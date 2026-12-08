import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../services/tauri", () => ({
  api: {
    getConnectionSummary: vi.fn(),
    connectSaved: vi.fn(),
    listConnections: vi.fn().mockResolvedValue([]),
    activateConnection: vi.fn(),
    deleteConnection: vi.fn(),
    testConnection: vi.fn(),
    saveConnection: vi.fn(),
    disconnectStorage: vi.fn(),
  },
  asApiError: (error: unknown) => error,
}));

import { api } from "../services/tauri";
import { useBucketsStore } from "./buckets";
import { useConnectionStore } from "./connection";
import { useFilesStore } from "./files";

const savedSummary = {
  id: "conn-1",
  name: "默认连接",
  provider: "minio" as const,
  endpoint: "https://minio.example.com",
  region: "us-east-1",
  bucket: "docs",
  allowInsecureHttp: false,
  active: true,
  connected: false,
  hasCredentials: true,
  secureStorageAvailable: true,
  lastUsedAt: null,
};

beforeEach(() => {
  setActivePinia(createPinia());
  vi.clearAllMocks();
});

describe("connectionStore.bootstrap", () => {
  it("keeps the saved summary and enters error when connectSaved fails", async () => {
    vi.mocked(api.getConnectionSummary).mockResolvedValue(savedSummary);
    vi.mocked(api.connectSaved).mockRejectedValue({
      code: "NETWORK_UNREACHABLE",
      message: "无法连接服务器",
      retryable: true,
    });

    const store = useConnectionStore();
    await store.bootstrap();

    expect(store.status).toBe("error");
    expect(store.summary?.bucket).toBe("docs");
    expect(store.error?.code).toBe("NETWORK_UNREACHABLE");
  });

  it("connects when saved credentials are accepted", async () => {
    vi.mocked(api.getConnectionSummary).mockResolvedValue(savedSummary);
    vi.mocked(api.connectSaved).mockResolvedValue({
      ...savedSummary,
      connected: true,
    });

    const store = useConnectionStore();
    await store.bootstrap();

    expect(store.status).toBe("connected");
    expect(store.summary?.connected).toBe(true);
    expect(store.error).toBeNull();
  });

  it("warns when credentials could not be persisted securely", () => {
    const store = useConnectionStore();
    store.summary = {
      ...savedSummary,
      connected: true,
      secureStorageAvailable: false,
    };

    expect(store.needsCredentialWarning).toBe(true);
  });

  it("stays disconnected when nothing is saved", async () => {
    vi.mocked(api.getConnectionSummary).mockResolvedValue(null);

    const store = useConnectionStore();
    await store.bootstrap();

    expect(store.status).toBe("disconnected");
    expect(store.summary).toBeNull();
  });
});

describe("connectionStore.saveConnection", () => {
  it("clears loaded files when only the provider changes", async () => {
    const store = useConnectionStore();
    store.summary = { ...savedSummary, connected: true };
    const clear = vi.spyOn(useFilesStore(), "clear");

    vi.mocked(api.saveConnection).mockResolvedValue({
      ...savedSummary,
      provider: "aliyunOss",
      connected: true,
    });

    await store.saveConnection({
      provider: "aliyunOss",
      endpoint: "https://minio.example.com",
      region: "us-east-1",
      accessKey: null,
      secretKey: null,
      allowInsecureHttp: false,
    });

    expect(clear).toHaveBeenCalled();
  });
});

describe("connectionStore.activate", () => {
  it("clears files and buckets loaded for the previous connection", async () => {
    const store = useConnectionStore();
    store.summary = { ...savedSummary, connected: true };
    const filesClear = vi.spyOn(useFilesStore(), "clear");
    const bucketsClear = vi.spyOn(useBucketsStore(), "clear");

    vi.mocked(api.activateConnection).mockResolvedValue({
      ...savedSummary,
      id: "conn-2",
      name: "另一连接",
      endpoint: "https://other.example.com",
      connected: true,
    });

    await store.activate("conn-2");

    expect(filesClear).toHaveBeenCalled();
    expect(bucketsClear).toHaveBeenCalled();
  });
});

describe("connectionStore.disconnect", () => {
  it("reloads the connection list so the current tag clears", async () => {
    const store = useConnectionStore();
    store.summary = { ...savedSummary, connected: true };
    store.connections = [{ ...savedSummary, connected: true }];
    store.status = "connected";

    vi.mocked(api.disconnectStorage).mockResolvedValue(undefined);
    vi.mocked(api.listConnections).mockResolvedValue([{ ...savedSummary, connected: false }]);

    await store.disconnect();

    expect(api.listConnections).toHaveBeenCalled();
    expect(store.connections[0]?.connected).toBe(false);
    expect(store.status).toBe("disconnected");
  });
});
