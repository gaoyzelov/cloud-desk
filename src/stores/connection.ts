import { defineStore } from "pinia";
import { api, asApiError, type ApiError } from "../services/tauri";
import type {
  ConnectionInput,
  ConnectionStatus,
  ConnectionSummary,
  Diagnostic,
} from "../types/contracts";
import { useBucketsStore } from "./buckets";
import { useFilesStore } from "./files";
import { useNetworkStore } from "./network";
import { useTransfersStore } from "./transfers";

interface ConnectionState {
  summary: ConnectionSummary | null;
  connections: ConnectionSummary[];
  status: ConnectionStatus;
  diagnostic: Diagnostic | null;
  error: ApiError | null;
  loading: boolean;
}

export const useConnectionStore = defineStore("connection", {
  state: (): ConnectionState => ({
    summary: null,
    connections: [],
    status: "disconnected",
    diagnostic: null,
    error: null,
    loading: false,
  }),

  getters: {
    isConnected: (state) => state.status === "connected",
    needsCredentialWarning: (state) =>
      state.summary?.connected === true && state.summary.secureStorageAvailable === false,
  },

  actions: {
    async bootstrap() {
      try {
        const summary = await api.getConnectionSummary();
        if (!summary) {
          this.summary = null;
          this.status = "disconnected";
          return;
        }

        this.summary = summary;
        if (!summary.hasCredentials) {
          this.status = "disconnected";
          return;
        }

        this.status = "connecting";
        try {
          this.summary = await api.connectSaved();
          this.status = "connected";
          this.error = null;
          this.diagnostic = null;
        } catch (error) {
          const apiError = asApiError(error);
          this.status = "error";
          this.error = apiError;
          this.diagnostic = {
            ok: false,
            code: apiError.code,
            message: apiError.message,
            detail: apiError.detail ?? null,
          };
        }
      } catch (error) {
        this.status = "error";
        this.error = asApiError(error);
      }
    },

    async loadConnections() {
      try {
        this.connections = await api.listConnections();
      } catch {
        this.connections = [];
      }
    },

    async activate(id: string): Promise<ConnectionSummary> {
      const summary = await api.activateConnection(id);
      this.summary = summary;
      this.status = "connected";
      this.error = null;
      this.diagnostic = null;
      useFilesStore().clear();
      useTransfersStore().clear();
      useBucketsStore().clear();
      await this.loadConnections();
      return summary;
    },

    async removeConnection(id: string): Promise<void> {
      await api.deleteConnection(id);
      if (this.summary?.id === id) {
        this.summary = null;
        this.status = "disconnected";
        this.error = null;
        this.diagnostic = null;
        useFilesStore().clear();
        useTransfersStore().clear();
        useBucketsStore().clear();
      }
      await this.loadConnections();
    },

    async saveConnection(input: ConnectionInput): Promise<ConnectionSummary> {
      this.loading = true;
      const previous = this.summary;
      try {
        const summary = await api.saveConnection(input);
        this.error = null;
        this.diagnostic = null;
        // Editing a non-active connection only writes the database, so the
        // session state must not follow it.
        if (summary.connected) {
          this.summary = summary;
          this.status = "connected";
          if (
            previous &&
            (previous.provider !== summary.provider ||
              previous.endpoint !== summary.endpoint ||
              previous.region !== summary.region ||
              previous.bucket !== summary.bucket)
          ) {
            useFilesStore().clear();
            useTransfersStore().clear();
          }
        }
        await this.loadConnections();
        return summary;
      } catch (error) {
        const apiError = asApiError(error);
        this.error = apiError;
        // Only a failed save of the session's own connection makes the
        // session unhealthy; failures elsewhere must not mark it broken.
        if (this.summary?.id === input.id) {
          this.status = "error";
        }
        throw apiError;
      } finally {
        this.loading = false;
      }
    },

    async selectBucket(bucket: string, force = false): Promise<ConnectionSummary> {
      const summary = await api.selectBucket(bucket, force);
      this.summary = summary;
      this.status = "connected";
      this.error = null;
      this.diagnostic = null;
      useFilesStore().clear();
      useTransfersStore().clear();
      return summary;
    },

    async deleteBucket(bucket: string): Promise<ConnectionSummary | null> {
      const summary = await api.deleteBucket(bucket);
      if (summary) {
        this.summary = summary;
        useFilesStore().clear();
        useTransfersStore().clear();
      }
      return summary;
    },

    async disconnect(force = false): Promise<void> {
      await api.disconnectStorage(force);
      useFilesStore().clear();
      useTransfersStore().clear();
      // Nothing can clear a stale link failure once the session is gone.
      useNetworkStore().reset();
      this.summary = this.summary ? { ...this.summary, connected: false } : null;
      this.status = "disconnected";
      this.diagnostic = null;
      this.error = null;
      // The backend marks every row as disconnected once the session is gone;
      // refresh so the list stops showing the stale "current" tag.
      await this.loadConnections();
    },
  },
});
