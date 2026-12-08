import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BucketInfo } from "../types/contracts";

vi.mock("../services/tauri", () => ({
  api: {
    listBuckets: vi.fn(),
    createBucket: vi.fn(),
    selectBucket: vi.fn(),
    deleteBucket: vi.fn(),
  },
  asApiError: (error: unknown) => error,
}));

import { api } from "../services/tauri";
import { useBucketsStore } from "./buckets";

const summary = {
  id: "conn-1",
  name: "默认连接",
  provider: "minio" as const,
  endpoint: "https://minio.example.com",
  region: "us-east-1",
  bucket: "docs",
  allowInsecureHttp: false,
  active: true,
  connected: true,
  hasCredentials: true,
  secureStorageAvailable: true,
  lastUsedAt: null,
};

beforeEach(() => {
  setActivePinia(createPinia());
  vi.clearAllMocks();
});

describe("bucketsStore", () => {
  it("sorts listed buckets by name", async () => {
    vi.mocked(api.listBuckets).mockResolvedValue([{ name: "z-docs" }, { name: "a-docs" }]);
    const store = useBucketsStore();

    await store.refresh();

    expect(store.buckets.map((bucket) => bucket.name)).toEqual(["a-docs", "z-docs"]);
    expect(store.loaded).toBe(true);
  });

  it("keeps the previous list when refresh fails", async () => {
    vi.mocked(api.listBuckets)
      .mockResolvedValueOnce([{ name: "docs" }])
      .mockRejectedValueOnce({ code: "ACCESS_DENIED", message: "denied" });
    const store = useBucketsStore();
    await store.refresh();

    await expect(store.refresh()).rejects.toMatchObject({
      code: "ACCESS_DENIED",
    });

    expect(store.buckets.map((bucket) => bucket.name)).toEqual(["docs"]);
    expect(store.error?.code).toBe("ACCESS_DENIED");
  });

  it("merges a created bucket without duplicating it", async () => {
    vi.mocked(api.listBuckets).mockResolvedValue([{ name: "docs" }]);
    vi.mocked(api.createBucket).mockResolvedValue({
      bucket: { name: "docs" },
      created: false,
    });
    const store = useBucketsStore();
    await store.refresh();

    await store.create("docs");
    await store.create("docs");

    expect(store.buckets).toEqual([{ name: "docs" }]);
  });

  it("removes a deleted bucket from the list", async () => {
    vi.mocked(api.listBuckets).mockResolvedValue([{ name: "docs" }, { name: "other" }]);
    vi.mocked(api.deleteBucket).mockResolvedValue(null);
    const store = useBucketsStore();
    await store.refresh();

    const summary = await store.remove("docs");

    expect(api.deleteBucket).toHaveBeenCalledWith("docs");
    expect(summary).toBeNull();
    expect(store.buckets.map((bucket) => bucket.name)).toEqual(["other"]);
  });

  it("ignores a refresh that finishes after the list was cleared", async () => {
    let resolveList: (value: BucketInfo[]) => void = () => {};
    vi.mocked(api.listBuckets).mockReturnValue(
      new Promise<BucketInfo[]>((resolve) => {
        resolveList = resolve;
      }),
    );
    const store = useBucketsStore();

    const pending = store.refresh();
    store.clear();
    resolveList([{ name: "stale" }]);

    await pending;

    expect(store.buckets).toEqual([]);
    expect(store.loaded).toBe(false);
    expect(store.loading).toBe(false);
  });

  it("keeps the newest refresh when an older one resolves later", async () => {
    const resolvers: Array<(value: BucketInfo[]) => void> = [];
    vi.mocked(api.listBuckets).mockImplementation(
      () =>
        new Promise<BucketInfo[]>((resolve) => {
          resolvers.push(resolve);
        }),
    );
    const store = useBucketsStore();

    const first = store.refresh();
    const second = store.refresh();

    resolvers[1]([{ name: "new" }]);
    await second;
    resolvers[0]([{ name: "old" }]);
    await first;

    expect(store.buckets.map((bucket) => bucket.name)).toEqual(["new"]);
  });

  it("opens a bucket through the connection store", async () => {
    vi.mocked(api.selectBucket).mockResolvedValue(summary);
    const store = useBucketsStore();

    const result = await store.open("docs", true);

    expect(api.selectBucket).toHaveBeenCalledWith("docs", true);
    expect(result.bucket).toBe("docs");
  });
});
