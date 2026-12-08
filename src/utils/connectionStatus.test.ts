import { describe, expect, it } from "vitest";
import { connectionStatusLabel } from "./connectionStatus";

describe("connectionStatusLabel", () => {
  it("reports connection lifecycle while no session is connected", () => {
    expect(
      connectionStatusLabel({ isConnected: false, status: "connecting", link: "online" }),
    ).toBe("连接中");
    expect(connectionStatusLabel({ isConnected: false, status: "error", link: "online" })).toBe(
      "连接异常",
    );
    expect(
      connectionStatusLabel({ isConnected: false, status: "disconnected", link: "online" }),
    ).toBe("未连接");
  });

  it("follows the live link once a session exists", () => {
    expect(connectionStatusLabel({ isConnected: true, status: "connected", link: "online" })).toBe(
      "已连接",
    );
    expect(connectionStatusLabel({ isConnected: true, status: "connected", link: "offline" })).toBe(
      "网络已断开",
    );
    expect(
      connectionStatusLabel({ isConnected: true, status: "connected", link: "unreachable" }),
    ).toBe("服务器不可达");
  });
});
