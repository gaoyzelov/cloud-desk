import { describe, expect, it } from "vitest";
import type { FileEntry } from "../types/contracts";
import { fileActionOptions } from "./fileActions";

const base = {
  key: "docs/a",
  name: "a",
  sizeBytes: null,
  lastModified: null,
};

describe("fileActionOptions", () => {
  it("offers open, details and delete for directories", () => {
    const entry: FileEntry = { ...base, kind: "directory" };
    expect(fileActionOptions(entry).map((option) => option.key)).toEqual([
      "open",
      "details",
      "delete",
    ]);
  });

  it("offers preview, download, details and delete for files", () => {
    const entry: FileEntry = { ...base, kind: "file" };
    expect(fileActionOptions(entry).map((option) => option.key)).toEqual([
      "preview",
      "download",
      "details",
      "delete",
    ]);
  });
});
