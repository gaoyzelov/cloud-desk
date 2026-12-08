import type { UnlistenFn } from "@tauri-apps/api/event";
import { defineStore } from "pinia";
import { api, asApiError, type ApiError } from "../services/tauri";
import type { TaskStatus, TransferTask } from "../types/contracts";
import { counts, filterTasks, type TransferFilter } from "../utils/transfer";
import { reportCallFailed } from "../utils/networkSignal";
import { useFilesStore } from "./files";

const TERMINAL: ReadonlySet<TaskStatus> = new Set(["succeeded", "failed", "cancelled"]);

interface TransfersState {
  tasks: TransferTask[];
  filter: TransferFilter;
  initialized: boolean;
  initializing: boolean;
  error: ApiError | null;
  unlisten: UnlistenFn | null;
}

export const useTransfersStore = defineStore("transfers", {
  state: (): TransfersState => ({
    tasks: [],
    filter: "all",
    initialized: false,
    initializing: false,
    error: null,
    unlisten: null,
  }),

  getters: {
    filtered: (state) => filterTasks(state.tasks, state.filter),
    counts: (state) => counts(state.tasks),
  },

  actions: {
    async init() {
      if (this.initialized || this.initializing) {
        return;
      }
      this.initializing = true;
      try {
        this.tasks = await api.listTransferTasks();
        this.unlisten = await api.onTransferChanged((task) => {
          this.upsert(task);
        });
        this.initialized = true;
        this.error = null;
      } catch (error) {
        this.error = asApiError(error);
      } finally {
        this.initializing = false;
      }
    },

    upsert(task: TransferTask) {
      const index = this.tasks.findIndex((item) => item.id === task.id);
      if (index === -1) {
        this.tasks.push(task);
        this.afterTask(task);
        return;
      }

      const current = this.tasks[index];
      if (task.attempt < current.attempt) {
        return;
      }
      if (
        TERMINAL.has(current.status) &&
        !TERMINAL.has(task.status) &&
        task.attempt <= current.attempt
      ) {
        return;
      }
      if (
        current.status === "succeeded" &&
        task.status !== "succeeded" &&
        task.attempt <= current.attempt
      ) {
        return;
      }

      this.tasks[index] = task;
      this.afterTask(task);
    },

    afterTask(task: TransferTask) {
      // Transfer runners bypass the IPC wrapper, so a link failure that happens
      // mid-transfer has to be reported from here.
      if (task.status === "failed" && task.errorCode) {
        reportCallFailed(task.errorCode);
      }
      if (typeof window === "undefined") {
        return;
      }
      if (
        task.kind === "upload" &&
        task.status === "succeeded" &&
        window.location.hash === "#/files"
      ) {
        void useFilesStore().refresh();
      }
    },

    async cancel(id: string) {
      try {
        await api.cancelTransferTask(id);
        this.error = null;
      } catch (error) {
        this.error = asApiError(error);
        throw this.error;
      }
    },

    async retry(id: string) {
      try {
        const taskId = await api.retryTransferTask(id);
        this.error = null;
        return taskId;
      } catch (error) {
        this.error = asApiError(error);
        throw this.error;
      }
    },

    setFilter(filter: TransferFilter) {
      this.filter = filter;
    },

    clear() {
      // Unsubscribe as well: events already queued by the previous session must
      // not resurrect tasks after the list was cleared. The next init()
      // re-subscribes and re-reads the current session.
      this.dispose();
      this.tasks = [];
      this.filter = "all";
      this.error = null;
    },

    dispose() {
      this.unlisten?.();
      this.unlisten = null;
      this.initialized = false;
    },
  },
});
