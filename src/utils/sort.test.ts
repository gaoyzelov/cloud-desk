import { describe, expect, it } from "vitest";
import { breadcrumbSegments, naturalCompare, sortEntries } from "./sort";
import type { FileEntry } from "../types/contracts";

const file = (name: string, sizeBytes = 0): FileEntry => ({
  key: name,
  name,
  kind: "file",
  sizeBytes,
  lastModified: null,
});

const directory = (name: string): FileEntry => ({
  key: `${name}/`,
  name,
  kind: "directory",
  sizeBytes: null,
  lastModified: null,
});

describe("naturalCompare", () => {
  it("orders embedded numbers numerically", () => {
    expect(naturalCompare("文件2", "文件10")).toBeLessThan(0);
  });

  it("distinguishes case", () => {
    expect(naturalCompare("项目 A", "项目a")).not.toBe(0);
  });
});

describe("breadcrumbSegments", () => {
  it("builds cumulative prefixes", () => {
    expect(breadcrumbSegments("docs/2026/")).toEqual([
      { label: "全部文件", prefix: "" },
      { label: "docs", prefix: "docs/" },
      { label: "2026", prefix: "docs/2026/" },
    ]);
  });

  it("handles the root prefix", () => {
    expect(breadcrumbSegments("")).toEqual([{ label: "全部文件", prefix: "" }]);
  });
});

describe("sortEntries", () => {
  it("keeps directories before files", () => {
    const sorted = sortEntries([file("a.txt"), directory("项目")], "name");
    expect(sorted.map((entry) => entry.name)).toEqual(["项目", "a.txt"]);
  });

  it("sorts names naturally", () => {
    const sorted = sortEntries([file("文件10"), file("文件2")], "name");
    expect(sorted.map((entry) => entry.name)).toEqual(["文件2", "文件10"]);
  });
});
