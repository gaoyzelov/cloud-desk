use crate::connection::provider::EndpointProfile;
use crate::error::AppError;
use aws_config::BehaviorVersion;
use aws_credential_types::Credentials;
use aws_sdk_s3::Client;
use aws_sdk_s3::config::{Region, RequestChecksumCalculation};
use aws_smithy_types::timeout::TimeoutConfig;
use std::time::Duration;

/// Fail fast when the host is unreachable, so the UI can surface a link error
/// instead of leaving a request pending for the SDK default.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Idle time allowed while reading a response. Continuous transfers keep the
/// connection busy, so this only kills stalled streams.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct S3Credentials {
    pub access_key: String,
    pub secret_key: String,
}

pub fn build_client(
    profile: &EndpointProfile,
    credentials: S3Credentials,
) -> Result<Client, AppError> {
    let provider = Credentials::new(
        credentials.access_key,
        credentials.secret_key,
        None,
        None,
        "clouddesk",
    );

    let timeouts = TimeoutConfig::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build();

    let config = aws_sdk_s3::config::Builder::new()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new(profile.region.clone()))
        .credentials_provider(provider)
        .endpoint_url(profile.endpoint.clone())
        .force_path_style(profile.force_path_style)
        // Third-party S3 implementations reject the aws-chunked trailer the SDK
        // adds when a checksum is calculated for every upload.
        .request_checksum_calculation(RequestChecksumCalculation::WhenRequired)
        .timeout_config(timeouts)
        .build();

    Ok(Client::from_conf(config))
}
