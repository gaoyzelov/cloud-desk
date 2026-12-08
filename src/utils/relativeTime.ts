const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const RELATIVE_DAYS = 30;

/**
 * Formats a Unix timestamp as a short relative time. Falls back to a local
 * date once the value is older than a month, so the label never grows
 * unbounded.
 */
export function formatRelativeTime(
  unixSeconds: number | null | undefined,
  now: number = Date.now(),
): string {
  if (unixSeconds == null) {
    return "从未使用";
  }
  const elapsed = Math.max(0, Math.floor(now / 1000) - unixSeconds);
  if (elapsed < MINUTE) {
    return "刚刚";
  }
  if (elapsed < HOUR) {
    return `${Math.floor(elapsed / MINUTE)} 分钟前`;
  }
  if (elapsed < DAY) {
    return `${Math.floor(elapsed / HOUR)} 小时前`;
  }
  if (elapsed < RELATIVE_DAYS * DAY) {
    return `${Math.floor(elapsed / DAY)} 天前`;
  }
  return new Date(unixSeconds * 1000).toLocaleDateString();
}
