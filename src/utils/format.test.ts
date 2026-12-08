import { describe, expect, it } from "vitest";
import { formatBytes, formatDateTime, formatType } from "./format";

describe("formatBytes", () => {
  it("formats zero bytes", () => {
    expect(formatBytes(0)).toBe("0 B");
  });

  it("formats kilobytes with one decimal", () => {
    expect(formatBytes(2048)).toBe("2.0 KB");
  });

  it("formats gigabytes", () => {
    expect(formatBytes(1024 ** 3)).toBe("1.0 GB");
  });

  it("uses a dash for unknown sizes", () => {
    expect(formatBytes(null)).toBe("—");
  });
});

describe("formatDateTime", () => {
  it("formats ISO timestamps", () => {
    const formatted = formatDateTime("2026-11-10T09:20:00Z");
    expect(formatted).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/);
  });

  it("uses a dash for missing timestamps", () => {
    expect(formatDateTime(null)).toBe("—");
  });
});

describe("formatType", () => {
  it("labels directories and file extensions", () => {
    expect(
      formatType({ key: "a/", name: "a", kind: "directory", sizeBytes: null, lastModified: null }),
    ).toBe("文件夹");
    expect(
      formatType({
        key: "a/report.PDF",
        name: "report.PDF",
        kind: "file",
        sizeBytes: 1,
        lastModified: null,
      }),
    ).toBe("PDF");
  });
});
