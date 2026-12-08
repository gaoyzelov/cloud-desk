import { afterEach, describe, expect, it, vi } from "vitest";
import {
  isNetworkCode,
  reportCallFailed,
  reportCallSucceeded,
  subscribeNetworkSignals,
} from "./networkSignal";

const unsubscribers: Array<() => void> = [];

afterEach(() => {
  while (unsubscribers.length > 0) {
    unsubscribers.pop()?.();
  }
});

describe("networkSignal", () => {
  it("recognizes only the reachability related codes", () => {
    expect(isNetworkCode("NETWORK_UNREACHABLE")).toBe(true);
    expect(isNetworkCode("TLS_ERROR")).toBe(true);
    expect(isNetworkCode("OBJECT_NOT_FOUND")).toBe(false);
    expect(isNetworkCode("")).toBe(false);
    expect(isNetworkCode(null)).toBe(false);
    expect(isNetworkCode(undefined)).toBe(false);
  });

  it("stays quiet for unrelated error codes", () => {
    const listener = vi.fn();
    unsubscribers.push(subscribeNetworkSignals(listener));

    reportCallFailed("ACCESS_DENIED");

    expect(listener).not.toHaveBeenCalled();
  });

  it("emits an unreachable signal and a recovered signal", () => {
    const listener = vi.fn();
    unsubscribers.push(subscribeNetworkSignals(listener));

    reportCallFailed("NETWORK_UNREACHABLE");
    reportCallSucceeded();

    expect(listener).toHaveBeenNthCalledWith(1, {
      kind: "unreachable",
      code: "NETWORK_UNREACHABLE",
    });
    expect(listener).toHaveBeenNthCalledWith(2, { kind: "ok" });
  });

  it("stops delivering after unsubscribe", () => {
    const listener = vi.fn();
    subscribeNetworkSignals(listener)();

    reportCallSucceeded();

    expect(listener).not.toHaveBeenCalled();
  });
});
