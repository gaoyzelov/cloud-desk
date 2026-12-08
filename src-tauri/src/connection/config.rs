use crate::connection::provider::{EndpointProfile, Provider, resolve_profile};
use crate::db::ConnectionRecord;
use crate::error::{AppError, error_code};
use serde::{Deserialize, Serialize};

pub const DEFAULT_REGION: &str = "us-east-1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInput {
    /// Present when editing an existing connection, absent when creating one.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub provider: Provider,
    pub endpoint: String,
    #[serde(default)]
    pub region: String,
    pub access_key: Option<String>,
    pub secret_key: Option<String>,
    pub allow_insecure_http: bool,
}

impl ConnectionInput {
    #[cfg(test)]
    pub fn test(endpoint: &str, region: &str, _access_key: &str) -> Self {
        Self {
            id: None,
            name: None,
            provider: Provider::Minio,
            endpoint: endpoint.to_string(),
            region: region.to_string(),
            access_key: None,
            secret_key: None,
            allow_insecure_http: false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSummary {
    pub id: String,
    pub name: String,
    pub provider: Provider,
    pub endpoint: String,
    pub region: String,
    pub bucket: Option<String>,
    pub allow_insecure_http: bool,
    /// The connection the app reconnects to on startup.
    pub active: bool,
    pub connected: bool,
    pub has_credentials: bool,
    pub secure_storage_available: bool,
    pub last_used_at: Option<i64>,
}

impl ConnectionRecord {
    pub fn summary(
        &self,
        active: bool,
        connected: bool,
        secure_storage_available: bool,
    ) -> ConnectionSummary {
        ConnectionSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            provider: self.provider,
            endpoint: self.endpoint.clone(),
            region: self.region.clone(),
            bucket: self.bucket.clone(),
            allow_insecure_http: self.allow_insecure_http,
            active,
            connected,
            has_credentials: self.has_credential,
            secure_storage_available,
            last_used_at: self.last_used_at,
        }
    }
}

pub fn summary_switches(current: &ConnectionSummary, next: &ConnectionInput) -> bool {
    current.provider != next.provider
        || current.endpoint != next.endpoint
        || current.region != next.region
}

/// A live transfer belongs to the session's connection. Replacing that
/// session — with a different target or with a different saved connection — is
/// what needs confirmation, so compare against the connected session when one
/// exists rather than against the record being edited.
pub fn ensure_connection_switch_allowed(
    session: Option<&ConnectionSummary>,
    target_id: &str,
    next: &ConnectionInput,
    active_tasks: usize,
) -> Result<(), AppError> {
    if active_tasks == 0 {
        return Ok(());
    }
    let Some(session) = session else {
        return Ok(());
    };
    if session.id != target_id || summary_switches(session, next) {
        return Err(AppError::new(
            error_code::TASKS_ACTIVE,
            "当前有传输任务，请完成或取消后再切换连接",
            false,
        ));
    }
    Ok(())
}

pub fn validate_probe(
    input: &ConnectionInput,
) -> Result<(ConnectionInput, EndpointProfile), AppError> {
    let access_key = normalize_optional(input.access_key.as_deref());
    let secret_key = normalize_optional(input.secret_key.as_deref());
    if access_key.is_some() != secret_key.is_some() {
        return Err(AppError::new(
            error_code::INVALID_CONFIG,
            "Access Key 与 Secret Key 必须同时填写",
            false,
        ));
    }

    let profile = resolve_profile(
        input.provider,
        &input.endpoint,
        &input.region,
        input.allow_insecure_http,
    )?;

    let validated = ConnectionInput {
        id: input.id.clone(),
        name: input.name.clone(),
        provider: profile.provider,
        endpoint: profile.endpoint.clone(),
        region: profile.region.clone(),
        access_key,
        secret_key,
        allow_insecure_http: input.allow_insecure_http,
    };
    Ok((validated, profile))
}

fn normalize_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

pub(crate) fn normalize_endpoint(
    endpoint: &str,
    allow_insecure_http: bool,
    bare_scheme: &str,
) -> Result<String, AppError> {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() {
        return Err(invalid_config("请填写服务地址"));
    }

    let lower = trimmed.to_ascii_lowercase();
    let (scheme, rest) = if lower.starts_with("https://") {
        ("https", &trimmed[8..])
    } else if lower.starts_with("http://") {
        ("http", &trimmed[7..])
    } else if trimmed.contains("://") {
        return Err(invalid_config("服务地址必须以 http:// 或 https:// 开头"));
    } else {
        // A bare host follows the provider: MinIO may be plain HTTP on a LAN
        // when the user has allowed insecure connections; OSS stays HTTPS.
        (bare_scheme, trimmed)
    };

    if scheme == "http" && !allow_insecure_http {
        return Err(AppError::new(
            error_code::INVALID_CONFIG,
            "默认要求 HTTPS；如确需 HTTP，请勾选允许不安全连接",
            false,
        ));
    }

    if rest.is_empty()
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains('@')
        || rest.chars().any(char::is_whitespace)
    {
        return Err(invalid_config("服务地址格式不正确"));
    }

    let host_end = rest.find('/').unwrap_or(rest.len());
    if host_end == 0 {
        return Err(invalid_config("服务地址缺少主机名"));
    }

    let normalized = format!("{}://{}", scheme, rest.trim_end_matches('/'));
    Ok(normalized)
}

pub(crate) fn validate_bucket(bucket: &str) -> Result<(), AppError> {
    let valid_length = (3..=63).contains(&bucket.len());
    let bytes = bucket.as_bytes();
    let valid_start = bytes
        .first()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let valid_end = bytes
        .last()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let valid_chars = bytes.iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'.' || *byte == b'-'
    });

    if !valid_length
        || !valid_start
        || !valid_end
        || !valid_chars
        || bucket.contains("..")
        || bucket.contains(".-")
        || bucket.contains("-.")
    {
        return Err(invalid_config(
            "存储桶名称不合法：3-63 位小写字母、数字、点或连字符",
        ));
    }
    Ok(())
}

pub fn validate_folder_name(name: &str) -> Result<(), AppError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_control)
    {
        return Err(invalid_config("文件夹名称不能为空或包含路径字符"));
    }
    if name.len() > 1024 {
        return Err(invalid_config("文件夹名称过长"));
    }
    Ok(())
}

pub fn join_key(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else if prefix.ends_with('/') {
        format!("{prefix}{name}")
    } else {
        format!("{prefix}/{name}")
    }
}

fn invalid_config(message: impl Into<String>) -> AppError {
    AppError::new(error_code::INVALID_CONFIG, message, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_endpoint_is_valid_and_normalized() {
        let cfg = ConnectionInput::test("HTTPS://minio.example.com/", "us-east-1", "");
        assert_eq!(
            validate_probe(&cfg).unwrap().0.endpoint,
            "https://minio.example.com"
        );
    }

    #[test]
    fn bare_host_defaults_to_https() {
        let cfg = ConnectionInput::test("minio.example.com", "", "");
        assert_eq!(
            validate_probe(&cfg).unwrap().0.endpoint,
            "https://minio.example.com"
        );
    }

    #[test]
    fn bare_minio_host_uses_http_when_insecure_is_allowed() {
        let mut cfg = ConnectionInput::test("192.0.2.10:9002", "us-east-1", "");
        cfg.allow_insecure_http = true;
        assert_eq!(
            validate_probe(&cfg).unwrap().0.endpoint,
            "http://192.0.2.10:9002"
        );
    }

    #[test]
    fn bare_oss_host_stays_https_when_insecure_is_allowed() {
        let mut cfg = ConnectionInput::test("oss-cn-shenzhen.aliyuncs.com", "", "");
        cfg.provider = crate::connection::provider::Provider::AliyunOss;
        cfg.allow_insecure_http = true;
        assert_eq!(
            validate_probe(&cfg).unwrap().0.endpoint,
            "https://s3.oss-cn-shenzhen.aliyuncs.com"
        );
    }

    #[test]
    fn blank_region_defaults_to_us_east_1() {
        let cfg = ConnectionInput::test("https://minio.example.com", "", "");
        assert_eq!(validate_probe(&cfg).unwrap().0.region, DEFAULT_REGION);
    }

    #[test]
    fn http_endpoint_requires_explicit_flag() {
        let cfg = ConnectionInput::test("http://localhost:9000", "us-east-1", "");
        assert_eq!(
            validate_probe(&cfg).unwrap_err().code,
            error_code::INVALID_CONFIG
        );
    }

    #[test]
    fn http_endpoint_is_accepted_when_explicitly_allowed() {
        let mut cfg = ConnectionInput::test("http://localhost:9000", "us-east-1", "");
        cfg.allow_insecure_http = true;
        assert_eq!(
            validate_probe(&cfg).unwrap().0.endpoint,
            "http://localhost:9000"
        );
    }

    #[test]
    fn folder_names_reject_path_semantics() {
        for name in ["", ".", "..", "a/b", "a\\b", "a\0b"] {
            assert_eq!(
                validate_folder_name(name).unwrap_err().code,
                error_code::INVALID_CONFIG
            );
        }
        assert!(validate_folder_name("项目 资料-2026").is_ok());
    }

    #[test]
    fn keys_join_prefix_and_name_without_normalizing() {
        assert_eq!(join_key("a/b/", "报告 1.pdf"), "a/b/报告 1.pdf");
        assert_eq!(join_key("", "readme.txt"), "readme.txt");
        assert_eq!(join_key("docs", "readme.txt"), "docs/readme.txt");
    }

    #[test]
    fn access_key_and_secret_must_be_provided_together() {
        let mut cfg = ConnectionInput::test("https://minio.example.com", "us-east-1", "");
        cfg.access_key = Some("ak".into());
        assert_eq!(
            validate_probe(&cfg).unwrap_err().code,
            error_code::INVALID_CONFIG
        );
    }

    #[test]
    fn probe_does_not_require_a_bucket() {
        let cfg = ConnectionInput::test("https://minio.example.com", "", "");
        assert!(validate_probe(&cfg).is_ok());
    }

    #[test]
    fn rejects_endpoint_with_query_or_credentials() {
        for endpoint in [
            "https://minio.example.com?x=1",
            "https://user:pass@minio.example.com",
            "https://minio.example.com#frag",
            "ftp://minio.example.com",
        ] {
            let cfg = ConnectionInput::test(endpoint, "us-east-1", "");
            assert_eq!(
                validate_probe(&cfg).unwrap_err().code,
                error_code::INVALID_CONFIG
            );
        }
    }

    fn record() -> ConnectionRecord {
        ConnectionRecord {
            id: "conn-1".into(),
            name: "默认连接".into(),
            provider: Provider::Minio,
            endpoint: "https://minio.example.com".into(),
            region: "us-east-1".into(),
            bucket: Some("docs".into()),
            allow_insecure_http: false,
            has_credential: true,
            created_at: 1,
            updated_at: 1,
            last_used_at: None,
        }
    }

    #[test]
    fn summary_carries_id_and_credential_state() {
        let summary = record().summary(false, true, false);

        assert_eq!(summary.id, "conn-1");
        assert_eq!(summary.name, "默认连接");
        // Different values so a swapped parameter order cannot slip through.
        assert!(!summary.active);
        assert!(summary.connected);
        assert!(summary.has_credentials);
        assert!(!summary.secure_storage_available);
    }

    #[test]
    fn detects_endpoint_region_or_provider_switches() {
        let current = record().summary(true, true, true);
        let same = ConnectionInput::test("https://minio.example.com", "us-east-1", "");
        let changed_region = ConnectionInput::test("https://minio.example.com", "eu-west-1", "");
        let changed_endpoint = ConnectionInput::test("https://other.example.com", "us-east-1", "");
        let mut changed_provider =
            ConnectionInput::test("https://minio.example.com", "us-east-1", "");
        changed_provider.provider = Provider::AliyunOss;

        assert!(!summary_switches(&current, &same));
        assert!(summary_switches(&current, &changed_region));
        assert!(summary_switches(&current, &changed_endpoint));
        assert!(summary_switches(&current, &changed_provider));
    }

    #[test]
    fn blocks_connection_switches_while_tasks_run() {
        let session = record().summary(true, true, true);
        let other_region = ConnectionInput::test("https://minio.example.com", "eu-west-1", "");
        let same = ConnectionInput::test("https://minio.example.com", "us-east-1", "");

        // Renaming the connected profile is not a switch.
        assert!(ensure_connection_switch_allowed(Some(&session), "conn-1", &same, 1).is_ok());
        assert_eq!(
            ensure_connection_switch_allowed(Some(&session), "conn-1", &other_region, 1)
                .unwrap_err()
                .code,
            error_code::TASKS_ACTIVE
        );
        // Saving a different connection activates it, so it must be blocked
        // even when the target happens to match the running session.
        assert_eq!(
            ensure_connection_switch_allowed(Some(&session), "conn-2", &same, 1)
                .unwrap_err()
                .code,
            error_code::TASKS_ACTIVE
        );
        assert!(ensure_connection_switch_allowed(None, "conn-2", &other_region, 1).is_ok());
        assert!(
            ensure_connection_switch_allowed(Some(&session), "conn-2", &other_region, 0).is_ok()
        );
    }

    #[test]
    fn rejects_invalid_bucket_names() {
        for bucket in ["", "ab", "Docs", "-docs", "docs-", "do cs", "docs..x"] {
            assert_eq!(
                validate_bucket(bucket).unwrap_err().code,
                error_code::INVALID_CONFIG
            );
        }
        assert!(validate_bucket("clouddesk-test").is_ok());
    }
}
