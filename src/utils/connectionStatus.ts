import type { ConnectionStatus } from "../types/contracts";

export type ConnectionLink = "online" | "offline" | "unreachable";

export interface ConnectionStatusInput {
  isConnected: boolean;
  status: ConnectionStatus;
  link: ConnectionLink;
}

/**
 * A configured session can be "connected" while the link is down, so the
 * indicator follows the live link whenever a session exists.
 */
export function connectionStatusLabel({
  isConnected,
  status,
  link,
}: ConnectionStatusInput): string {
  if (!isConnected) {
    switch (status) {
      case "connecting":
        return "连接中";
      case "error":
        return "连接异常";
      default:
        return "未连接";
    }
  }
  switch (link) {
    case "offline":
      return "网络已断开";
    case "unreachable":
      return "服务器不可达";
    default:
      return "已连接";
  }
}
