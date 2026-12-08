use aws_sdk_s3::primitives::ByteStream;
use clouddesk_lib::connection::{
    ConnectionInput, Provider, S3Credentials, buckets, build_client, validate_probe,
};
use clouddesk_lib::error::error_code;
use clouddesk_lib::storage::{EntryKind, ProgressFn, S3Storage, Storage};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[tokio::test]
async fn minio_round_trip() {
    let Some(endpoint) = env_value("CLOUDDESK_TEST_ENDPOINT") else {
        eprintln!("skipping MinIO integration test: CLOUDDESK_TEST_ENDPOINT is not set");
        return;
    };
    let Some(bucket) = env_value("CLOUDDESK_TEST_BUCKET") else {
        eprintln!("skipping MinIO integration test: CLOUDDESK_TEST_BUCKET is not set");
        return;
    };
    let Some(access_key) = env_value("CLOUDDESK_TEST_ACCESS_KEY") else {
        eprintln!("skipping MinIO integration test: CLOUDDESK_TEST_ACCESS_KEY is not set");
        return;
    };
    let Some(secret_key) = env_value("CLOUDDESK_TEST_SECRET_KEY") else {
        eprintln!("skipping MinIO integration test: CLOUDDESK_TEST_SECRET_KEY is not set");
        return;
    };
    let region = env_value("CLOUDDESK_TEST_REGION").unwrap_or_else(|| "us-east-1".into());

    let input = ConnectionInput {
        id: None,
        name: None,
        provider: Provider::Minio,
        endpoint: endpoint.clone(),
        region,
        access_key: Some(access_key.clone()),
        secret_key: Some(secret_key.clone()),
        allow_insecure_http: endpoint.starts_with("http://"),
    };
    let (validated, profile) = validate_probe(&input).expect("valid connection input");
    let client = build_client(
        &profile,
        S3Credentials {
            access_key,
            secret_key,
        },
    )
    .expect("build S3 client");

    if env_value("CLOUDDESK_TEST_CREATE_BUCKET").as_deref() == Some("1") {
        match buckets::create(&client, &bucket, &validated.region, validated.provider).await {
            Ok(_) => {}
            Err(error) if error.code == error_code::ACCESS_DENIED => {
                eprintln!("skipping bucket creation: CreateBucket permission denied");
            }
            Err(error) => panic!("create test bucket failed: {error}"),
        }
    }

    match buckets::list(&client).await {
        Ok(list) => assert!(
            list.iter().any(|item| item.name == bucket),
            "test bucket should be visible in the bucket list"
        ),
        Err(error) if error.code == error_code::ACCESS_DENIED => {
            eprintln!("skipping bucket list assertion: ListBuckets permission denied");
        }
        Err(error) => panic!("list buckets failed: {error}"),
    }

    let storage = S3Storage::new(client, bucket.clone());

    storage.test().await.expect("MinIO connection should work");

    let prefix = format!("it-{}/", uuid::Uuid::new_v4());
    storage.put_empty(&prefix).await.expect("create directory");

    let root = storage.list("", None, 100).await.expect("list bucket root");
    assert!(
        root.entries
            .iter()
            .any(|entry| entry.key == prefix && entry.kind == EntryKind::Directory),
        "directory placeholder should be visible at the bucket root"
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let empty = dir.path().join("empty.bin");
    let small = dir.path().join("small.txt");
    let large = dir.path().join("large.bin");
    let text = dir.path().join("你好 世界.txt");

    std::fs::write(&empty, []).unwrap();
    std::fs::write(&small, vec![b'a'; 10 * 1024]).unwrap();
    std::fs::write(&large, vec![b'b'; 17 * 1024 * 1024]).unwrap();
    std::fs::write(&text, "hello 世界\n".as_bytes()).unwrap();

    let no_progress: ProgressFn = Arc::new(|_| {});
    let files = [
        (&empty, "empty.bin"),
        (&small, "small.txt"),
        (&large, "large.bin"),
        (&text, "你好 世界.txt"),
    ];
    for (path, name) in files {
        storage
            .upload_file(
                path,
                &format!("{prefix}{name}"),
                CancellationToken::new(),
                no_progress.clone(),
            )
            .await
            .unwrap_or_else(|error| panic!("upload {name} failed: {error}"));
    }

    let listing = storage
        .list(&prefix, None, 100)
        .await
        .expect("list test prefix");
    for (_, name) in files {
        assert!(
            listing.entries.iter().any(|entry| entry.name == name),
            "listing should contain {name}"
        );
    }
    let large_entry = listing
        .entries
        .iter()
        .find(|entry| entry.name == "large.bin")
        .expect("large file in listing");
    assert_eq!(large_entry.size_bytes, Some(17 * 1024 * 1024));

    storage
        .delete_object(&format!("{prefix}empty.bin"))
        .await
        .expect("delete empty object");
    let after_delete = storage
        .list(&prefix, None, 100)
        .await
        .expect("list after delete");
    assert!(
        !after_delete
            .entries
            .iter()
            .any(|entry| entry.name == "empty.bin"),
        "deleted object should not be listed"
    );

    let downloaded_small = dir.path().join("downloaded-small.txt");
    let written = storage
        .download_object(
            &format!("{prefix}small.txt"),
            &downloaded_small,
            None,
            CancellationToken::new(),
            no_progress.clone(),
        )
        .await
        .expect("download small file");
    assert_eq!(written, 10 * 1024);
    assert_eq!(
        std::fs::read(&downloaded_small).unwrap(),
        std::fs::read(&small).unwrap()
    );

    let downloaded_large = dir.path().join("downloaded-large.bin");
    storage
        .download_object(
            &format!("{prefix}large.bin"),
            &downloaded_large,
            None,
            CancellationToken::new(),
            no_progress.clone(),
        )
        .await
        .expect("download large file");
    assert_eq!(
        std::fs::read(&downloaded_large).unwrap(),
        std::fs::read(&large).unwrap()
    );

    let downloaded_text = dir.path().join("downloaded-text.txt");
    storage
        .download_object(
            &format!("{prefix}你好 世界.txt"),
            &downloaded_text,
            None,
            CancellationToken::new(),
            no_progress,
        )
        .await
        .expect("download text file");
    let utf8 = String::from_utf8(std::fs::read(&downloaded_text).unwrap()).expect("UTF-8 text");
    assert_eq!(utf8, "hello 世界\n");

    // Best-effort cleanup. A test account without DeleteObject may leave this prefix
    // for the bucket's lifecycle policy.
    for key in [
        prefix.clone(),
        format!("{prefix}empty.bin"),
        format!("{prefix}small.txt"),
        format!("{prefix}large.bin"),
        format!("{prefix}你好 世界.txt"),
    ] {
        if let Err(error) = storage
            .client()
            .delete_object()
            .bucket(&bucket)
            .key(&key)
            .send()
            .await
        {
            eprintln!("cleanup failed for {key}: {error}");
        }
    }
}

#[tokio::test]
async fn minio_creates_and_removes_a_unique_bucket() {
    let Some(endpoint) = env_value("CLOUDDESK_TEST_ENDPOINT") else {
        eprintln!("skipping bucket create test: endpoint not set");
        return;
    };
    let Some(access_key) = env_value("CLOUDDESK_TEST_ACCESS_KEY") else {
        eprintln!("skipping bucket create test: access key not set");
        return;
    };
    let Some(secret_key) = env_value("CLOUDDESK_TEST_SECRET_KEY") else {
        eprintln!("skipping bucket create test: secret key not set");
        return;
    };
    let region = env_value("CLOUDDESK_TEST_REGION").unwrap_or_else(|| "us-east-1".into());
    let input = ConnectionInput {
        id: None,
        name: None,
        provider: Provider::Minio,
        endpoint: endpoint.clone(),
        region: region.clone(),
        access_key: Some(access_key.clone()),
        secret_key: Some(secret_key.clone()),
        allow_insecure_http: endpoint.starts_with("http://"),
    };
    let (_, profile) = validate_probe(&input).expect("valid connection input");
    let client = build_client(
        &profile,
        S3Credentials {
            access_key,
            secret_key,
        },
    )
    .expect("build S3 client");

    let name = format!("clouddesk-it-{}", uuid::Uuid::new_v4().simple());
    match buckets::create(&client, &name, &region, Provider::Minio).await {
        Ok(result) => assert_eq!(result.bucket.name, name),
        Err(error) if error.code == error_code::ACCESS_DENIED => {
            eprintln!("skipping bucket create test: CreateBucket permission denied");
            return;
        }
        Err(error) => panic!("create bucket failed: {error}"),
    }

    let listed = buckets::list(&client).await.expect("list buckets");
    assert!(listed.iter().any(|item| item.name == name));

    client
        .put_object()
        .bucket(&name)
        .key("probe.txt")
        .body(ByteStream::from_static(b"probe"))
        .send()
        .await
        .expect("put probe object");
    let error = buckets::delete(&client, &name).await.unwrap_err();
    assert_eq!(error.code, error_code::BUCKET_NOT_EMPTY);

    client
        .delete_object()
        .bucket(&name)
        .key("probe.txt")
        .send()
        .await
        .expect("delete probe object");
    buckets::delete(&client, &name)
        .await
        .expect("delete empty bucket");
}
