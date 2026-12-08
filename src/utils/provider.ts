import type { Provider } from "../types/contracts";

/** Short uppercase label used by the sidebar endpoint card. */
export function providerLabel(provider: Provider | null | undefined): string {
  return provider === "aliyunOss" ? "ALIYUN OSS" : "MINIO";
}

/** Human-readable provider name used in forms and connection lists. */
export function providerDisplayName(provider: Provider | null | undefined): string {
  return provider === "aliyunOss" ? "阿里云 OSS" : "MinIO";
}
