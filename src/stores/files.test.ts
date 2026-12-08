import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { FileEntry, ListResult } from "../types/contracts";

vi.mock("../services/tauri", () => ({
  api: { listEntries: vi.fn() },
  asApiError: (error: unknown) => error,
}));

import { api } from "../services/tauri";
import { useFilesStore } from "./files";

const file = (name: string): FileEntry => ({
  key: name,
  name,
  kind: "file",
  sizeBytes: 1,
  lastModified: null,
  etag: null,
});

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((resolver) => {
    resolve = resolver;
  });
  return { promise, resolve };
}

function result(prefix: string, names: string[], token: string | null = null): ListResult {
  return {
    prefix,
    entries: names.map(file),
    nextContinuationToken: token,
  };
}

beforeEach(() => {
  setActivePinia(createPinia());
  vi.clearAllMocks();
});

describe("filesStore", () => {
  it("does not let a stale response overwrite a newer prefix", async () => {
    const oldResponse = deferred<ListResult>();
    const freshResponse = deferred<ListResult>();
    vi.mocked(api.listEntries)
      .mockReturnValueOnce(oldResponse.promise)
      .mockReturnValueOnce(freshResponse.promise);

    const store = useFilesStore();
    const first = store.load("a/");
    const second = store.load("b/");

    freshResponse.resolve(result("b/", ["new.txt"]));
    await second;
    oldResponse.resolve(result("a/", ["old.txt"], "old-token"));
    await first;

    expect(store.prefix).toBe("b/");
    expect(store.entries.map((entry) => entry.name)).toEqual(["new.txt"]);
    expect(store.nextToken).toBeNull();
  });

  it("appends the next page and updates the continuation token", async () => {
    vi.mocked(api.listEntries)
      .mockResolvedValueOnce(result("docs/", ["a.txt"], "token-1"))
      .mockResolvedValueOnce(result("docs/", ["b.txt"], null));

    const store = useFilesStore();
    await store.load("docs/");
    await store.loadMore();

    expect(store.entries.map((entry) => entry.name)).toEqual(["a.txt", "b.txt"]);
    expect(store.nextToken).toBeNull();
  });

  it("refresh clears the old continuation token for the same prefix", async () => {
    vi.mocked(api.listEntries)
      .mockResolvedValueOnce(result("docs/", ["a.txt"], "token-1"))
      .mockResolvedValueOnce(result("docs/", ["a.txt", "b.txt"], null));

    const store = useFilesStore();
    await store.load("docs/");
    await store.refresh();

    expect(api.listEntries).toHaveBeenLastCalledWith("docs/", null, 100);
    expect(store.entries).toHaveLength(2);
    expect(store.nextToken).toBeNull();
  });

  it("clears loadingMore when the directory changes mid-pagination", async () => {
    const more = deferred<ListResult>();
    vi.mocked(api.listEntries)
      .mockResolvedValueOnce(result("a/", ["x.txt"], "token-1"))
      .mockReturnValueOnce(more.promise)
      .mockResolvedValueOnce(result("b/", ["y.txt"]));

    const store = useFilesStore();
    await store.load("a/");
    const loadingMore = store.loadMore();
    await store.load("b/");

    more.resolve(result("a/", ["x.txt", "z.txt"], null));
    await loadingMore;

    expect(store.prefix).toBe("b/");
    expect(store.loadingMore).toBe(false);
    expect(store.entries.map((entry) => entry.name)).toEqual(["y.txt"]);
  });

  it("derives parent prefixes when going up", async () => {
    vi.mocked(api.listEntries).mockResolvedValue(result("", []));

    const store = useFilesStore();
    await store.navigateTo("docs/2026/");
    await store.goUp();

    expect(store.prefix).toBe("docs/");
    expect(api.listEntries).toHaveBeenLastCalledWith("docs/", null, 100);
  });
});
