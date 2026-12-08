import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { TransferTask } from "../types/contracts";

vi.mock("../services/tauri", () => ({
  api: {
    listTransferTasks: vi.fn(),
    onTransferChanged: vi.fn(),
    cancelTransferTask: vi.fn(),
    retryTransferTask: vi.fn(),
  },
  asApiError: (error: unknown) => error,
}));

import { api } from "../services/tauri";
import { useTransfersStore } from "./transfers";

const runningTask: TransferTask = {
  id: "task-1",
  kind: "upload",
  fileName: "report.pdf",
  source: "C:/tmp/report.pdf",
  destination: "s3://docs/report.pdf",
  status: "running",
  transferredBytes: 50,
  totalBytes: 100,
  attempt: 1,
};

beforeEach(() => {
  setActivePinia(createPinia());
  vi.clearAllMocks();
  vi.mocked(api.onTransferChanged).mockResolvedValue(() => {});
});

describe("transfersStore", () => {
  it("loads a snapshot before subscribing to events", async () => {
    vi.mocked(api.listTransferTasks).mockResolvedValue([runningTask]);
    const store = useTransfersStore();

    await store.init();

    expect(store.tasks).toHaveLength(1);
    expect(api.onTransferChanged).toHaveBeenCalledTimes(1);

    await store.init();
    expect(api.onTransferChanged).toHaveBeenCalledTimes(1);
  });

  it("keeps a terminal status against a late running event", () => {
    const store = useTransfersStore();
    store.upsert(runningTask);
    store.upsert({ ...runningTask, status: "succeeded", transferredBytes: 100 });

    store.upsert({ ...runningTask, status: "running", transferredBytes: 60 });

    expect(store.tasks[0].status).toBe("succeeded");
    expect(store.tasks[0].transferredBytes).toBe(100);
  });

  it("ignores events from an older attempt", () => {
    const store = useTransfersStore();
    store.upsert({ ...runningTask, attempt: 2, status: "queued" });

    store.upsert({ ...runningTask, attempt: 1, status: "failed" });

    expect(store.tasks[0].attempt).toBe(2);
    expect(store.tasks[0].status).toBe("queued");
  });

  it("accepts a retry event that starts a new attempt", () => {
    const store = useTransfersStore();
    store.upsert({ ...runningTask, status: "failed", attempt: 1 });

    store.upsert({
      ...runningTask,
      status: "queued",
      attempt: 2,
      transferredBytes: 0,
    });

    expect(store.tasks[0].status).toBe("queued");
    expect(store.tasks[0].attempt).toBe(2);
  });

  it("does not let a late failure overwrite a success", () => {
    const store = useTransfersStore();
    store.upsert({ ...runningTask, status: "succeeded", attempt: 1 });

    store.upsert({ ...runningTask, status: "failed", attempt: 1 });

    expect(store.tasks[0].status).toBe("succeeded");
  });

  it("clears task history and drops the event subscription", async () => {
    vi.mocked(api.listTransferTasks).mockResolvedValue([runningTask]);
    const unlisten = vi.fn();
    vi.mocked(api.onTransferChanged).mockResolvedValue(unlisten);
    const store = useTransfersStore();
    await store.init();
    expect(store.tasks).toHaveLength(1);

    store.clear();

    expect(store.tasks).toHaveLength(0);
    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(store.initialized).toBe(false);
  });

  it("cancels and retries through the service", async () => {
    vi.mocked(api.cancelTransferTask).mockResolvedValue();
    vi.mocked(api.retryTransferTask).mockResolvedValue("task-1");
    const store = useTransfersStore();

    await store.cancel("task-1");
    await store.retry("task-1");

    expect(api.cancelTransferTask).toHaveBeenCalledWith("task-1");
    expect(api.retryTransferTask).toHaveBeenCalledWith("task-1");
  });
});
