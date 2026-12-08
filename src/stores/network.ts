import { defineStore } from "pinia";
import { api } from "../services/tauri";
import { subscribeNetworkSignals, type NetworkSignal } from "../utils/networkSignal";

export type LinkStatus = "online" | "offline" | "unreachable";

interface NetworkState {
  link: LinkStatus;
  localOnline: boolean;
  lastErrorCode: string | null;
  recoveredAt: number | null;
}

const RECOVERED_NOTICE_MS = 2000;

let teardown: (() => void) | null = null;
let recoveredTimer: ReturnType<typeof setTimeout> | null = null;

function readOnline(): boolean {
  return typeof navigator === "undefined" ? true : navigator.onLine;
}

export const useNetworkStore = defineStore("network", {
  state: (): NetworkState => ({
    link: "online",
    localOnline: true,
    lastErrorCode: null,
    recoveredAt: null,
  }),

  getters: {
    isDegraded: (state) => state.link !== "online",
    isTlsError: (state) => state.lastErrorCode === "TLS_ERROR",
  },

  actions: {
    /**
     * Subscribes to the local link events and to the API failure signal. Safe to
     * call more than once; only the first call registers listeners.
     */
    init() {
      if (teardown || typeof window === "undefined") {
        return;
      }
      this.localOnline = readOnline();
      this.link = this.localOnline ? "online" : "offline";

      const onOnline = () => {
        this.applyLocalOnline(true);
        // The adapter being back does not prove MinIO is reachable, so confirm
        // with one real request instead of declaring recovery on faith.
        void this.verifyReachable();
      };
      const onOffline = () => this.applyLocalOnline(false);
      const onVisibilityChange = () => {
        // WebView2 can miss online/offline events across sleep and wake, so
        // re-read the flag when the window becomes visible again.
        if (document.visibilityState === "visible") {
          this.applyLocalOnline(readOnline());
        }
      };

      window.addEventListener("online", onOnline);
      window.addEventListener("offline", onOffline);
      document.addEventListener("visibilitychange", onVisibilityChange);
      const unsubscribe = subscribeNetworkSignals((signal) => this.applySignal(signal));

      teardown = () => {
        window.removeEventListener("online", onOnline);
        window.removeEventListener("offline", onOffline);
        document.removeEventListener("visibilitychange", onVisibilityChange);
        unsubscribe();
        teardown = null;
      };
    },

    applyLocalOnline(online: boolean) {
      const wasOffline = this.link === "offline";
      this.localOnline = online;
      if (!online) {
        this.link = "offline";
        this.clearRecovered();
        return;
      }
      if (wasOffline) {
        this.markRecovered();
      }
    },

    applySignal(signal: NetworkSignal) {
      if (signal.kind === "ok") {
        this.lastErrorCode = null;
        if (this.localOnline && this.link !== "online") {
          this.markRecovered();
        }
        return;
      }

      this.lastErrorCode = signal.code;
      // A fresh failure must withdraw the green notice; otherwise it would
      // cover the real state for the remaining two seconds.
      this.clearRecovered();
      if (!this.localOnline) {
        this.link = "offline";
        return;
      }
      this.link = "unreachable";
    },

    /**
     * Resolves whether the object storage is actually reachable after the local
     * link returns. The outcome arrives through the normal signal path.
     */
    async verifyReachable() {
      try {
        await api.listBuckets();
      } catch {
        // The call wrapper already reported the outcome.
      }
    },

    markRecovered() {
      this.link = "online";
      this.lastErrorCode = null;
      this.recoveredAt = Date.now();
      this.scheduleRecoveredNotice();
    },

    scheduleRecoveredNotice() {
      if (recoveredTimer) {
        clearTimeout(recoveredTimer);
      }
      recoveredTimer = setTimeout(() => {
        recoveredTimer = null;
        this.recoveredAt = null;
      }, RECOVERED_NOTICE_MS);
    },

    clearRecovered() {
      if (recoveredTimer) {
        clearTimeout(recoveredTimer);
        recoveredTimer = null;
      }
      this.recoveredAt = null;
    },

    /** Forget a stale failure, e.g. after the session is disconnected. */
    reset() {
      this.link = this.localOnline ? "online" : "offline";
      this.lastErrorCode = null;
      this.clearRecovered();
    },

    /** Releases the window listeners; mainly useful for tests and HMR. */
    dispose() {
      teardown?.();
      this.clearRecovered();
    },
  },
});
