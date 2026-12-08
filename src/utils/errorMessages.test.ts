import { describe, expect, it } from "vitest";
import { toMessage } from "./errorMessages";

describe("toMessage", () => {
  it("maps auth failures to actionable copy", () => {
    const message = toMessage("AUTH_FAILED", "操作失败");

    expect(message.title).toContain("连接验证失败");
    expect(message.advice).toContain("访问密钥");
  });

  it("mentions the network for unreachable errors", () => {
    expect(toMessage("NETWORK_UNREACHABLE", "操作失败").title).toContain("网络");
  });

  it("falls back for unknown codes", () => {
    expect(toMessage("SOMETHING_NEW", "操作失败").title).toBe("操作失败");
  });
});
