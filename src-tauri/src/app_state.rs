use crate::connection::config::ConnectionSummary;
use crate::connection::credentials::CredentialStore;
use crate::db::{ConnectionRecord, Database};
use crate::error::AppError;
use crate::path_auth::PathAuthorizer;
use crate::paths;
use crate::preview::PreviewCache;
use crate::settings::AppSettings;
use crate::storage::Storage;
use crate::transfer::{SqliteRecorder, TauriEventSink, TransferManager};
use aws_sdk_s3::Client;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::sync::{Mutex, RwLock};

pub const DATABASE_FILE: &str = "clouddesk.db";

/// Transfers run three at a time. The semaphore is sized once at startup and
/// settings do not expose this value, so it is a constant rather than state.
const TRANSFER_CONCURRENCY: usize = 3;

pub struct ConnectedStorage {
    pub summary: ConnectionSummary,
    pub client: Client,
    pub storage: Option<Arc<dyn Storage>>,
}

pub struct AppState {
    pub db: Arc<Database>,
    pub connected: RwLock<Option<ConnectedStorage>>,
    pub settings: RwLock<AppSettings>,
    pub credentials: Mutex<CredentialStore>,
    pub transfers: Arc<TransferManager>,
    pub paths: Mutex<PathAuthorizer>,
    pub previews: Arc<PreviewCache>,
}

impl AppState {
    pub fn new(app: &AppHandle) -> Result<Self, AppError> {
        let config_dir = paths::config_dir(app)?;
        let db = Arc::new(Database::open(&config_dir.join(DATABASE_FILE))?);
        let settings = db.load_settings()?;
        let credentials = CredentialStore::new();
        let transfers = Arc::new(TransferManager::new(
            TRANSFER_CONCURRENCY,
            Arc::new(TauriEventSink::new(app.clone())),
            Some(Arc::new(SqliteRecorder::new(db.clone()))),
        ));
        let previews = Arc::new(PreviewCache::new(paths::preview_dir(app)?));

        Ok(Self {
            db,
            connected: RwLock::new(None),
            settings: RwLock::new(settings),
            credentials: Mutex::new(credentials),
            transfers,
            paths: Mutex::new(PathAuthorizer::default()),
            previews,
        })
    }

    /// The connection the app reconnects to on startup.
    pub fn active_connection(&self) -> Result<Option<ConnectionRecord>, AppError> {
        match self.db.active_connection_id()? {
            Some(id) => self.db.get_connection(&id),
            None => Ok(None),
        }
    }
}
