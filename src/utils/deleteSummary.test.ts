import { describe, expect, it } from "vitest";
import { describeDeleteFailures } from "./deleteSummary";

describe("describeDeleteFailures", () => {
  it("returns an empty string when nothing failed", () => {
    expect(describeDeleteFailures([])).toBe("");
  });

  it("groups failures by code and counts them", () => {
    const summary = describeDeleteFailures([
      { key: "docs/", code: "DIRECTORY_NOT_EMPTY", message: "目录不为空" },
      { key: "assets/", code: "DIRECTORY_NOT_EMPTY", message: "目录不为空" },
      { key: "secret.txt", code: "ACCESS_DENIED", message: "没有访问权限" },
    ]);

    expect(summary).toBe("目录不为空 ×2；没有访问权限");
  });

  it("omits the count for a single failure", () => {
    expect(
      describeDeleteFailures([{ key: "gone.txt", code: "OBJECT_NOT_FOUND", message: "" }]),
    ).toBe("文件不存在");
  });

  it("falls back for unknown codes", () => {
    expect(describeDeleteFailures([{ key: "x", code: "UNKNOWN_CODE", message: "" }])).toBe(
      "删除失败",
    );
  });
});
