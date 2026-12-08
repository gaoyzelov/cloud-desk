import { describe, expect, it } from "vitest";
import { providerDisplayName, providerLabel } from "./provider";

describe("providerLabel", () => {
  it("labels MinIO as the default provider", () => {
    expect(providerLabel("minio")).toBe("MINIO");
    expect(providerLabel(undefined)).toBe("MINIO");
    expect(providerLabel(null)).toBe("MINIO");
  });

  it("labels Aliyun OSS", () => {
    expect(providerLabel("aliyunOss")).toBe("ALIYUN OSS");
  });
});

describe("providerDisplayName", () => {
  it("uses title case for MinIO", () => {
    expect(providerDisplayName("minio")).toBe("MinIO");
    expect(providerDisplayName(undefined)).toBe("MinIO");
    expect(providerDisplayName(null)).toBe("MinIO");
  });

  it("uses the Chinese product name for Aliyun OSS", () => {
    expect(providerDisplayName("aliyunOss")).toBe("阿里云 OSS");
  });
});
