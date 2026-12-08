# 安全策略

## 支持的版本

| 版本  | 状态         |
| ----- | ------------ |
| 0.3.x | 接受安全报告 |
| < 0.3 | 不再维护     |

## 报告漏洞

请**不要**通过公开 Issue 报告安全漏洞。请使用 GitHub 的
[Private Vulnerability Reporting](https://github.com/gaoyzelov/cloud-desk/security/advisories/new)
私下提交，并尽量包含：

- 受影响版本与 Windows 版本
- 复现步骤或概念验证
- 影响范围（凭证泄露、任意文件读写、远程代码执行等）
- 你希望公开的时间线（如有）

我们会在 7 天内确认收到，并在修复发布后与你协调披露。请勿在修复发布前公开细节。

## 安全边界

CloudDesk 的设计遵循以下约束，报告漏洞时可按这些边界判断影响：

- **凭证不进入前端**：Access Key / Secret Key 只在 Rust 侧使用，通过 IPC 传递的只有 `{ code, message, retryable, detail? }` 与文件路径、大小、状态。
- **凭证存储**：优先写入 Windows Credential Manager（服务名 `CloudDesk`）；系统凭据存储不可用时只保留在进程内存，不写入 SQLite。
- **网络**：默认 HTTPS；HTTP 必须由用户显式勾选并确认。TLS 证书校验不会被跳过。
- **预览**：对象内容按不可信数据处理。HTML/SVG/XML 不以可执行方式渲染；Office/邮件由查看器内置的 DOMPurify 清洗；CSP 禁止 iframe、远程脚本、远程图片与远程字体。
- **本地路径**：下载目标必须来自系统文件对话框并经过 `PathAuthorizer` 规范化；下载先写入 `.part` 文件，长度校验后通过备份 + 重命名替换。
- **数据库**：SQLite 位于 `%APPDATA%\clouddesk`，不保存明文密钥；损坏的数据库会被隔离并重新创建，不会静默丢数据。
- **日志**：不记录密钥、签名串或预签名 URL。

## 已知非问题

- 安装包未签名，Windows SmartScreen 可能提示；这不是漏洞。
- 应用不提供自动更新，需手动下载新版本。
- 卸载会删除 `%APPDATA%\clouddesk` 与 `%LOCALAPPDATA%\clouddesk`，但不会删除 Windows Credential Manager 中的条目。

## 依赖安全

- 依赖更新由 Dependabot 跟踪。
- 发布前运行 `cargo audit` 与 `pnpm audit`，high/critical 问题优先修复。
- `dompurify` 已通过 `pnpm-workspace.yaml` 的 override 固定到 `>=3.5.0`，修复 Office/邮件预览中的
  SAFE_FOR_TEMPLATES 绕过。

截至 2026-12-08，`pnpm audit` 仍会报告以下上游传递依赖告警，均已评估为当前不可达：

| 组件              | 来源                                          | 评估                                                                      |
| ----------------- | --------------------------------------------- | ------------------------------------------------------------------------- |
| `lodash@3.2.0`    | `@open-file-viewer/core → mammoth → argparse` | 仅 `mammoth` 的 CLI 入口使用 `argparse`；应用只用库 API，不解析命令行参数 |
| `ag-psd <=31.0.0` | `@open-file-viewer/core`                      | CloudDesk 的分类器不把 PSD 归入可预览类型，该解析路径不会被触发           |
| `katex <0.18.2`   | `@open-file-viewer/core → mermaid`            | low；攻击面依赖 Mermaid 图表渲染，且 CSP 禁止内联脚本与远程资源           |

如果上游发布兼容修复，会优先升级 `@open-file-viewer`；在此之前不会为了消除告警而强制跨大版本覆盖。
