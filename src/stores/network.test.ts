import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../services/tauri", () => ({
  api: { listBuckets: vi.fn().mockResolvedValue([]) },
}));

import { useNetworkStore } from "./network";

beforeEach(() => {
  setActivePinia(createPinia());
  vi.useFakeTimers();
});

afterEach(() => {
  useNetworkStore().dispose();
  vi.useRealTimers();
});

describe("networkStore", () => {
  it("reports the local link going down", () => {
    const store = useNetworkStore();

    store.applyLocalOnline(false);

    expect(store.link).toBe("offline");
    expect(store.localOnline).toBe(false);
    expect(store.recoveredAt).toBeNull();
  });

  it("keeps a remote failure local when the link is already down", () => {
    const store = useNetworkStore();
    store.applyLocalOnline(false);

    store.applySignal({ kind: "unreachable", code: "NETWORK_UNREACHABLE" });

    expect(store.link).toBe("offline");
  });

  it("marks the server unreachable while the local link is up", () => {
    const store = useNetworkStore();

    store.applySignal({ kind: "unreachable", code: "TLS_ERROR" });

    expect(store.link).toBe("unreachable");
    expect(store.isTlsError).toBe(true);
  });

  it("recovers on the next successful call", () => {
    const store = useNetworkStore();
    store.applySignal({ kind: "unreachable", code: "NETWORK_UNREACHABLE" });

    store.applySignal({ kind: "ok" });

    expect(store.link).toBe("online");
    expect(store.recoveredAt).not.toBeNull();
  });

  it("announces recovery when the local link returns", () => {
    const store = useNetworkStore();
    store.applyLocalOnline(false);

    store.applyLocalOnline(true);

    expect(store.link).toBe("online");
    expect(store.recoveredAt).not.toBeNull();
  });

  it("hides the recovery notice after the timeout", () => {
    const store = useNetworkStore();
    store.applyLocalOnline(false);
    store.applyLocalOnline(true);

    vi.advanceTimersByTime(2_000);

    expect(store.recoveredAt).toBeNull();
  });

  it("withdraws the recovery notice when a new failure arrives", () => {
    const store = useNetworkStore();
    store.applyLocalOnline(false);
    store.applyLocalOnline(true);
    expect(store.recoveredAt).not.toBeNull();

    store.applySignal({ kind: "unreachable", code: "NETWORK_UNREACHABLE" });

    expect(store.link).toBe("unreachable");
    expect(store.recoveredAt).toBeNull();
  });

  it("forgets a stale failure on reset", () => {
    const store = useNetworkStore();
    store.applySignal({ kind: "unreachable", code: "TLS_ERROR" });

    store.reset();

    expect(store.link).toBe("online");
    expect(store.lastErrorCode).toBeNull();
    expect(store.recoveredAt).toBeNull();
  });
});
