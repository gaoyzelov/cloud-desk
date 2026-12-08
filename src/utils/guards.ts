import type { TransferTask } from "../types/contracts";

export function hasActiveTasks(tasks: TransferTask[]): boolean {
  return tasks.some((task) => task.status === "queued" || task.status === "running");
}

export function shouldConfirmExit(tasks: TransferTask[]): boolean {
  return hasActiveTasks(tasks);
}
