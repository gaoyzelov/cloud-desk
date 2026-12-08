pub mod buckets;
pub mod config;
pub mod credentials;
pub mod provider;
pub mod s3_client;

pub use buckets::{BucketInfo, CreateBucketResult};
pub(crate) use config::validate_bucket;
pub use config::{
    ConnectionInput, ConnectionSummary, DEFAULT_REGION, ensure_connection_switch_allowed, join_key,
    summary_switches, validate_folder_name, validate_probe,
};
pub use credentials::{CredentialStore, credential_user};
pub use provider::{EndpointProfile, Provider, resolve_profile};
pub use s3_client::{S3Credentials, build_client};
