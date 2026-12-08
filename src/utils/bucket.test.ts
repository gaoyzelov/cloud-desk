import { describe, expect, it } from "vitest";
import { bucketNameError, isBucketListUnavailable } from "./bucket";

describe("isBucketListUnavailable", () => {
  it("treats missing permission and unsupported API alike", () => {
    expect(isBucketListUnavailable("ACCESS_DENIED")).toBe(true);
    expect(isBucketListUnavailable("LIST_BUCKETS_UNSUPPORTED")).toBe(true);
  });

  it("ignores other failures and missing codes", () => {
    expect(isBucketListUnavailable("NETWORK_UNREACHABLE")).toBe(false);
    expect(isBucketListUnavailable(null)).toBe(false);
    expect(isBucketListUnavailable(undefined)).toBe(false);
  });
});

describe("bucketNameError", () => {
  it("accepts valid S3 bucket names", () => {
    for (const name of ["docs", "my-bucket-01", "a.b.c"]) {
      expect(bucketNameError(name)).toBe("");
    }
  });

  it("rejects invalid names", () => {
    const invalid = [
      "",
      "ab",
      "a".repeat(64),
      "Docs",
      "-docs",
      "docs-",
      "do cs",
      "docs..x",
      "docs.-x",
      "docs-.x",
      "docs_1",
    ];
    for (const name of invalid) {
      expect(bucketNameError(name)).not.toBe("");
    }
  });
});
