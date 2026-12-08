use crate::app_state::{AppState, ConnectedStorage};
use crate::connection::{
    BucketInfo, ConnectionInput, ConnectionSummary, CreateBucketResult, EndpointProfile, Provider,
    S3Credentials, buckets, build_client, credential_user, ensure_connection_switch_allowed,
    summary_switches, validate_bucket, validate_probe,
};
use crate::db::ConnectionRecord;
use crate::error::{AppError, error_code};
use crate::storage::{S3Storage, Storage};
use aws_sdk_s3::Client;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub ok: bool,
    pub code: Option<String>,
    pub message: String,
    pub detail: Option<String>,
}

fn storage_for(client: &Client, bucket: &str) -> Arc<dyn Storage> {
    Arc::new(S3Storage::new(client.clone(), bucket.to_string()))
}

async fn session_client(state: &AppState) -> Result<Client, AppError> {
    let connected = state.connected.read().await;
    connected
        .as_ref()
        .map(|connected| connected.client.clone())
        .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "尚未连接存储空间", false))
}

/// Uses the submitted keys when present, otherwise the keyring entry of the
/// connection being edited. A brand-new connection therefore must submit keys.
async fn resolve_credentials(
    validated: &ConnectionInput,
    id: &str,
    state: &AppState,
) -> Result<S3Credentials, AppError> {
    if let (Some(access_key), Some(secret_key)) =
        (validated.access_key.clone(), validated.secret_key.clone())
    {
        return Ok(S3Credentials {
            access_key,
            secret_key,
        });
    }

    let stored = state
        .credentials
        .lock()
        .await
        .load(&credential_user(id))?
        .ok_or_else(|| {
            AppError::new(
                error_code::INVALID_CONFIG,
                "请填写 Access Key 与 Secret Key",
                false,
            )
        })?;
    Ok(S3Credentials {
        access_key: stored.0,
        secret_key: stored.1,
    })
}

fn provider_label(provider: Provider) -> &'static str {
    match provider {
        Provider::Minio => "MinIO",
        Provider::AliyunOss => "阿里云 OSS",
    }
}

fn default_connection_name(provider: Provider, existing: &[ConnectionRecord]) -> String {
    let same_provider = existing
        .iter()
        .filter(|record| record.provider == provider)
        .count();
    format!("{} {}", provider_label(provider), same_provider + 1)
}

struct AccessOutcome {
    code: Option<String>,
    message: String,
}

/// Verifies that the credentials can reach the service. A missing ListBuckets
/// permission (or an implementation without it) still counts as connected.
async fn verify_access(client: &Client) -> Result<AccessOutcome, AppError> {
    match buckets::list(client).await {
        Ok(buckets) => Ok(AccessOutcome {
            code: None,
            message: if buckets.is_empty() {
                "凭证可用，账号下暂无存储桶".to_string()
            } else {
                format!("凭证可用，已获取 {} 个存储桶", buckets.len())
            },
        }),
        Err(error) if error.code == error_code::ACCESS_DENIED => Ok(AccessOutcome {
            code: Some(error.code),
            message: error.message,
        }),
        Err(error) if error.code == error_code::LIST_BUCKETS_UNSUPPORTED => Ok(AccessOutcome {
            code: Some(error.code),
            message: error.message,
        }),
        Err(error) => Err(error),
    }
}

/// Outcome of verifying the saved bucket during connect/activate.
enum BucketProbe {
    /// Verified reachable, or no bucket configured.
    Ready {
        bucket: Option<String>,
        storage: Option<Arc<dyn Storage>>,
    },
    /// Verified missing (404); the saved bucket should be cleared.
    Missing,
    /// Inconclusive (denied, unreachable, server error): keep the saved bucket
    /// and hand back a storage so later calls surface the real error.
    Unverified {
        bucket: String,
        storage: Arc<dyn Storage>,
    },
}

impl BucketProbe {
    /// Bucket to persist and the storage to use for this session. Only a
    /// confirmed 404 clears the saved value; an inconclusive probe keeps it so
    /// a permission hiccup cannot wipe the user's configuration.
    fn into_saved(self) -> (Option<String>, Option<Arc<dyn Storage>>) {
        match self {
            BucketProbe::Ready { bucket, storage } => (bucket, storage),
            BucketProbe::Missing => (None, None),
            BucketProbe::Unverified { bucket, storage } => (Some(bucket), Some(storage)),
        }
    }
}

async fn probe_bucket(client: &Client, bucket: Option<String>) -> BucketProbe {
    let Some(bucket) = bucket else {
        return BucketProbe::Ready {
            bucket: None,
            storage: None,
        };
    };
    let candidate = storage_for(client, &bucket);
    match candidate.test().await {
        Ok(()) => BucketProbe::Ready {
            bucket: Some(bucket),
            storage: Some(candidate),
        },
        Err(error) if keeps_saved_bucket(&error) => {
            tracing::warn!(
                code = %error.code,
                bucket = %bucket,
                "bucket probe was inconclusive; keeping the saved bucket"
            );
            BucketProbe::Unverified {
                bucket,
                storage: candidate,
            }
        }
        Err(_) => BucketProbe::Missing,
    }
}

/// Only a confirmed missing bucket may clear the stored value. Denied or
/// unreachable buckets are inconclusive and must leave the configuration alone.
fn keeps_saved_bucket(error: &AppError) -> bool {
    error.code != error_code::OBJECT_NOT_FOUND
}

#[tauri::command]
pub async fn test_connection(
    input: ConnectionInput,
    state: State<'_, AppState>,
) -> Result<Diagnostic, AppError> {
    let (validated, profile) = validate_probe(&input)?;
    let id = validated.id.clone().unwrap_or_default();
    let credentials = resolve_credentials(&validated, &id, &state).await?;
    let client = build_client(&profile, credentials)?;

    match verify_access(&client).await {
        Ok(outcome) => Ok(Diagnostic {
            ok: true,
            code: outcome.code,
            message: outcome.message,
            detail: None,
        }),
        Err(error) => Ok(Diagnostic {
            ok: false,
            code: Some(error.code),
            message: error.message,
            detail: error.detail,
        }),
    }
}

#[tauri::command]
pub async fn save_connection(
    input: ConnectionInput,
    state: State<'_, AppState>,
) -> Result<ConnectionSummary, AppError> {
    let (validated, profile) = validate_probe(&input)?;
    let id = validated
        .id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let existing = state.db.get_connection(&id)?;
    let active_id = state.db.active_connection_id()?;
    let session_summary = state
        .connected
        .read()
        .await
        .as_ref()
        .map(|connected| connected.summary.clone());
    // Saving a brand-new connection also makes it active, matching the "save
    // and connect" action in the settings form.
    let becomes_active =
        validated.id.is_none() || active_id.is_none() || active_id.as_deref() == Some(id.as_str());

    if becomes_active {
        ensure_connection_switch_allowed(
            session_summary.as_ref(),
            &id,
            &validated,
            state.transfers.active_count(),
        )?;
    }

    let credentials = resolve_credentials(&validated, &id, &state).await?;
    let client = build_client(&profile, credentials.clone())?;
    verify_access(&client).await?;

    let (active_bucket, storage) = probe_bucket(
        &client,
        existing.as_ref().and_then(|record| record.bucket.clone()),
    )
    .await
    .into_saved();

    let user = credential_user(&id);
    let (secure_storage_available, has_credential) =
        match (&validated.access_key, &validated.secret_key) {
            (Some(access_key), Some(secret_key)) => {
                let stored = state
                    .credentials
                    .lock()
                    .await
                    .save(&user, access_key, secret_key)?;
                // The old keyring entry may be stale when this save failed, so
                // only report a credential when the new secret was persisted.
                (stored, stored)
            }
            _ => {
                let store = state.credentials.lock().await;
                (store.secure_storage_available(), store.persisted(&user))
            }
        };

    let all = state.db.list_connections()?;
    let name = validated
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .or_else(|| existing.as_ref().map(|record| record.name.clone()))
        .unwrap_or_else(|| default_connection_name(validated.provider, &all));

    let record = ConnectionRecord {
        id: id.clone(),
        name,
        provider: validated.provider,
        endpoint: validated.endpoint.clone(),
        region: validated.region.clone(),
        bucket: active_bucket.clone(),
        allow_insecure_http: validated.allow_insecure_http,
        has_credential,
        // Timestamps are owned by the database.
        created_at: 0,
        updated_at: 0,
        last_used_at: existing.as_ref().and_then(|record| record.last_used_at),
    };
    state.db.upsert_connection(&record, becomes_active)?;
    if becomes_active {
        state.db.touch_connection(&id)?;
    }

    let previous_session_bucket = session_summary
        .as_ref()
        .and_then(|summary| summary.bucket.clone());
    let switching = becomes_active
        && (session_summary
            .as_ref()
            .is_some_and(|summary| summary.id != id || summary_switches(summary, &validated))
            || previous_session_bucket != active_bucket);
    if switching {
        state.previews.clear();
        state.transfers.clear_all();
    }

    let summary = record.summary(becomes_active, becomes_active, secure_storage_available);
    if becomes_active {
        *state.connected.write().await = Some(ConnectedStorage {
            summary: summary.clone(),
            client,
            storage,
        });
    }

    Ok(summary)
}

#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionSummary>, AppError> {
    let secure_storage_available = state.credentials.lock().await.secure_storage_available();
    let connected_id = state
        .connected
        .read()
        .await
        .as_ref()
        .map(|connected| connected.summary.id.clone());
    let active_id = state.db.active_connection_id()?;
    let records = state.db.list_connections()?;

    Ok(records
        .iter()
        .map(|record| {
            let active = active_id.as_deref() == Some(record.id.as_str());
            let connected = connected_id.as_deref() == Some(record.id.as_str());
            record.summary(active, connected, secure_storage_available)
        })
        .collect())
}

#[tauri::command]
pub async fn activate_connection(
    id: String,
    state: State<'_, AppState>,
) -> Result<ConnectionSummary, AppError> {
    if state.transfers.active_count() > 0 {
        return Err(AppError::new(
            error_code::TASKS_ACTIVE,
            "当前有传输任务，请完成或取消后再切换连接",
            false,
        ));
    }

    let record = state
        .db
        .get_connection(&id)?
        .ok_or_else(|| AppError::new(error_code::OBJECT_NOT_FOUND, "连接配置不存在", false))?;
    let credentials = state
        .credentials
        .lock()
        .await
        .load(&credential_user(&id))?
        .ok_or_else(|| {
            AppError::new(
                error_code::INVALID_CONFIG,
                "未找到该连接的访问密钥，请重新填写",
                false,
            )
        })?;

    let input = ConnectionInput {
        id: Some(record.id.clone()),
        name: Some(record.name.clone()),
        provider: record.provider,
        endpoint: record.endpoint.clone(),
        region: record.region.clone(),
        access_key: Some(credentials.0.clone()),
        secret_key: Some(credentials.1.clone()),
        allow_insecure_http: record.allow_insecure_http,
    };
    let (_validated, profile) = validate_probe(&input)?;
    let client = build_client(
        &profile,
        S3Credentials {
            access_key: credentials.0,
            secret_key: credentials.1,
        },
    )?;
    verify_access(&client).await?;

    let (bucket, storage) = probe_bucket(&client, record.bucket.clone())
        .await
        .into_saved();
    state.db.set_active_connection(Some(&id))?;
    state.db.update_bucket(&id, bucket.as_deref())?;
    state.db.touch_connection(&id)?;

    state.previews.clear();
    state.transfers.clear_all();

    let mut record = record;
    record.bucket = bucket;
    let secure_storage_available = state.credentials.lock().await.secure_storage_available();
    let summary = record.summary(true, true, secure_storage_available);
    *state.connected.write().await = Some(ConnectedStorage {
        summary: summary.clone(),
        client,
        storage,
    });
    Ok(summary)
}

#[tauri::command]
pub async fn delete_connection(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    let is_active = state.db.active_connection_id()?.as_deref() == Some(id.as_str());
    if is_active && state.transfers.active_count() > 0 {
        return Err(AppError::new(
            error_code::TASKS_ACTIVE,
            "当前有传输任务，请完成或取消后再删除连接",
            false,
        ));
    }

    state.db.delete_connection(&id)?;
    state.credentials.lock().await.delete(&credential_user(&id));

    if is_active {
        state.transfers.clear_all();
        state.previews.clear();
        *state.connected.write().await = None;
    }
    Ok(())
}

#[tauri::command]
pub async fn connect_saved(state: State<'_, AppState>) -> Result<ConnectionSummary, AppError> {
    let record = state
        .active_connection()?
        .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "尚未保存连接配置", false))?;
    let credentials = state
        .credentials
        .lock()
        .await
        .load(&credential_user(&record.id))?
        .ok_or_else(|| {
            AppError::new(
                error_code::INVALID_CONFIG,
                "未找到已保存的访问密钥，请重新填写",
                false,
            )
        })?;

    let input = ConnectionInput {
        id: Some(record.id.clone()),
        name: Some(record.name.clone()),
        provider: record.provider,
        endpoint: record.endpoint.clone(),
        region: record.region.clone(),
        access_key: Some(credentials.0.clone()),
        secret_key: Some(credentials.1.clone()),
        allow_insecure_http: record.allow_insecure_http,
    };
    let (_validated, profile) = validate_probe(&input)?;
    let client = build_client(
        &profile,
        S3Credentials {
            access_key: credentials.0,
            secret_key: credentials.1,
        },
    )?;
    verify_access(&client).await?;

    let (bucket, storage) = probe_bucket(&client, record.bucket.clone())
        .await
        .into_saved();
    if record.bucket != bucket {
        state.db.update_bucket(&record.id, bucket.as_deref())?;
    }
    state.db.touch_connection(&record.id)?;

    let mut record = record;
    record.bucket = bucket;
    let secure_storage_available = state.credentials.lock().await.secure_storage_available();
    let summary = record.summary(true, true, secure_storage_available);
    *state.connected.write().await = Some(ConnectedStorage {
        summary: summary.clone(),
        client,
        storage,
    });
    Ok(summary)
}

#[tauri::command]
pub async fn list_buckets(
    input: Option<ConnectionInput>,
    state: State<'_, AppState>,
) -> Result<Vec<BucketInfo>, AppError> {
    let client = match input {
        Some(input) => {
            let (validated, profile) = validate_probe(&input)?;
            let id = validated.id.clone().unwrap_or_default();
            let credentials = resolve_credentials(&validated, &id, &state).await?;
            build_client(&profile, credentials)?
        }
        None => session_client(&state).await?,
    };
    buckets::list(&client).await
}

#[tauri::command]
pub async fn create_bucket(
    input: Option<ConnectionInput>,
    bucket: String,
    state: State<'_, AppState>,
) -> Result<CreateBucketResult, AppError> {
    validate_bucket(&bucket)?;
    let (client, region, provider) = match input {
        Some(input) => {
            let (validated, profile, credentials) = resolve_probe(&input, &state).await?;
            let region = validated.region.clone();
            (
                build_client(&profile, credentials)?,
                region,
                validated.provider,
            )
        }
        None => {
            let connected = state.connected.read().await;
            let connected = connected.as_ref().ok_or_else(|| {
                AppError::new(error_code::INVALID_CONFIG, "尚未连接存储空间", false)
            })?;
            (
                connected.client.clone(),
                connected.summary.region.clone(),
                connected.summary.provider,
            )
        }
    };
    buckets::create(&client, &bucket, &region, provider).await
}

#[tauri::command]
pub async fn delete_bucket(
    bucket: String,
    state: State<'_, AppState>,
) -> Result<Option<ConnectionSummary>, AppError> {
    validate_bucket(&bucket)?;
    let client = session_client(&state).await?;
    let active_bucket = {
        let connected = state.connected.read().await;
        connected
            .as_ref()
            .and_then(|connected| connected.summary.bucket.clone())
    };

    if active_bucket.as_deref() == Some(bucket.as_str()) && state.transfers.active_count() > 0 {
        return Err(AppError::new(
            error_code::TASKS_ACTIVE,
            "当前存储桶有传输任务，请完成或取消后再删除",
            false,
        ));
    }

    buckets::delete(&client, &bucket).await?;

    if active_bucket.as_deref() != Some(bucket.as_str()) {
        return Ok(None);
    }

    state.transfers.clear_all();
    state.previews.clear();
    let summary = {
        let mut connected = state.connected.write().await;
        let connected = connected
            .as_mut()
            .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "尚未连接存储空间", false))?;
        connected.storage = None;
        connected.summary.bucket = None;
        connected.summary.clone()
    };
    state.db.update_bucket(&summary.id, None)?;
    Ok(Some(summary))
}

#[tauri::command]
pub async fn select_bucket(
    bucket: String,
    force: bool,
    state: State<'_, AppState>,
) -> Result<ConnectionSummary, AppError> {
    validate_bucket(&bucket)?;
    let client = session_client(&state).await?;
    let candidate = storage_for(&client, &bucket);
    candidate.test().await?;

    if state.transfers.active_count() > 0 {
        if !force {
            return Err(AppError::new(
                error_code::TASKS_ACTIVE,
                "当前有传输任务，请完成或取消后再切换存储桶",
                false,
            ));
        }
        state.transfers.cancel_all();
    }

    state.transfers.clear_all();
    state.previews.clear();

    let summary = {
        let mut connected = state.connected.write().await;
        let connected = connected
            .as_mut()
            .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "尚未连接存储空间", false))?;
        connected.summary.bucket = Some(bucket.clone());
        connected.storage = Some(candidate);
        connected.summary.clone()
    };

    state.db.update_bucket(&summary.id, Some(&bucket))?;
    Ok(summary)
}

#[tauri::command]
pub async fn get_connection_summary(
    state: State<'_, AppState>,
) -> Result<Option<ConnectionSummary>, AppError> {
    {
        let connected = state.connected.read().await;
        if let Some(connected) = connected.as_ref() {
            return Ok(Some(connected.summary.clone()));
        }
    }

    let Some(record) = state.active_connection()? else {
        return Ok(None);
    };
    let secure_storage_available = state.credentials.lock().await.secure_storage_available();
    Ok(Some(record.summary(true, false, secure_storage_available)))
}

#[tauri::command]
pub async fn disconnect_storage(force: bool, state: State<'_, AppState>) -> Result<(), AppError> {
    if state.transfers.active_count() > 0 {
        if !force {
            return Err(AppError::new(
                error_code::TASKS_ACTIVE,
                "当前有传输任务，请完成或取消后再断开连接",
                false,
            ));
        }
        state.transfers.cancel_all();
    }

    state.transfers.clear_all();
    state.previews.clear();
    *state.connected.write().await = None;
    Ok(())
}

async fn resolve_probe(
    input: &ConnectionInput,
    state: &AppState,
) -> Result<(ConnectionInput, EndpointProfile, S3Credentials), AppError> {
    let (validated, profile) = validate_probe(input)?;
    let id = validated.id.clone().unwrap_or_default();
    let credentials = resolve_credentials(&validated, &id, state).await?;
    Ok((validated, profile, credentials))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_bucket_clears_the_saved_value() {
        assert!(!keeps_saved_bucket(&AppError::new(
            error_code::OBJECT_NOT_FOUND,
            "no such bucket",
            false,
        )));

        for code in [
            error_code::ACCESS_DENIED,
            error_code::NETWORK_UNREACHABLE,
            error_code::TRANSFER_FAILED,
            error_code::TLS_ERROR,
        ] {
            assert!(
                keeps_saved_bucket(&AppError::new(code, "inconclusive", true)),
                "{code} must keep the saved bucket"
            );
        }
    }
}
