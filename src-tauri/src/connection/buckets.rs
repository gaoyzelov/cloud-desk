use crate::error::{AppError, error_code};
use crate::storage::error_map::{map_sdk_error, service_error_code};
use aws_sdk_s3::Client;
use aws_sdk_s3::types::{BucketLocationConstraint, CreateBucketConfiguration};
use serde::Serialize;

use super::config::DEFAULT_REGION;
use super::provider::Provider;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BucketInfo {
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBucketResult {
    pub bucket: BucketInfo,
    pub created: bool,
}

pub async fn list(client: &Client) -> Result<Vec<BucketInfo>, AppError> {
    match client.list_buckets().send().await {
        Ok(output) => {
            let mut buckets: Vec<BucketInfo> = output
                .buckets()
                .iter()
                .filter_map(|bucket| bucket.name())
                .map(|name| BucketInfo {
                    name: name.to_string(),
                })
                .collect();
            buckets.sort_by(|left, right| left.name.cmp(&right.name));
            Ok(buckets)
        }
        Err(error) => {
            if let Some(mapped) = service_error_code(&error).and_then(list_bucket_error) {
                return Err(mapped);
            }
            Err(map_sdk_error(error))
        }
    }
}

/// Some S3 compatible services (e.g. OSS) do not expose ListBuckets. Those
/// codes mean "connected, but the bucket has to be entered manually".
fn list_bucket_error(code: &str) -> Option<AppError> {
    match code {
        "AccessDenied" => Some(AppError::new(
            error_code::ACCESS_DENIED,
            "当前凭证没有列出存储桶的权限，可手动输入已有 Bucket 名称",
            false,
        )),
        "NotImplemented" | "MethodNotAllowed" | "InvalidRequest" => Some(AppError::new(
            error_code::LIST_BUCKETS_UNSUPPORTED,
            "当前服务不支持列举存储桶，请手动输入 Bucket 名称",
            false,
        )),
        _ => None,
    }
}

pub async fn create(
    client: &Client,
    name: &str,
    region: &str,
    provider: Provider,
) -> Result<CreateBucketResult, AppError> {
    let mut request = client.create_bucket().bucket(name);
    if let Some(constraint) = location_constraint(provider, region) {
        let configuration = CreateBucketConfiguration::builder()
            .location_constraint(constraint)
            .build();
        request = request.create_bucket_configuration(configuration);
    }

    match request.send().await {
        Ok(_) => Ok(CreateBucketResult {
            bucket: BucketInfo {
                name: name.to_string(),
            },
            created: true,
        }),
        Err(error) => match service_error_code(&error) {
            Some("BucketAlreadyOwnedByYou") => Ok(CreateBucketResult {
                bucket: BucketInfo {
                    name: name.to_string(),
                },
                created: false,
            }),
            Some("BucketAlreadyExists") => Err(AppError::new(
                error_code::BUCKET_ALREADY_EXISTS,
                "存储桶名称已被占用，请更换名称",
                false,
            )),
            Some("AccessDenied") => Err(AppError::new(
                error_code::ACCESS_DENIED,
                "没有创建存储桶的权限，可手动输入已有 Bucket 名称",
                false,
            )),
            _ => Err(map_sdk_error(error)),
        },
    }
}

pub async fn delete(client: &Client, name: &str) -> Result<(), AppError> {
    if bucket_has_objects(client, name).await? {
        return Err(AppError::new(
            error_code::BUCKET_NOT_EMPTY,
            "存储桶不为空，请先删除其中的文件",
            false,
        ));
    }
    match client.delete_bucket().bucket(name).send().await {
        Ok(_) => Ok(()),
        Err(error) => match service_error_code(&error) {
            Some("BucketNotEmpty") => Err(AppError::new(
                error_code::BUCKET_NOT_EMPTY,
                "存储桶不为空，请先删除其中的文件",
                false,
            )),
            Some("AccessDenied") => Err(AppError::new(
                error_code::ACCESS_DENIED,
                "没有删除存储桶的权限",
                false,
            )),
            _ => Err(map_sdk_error(error)),
        },
    }
}

/// Best effort: listing may be forbidden while DeleteBucket is allowed, so
/// only permission-shaped failures fall back to the server-side check. Any
/// other error (network, missing bucket) is surfaced as-is.
async fn bucket_has_objects(client: &Client, name: &str) -> Result<bool, AppError> {
    match client
        .list_objects_v2()
        .bucket(name)
        .max_keys(1)
        .send()
        .await
    {
        Ok(output) => Ok(!output.contents().is_empty()),
        Err(error) => match service_error_code(&error) {
            Some("AccessDenied") | Some("NotImplemented") | Some("MethodNotAllowed") => Ok(false),
            _ => Err(map_sdk_error(error)),
        },
    }
}

fn location_constraint(provider: Provider, region: &str) -> Option<BucketLocationConstraint> {
    // OSS derives the bucket region from the endpoint and does not document
    // LocationConstraint for its S3-compatible API, so sending one risks an
    // InvalidLocationConstraint failure.
    if provider == Provider::AliyunOss || region.is_empty() || region == DEFAULT_REGION {
        None
    } else {
        Some(BucketLocationConstraint::from(region))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_list_permission_and_unsupported_codes() {
        assert_eq!(
            list_bucket_error("AccessDenied").unwrap().code,
            error_code::ACCESS_DENIED
        );
        for code in ["NotImplemented", "MethodNotAllowed", "InvalidRequest"] {
            assert_eq!(
                list_bucket_error(code).unwrap().code,
                error_code::LIST_BUCKETS_UNSUPPORTED
            );
        }
        assert!(list_bucket_error("NoSuchBucket").is_none());
    }

    #[test]
    fn oss_never_sends_a_location_constraint() {
        assert!(location_constraint(Provider::AliyunOss, "cn-shenzhen").is_none());
        assert!(location_constraint(Provider::AliyunOss, "us-east-1").is_none());
    }

    #[test]
    fn us_east_1_has_no_location_constraint() {
        assert!(location_constraint(Provider::Minio, "").is_none());
        assert!(location_constraint(Provider::Minio, DEFAULT_REGION).is_none());
    }

    #[test]
    fn other_regions_set_location_constraint() {
        assert_eq!(
            location_constraint(Provider::Minio, "eu-west-1"),
            Some(BucketLocationConstraint::EuWest1)
        );
    }
}
