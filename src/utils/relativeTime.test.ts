import { describe, expect, it } from "vitest";
import { formatRelativeTime } from "./relativeTime";

const now = 1_800_000_000_000; // fixed epoch ms
const nowSeconds = now / 1000;

describe("formatRelativeTime", () => {
  it("labels a missing timestamp", () => {
    expect(formatRelativeTime(null, now)).toBe("从未使用");
    expect(formatRelativeTime(undefined, now)).toBe("从未使用");
  });

  it("treats the present as just now", () => {
    expect(formatRelativeTime(nowSeconds, now)).toBe("刚刚");
    expect(formatRelativeTime(nowSeconds - 59, now)).toBe("刚刚");
  });

  it("switches to minutes, hours and days", () => {
    expect(formatRelativeTime(nowSeconds - 60, now)).toBe("1 分钟前");
    expect(formatRelativeTime(nowSeconds - 59 * 60, now)).toBe("59 分钟前");
    expect(formatRelativeTime(nowSeconds - 3600, now)).toBe("1 小时前");
    expect(formatRelativeTime(nowSeconds - 23 * 3600, now)).toBe("23 小时前");
    expect(formatRelativeTime(nowSeconds - 86400, now)).toBe("1 天前");
    expect(formatRelativeTime(nowSeconds - 29 * 86400, now)).toBe("29 天前");
  });

  it("falls back to a date beyond a month", () => {
    expect(formatRelativeTime(nowSeconds - 30 * 86400, now)).not.toContain("前");
  });

  it("never reports a future timestamp as negative", () => {
    expect(formatRelativeTime(nowSeconds + 120, now)).toBe("刚刚");
  });
});
