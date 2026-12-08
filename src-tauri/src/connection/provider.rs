use crate::connection::config::{DEFAULT_REGION, normalize_endpoint};
use crate::error::{AppError, error_code};
use serde::{Deserialize, Serialize};

/// Storage provider profiles supported by the connection layer. The value is
/// chosen explicitly in the UI; configs written before this field existed
/// deserialize as `Minio` to keep older setups working.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    #[default]
    Minio,
    AliyunOss,
}

impl Provider {
    /// Stable database representation; keep in sync with the serde form.
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Minio => "minio",
            Provider::AliyunOss => "aliyunOss",
        }
    }

    /// Unknown values fall back to MinIO instead of failing the row load.
    pub fn from_db(value: &str) -> Self {
        match value {
            "aliyunOss" => Provider::AliyunOss,
            _ => Provider::Minio,
        }
    }
}

/// Everything the S3 client needs that depends on the provider. Computed once
/// per connection attempt and reused when rebuilding the client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointProfile {
    pub provider: Provider,
    /// Final endpoint handed to the SDK (already rewritten for OSS).
    pub endpoint: String,
    pub region: String,
    /// OSS only accepts virtual-hosted requests; MinIO needs path style.
    pub force_path_style: bool,
}

pub fn resolve_profile(
    provider: Provider,
    endpoint: &str,
    region: &str,
    allow_insecure_http: bool,
) -> Result<EndpointProfile, AppError> {
    let bare_scheme = if provider == Provider::Minio && allow_insecure_http {
        "http"
    } else {
        "https"
    };
    let normalized = normalize_endpoint(endpoint, allow_insecure_http, bare_scheme)?;
    let (scheme, host, path) = split_endpoint(&normalized);
    let explicit_region = region.trim();

    match provider {
        Provider::Minio => Ok(EndpointProfile {
            provider,
            endpoint: normalized,
            region: if explicit_region.is_empty() {
                DEFAULT_REGION.to_string()
            } else {
                explicit_region.to_string()
            },
            force_path_style: true,
        }),
        Provider::AliyunOss => {
            let host = oss_host(host)?;
            let region = if explicit_region.is_empty() {
                oss_region_from_host(&host)
                    .filter(|region| is_plausible_region(region))
                    .ok_or_else(|| {
                        invalid_config("请填写 Region，例如 cn-shenzhen；也可直接填写 OSS 原生域名")
                    })?
            } else {
                explicit_region.to_string()
            };
            Ok(EndpointProfile {
                provider,
                endpoint: format!("{scheme}://{host}{path}"),
                region,
                force_path_style: false,
            })
        }
    }
}

fn split_endpoint(endpoint: &str) -> (&str, &str, &str) {
    let (scheme, rest) = endpoint.split_once("://").unwrap_or(("https", endpoint));
    match rest.find('/') {
        Some(index) => (scheme, &rest[..index], &rest[index..]),
        None => (scheme, rest, ""),
    }
}

/// Rewrites the native OSS host (`oss-{region}.aliyuncs.com`) into the S3
/// compatible host (`s3.oss-{region}.aliyuncs.com`). Custom CNAMEs and already
/// compatible hosts are returned unchanged; the result is lower-cased because
/// the host ends up in the signed request.
fn oss_host(host: &str) -> Result<String, AppError> {
    const ACCELERATE_HOSTS: [&str; 4] = [
        "oss-accelerate.aliyuncs.com",
        "oss-accelerate-overseas.aliyuncs.com",
        "s3.oss-accelerate.aliyuncs.com",
        "s3.oss-accelerate-overseas.aliyuncs.com",
    ];

    let lower = host.to_ascii_lowercase();
    let aliyun_host = lower.ends_with(".aliyuncs.com");
    if lower.contains("aliyuncs") && !aliyun_host {
        return Err(invalid_config(
            "服务地址格式不正确，OSS 地址应以 .aliyuncs.com 结尾",
        ));
    }
    if ACCELERATE_HOSTS.contains(&lower.as_str()) {
        return Err(invalid_config(
            "暂不支持 OSS 传输加速端点，请填写区域端点，例如 s3.oss-cn-shenzhen.aliyuncs.com",
        ));
    }
    if lower.starts_with("s3.oss-") {
        if !aliyun_host {
            return Err(invalid_config(
                "服务地址格式不正确，OSS 地址应以 .aliyuncs.com 结尾",
            ));
        }
        return Ok(lower);
    }
    if lower.starts_with("oss-") && aliyun_host {
        let region = oss_region_from_host(&lower).filter(|region| is_plausible_region(region));
        if region.is_none() {
            return Err(invalid_config(
                "无法从该地址推导 Region，请填写 s3.oss-{region}.aliyuncs.com 并在高级设置中指定 Region",
            ));
        }
        return Ok(format!("s3.{lower}"));
    }
    if aliyun_host && lower.contains(".oss-") {
        return Err(invalid_config(
            "服务地址不应包含 Bucket 名称，请填写如 s3.oss-cn-shenzhen.aliyuncs.com",
        ));
    }
    Ok(lower)
}

fn oss_region_from_host(host: &str) -> Option<String> {
    let lower = host.to_ascii_lowercase();
    let rest = lower.strip_suffix(".aliyuncs.com")?;
    let region = rest
        .strip_prefix("s3.oss-")
        .or_else(|| rest.strip_prefix("oss-"))?;
    let region = region.strip_suffix("-internal").unwrap_or(region);
    if region.is_empty()
        || !region
            .chars()
            .all(|value| value.is_ascii_lowercase() || value.is_ascii_digit() || value == '-')
    {
        return None;
    }
    Some(region.to_string())
}

fn invalid_config(message: impl Into<String>) -> AppError {
    AppError::new(error_code::INVALID_CONFIG, message, false)
}

/// Alibaba Cloud region IDs look like `cn-hangzhou`, `ap-southeast-1` or
/// `us-west-2`. This rejects marketing names found in other `oss-*` hosts such
/// as `oss-accelerate`, which have no S3 compatible endpoint.
fn is_plausible_region(region: &str) -> bool {
    let mut parts = region.split('-');
    let Some(prefix) = parts.next() else {
        return false;
    };
    matches!(
        prefix,
        "cn" | "ap" | "eu" | "us" | "me" | "na" | "af" | "sa"
    ) && parts.next().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_oss_endpoint_is_rewritten() {
        let profile = resolve_profile(
            Provider::AliyunOss,
            "oss-cn-shenzhen.aliyuncs.com",
            "",
            false,
        )
        .unwrap();

        assert_eq!(profile.endpoint, "https://s3.oss-cn-shenzhen.aliyuncs.com");
        assert_eq!(profile.region, "cn-shenzhen");
        assert!(!profile.force_path_style);
    }

    #[test]
    fn internal_endpoint_keeps_the_internal_suffix() {
        let profile = resolve_profile(
            Provider::AliyunOss,
            "https://oss-cn-shenzhen-internal.aliyuncs.com",
            "",
            false,
        )
        .unwrap();

        assert_eq!(
            profile.endpoint,
            "https://s3.oss-cn-shenzhen-internal.aliyuncs.com"
        );
        assert_eq!(profile.region, "cn-shenzhen");
    }

    #[test]
    fn already_compatible_endpoint_is_untouched() {
        let profile = resolve_profile(
            Provider::AliyunOss,
            "https://s3.oss-cn-shanghai.aliyuncs.com",
            "",
            false,
        )
        .unwrap();

        assert_eq!(profile.endpoint, "https://s3.oss-cn-shanghai.aliyuncs.com");
        assert_eq!(profile.region, "cn-shanghai");
    }

    #[test]
    fn explicit_region_wins_over_the_host() {
        let profile = resolve_profile(
            Provider::AliyunOss,
            "https://s3.oss-cn-shenzhen.aliyuncs.com",
            "cn-hangzhou",
            false,
        )
        .unwrap();

        assert_eq!(profile.region, "cn-hangzhou");
    }

    #[test]
    fn custom_cname_requires_an_explicit_region() {
        let error = resolve_profile(Provider::AliyunOss, "https://files.example.com", "", false)
            .unwrap_err();
        assert_eq!(error.code, error_code::INVALID_CONFIG);

        let profile = resolve_profile(
            Provider::AliyunOss,
            "https://files.example.com",
            "cn-shenzhen",
            false,
        )
        .unwrap();
        assert_eq!(profile.region, "cn-shenzhen");
    }

    #[test]
    fn bucket_subdomain_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "https://mybucket.oss-cn-shenzhen.aliyuncs.com",
            "cn-shenzhen",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn mixed_case_host_is_lower_cased() {
        let profile = resolve_profile(
            Provider::AliyunOss,
            "OSS-CN-SHENZHEN.ALIYUNCS.COM",
            "",
            false,
        )
        .unwrap();

        assert_eq!(profile.endpoint, "https://s3.oss-cn-shenzhen.aliyuncs.com");
        assert_eq!(profile.region, "cn-shenzhen");
    }

    #[test]
    fn accelerate_endpoint_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "oss-accelerate.aliyuncs.com",
            "cn-shenzhen",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn s3_compatible_accelerate_endpoint_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "s3.oss-accelerate.aliyuncs.com",
            "cn-shenzhen",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn s3_prefix_without_aliyun_suffix_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "s3.oss-custom.example.com",
            "cn-shenzhen",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn implausible_region_in_compatible_host_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "s3.oss-marketing.aliyuncs.com",
            "",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn malformed_aliyun_suffix_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "https://oss-cn-shenzhen.aliyuncs.com.cn",
            "cn-shenzhen",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn unknown_region_token_is_rejected() {
        let error = resolve_profile(
            Provider::AliyunOss,
            "https://oss-marketing.aliyuncs.com",
            "cn-shenzhen",
            false,
        )
        .unwrap_err();

        assert_eq!(error.code, error_code::INVALID_CONFIG);
    }

    #[test]
    fn path_is_preserved_when_rewriting() {
        let profile = resolve_profile(
            Provider::AliyunOss,
            "https://oss-cn-shenzhen.aliyuncs.com/prefix",
            "",
            false,
        )
        .unwrap();

        assert_eq!(
            profile.endpoint,
            "https://s3.oss-cn-shenzhen.aliyuncs.com/prefix"
        );
    }

    #[test]
    fn minio_keeps_path_style_and_default_region() {
        let profile = resolve_profile(Provider::Minio, "minio.example.com", "", false).unwrap();

        assert_eq!(profile.endpoint, "https://minio.example.com");
        assert_eq!(profile.region, DEFAULT_REGION);
        assert!(profile.force_path_style);
    }

    #[test]
    fn provider_database_form_matches_serde() {
        for provider in [Provider::Minio, Provider::AliyunOss] {
            let json = serde_json::to_string(&provider).unwrap();
            assert_eq!(json.trim_matches('"'), provider.as_str());
            assert_eq!(Provider::from_db(provider.as_str()), provider);
        }
    }

    #[test]
    fn provider_round_trips_as_camel_case() {
        assert_eq!(
            serde_json::to_string(&Provider::AliyunOss).unwrap(),
            "\"aliyunOss\""
        );
        assert_eq!(
            serde_json::from_str::<Provider>("\"minio\"").unwrap(),
            Provider::Minio
        );
        assert_eq!(Provider::default(), Provider::Minio);
    }
}
