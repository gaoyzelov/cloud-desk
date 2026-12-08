import { describe, expect, it } from "vitest";
import type { TaskStatus, TransferHistoryEntry, TransferTask } from "../types/contracts";
import {
  counts,
  filterTasks,
  formatSpeed,
  mergeHistoryPages,
  taskProgress,
  transferStatusLabel,
} from "./transfer";

const task = (
  id: string,
  status: TaskStatus,
  overrides: Partial<TransferTask> = {},
): TransferTask => ({
  id,
  kind: "upload",
  fileName: `${id}.txt`,
  source: `C:/tmp/${id}.txt`,
  destination: `s3://docs/${id}.txt`,
  status,
  transferredBytes: 0,
  totalBytes: 10,
  attempt: 1,
  ...overrides,
});

const tasks = [
  task("a", "queued"),
  task("b", "running", { transferredBytes: 5 }),
  task("c", "succeeded", { transferredBytes: 10 }),
  task("d", "failed", { errorCode: "TRANSFER_FAILED" }),
  task("e", "cancelled"),
];

describe("filterTasks", () => {
  it("returns all tasks", () => {
    expect(filterTasks(tasks, "all")).toHaveLength(5);
  });

  it("returns queued and running tasks", () => {
    expect(filterTasks(tasks, "active").map((item) => item.id)).toEqual(["a", "b"]);
  });

  it("returns failed and cancelled tasks", () => {
    expect(filterTasks(tasks, "failed").map((item) => item.id)).toEqual(["d", "e"]);
  });
});

describe("counts", () => {
  it("counts each status bucket", () => {
    expect(counts(tasks)).toEqual({
      active: 2,
      succeeded: 1,
      failed: 1,
      cancelled: 1,
    });
  });
});

describe("taskProgress", () => {
  it("returns a rounded percentage", () => {
    expect(taskProgress(task("b", "running", { transferredBytes: 3, totalBytes: 10 }))).toBe(30);
  });

  it("returns null when total is unknown", () => {
    expect(taskProgress(task("b", "running", { totalBytes: null }))).toBeNull();
  });

  it("returns 100 for succeeded tasks", () => {
    expect(taskProgress(task("c", "succeeded", { transferredBytes: 10 }))).toBe(100);
  });
});

describe("formatSpeed", () => {
  it("formats bytes per second", () => {
    expect(formatSpeed(2048)).toBe("2.0 KB/s");
  });

  it("uses a dash for missing speed", () => {
    expect(formatSpeed(null)).toBe("—");
  });
});

describe("transferStatusLabel", () => {
  it("labels running tasks by direction", () => {
    expect(transferStatusLabel(task("u", "running"))).toBe("上传中");
    expect(transferStatusLabel(task("d", "running", { kind: "download" }))).toBe("下载中");
  });
});

const historyEntry = (taskId: string, attempt: number): TransferHistoryEntry => ({
  taskId,
  attempt,
  kind: "upload",
  fileName: `${taskId}.txt`,
  source: "C:/tmp/a.txt",
  destination: "s3://docs/a.txt",
  status: "succeeded",
  bytes: 10,
  finishedAt: 0,
});

describe("mergeHistoryPages", () => {
  it("appends a new page in order", () => {
    const merged = mergeHistoryPages(
      [historyEntry("a", 1)],
      [historyEntry("b", 1), historyEntry("b", 2)],
    );
    expect(merged.map((entry) => `${entry.taskId}-${entry.attempt}`)).toEqual([
      "a-1",
      "b-1",
      "b-2",
    ]);
  });

  it("skips entries that are already loaded", () => {
    const duplicate = historyEntry("a", 1);
    const merged = mergeHistoryPages([duplicate], [duplicate, historyEntry("c", 1)]);
    expect(merged.map((entry) => `${entry.taskId}-${entry.attempt}`)).toEqual(["a-1", "c-1"]);
  });

  it("keeps a retry attempt of an existing task", () => {
    const merged = mergeHistoryPages([historyEntry("a", 1)], [historyEntry("a", 2)]);
    expect(merged.map((entry) => entry.attempt)).toEqual([1, 2]);
  });
});
