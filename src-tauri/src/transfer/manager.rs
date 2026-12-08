use super::events::TransferEventSink;
use super::task::{TaskStatus, TransferReporter, TransferSpec, TransferTask};
use crate::error::{AppError, error_code};
use indexmap::IndexMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

struct TaskInner {
    data: Mutex<TransferTask>,
    spec: TransferSpec,
    cancel: Mutex<CancellationToken>,
    /// Set when the session is cleared; a runner finishing afterwards must not
    /// emit events for a task the UI no longer knows about.
    stale: AtomicBool,
}

impl TaskInner {
    fn token(&self) -> CancellationToken {
        self.cancel.lock().unwrap().clone()
    }

    fn reset_token(&self) {
        *self.cancel.lock().unwrap() = CancellationToken::new();
    }
}

pub struct TransferManager {
    tasks: RwLock<IndexMap<String, Arc<TaskInner>>>,
    semaphore: Arc<Semaphore>,
    sink: Arc<dyn TransferEventSink>,
    recorder: Option<Arc<dyn TaskRecorder>>,
}

/// Archives terminal tasks (success, failure, cancellation) to persistent
/// storage. Implementations must not block for long: the call happens on the
/// task runner's thread.
pub trait TaskRecorder: Send + Sync {
    fn record(&self, task: &TransferTask);
}

impl TransferManager {
    pub fn new(
        concurrency: usize,
        sink: Arc<dyn TransferEventSink>,
        recorder: Option<Arc<dyn TaskRecorder>>,
    ) -> Self {
        Self {
            tasks: RwLock::new(IndexMap::new()),
            semaphore: Arc::new(Semaphore::new(concurrency.max(1))),
            sink,
            recorder,
        }
    }

    pub fn enqueue(&self, spec: TransferSpec) -> String {
        let id = Uuid::new_v4().to_string();
        let task = TransferTask {
            id: id.clone(),
            kind: spec.kind,
            file_name: spec.file_name.clone(),
            source: spec.source.clone(),
            destination: spec.destination.clone(),
            status: TaskStatus::Queued,
            transferred_bytes: 0,
            total_bytes: spec.total_bytes,
            attempt: 1,
            connection_id: spec.connection_id.clone(),
            error_code: None,
            error_message: None,
            speed_bytes_per_sec: None,
        };
        let inner = Arc::new(TaskInner {
            data: Mutex::new(task),
            spec,
            cancel: Mutex::new(CancellationToken::new()),
            stale: AtomicBool::new(false),
        });

        self.tasks
            .write()
            .unwrap()
            .insert(id.clone(), inner.clone());
        self.emit(&inner);
        let attempt = 1;
        let token = inner.token();
        self.spawn_runner(inner, attempt, token);
        id
    }

    pub fn snapshot(&self) -> Vec<TransferTask> {
        self.tasks
            .read()
            .unwrap()
            .values()
            .map(|inner| inner.data.lock().unwrap().clone())
            .collect()
    }

    pub fn active_count(&self) -> usize {
        self.tasks
            .read()
            .unwrap()
            .values()
            .filter(|inner| {
                matches!(
                    inner.data.lock().unwrap().status,
                    TaskStatus::Queued | TaskStatus::Running
                )
            })
            .count()
    }

    pub fn cancel(&self, id: &str) -> Result<(), AppError> {
        let inner = self.get(id)?;
        inner.token().cancel();

        let snapshot = {
            let mut data = inner.data.lock().unwrap();
            if matches!(data.status, TaskStatus::Queued | TaskStatus::Running) {
                data.status = TaskStatus::Cancelled;
                data.speed_bytes_per_sec = None;
                Some(data.clone())
            } else {
                None
            }
        };
        if let Some(task) = snapshot {
            self.sink.task_changed(&task);
            self.record(&task);
        }
        Ok(())
    }

    pub fn retry(&self, id: &str) -> Result<String, AppError> {
        let inner = self.get(id)?;
        let snapshot = {
            let mut data = inner.data.lock().unwrap();
            if !matches!(data.status, TaskStatus::Failed | TaskStatus::Cancelled) {
                return Err(AppError::new(
                    error_code::INVALID_CONFIG,
                    "只有失败或已取消的任务可以重试",
                    false,
                ));
            }
            data.status = TaskStatus::Queued;
            data.transferred_bytes = 0;
            data.total_bytes = inner.spec.total_bytes;
            data.attempt += 1;
            data.error_code = None;
            data.error_message = None;
            data.speed_bytes_per_sec = None;
            data.clone()
        };

        inner.reset_token();
        self.sink.task_changed(&snapshot);
        let attempt = snapshot.attempt;
        let token = inner.token();
        self.spawn_runner(inner, attempt, token);
        Ok(id.to_string())
    }

    pub fn cancel_all(&self) {
        let ids: Vec<String> = self.tasks.read().unwrap().keys().cloned().collect();
        for id in ids {
            let _ = self.cancel(&id);
        }
    }

    pub fn clear_all(&self) {
        let mut tasks = self.tasks.write().unwrap();
        for inner in tasks.values() {
            // Mark first so any in-flight progress/finalize is dropped even if
            // it already captured the task before the map was cleared.
            inner.stale.store(true, Ordering::SeqCst);
            inner.token().cancel();
        }
        tasks.clear();
    }

    fn get(&self, id: &str) -> Result<Arc<TaskInner>, AppError> {
        self.tasks
            .read()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::new(error_code::OBJECT_NOT_FOUND, "传输任务不存在", false))
    }

    fn emit(&self, inner: &TaskInner) {
        let task = inner.data.lock().unwrap().clone();
        self.sink.task_changed(&task);
    }

    fn record(&self, task: &TransferTask) {
        if let Some(recorder) = &self.recorder {
            recorder.record(task);
        }
    }

    fn spawn_runner(&self, inner: Arc<TaskInner>, attempt: u32, token: CancellationToken) {
        let semaphore = self.semaphore.clone();
        let sink = self.sink.clone();
        let recorder = self.recorder.clone();

        tokio::spawn(async move {
            let permit = match semaphore.acquire().await {
                Ok(permit) => permit,
                Err(_) => return,
            };

            if inner.data.lock().unwrap().attempt != attempt {
                drop(permit);
                return;
            }
            if token.is_cancelled() {
                drop(permit);
                return;
            }

            if let Err(error) = inner.spec.job.preflight().await {
                let (status, error) = if token.is_cancelled() {
                    (TaskStatus::Cancelled, None)
                } else {
                    (TaskStatus::Failed, Some(error))
                };
                finalize(&inner, &sink, recorder.as_ref(), attempt, status, error);
                drop(permit);
                return;
            }

            if token.is_cancelled() {
                finalize(
                    &inner,
                    &sink,
                    recorder.as_ref(),
                    attempt,
                    TaskStatus::Cancelled,
                    None,
                );
                drop(permit);
                return;
            }

            {
                let mut data = inner.data.lock().unwrap();
                if data.attempt != attempt {
                    drop(data);
                    drop(permit);
                    return;
                }
                data.status = TaskStatus::Running;
                data.speed_bytes_per_sec = None;
                let snapshot = data.clone();
                drop(data);
                sink.task_changed(&snapshot);
            }

            let reporter: Arc<dyn TransferReporter> = Arc::new(TaskReporter {
                inner: inner.clone(),
                sink: sink.clone(),
                attempt,
                state: Mutex::new(ReporterState {
                    last_emit: Instant::now() - PROGRESS_INTERVAL,
                    last_bytes: 0,
                    last_instant: Instant::now(),
                }),
            });

            let result = inner.spec.job.run(token.clone(), reporter).await;
            let status = if token.is_cancelled() {
                TaskStatus::Cancelled
            } else {
                match &result {
                    Ok(()) => TaskStatus::Succeeded,
                    Err(error) if error.code == error_code::CANCELLED => TaskStatus::Cancelled,
                    Err(_) => TaskStatus::Failed,
                }
            };
            let error = result
                .err()
                .filter(|error| error.code != error_code::CANCELLED);
            finalize(&inner, &sink, recorder.as_ref(), attempt, status, error);
            drop(permit);
        });
    }
}

fn finalize(
    inner: &Arc<TaskInner>,
    sink: &Arc<dyn TransferEventSink>,
    recorder: Option<&Arc<dyn TaskRecorder>>,
    attempt: u32,
    status: TaskStatus,
    error: Option<AppError>,
) {
    let snapshot = {
        let mut data = inner.data.lock().unwrap();
        if data.attempt != attempt {
            return;
        }
        if data.status == TaskStatus::Cancelled && status == TaskStatus::Cancelled {
            return;
        }
        let status = if data.status == TaskStatus::Cancelled {
            TaskStatus::Cancelled
        } else {
            status
        };
        data.status = status;
        data.error_code = error.as_ref().map(|error| error.code.clone());
        data.error_message = error.as_ref().map(|error| error.message.clone());
        data.speed_bytes_per_sec = None;
        data.clone()
    };
    if inner.stale.load(Ordering::SeqCst) {
        // The session moved on: keep the archive row for the history, but keep
        // the task out of the cleared UI list.
        if let Some(recorder) = recorder {
            recorder.record(&snapshot);
        }
        return;
    }
    sink.task_changed(&snapshot);
    if let Some(recorder) = recorder {
        recorder.record(&snapshot);
    }
}

struct ReporterState {
    last_emit: Instant,
    last_bytes: u64,
    last_instant: Instant,
}

struct TaskReporter {
    inner: Arc<TaskInner>,
    sink: Arc<dyn TransferEventSink>,
    attempt: u32,
    state: Mutex<ReporterState>,
}

impl TransferReporter for TaskReporter {
    fn set_total(&self, total: u64) {
        let mut data = self.inner.data.lock().unwrap();
        if data.attempt != self.attempt {
            return;
        }
        data.total_bytes = Some(total);
    }

    fn progress(&self, transferred: u64) {
        if self.inner.stale.load(Ordering::SeqCst) {
            return;
        }
        let snapshot = {
            let mut data = self.inner.data.lock().unwrap();
            if data.attempt != self.attempt
                || matches!(
                    data.status,
                    TaskStatus::Succeeded | TaskStatus::Failed | TaskStatus::Cancelled
                )
            {
                return;
            }
            data.transferred_bytes = transferred;

            let mut state = self.state.lock().unwrap();
            let now = Instant::now();
            let elapsed = now.duration_since(state.last_instant).as_secs_f64();
            if elapsed > 0.0 {
                let delta = transferred.saturating_sub(state.last_bytes);
                data.speed_bytes_per_sec = Some((delta as f64 / elapsed) as u64);
                state.last_bytes = transferred;
                state.last_instant = now;
            }

            let should_emit = now.duration_since(state.last_emit) >= PROGRESS_INTERVAL;
            if should_emit {
                state.last_emit = now;
                Some(data.clone())
            } else {
                None
            }
        };

        if let Some(task) = snapshot {
            self.sink.task_changed(&task);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::task::{TaskKind, TransferJob};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::time::sleep;

    #[derive(Default)]
    struct RecordingSink {
        tasks: Mutex<Vec<TransferTask>>,
    }

    impl TransferEventSink for RecordingSink {
        fn task_changed(&self, task: &TransferTask) {
            self.tasks.lock().unwrap().push(task.clone());
        }
    }

    impl RecordingSink {
        fn statuses(&self, id: &str) -> Vec<TaskStatus> {
            self.tasks
                .lock()
                .unwrap()
                .iter()
                .filter(|task| task.id == id)
                .map(|task| task.status)
                .collect()
        }
    }

    struct BlockingJob {
        started: AtomicUsize,
        release: Semaphore,
    }

    impl Default for BlockingJob {
        fn default() -> Self {
            Self {
                started: AtomicUsize::new(0),
                release: Semaphore::new(0),
            }
        }
    }

    impl BlockingJob {
        async fn wait_started(&self, count: usize) {
            for _ in 0..400 {
                if self.started.load(Ordering::SeqCst) >= count {
                    return;
                }
                sleep(Duration::from_millis(5)).await;
            }
            panic!("timed out waiting for {count} started jobs");
        }

        fn release_one(&self) {
            self.release.add_permits(1);
        }
    }

    #[async_trait::async_trait]
    impl TransferJob for BlockingJob {
        async fn preflight(&self) -> Result<(), AppError> {
            Ok(())
        }

        async fn run(
            &self,
            _cancel: CancellationToken,
            reporter: Arc<dyn TransferReporter>,
        ) -> Result<(), AppError> {
            self.started.fetch_add(1, Ordering::SeqCst);
            let _permit = self.release.acquire().await.unwrap();
            reporter.progress(1);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FlakyJob {
        attempts: AtomicUsize,
        preflights: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl TransferJob for FlakyJob {
        async fn preflight(&self) -> Result<(), AppError> {
            self.preflights.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        async fn run(
            &self,
            _cancel: CancellationToken,
            reporter: Arc<dyn TransferReporter>,
        ) -> Result<(), AppError> {
            let attempt = self.attempts.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt == 1 {
                return Err(AppError::new(
                    error_code::TRANSFER_FAILED,
                    "first attempt failed",
                    true,
                ));
            }
            reporter.progress(10);
            Ok(())
        }
    }

    fn upload_spec(name: String, job: Arc<dyn TransferJob>) -> TransferSpec {
        TransferSpec {
            kind: TaskKind::Upload,
            file_name: name.clone(),
            source: format!("C:/tmp/{name}"),
            destination: format!("s3://docs/{name}"),
            total_bytes: Some(10),
            connection_id: None,
            job,
        }
    }

    fn manager() -> (Arc<TransferManager>, Arc<RecordingSink>) {
        let sink = Arc::new(RecordingSink::default());
        let manager = Arc::new(TransferManager::new(3, sink.clone(), None));
        (manager, sink)
    }

    async fn wait_for_status(manager: &TransferManager, id: &str, status: TaskStatus) {
        for _ in 0..400 {
            if manager
                .snapshot()
                .iter()
                .any(|task| task.id == id && task.status == status)
            {
                return;
            }
            sleep(Duration::from_millis(5)).await;
        }
        panic!("task {id} did not reach {status:?}");
    }

    #[tokio::test]
    async fn runs_at_most_three_tasks_and_queues_the_fourth() {
        let job = Arc::new(BlockingJob::default());
        let (manager, _) = manager();

        for index in 0..4 {
            manager.enqueue(upload_spec(format!("f{index}.txt"), job.clone()));
        }

        job.wait_started(3).await;
        let snapshot = manager.snapshot();
        assert_eq!(
            snapshot
                .iter()
                .filter(|task| task.status == TaskStatus::Running)
                .count(),
            3
        );
        assert_eq!(
            snapshot
                .iter()
                .filter(|task| task.status == TaskStatus::Queued)
                .count(),
            1
        );

        job.release_one();
        job.wait_started(4).await;
        manager.cancel_all();
    }

    #[tokio::test]
    async fn cancelling_queued_task_never_runs() {
        let job = Arc::new(BlockingJob::default());
        let (manager, _) = manager();

        let mut ids = Vec::new();
        for index in 0..4 {
            ids.push(manager.enqueue(upload_spec(format!("q{index}.txt"), job.clone())));
        }

        job.wait_started(3).await;
        let queued = manager
            .snapshot()
            .into_iter()
            .find(|task| task.status == TaskStatus::Queued)
            .expect("one queued task");
        manager.cancel(&queued.id).unwrap();
        assert_eq!(
            manager
                .snapshot()
                .into_iter()
                .find(|task| task.id == queued.id)
                .unwrap()
                .status,
            TaskStatus::Cancelled
        );

        job.release_one();
        sleep(Duration::from_millis(80)).await;
        assert_eq!(job.started.load(Ordering::SeqCst), 3);
        manager.cancel_all();
        assert_eq!(ids.len(), 4);
    }

    #[tokio::test]
    async fn cancelling_then_retrying_a_queued_task_runs_it_once() {
        let job = Arc::new(BlockingJob::default());
        let (manager, _) = manager();

        for index in 0..4 {
            manager.enqueue(upload_spec(format!("r{index}.txt"), job.clone()));
        }
        job.wait_started(3).await;

        let queued = manager
            .snapshot()
            .into_iter()
            .find(|task| task.status == TaskStatus::Queued)
            .expect("one queued task");
        manager.cancel(&queued.id).unwrap();
        manager.retry(&queued.id).unwrap();

        job.release_one();
        job.wait_started(4).await;
        sleep(Duration::from_millis(80)).await;
        assert_eq!(
            job.started.load(Ordering::SeqCst),
            4,
            "the cancelled runner must not execute after retry"
        );

        job.release_one();
        wait_for_status(&manager, &queued.id, TaskStatus::Succeeded).await;
        manager.cancel_all();
    }

    #[tokio::test]
    async fn clear_all_removes_task_history() {
        let job = Arc::new(BlockingJob::default());
        let (manager, _) = manager();
        manager.enqueue(upload_spec("clear.txt".into(), job));

        manager.clear_all();

        assert!(manager.snapshot().is_empty());
        assert_eq!(manager.active_count(), 0);
    }

    #[tokio::test]
    async fn cleared_tasks_do_not_emit_late_events() {
        let job = Arc::new(BlockingJob::default());
        let sink = Arc::new(RecordingSink::default());
        let manager = TransferManager::new(3, sink.clone(), None);

        manager.enqueue(upload_spec("ghost.txt".into(), job.clone()));
        job.wait_started(1).await;

        manager.clear_all();
        let emitted_after_clear = sink.tasks.lock().unwrap().len();

        // Let the runner finish after the session was cleared.
        job.release_one();
        sleep(Duration::from_millis(80)).await;

        assert_eq!(
            sink.tasks.lock().unwrap().len(),
            emitted_after_clear,
            "a stale runner must not resurrect the cleared task"
        );
        assert!(manager.snapshot().is_empty());
    }

    #[derive(Default)]
    struct RecordingRecorder {
        tasks: Mutex<Vec<TransferTask>>,
    }

    impl TaskRecorder for RecordingRecorder {
        fn record(&self, task: &TransferTask) {
            self.tasks.lock().unwrap().push(task.clone());
        }
    }

    #[tokio::test]
    async fn recorder_receives_terminal_tasks() {
        let job = Arc::new(FlakyJob::default());
        let sink = Arc::new(RecordingSink::default());
        let recorder = Arc::new(RecordingRecorder::default());
        let manager = TransferManager::new(3, sink, Some(recorder.clone()));

        let id = manager.enqueue(upload_spec("record.txt".into(), job));
        wait_for_status(&manager, &id, TaskStatus::Failed).await;
        for _ in 0..100 {
            if recorder.tasks.lock().unwrap().len() == 1 {
                break;
            }
            sleep(Duration::from_millis(5)).await;
        }

        let recorded = recorder.tasks.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].id, id);
        assert_eq!(recorded[0].status, TaskStatus::Failed);
    }

    #[tokio::test]
    async fn retry_increments_attempt_and_emits_succeeded_once() {
        let job = Arc::new(FlakyJob::default());
        let sink = Arc::new(RecordingSink::default());
        let manager = TransferManager::new(3, sink.clone(), None);

        let id = manager.enqueue(upload_spec("retry.txt".into(), job.clone()));
        wait_for_status(&manager, &id, TaskStatus::Failed).await;

        manager.retry(&id).unwrap();
        wait_for_status(&manager, &id, TaskStatus::Succeeded).await;

        let task = manager
            .snapshot()
            .into_iter()
            .find(|task| task.id == id)
            .unwrap();
        assert_eq!(task.attempt, 2);
        assert!(task.error_code.is_none());
        assert_eq!(
            sink.statuses(&id)
                .iter()
                .filter(|status| **status == TaskStatus::Succeeded)
                .count(),
            1
        );
        assert_eq!(job.preflights.load(Ordering::SeqCst), 2);
    }
}
