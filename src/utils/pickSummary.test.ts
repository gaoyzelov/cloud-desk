import { describe, expect, it } from "vitest";
import { describePickedFiles } from "./pickSummary";

describe("describePickedFiles", () => {
  it("returns an empty string when nothing was rejected", () => {
    expect(describePickedFiles([])).toBe("");
  });

  it("prefers the backend message over the code title", () => {
    expect(
      describePickedFiles([
        { name: "gone.txt", code: "LOCAL_PATH_INVALID", message: "文件路径无效" },
      ]),
    ).toBe("1 个文件无法读取，已跳过（例如 gone.txt：文件路径无效）");
  });

  it("falls back to the mapped title when the message is empty", () => {
    expect(
      describePickedFiles([{ name: "gone.txt", code: "LOCAL_PERMISSION_DENIED", message: "" }]),
    ).toBe("1 个文件无法读取，已跳过（例如 gone.txt：本地文件访问被拒绝）");
  });
});
