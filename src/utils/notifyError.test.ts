import { beforeEach, describe, expect, it, vi } from "vitest";
import { ERROR_TOAST_QUIET_MS, notifyError, resetErrorToastThrottle } from "./notifyError";

function toast() {
  return { error: vi.fn() };
}

beforeEach(() => {
  resetErrorToastThrottle();
});

describe("notifyError", () => {
  it("shows the first occurrence of a code", () => {
    const sink = toast();

    expect(notifyError(sink, "NETWORK_UNREACHABLE", "无法连接", 1_000)).toBe(true);
    expect(sink.error).toHaveBeenCalledWith("无法连接");
  });

  it("suppresses repeats within the quiet window", () => {
    const sink = toast();

    notifyError(sink, "NETWORK_UNREACHABLE", "无法连接", 1_000);
    const shown = notifyError(
      sink,
      "NETWORK_UNREACHABLE",
      "无法连接",
      1_000 + ERROR_TOAST_QUIET_MS - 1,
    );

    expect(shown).toBe(false);
    expect(sink.error).toHaveBeenCalledTimes(1);
  });

  it("shows the code again once the quiet window has passed", () => {
    const sink = toast();

    notifyError(sink, "NETWORK_UNREACHABLE", "无法连接", 1_000);
    const shown = notifyError(
      sink,
      "NETWORK_UNREACHABLE",
      "无法连接",
      1_000 + ERROR_TOAST_QUIET_MS,
    );

    expect(shown).toBe(true);
    expect(sink.error).toHaveBeenCalledTimes(2);
  });

  it("throttles network codes independently of other failures", () => {
    const sink = toast();

    notifyError(sink, "NETWORK_UNREACHABLE", "无法连接", 1_000);
    notifyError(sink, "TRANSFER_FAILED", "传输失败", 1_000);
    notifyError(sink, "NETWORK_UNREACHABLE", "无法连接", 1_001);

    expect(sink.error).toHaveBeenCalledTimes(2);
  });

  it("never throttles codes that have no banner fallback", () => {
    const sink = toast();

    notifyError(sink, null, "操作失败", 1_000);
    notifyError(sink, undefined, "操作失败", 1_000);
    notifyError(sink, "TASKS_ACTIVE", "请先完成传输", 1_000);
    notifyError(sink, "TASKS_ACTIVE", "请先完成传输", 1_000);

    expect(sink.error).toHaveBeenCalledTimes(4);
  });
});
