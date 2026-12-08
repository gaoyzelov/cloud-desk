import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  BucketInfo,
  ConflictInfo,
  ConnectionInput,
  ConnectionSummary,
  CreateBucketResult,
  DeleteObjectsResult,
  Diagnostic,
  DownloadTarget,
  EnqueueUploadsResult,
  ListResult,
  PickUploadsResult,
  ObjectDetails,
  PreviewResource,
  TransferTask,
  TransferHistoryPage,
  TransferHistoryStats,
  HistoryCursor,
} from "../types/contracts";
import { isNetworkCode, reportCallFailed, reportCallSucceeded } from "../utils/networkSignal";

export class ApiError extends Error {
  code: string;
  retryable: boolean;
  detail?: string;

  constructor(code: string, message: string, retryable: boolean, detail?: string) {
    super(message);
    this.name = "ApiError";
    this.code = code;
    this.retryable = retryable;
    this.detail = detail;
  }
}

export function asApiError(error: unknown): ApiError {
  if (error instanceof ApiError) {
    return error;
  }
  if (typeof error === "object" && error !== null) {
    const value = error as Record<string, unknown>;
    if (typeof value.code === "string" && typeof value.message === "string") {
      return new ApiError(
        value.code,
        value.message,
        Boolean(value.retryable),
        typeof value.detail === "string" ? value.detail : undefined,
      );
    }
  }
  return new ApiError("INTERNAL_ERROR", "操作失败，请稍后重试", false, String(error));
}

// Only commands that actually reach the object storage may clear a link
// failure. Local commands such as get_app_settings succeed while MinIO is
// still unreachable and must not hide the banner.
const NETWORK_COMMANDS = new Set([
  "test_connection",
  "save_connection",
  "connect_saved",
  "activate_connection",
  "list_buckets",
  "create_bucket",
  "select_bucket",
  "delete_bucket",
  "delete_objects",
  "list_entries",
  "create_directory",
  "get_object_details",
  "check_upload_conflicts",
  "enqueue_uploads",
  "enqueue_download",
  "prepare_preview",
]);

/**
 * Some network commands report per-request failures inside their payload while
 * still resolving. The banner must not be cleared by a probe that just failed.
 */
export function networkFailureOf(command: string, result: unknown): string | null {
  if (command === "test_connection") {
    const diagnostic = result as Diagnostic | null;
    if (diagnostic?.ok === false && isNetworkCode(diagnostic.code)) {
      return diagnostic.code ?? "NETWORK_UNREACHABLE";
    }
    return null;
  }
  if (command === "delete_objects") {
    const summary = result as DeleteObjectsResult | null;
    const failure = summary?.failed.find((item) => isNetworkCode(item.code));
    return failure?.code ?? null;
  }
  return null;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    const result = await invoke<T>(command, args);
    if (NETWORK_COMMANDS.has(command)) {
      const failure = networkFailureOf(command, result);
      if (failure) {
        reportCallFailed(failure);
      } else {
        reportCallSucceeded();
      }
    }
    return result;
  } catch (error) {
    const apiError = asApiError(error);
    reportCallFailed(apiError.code);
    throw apiError;
  }
}

export const api = {
  testConnection(input: ConnectionInput): Promise<Diagnostic> {
    return call<Diagnostic>("test_connection", { input });
  },
  saveConnection(input: ConnectionInput): Promise<ConnectionSummary> {
    return call<ConnectionSummary>("save_connection", { input });
  },
  connectSaved(): Promise<ConnectionSummary> {
    return call<ConnectionSummary>("connect_saved");
  },
  getConnectionSummary(): Promise<ConnectionSummary | null> {
    return call<ConnectionSummary | null>("get_connection_summary");
  },
  listConnections(): Promise<ConnectionSummary[]> {
    return call<ConnectionSummary[]>("list_connections");
  },
  activateConnection(id: string): Promise<ConnectionSummary> {
    return call<ConnectionSummary>("activate_connection", { id });
  },
  deleteConnection(id: string): Promise<void> {
    return call<void>("delete_connection", { id });
  },
  disconnectStorage(force = false): Promise<void> {
    return call<void>("disconnect_storage", { force });
  },
  listBuckets(input?: ConnectionInput | null): Promise<BucketInfo[]> {
    return call<BucketInfo[]>("list_buckets", { input: input ?? null });
  },
  createBucket(name: string, input?: ConnectionInput | null): Promise<CreateBucketResult> {
    return call<CreateBucketResult>("create_bucket", {
      bucket: name,
      input: input ?? null,
    });
  },
  selectBucket(bucket: string, force = false): Promise<ConnectionSummary> {
    return call<ConnectionSummary>("select_bucket", { bucket, force });
  },
  deleteBucket(bucket: string): Promise<ConnectionSummary | null> {
    return call<ConnectionSummary | null>("delete_bucket", { bucket });
  },
  deleteObjects(keys: string[]): Promise<DeleteObjectsResult> {
    return call<DeleteObjectsResult>("delete_objects", { keys });
  },
  listEntries(prefix: string, token: string | null = null, limit = 100): Promise<ListResult> {
    return call<ListResult>("list_entries", { prefix, token, limit });
  },
  createDirectory(parentPrefix: string, name: string): Promise<void> {
    return call<void>("create_directory", { parentPrefix, name });
  },
  getObjectDetails(key: string): Promise<ObjectDetails> {
    return call<ObjectDetails>("get_object_details", { key });
  },
  pickUploadFiles(): Promise<PickUploadsResult> {
    return call<PickUploadsResult>("pick_upload_files");
  },
  checkUploadConflicts(targetPrefix: string, names: string[]): Promise<ConflictInfo[]> {
    return call<ConflictInfo[]>("check_upload_conflicts", {
      targetPrefix,
      names,
    });
  },
  enqueueUploads(
    paths: string[],
    targetPrefix: string,
    overwriteNames: string[],
  ): Promise<EnqueueUploadsResult> {
    return call<EnqueueUploadsResult>("enqueue_uploads", {
      paths,
      targetPrefix,
      overwriteNames,
    });
  },
  pickDownloadPath(defaultName: string): Promise<DownloadTarget | null> {
    return call<DownloadTarget | null>("pick_download_path", { defaultName });
  },
  enqueueDownload(key: string, targetPath: string, overwrite: boolean): Promise<string> {
    return call<string>("enqueue_download", {
      key,
      targetPath,
      overwrite,
    });
  },
  listTransferTasks(): Promise<TransferTask[]> {
    return call<TransferTask[]>("list_transfer_tasks");
  },
  listTransferHistory(
    limit = 100,
    cursor: HistoryCursor | null = null,
  ): Promise<TransferHistoryPage> {
    return call<TransferHistoryPage>("list_transfer_history", {
      limit,
      cursor,
    });
  },
  clearTransferHistory(): Promise<void> {
    return call<void>("clear_transfer_history");
  },
  getTransferHistoryStats(): Promise<TransferHistoryStats> {
    return call<TransferHistoryStats>("transfer_history_stats");
  },
  cancelTransferTask(taskId: string): Promise<void> {
    return call<void>("cancel_transfer_task", { taskId });
  },
  retryTransferTask(taskId: string): Promise<string> {
    return call<string>("retry_transfer_task", { taskId });
  },
  onTransferChanged(handler: (task: TransferTask) => void): Promise<UnlistenFn> {
    return listen<TransferTask>("transfer:changed", (event) => handler(event.payload));
  },
  preparePreview(key: string): Promise<PreviewResource> {
    return call<PreviewResource>("prepare_preview", { key });
  },
  releasePreview(previewId: string): Promise<void> {
    return call<void>("release_preview", { previewId });
  },
  getAppSettings(): Promise<AppSettings> {
    return call<AppSettings>("get_app_settings");
  },
  saveAppSettings(settings: AppSettings): Promise<AppSettings> {
    return call<AppSettings>("save_app_settings", { settings });
  },
};
