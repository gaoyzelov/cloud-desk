import { describe, expect, it } from "vitest";
import type { TaskStatus, TransferTask } from "../types/contracts";
import { hasActiveTasks, shouldConfirmExit } from "./guards";

const task = (status: TaskStatus): TransferTask => ({
  id: `task-${status}`,
  kind: "upload",
  fileName: "a.txt",
  source: "C:/tmp/a.txt",
  destination: "s3://docs/a.txt",
  status,
  transferredBytes: 0,
  totalBytes: 10,
  attempt: 1,
});

describe("hasActiveTasks", () => {
  it("is true for queued and running tasks", () => {
    expect(hasActiveTasks([task("queued")])).toBe(true);
    expect(hasActiveTasks([task("running")])).toBe(true);
  });

  it("is false for terminal tasks", () => {
    expect(hasActiveTasks([task("succeeded")])).toBe(false);
    expect(hasActiveTasks([task("failed")])).toBe(false);
    expect(hasActiveTasks([task("cancelled")])).toBe(false);
  });
});

describe("shouldConfirmExit", () => {
  it("requires confirmation while tasks are active", () => {
    expect(shouldConfirmExit([task("queued")])).toBe(true);
    expect(shouldConfirmExit([task("running"), task("succeeded")])).toBe(true);
  });

  it("does not require confirmation without active tasks", () => {
    expect(shouldConfirmExit([task("succeeded")])).toBe(false);
    expect(shouldConfirmExit([])).toBe(false);
  });
});
