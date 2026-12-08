import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { networkFailureOf } from "./tauri";

describe("networkFailureOf", () => {
  it("flags a diagnostic that reported a link failure", () => {
    expect(
      networkFailureOf("test_connection", {
        ok: false,
        code: "NETWORK_UNREACHABLE",
        message: "无法连接服务器，请检查地址与网络",
      }),
    ).toBe("NETWORK_UNREACHABLE");
  });

  it("leaves a successful diagnostic alone", () => {
    expect(networkFailureOf("test_connection", { ok: true, message: "连接成功" })).toBeNull();
  });

  it("ignores diagnostic failures unrelated to reachability", () => {
    expect(
      networkFailureOf("test_connection", {
        ok: false,
        code: "AUTH_FAILED",
        message: "连接验证失败",
      }),
    ).toBeNull();
  });

  it("finds a link failure inside a batch delete", () => {
    expect(
      networkFailureOf("delete_objects", {
        deleted: ["a.txt"],
        failed: [{ key: "b.txt", code: "NETWORK_UNREACHABLE", message: "无法连接" }],
      }),
    ).toBe("NETWORK_UNREACHABLE");
  });

  it("ignores unrelated delete failures and other commands", () => {
    expect(
      networkFailureOf("delete_objects", {
        deleted: [],
        failed: [{ key: "b.txt", code: "ACCESS_DENIED", message: "没有权限" }],
      }),
    ).toBeNull();
    expect(networkFailureOf("list_entries", null)).toBeNull();
  });
});
