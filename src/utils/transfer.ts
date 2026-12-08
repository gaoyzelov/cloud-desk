import type { TransferHistoryEntry, TransferTask } from "../types/contracts";
import { formatBytes } from "./format";

export type TransferFilter = "all" | "active" | "succeeded" | "failed";

export interface TransferCounts {
  active: number;
  succeeded: number;
  failed: number;
  cancelled: number;
}

export function filterTasks(tasks: TransferTask[], filter: TransferFilter): TransferTask[] {
  switch (filter) {
    case "active":
      return tasks.filter((task) => task.status === "queued" || task.status === "running");
    case "succeeded":
      return tasks.filter((task) => task.status === "succeeded");
    case "failed":
      return tasks.filter((task) => task.status === "failed" || task.status === "cancelled");
    case "all":
    default:
      return tasks;
  }
}

export function counts(tasks: TransferTask[]): TransferCounts {
  const result: TransferCounts = {
    active: 0,
    succeeded: 0,
    failed: 0,
    cancelled: 0,
  };
  for (const task of tasks) {
    switch (task.status) {
      case "queued":
      case "running":
        result.active += 1;
        break;
      case "succeeded":
        result.succeeded += 1;
        break;
      case "failed":
        result.failed += 1;
        break;
      case "cancelled":
        result.cancelled += 1;
        break;
    }
  }
  return result;
}

export function taskProgress(task: TransferTask): number | null {
  if (task.status === "succeeded") {
    return 100;
  }
  if (task.totalBytes === null || task.totalBytes <= 0) {
    return null;
  }
  const percentage = (task.transferredBytes / task.totalBytes) * 100;
  return Math.min(100, Math.max(0, Math.round(percentage)));
}

export function formatSpeed(bytesPerSec: number | null | undefined): string {
  if (
    bytesPerSec === null ||
    bytesPerSec === undefined ||
    !Number.isFinite(bytesPerSec) ||
    bytesPerSec <= 0
  ) {
    return "—";
  }
  return `${formatBytes(bytesPerSec)}/s`;
}

export function transferStatusLabel(task: TransferTask): string {
  switch (task.status) {
    case "queued":
      return "等待中";
    case "running":
      return task.kind === "upload" ? "上传中" : "下载中";
    case "succeeded":
      return "已完成";
    case "failed":
      return "传输失败";
    case "cancelled":
      return "已取消";
  }
}

/** Appends a freshly fetched history page, skipping attempts that are already
 * present so an overlapping page can never duplicate a row in the list. */
export function mergeHistoryPages(
  existing: TransferHistoryEntry[],
  incoming: TransferHistoryEntry[],
): TransferHistoryEntry[] {
  const seen = new Set(existing.map((entry) => `${entry.taskId}-${entry.attempt}`));
  const merged = existing.slice();
  for (const entry of incoming) {
    const key = `${entry.taskId}-${entry.attempt}`;
    if (seen.has(key)) {
      continue;
    }
    seen.add(key);
    merged.push(entry);
  }
  return merged;
}
