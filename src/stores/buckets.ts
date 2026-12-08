import { defineStore } from "pinia";
import { api, asApiError, type ApiError } from "../services/tauri";
import type {
  BucketInfo,
  ConnectionInput,
  ConnectionSummary,
  CreateBucketResult,
} from "../types/contracts";
import { useConnectionStore } from "./connection";

interface BucketsState {
  buckets: BucketInfo[];
  loading: boolean;
  loaded: boolean;
  error: ApiError | null;
  requestId: number;
}

export const useBucketsStore = defineStore("buckets", {
  state: (): BucketsState => ({
    buckets: [],
    loading: false,
    loaded: false,
    error: null,
    requestId: 0,
  }),

  actions: {
    async refresh(input?: ConnectionInput | null): Promise<BucketInfo[]> {
      const requestId = ++this.requestId;
      this.loading = true;
      try {
        const buckets = await api.listBuckets(input);
        if (requestId !== this.requestId) {
          return this.buckets;
        }
        this.buckets = [...buckets].sort((left, right) => left.name.localeCompare(right.name));
        this.loaded = true;
        this.error = null;
        return this.buckets;
      } catch (error) {
        if (requestId !== this.requestId) {
          return this.buckets;
        }
        this.error = asApiError(error);
        throw this.error;
      } finally {
        if (requestId === this.requestId) {
          this.loading = false;
        }
      }
    },

    async create(name: string, input?: ConnectionInput | null): Promise<CreateBucketResult> {
      const result = await api.createBucket(name, input);
      const exists = this.buckets.some((bucket) => bucket.name === result.bucket.name);
      if (!exists) {
        this.buckets = [...this.buckets, result.bucket].sort((left, right) =>
          left.name.localeCompare(right.name),
        );
      }
      this.loaded = true;
      this.error = null;
      return result;
    },

    async open(name: string, force = false): Promise<ConnectionSummary> {
      return useConnectionStore().selectBucket(name, force);
    },

    async remove(name: string): Promise<ConnectionSummary | null> {
      const summary = await useConnectionStore().deleteBucket(name);
      this.buckets = this.buckets.filter((bucket) => bucket.name !== name);
      return summary;
    },

    clear() {
      // Invalidate any in-flight refresh so it cannot write the previous
      // connection's buckets back after the switch.
      this.requestId += 1;
      this.buckets = [];
      this.loading = false;
      this.loaded = false;
      this.error = null;
    },
  },
});
