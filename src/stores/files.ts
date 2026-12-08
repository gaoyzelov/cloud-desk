import { defineStore } from "pinia";
import { api, asApiError, type ApiError } from "../services/tauri";
import type { FileEntry } from "../types/contracts";
import { sortEntries, type SortMode } from "../utils/sort";

interface FilesState {
  prefix: string;
  entries: FileEntry[];
  nextToken: string | null;
  loading: boolean;
  loadingMore: boolean;
  error: ApiError | null;
  sortMode: SortMode;
  requestId: number;
}

function childPrefix(prefix: string, name: string): string {
  const base = prefix === "" || prefix.endsWith("/") ? prefix : `${prefix}/`;
  return `${base}${name}/`;
}

function parentPrefix(prefix: string): string {
  const parts = prefix.split("/").filter(Boolean);
  parts.pop();
  return parts.length > 0 ? `${parts.join("/")}/` : "";
}

export const useFilesStore = defineStore("files", {
  state: (): FilesState => ({
    prefix: "",
    entries: [],
    nextToken: null,
    loading: false,
    loadingMore: false,
    error: null,
    sortMode: "name",
    requestId: 0,
  }),

  getters: {
    sortedEntries: (state) => sortEntries(state.entries, state.sortMode),
  },

  actions: {
    async load(prefix: string) {
      const requestId = ++this.requestId;
      this.prefix = prefix;
      this.entries = [];
      this.nextToken = null;
      this.error = null;
      this.loading = true;
      this.loadingMore = false;

      try {
        const result = await api.listEntries(prefix, null, 100);
        if (requestId !== this.requestId) {
          return;
        }
        this.entries = result.entries;
        this.nextToken = result.nextContinuationToken;
      } catch (error) {
        if (requestId !== this.requestId) {
          return;
        }
        this.error = asApiError(error);
      } finally {
        if (requestId === this.requestId) {
          this.loading = false;
        }
      }
    },

    async loadMore() {
      if (!this.nextToken || this.loadingMore) {
        return;
      }

      const requestId = this.requestId;
      const token = this.nextToken;
      this.loadingMore = true;

      try {
        const result = await api.listEntries(this.prefix, token, 100);
        if (requestId !== this.requestId) {
          return;
        }
        this.entries = [...this.entries, ...result.entries];
        this.nextToken = result.nextContinuationToken;
      } catch (error) {
        if (requestId === this.requestId) {
          this.error = asApiError(error);
        }
      } finally {
        if (requestId === this.requestId) {
          this.loadingMore = false;
        }
      }
    },

    async refresh() {
      await this.load(this.prefix);
    },

    async enter(name: string) {
      await this.load(childPrefix(this.prefix, name));
    },

    async goUp() {
      await this.load(parentPrefix(this.prefix));
    },

    async navigateTo(prefix: string) {
      await this.load(prefix);
    },

    setSortMode(mode: SortMode) {
      this.sortMode = mode;
    },

    clear() {
      this.requestId += 1;
      this.prefix = "";
      this.entries = [];
      this.nextToken = null;
      this.loading = false;
      this.loadingMore = false;
      this.error = null;
    },
  },
});
