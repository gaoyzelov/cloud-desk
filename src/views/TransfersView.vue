<script setup lang="ts">
import { ArrowUpDown, Trash2 } from "@lucide/vue";
import { NButton, NTag, useDialog, useMessage } from "naive-ui";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import EmptyState from "../components/EmptyState.vue";
import ErrorState from "../components/ErrorState.vue";
import PageHeader from "../components/PageHeader.vue";
import SegmentedTabs from "../components/SegmentedTabs.vue";
import TransferList from "../components/TransferList.vue";
import { api } from "../services/tauri";
import { useTransfersStore } from "../stores/transfers";
import type {
  HistoryCursor,
  TaskStatus,
  TransferHistoryEntry,
  TransferHistoryStats,
} from "../types/contracts";
import { mergeHistoryPages } from "../utils/transfer";
import type { TransferFilter } from "../utils/transfer";
import { toMessage } from "../utils/errorMessages";
import { notifyError } from "../utils/notifyError";

const store = useTransfersStore();
const message = useMessage();
const dialog = useDialog();
const router = useRouter();

const filters: Array<{ key: TransferFilter | "history"; label: string }> = [
  { key: "all", label: "全部" },
  { key: "active", label: "传输中" },
  { key: "succeeded", label: "已完成" },
  { key: "failed", label: "失败/取消" },
  { key: "history", label: "历史" },
];

const HISTORY_PAGE_SIZE = 50;
const showHistory = ref(false);
const history = ref<TransferHistoryEntry[]>([]);
const historyLoading = ref(false);
const historyLoadingMore = ref(false);
const historyHasMore = ref(false);
const clearingHistory = ref(false);
const historyCursor = ref<HistoryCursor | null>(null);
// Bumped whenever the loaded page is invalidated (clear, reload) so an
// in-flight response cannot write stale entries or a stale cursor back.
let historyEpoch = 0;
const historyStats = ref<TransferHistoryStats>({
  succeeded: 0,
  failed: 0,
  cancelled: 0,
});
let statsTimer: ReturnType<typeof setTimeout> | null = null;

async function refreshHistoryStats() {
  try {
    historyStats.value = await api.getTransferHistoryStats();
  } catch {
    // Statistics are supplementary; keep the previous numbers on failure.
  }
}

// Terminal tasks are archived immediately, so coalesce bursts of completions
// into a single aggregate query instead of one per event. Each source is a
// plain number: a single-function source returning an array would compare by
// reference and fire on every progress tick, resetting the timer forever.
function scheduleStatsRefresh() {
  if (statsTimer !== null) {
    clearTimeout(statsTimer);
  }
  statsTimer = setTimeout(() => {
    statsTimer = null;
    void refreshHistoryStats();
  }, 300);
}

async function loadHistory() {
  if (historyLoading.value) {
    return;
  }
  const epoch = ++historyEpoch;
  historyLoading.value = true;
  try {
    const page = await api.listTransferHistory(HISTORY_PAGE_SIZE, null);
    if (epoch !== historyEpoch) {
      return;
    }
    history.value = page.entries;
    historyCursor.value = page.nextCursor;
    historyHasMore.value = page.nextCursor !== null;
  } catch {
    if (epoch === historyEpoch) {
      message.error("读取传输历史失败");
    }
  } finally {
    // Always reset: a stale response must not leave the tab stuck in a
    // loading state that blocks future reloads.
    historyLoading.value = false;
  }
}

async function loadMoreHistory() {
  if (historyLoadingMore.value || !historyHasMore.value) {
    return;
  }
  const epoch = historyEpoch;
  historyLoadingMore.value = true;
  try {
    const page = await api.listTransferHistory(HISTORY_PAGE_SIZE, historyCursor.value);
    if (epoch !== historyEpoch) {
      return;
    }
    history.value = mergeHistoryPages(history.value, page.entries);
    historyCursor.value = page.nextCursor;
    historyHasMore.value = page.nextCursor !== null;
  } catch {
    message.error("读取更多历史失败");
  } finally {
    historyLoadingMore.value = false;
  }
}

function handleClearHistory() {
  if (clearingHistory.value) {
    return;
  }
  dialog.warning({
    title: "清空传输历史",
    content:
      "将删除所有已归档的传输历史（包括尚未加载到列表里的记录），此操作不可恢复。正在进行的传输不受影响。",
    positiveText: "清空",
    negativeText: "取消",
    onPositiveClick: async () => {
      clearingHistory.value = true;
      try {
        await api.clearTransferHistory();
        historyEpoch += 1;
        history.value = [];
        historyCursor.value = null;
        historyHasMore.value = false;
        historyStats.value = { succeeded: 0, failed: 0, cancelled: 0 };
        message.success("传输历史已清空");
      } catch {
        message.error("清空传输历史失败");
      } finally {
        clearingHistory.value = false;
      }
    },
  });
}

const hasError = computed(() =>
  Boolean(store.error && store.tasks.length === 0 && !store.initializing),
);

onMounted(() => {
  void store.init();
  void refreshHistoryStats();
});

watch([() => store.counts.succeeded, () => store.counts.failed, () => store.counts.cancelled], () =>
  scheduleStatsRefresh(),
);

onBeforeUnmount(() => {
  if (statsTimer !== null) {
    clearTimeout(statsTimer);
  }
});

function handleFilter(key: string) {
  if (key === "history") {
    showHistory.value = true;
    void loadHistory();
    return;
  }
  showHistory.value = false;
  store.setFilter(key as TransferFilter);
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

function formatTime(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString();
}

function historyStatusLabel(status: TaskStatus): string {
  switch (status) {
    case "succeeded":
      return "完成";
    case "failed":
      return "失败";
    case "cancelled":
      return "已取消";
    case "running":
      return "传输中";
    default:
      return "排队中";
  }
}

function historyStatusType(status: TaskStatus): "success" | "error" | "default" {
  if (status === "succeeded") {
    return "success";
  }
  if (status === "failed") {
    return "error";
  }
  return "default";
}

async function handleCancel(id: string) {
  try {
    await store.cancel(id);
  } catch {
    notifyError(message, store.error?.code, toMessage(store.error?.code, "取消传输失败").title);
  }
}

async function handleRetry(id: string) {
  try {
    await store.retry(id);
  } catch {
    notifyError(message, store.error?.code, toMessage(store.error?.code, "重试失败").title);
  }
}
</script>

<template>
  <section class="transfers-page page">
    <PageHeader title="传输列表" subtitle="上传与下载任务会显示在这里，统计包含已归档历史">
      <div class="stats">
        <span class="stat">
          <strong>{{ store.counts.active }}</strong>
          <span>进行中</span>
        </span>
        <span class="stat">
          <strong>{{ historyStats.succeeded }}</strong>
          <span>已完成</span>
        </span>
        <span class="stat">
          <strong>{{ historyStats.failed + historyStats.cancelled }}</strong>
          <span>失败/取消</span>
        </span>
      </div>
    </PageHeader>

    <SegmentedTabs
      :model-value="showHistory ? 'history' : store.filter"
      class="transfer-tabs"
      :items="filters"
      aria-label="传输任务筛选"
      @update:model-value="handleFilter"
    />

    <div v-if="showHistory" class="panel history-panel">
      <div v-if="history.length > 0" class="history-head">
        <span class="history-count">已加载 {{ history.length }} 条</span>
        <n-button
          size="small"
          quaternary
          type="error"
          :loading="clearingHistory"
          :disabled="historyLoading || historyLoadingMore"
          @click="handleClearHistory"
        >
          <template #icon><Trash2 :size="14" /></template>
          清空历史
        </n-button>
      </div>
      <div v-if="history.length === 0" class="history-empty">
        {{ historyLoading ? "正在读取历史…" : "暂无历史记录" }}
      </div>
      <div v-for="entry in history" :key="`${entry.taskId}-${entry.attempt}`" class="history-row">
        <div class="history-copy">
          <div class="history-name">{{ entry.fileName }}</div>
          <div class="history-meta">
            {{ entry.kind === "upload" ? "上传" : "下载" }}
            · {{ formatTime(entry.finishedAt) }} · {{ formatBytes(entry.bytes) }}
            <template v-if="entry.attempt > 1"> · 第 {{ entry.attempt }} 次 </template>
          </div>
        </div>
        <n-tag size="small" :type="historyStatusType(entry.status)" :bordered="false">
          {{ historyStatusLabel(entry.status) }}
        </n-tag>
      </div>
      <div v-if="historyHasMore" class="history-more">
        <n-button
          size="small"
          :loading="historyLoadingMore"
          :disabled="clearingHistory || historyLoading"
          @click="loadMoreHistory"
        >
          加载更多
        </n-button>
      </div>
      <div v-else-if="history.length > 0" class="history-more history-end">已显示全部历史</div>
    </div>

    <div v-else-if="hasError" class="panel state-panel">
      <ErrorState
        title="传输列表加载失败"
        :description="toMessage(store.error?.code, '请稍后重试').advice"
        @retry="store.init()"
      />
    </div>

    <div v-else-if="store.filtered.length === 0" class="panel state-panel">
      <EmptyState
        title="暂无传输任务"
        description="上传或下载文件后，任务会显示在这里。"
        action-label="去全部文件"
        @action="router.push('/files')"
      >
        <template #icon><ArrowUpDown :size="24" /></template>
      </EmptyState>
    </div>

    <TransferList v-else :tasks="store.filtered" @cancel="handleCancel" @retry="handleRetry" />
  </section>
</template>

<style scoped>
.transfers-page {
  width: 100%;
}

.transfer-tabs {
  margin-bottom: 12px;
}

.history-panel {
  padding: 4px 16px;
}

.history-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 0;
}

.history-count {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.history-empty {
  padding: 32px 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-body);
  text-align: center;
}

.history-more {
  display: flex;
  justify-content: center;
  padding: 14px 0 6px;
}

.history-end {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.history-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 0;
  border-bottom: 1px solid var(--color-border);
}

.history-row:last-child {
  border-bottom: 0;
}

.history-copy {
  min-width: 0;
}

.history-name {
  overflow: hidden;
  font-size: var(--font-size-table);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.history-meta {
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.stats {
  display: flex;
  gap: 18px;
  padding-top: 1px;
}

.stat {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  white-space: nowrap;
}

.stat strong {
  color: var(--color-text);
  font-size: 17px;
  font-weight: 650;
  line-height: 1.2;
}
</style>
