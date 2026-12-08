import { describe, expect, it } from "vitest";
import type { PreviewKind } from "../types/contracts";
import { fitForKind, isMpegtsVideo, isViewerDownloadTarget, needsBlobSource } from "./preview";

describe("needsBlobSource", () => {
  it("loads PDFs as Blob to avoid the CSP-blocked iframe fallback", () => {
    expect(needsBlobSource("pdf")).toBe(true);
  });

  it("lets the viewer fetch every other format itself", () => {
    const kinds: PreviewKind[] = ["image", "text", "office", "media", "archive", "email"];
    for (const kind of kinds) {
      expect(needsBlobSource(kind)).toBe(false);
    }
  });
});

describe("fitForKind", () => {
  it("fits paginated documents to the pane width so text stays readable", () => {
    expect(fitForKind("pdf")).toBe("width");
    expect(fitForKind("office")).toBe("width");
  });

  it("keeps containment for single-page media", () => {
    const kinds: PreviewKind[] = ["image", "text", "media", "archive", "email"];
    for (const kind of kinds) {
      expect(fitForKind(kind)).toBe("contain");
    }
  });
});

describe("isMpegtsVideo", () => {
  it("matches FLV files by extension or MIME", () => {
    expect(isMpegtsVideo("flv", "")).toBe(true);
    expect(isMpegtsVideo("FLV", "video/x-flv")).toBe(true);
    expect(isMpegtsVideo("", "video/x-flv")).toBe(true);
  });

  it("leaves other video formats to the native player", () => {
    expect(isMpegtsVideo("mp4", "video/mp4")).toBe(false);
    expect(isMpegtsVideo("mkv", "video/x-matroska")).toBe(false);
    expect(isMpegtsVideo("avi", "video/x-msvideo")).toBe(false);
  });
});

describe("isViewerDownloadTarget", () => {
  const inFallback = {
    closest: (selector: string) =>
      selector === "a[download]" || selector === ".ofv-fallback" ? {} : null,
  };
  const contentLink = {
    closest: (selector: string) => (selector === "a[download]" ? {} : null),
  };

  it("detects clicks on the viewer's failure-fallback download link", () => {
    expect(isViewerDownloadTarget(inFallback)).toBe(true);
  });

  it("leaves content links such as email attachments alone", () => {
    expect(isViewerDownloadTarget(contentLink)).toBe(false);
  });

  it("ignores clicks elsewhere in the viewer", () => {
    expect(isViewerDownloadTarget({ closest: () => null })).toBe(false);
  });

  it("ignores targets that cannot be an element", () => {
    expect(isViewerDownloadTarget(null)).toBe(false);
    expect(isViewerDownloadTarget(undefined)).toBe(false);
    expect(isViewerDownloadTarget({})).toBe(false);
    expect(isViewerDownloadTarget("a")).toBe(false);
  });
});
