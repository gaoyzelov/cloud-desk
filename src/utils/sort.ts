import type { FileEntry } from "../types/contracts";

export type SortMode = "name" | "size" | "modified";

const collator = new Intl.Collator("zh-CN", {
  numeric: true,
  sensitivity: "variant",
});

export function naturalCompare(left: string, right: string): number {
  return collator.compare(left, right);
}

export interface BreadcrumbSegment {
  label: string;
  prefix: string;
}

export function breadcrumbSegments(prefix: string): BreadcrumbSegment[] {
  const segments: BreadcrumbSegment[] = [{ label: "全部文件", prefix: "" }];
  let current = "";
  for (const part of prefix.split("/").filter(Boolean)) {
    current += `${part}/`;
    segments.push({ label: part, prefix: current });
  }
  return segments;
}

function modifiedTime(entry: FileEntry): number {
  const value = Date.parse(entry.lastModified ?? "");
  return Number.isNaN(value) ? 0 : value;
}

export function sortEntries(entries: FileEntry[], mode: SortMode): FileEntry[] {
  return [...entries].sort((left, right) => {
    if (left.kind !== right.kind) {
      return left.kind === "directory" ? -1 : 1;
    }

    switch (mode) {
      case "size":
        return (right.sizeBytes ?? -1) - (left.sizeBytes ?? -1);
      case "modified":
        return modifiedTime(right) - modifiedTime(left);
      case "name":
      default:
        return naturalCompare(left.name, right.name);
    }
  });
}
