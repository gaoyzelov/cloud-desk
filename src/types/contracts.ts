export type Provider = "minio" | "aliyunOss";

export interface ConnectionInput {
  id?: string | null;
  name?: string | null;
  provider: Provider;
  endpoint: string;
  /** Empty string means the backend defaults to us-east-1. */
  region: string;
  accessKey: string | null;
  secretKey: string | null;
  allowInsecureHttp: boolean;
}

export interface ConnectionSummary {
  id: string;
  name: string;
  provider: Provider;
  endpoint: string;
  region: string;
  bucket: string | null;
  allowInsecureHttp: boolean;
  /** The connection the app reconnects to on startup. */
  active: boolean;
  connected: boolean;
  hasCredentials: boolean;
  secureStorageAvailable: boolean;
  /** Unix seconds. */
  lastUsedAt: number | null;
}

export interface BucketInfo {
  name: string;
}

export interface CreateBucketResult {
  bucket: BucketInfo;
  created: boolean;
}

export interface DeleteFailure {
  key: string;
  code: string;
  message: string;
}

export interface DeleteObjectsResult {
  deleted: string[];
  failed: DeleteFailure[];
}

export interface Diagnostic {
  ok: boolean;
  code?: string | null;
  message: string;
  detail?: string | null;
}

export type ConnectionStatus = "disconnected" | "connecting" | "connected" | "error";

export type EntryKind = "directory" | "file";

export interface FileEntry {
  key: string;
  name: string;
  kind: EntryKind;
  sizeBytes: number | null;
  lastModified: string | null;
  etag?: string | null;
}

export interface ListResult {
  prefix: string;
  entries: FileEntry[];
  nextContinuationToken: string | null;
}

export interface ObjectDetails {
  entry: FileEntry;
  bucket: string;
  contentType: string | null;
  etag: string | null;
  metadataAvailable: boolean;
}

export interface LocalFileInfo {
  path: string;
  name: string;
  sizeBytes: number;
}

export interface PickUploadsResult {
  files: LocalFileInfo[];
  rejected: UploadFailure[];
}

export interface ConflictInfo {
  name: string;
  exists: boolean;
}

export interface UploadFailure {
  name: string;
  code: string;
  message: string;
}

export interface EnqueueUploadsResult {
  taskIds: string[];
  skipped: string[];
  failed: UploadFailure[];
}

export interface DownloadTarget {
  path: string;
  targetExists: boolean;
}

export type TaskKind = "upload" | "download";

export type TaskStatus = "queued" | "running" | "succeeded" | "failed" | "cancelled";

export interface TransferTask {
  id: string;
  kind: TaskKind;
  fileName: string;
  source: string;
  destination: string;
  status: TaskStatus;
  transferredBytes: number;
  totalBytes: number | null;
  attempt: number;
  connectionId?: string | null;
  errorCode?: string | null;
  errorMessage?: string | null;
  speedBytesPerSec?: number | null;
}

export interface TransferHistoryEntry {
  taskId: string;
  attempt: number;
  connectionId?: string | null;
  kind: TaskKind;
  fileName: string;
  source: string;
  destination: string;
  status: TaskStatus;
  bytes: number;
  errorCode?: string | null;
  /** Unix seconds. */
  finishedAt: number;
}

export interface TransferHistoryStats {
  succeeded: number;
  failed: number;
  cancelled: number;
}

/** Keyset cursor for history pages; `rowId` breaks same-second ties. */
export interface HistoryCursor {
  finishedAt: number;
  rowId: number;
}

export interface TransferHistoryPage {
  entries: TransferHistoryEntry[];
  nextCursor: HistoryCursor | null;
}

export type PreviewKind = "image" | "text" | "pdf" | "office" | "media" | "archive" | "email";

export interface PreviewResource {
  previewId: string;
  kind: PreviewKind;
  contentType: string;
  filePath: string;
  sizeBytes: number;
}

export interface AppSettings {
  defaultDownloadDir: string | null;
  closeToTray: boolean;
}
