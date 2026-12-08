import type { UploadFailure } from "../types/contracts";
import { toMessage } from "./errorMessages";

/** Toast text for files that could not be read after the picker returned.
 * Prefers the backend message (specific, already localized) over the generic
 * error-code title, which can be misleading for local path failures. */
export function describePickedFiles(rejected: UploadFailure[]): string {
  if (rejected.length === 0) {
    return "";
  }
  const first = rejected[0];
  const detail = first.message || toMessage(first.code, "无法读取文件").title;
  return `${rejected.length} 个文件无法读取，已跳过（例如 ${first.name}：${detail}）`;
}
