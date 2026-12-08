import type { PreviewKind } from "../types/contracts";

export function needsBlobSource(kind: PreviewKind): boolean {
  return kind === "pdf";
}

export function fitForKind(kind: PreviewKind): "width" | "contain" {
  return kind === "pdf" || kind === "office" ? "width" : "contain";
}

export function isMpegtsVideo(extension: string, mimeType: string): boolean {
  const ext = extension.trim().toLowerCase();
  const mime = mimeType.trim().toLowerCase();
  return ext === "flv" || mime === "video/x-flv";
}

/**
 * The viewer renders failure fallbacks (PDF, video, encrypted files) as an
 * `<a download>` link. WebView2 follows it silently into the Downloads folder,
 * so the caller routes those clicks through the app's own download flow.
 * Content links — for example email attachment items, which are also
 * `<a download>` — must keep their own href.
 */
export function isViewerDownloadTarget(target: unknown): boolean {
  if (typeof target !== "object" || target === null) {
    return false;
  }
  const closest = (target as { closest?: unknown }).closest;
  if (typeof closest !== "function") {
    return false;
  }
  if (!closest.call(target, "a[download]")) {
    return false;
  }
  return Boolean(closest.call(target, ".ofv-fallback"));
}
