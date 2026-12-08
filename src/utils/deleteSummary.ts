import type { DeleteFailure } from "../types/contracts";
import { toMessage } from "./errorMessages";

/** Groups delete failures by error code so one message explains what actually
 * failed instead of showing only the first object's message. */
export function describeDeleteFailures(failed: DeleteFailure[]): string {
  const counts = new Map<string, number>();
  for (const item of failed) {
    counts.set(item.code, (counts.get(item.code) ?? 0) + 1);
  }
  return [...counts.entries()]
    .map(([code, count]) => {
      const title = toMessage(code, "删除失败").title;
      // Avoid repeating the count already carried by the caller's prefix.
      return count === 1 ? title : `${title} ×${count}`;
    })
    .join("；");
}
