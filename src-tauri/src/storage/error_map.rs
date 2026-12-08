use crate::error::{AppError, error_code};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};

pub fn classify_service_code(code: &str) -> AppError {
    match code {
        "NoSuchBucket" | "BucketNotFound" => AppError::new(
            error_code::BUCKET_NOT_FOUND_OR_HIDDEN,
            "存储桶不存在或不可见",
            false,
        ),
        "AccessDenied" | "AccessDeniedException" | "403" => {
            AppError::new(error_code::ACCESS_DENIED, "没有访问权限", false)
        }
        "InvalidAccessKeyId" | "SignatureDoesNotMatch" | "ExpiredToken" | "InvalidToken" => {
            AppError::new(
                error_code::AUTH_FAILED,
                "连接验证失败，请检查访问密钥",
                false,
            )
        }
        // OSS rejects requests whose timestamp drifts more than 15 minutes.
        "RequestTimeTooSkewed" | "RequestExpired" => AppError::new(
            error_code::CLOCK_SKEW,
            "本机时间与服务器相差超过 15 分钟，请校准系统时间",
            false,
        ),
        // Raised when a path-style request reaches OSS, which only accepts
        // virtual-hosted addressing.
        "SecondLevelDomainForbidden" => AppError::new(
            error_code::INVALID_CONFIG,
            "该服务要求使用虚拟托管方式访问，请检查服务商选择",
            false,
        ),
        // Archive objects must be restored before they can be read.
        "InvalidObjectState" => AppError::new(
            error_code::OBJECT_ARCHIVED,
            "对象处于归档状态，请先解冻后再操作",
            false,
        ),
        "NoSuchKey" | "NotFound" | "404" => {
            AppError::new(error_code::OBJECT_NOT_FOUND, "文件不存在", false)
        }
        "BucketAlreadyExists" => AppError::new(
            error_code::BUCKET_ALREADY_EXISTS,
            "存储桶名称已被占用，请更换名称",
            false,
        ),
        "BucketNotEmpty" => AppError::new(
            error_code::BUCKET_NOT_EMPTY,
            "存储桶不为空，请先删除其中的文件",
            false,
        ),
        "InvalidBucketName" => AppError::new(error_code::INVALID_CONFIG, "存储桶名称不合法", false),
        "InvalidLocationConstraint" | "IllegalLocationConstraintException" => AppError::new(
            error_code::INVALID_CONFIG,
            "Region 与存储桶创建位置不匹配，请检查高级设置中的 Region",
            false,
        ),
        "SlowDown" | "RequestTimeout" | "Throttling" | "InternalError" | "ServiceUnavailable"
        | "500" | "503" => AppError::new(
            error_code::TRANSFER_FAILED,
            "服务暂时不可用，请稍后重试",
            true,
        ),
        other => AppError::new(error_code::TRANSFER_FAILED, "对象存储请求失败", false)
            .with_detail(format!("service code: {other}")),
    }
}

pub fn classify_dispatch_message(message: &str) -> AppError {
    let lower = message.to_lowercase();
    if ["tls", "certificate", "handshake", "ssl"]
        .iter()
        .any(|keyword| lower.contains(keyword))
    {
        return AppError::new(error_code::TLS_ERROR, "安全连接失败，请检查证书配置", false);
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return AppError::new(
            error_code::NETWORK_UNREACHABLE,
            "连接服务器超时，请检查网络",
            true,
        );
    }
    AppError::new(
        error_code::NETWORK_UNREACHABLE,
        "无法连接服务器，请检查地址与网络",
        true,
    )
}

pub fn map_sdk_error<E, R>(error: SdkError<E, R>) -> AppError
where
    E: ProvideErrorMetadata,
{
    match &error {
        SdkError::ServiceError(context) => {
            let code = context.err().code().unwrap_or("Unknown");
            classify_service_code(code)
        }
        SdkError::DispatchFailure(failure) => {
            let message = failure
                .as_connector_error()
                .map(ToString::to_string)
                .unwrap_or_default();
            classify_dispatch_message(&message)
        }
        SdkError::TimeoutError(_) => AppError::new(
            error_code::NETWORK_UNREACHABLE,
            "连接服务器超时，请检查网络",
            true,
        ),
        SdkError::ResponseError(_) => {
            AppError::new(error_code::TRANSFER_FAILED, "服务器响应无法解析", true)
        }
        SdkError::ConstructionFailure(_) => {
            AppError::new(error_code::INTERNAL_ERROR, "请求构造失败", false)
        }
        _ => AppError::new(error_code::INTERNAL_ERROR, "对象存储请求失败", false),
    }
}

pub fn service_error_code<E, R>(error: &SdkError<E, R>) -> Option<&str>
where
    E: ProvideErrorMetadata,
{
    match error {
        SdkError::ServiceError(context) => context.err().code(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::error_code;

    #[test]
    fn maps_service_error_codes_to_app_codes() {
        assert_eq!(
            classify_service_code("NoSuchBucket").code,
            error_code::BUCKET_NOT_FOUND_OR_HIDDEN
        );
        assert_eq!(
            classify_service_code("AccessDenied").code,
            error_code::ACCESS_DENIED
        );
        assert_eq!(
            classify_service_code("InvalidAccessKeyId").code,
            error_code::AUTH_FAILED
        );
        assert_eq!(
            classify_service_code("SignatureDoesNotMatch").code,
            error_code::AUTH_FAILED
        );
        assert_eq!(
            classify_service_code("NoSuchKey").code,
            error_code::OBJECT_NOT_FOUND
        );
        assert!(classify_service_code("SlowDown").retryable);
        assert_eq!(
            classify_service_code("BucketAlreadyExists").code,
            error_code::BUCKET_ALREADY_EXISTS
        );
        assert_eq!(
            classify_service_code("InvalidBucketName").code,
            error_code::INVALID_CONFIG
        );
        assert_eq!(
            classify_service_code("InvalidLocationConstraint").code,
            error_code::INVALID_CONFIG
        );
    }

    #[test]
    fn classifies_tls_handshake_failures() {
        assert_eq!(
            classify_dispatch_message("tls handshake failed").code,
            error_code::TLS_ERROR
        );
        assert_eq!(
            classify_dispatch_message("certificate verify failed").code,
            error_code::TLS_ERROR
        );
        assert_eq!(
            classify_dispatch_message("connection refused").code,
            error_code::NETWORK_UNREACHABLE
        );
    }

    #[test]
    fn classifies_aliyun_specific_errors() {
        assert_eq!(
            classify_service_code("RequestTimeTooSkewed").code,
            error_code::CLOCK_SKEW
        );
        assert_eq!(
            classify_service_code("InvalidObjectState").code,
            error_code::OBJECT_ARCHIVED
        );
        assert_eq!(
            classify_service_code("SecondLevelDomainForbidden").code,
            error_code::INVALID_CONFIG
        );
    }
}
