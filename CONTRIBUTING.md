# 贡献指南

感谢你愿意改进 CloudDesk。提交代码前，请先阅读本文件与 [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)。

## 环境要求

- Windows 10/11 x64
- WebView2 Runtime（Windows 11 自带）
- Rust 1.94.1+（MSVC 工具链）。`rust-toolchain.toml` 已固定 1.99.1，rustup 会自动安装
- Visual Studio 2022 C++ Build Tools
- Node.js 22.13+、pnpm 11+

## 本地开发

```bash
pnpm install
pnpm tauri dev
```

前端单独调试可运行 `pnpm dev`，但 Tauri 命令、托盘、剪贴板、文件对话框等能力只在 `pnpm tauri dev` 中可用。

## 提交前检查

请确保以下命令全部通过（与 CI 一致）：

```bash
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
pnpm build

cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

如果改动涉及打包配置、图标或 `windows/hooks.nsh`，请额外运行：

```bash
pnpm tauri build
```

## 提交规范

使用 [Conventional Commits](https://www.conventionalcommits.org/)：

```
<type>(<scope>): <summary>
```

常用 type：`feat`、`fix`、`refactor`、`test`、`docs`、`chore`、`perf`。
scope 可省略，例如 `feat(files): 支持删除空目录`。

- 一个提交只做一件事，避免把格式化与功能改动混在一起。
- 提交信息可使用中文或英文，但同一 PR 内保持一致。
- 不要提交生成物：`dist/`、`src-tauri/target/`、`public/pdfjs/`、`src-tauri/gen/`。

## Pull Request

1. 从 `main` 创建分支，分支名建议 `feat/<topic>`、`fix/<topic>`。
2. 在 PR 描述中说明：改了什么、为什么改、如何验证。
3. UI 改动请附截图（明暗模式各一张更佳）。
4. 确认 CI 全绿后再请求评审。
5. 不要在 PR 中附带真实凭证、内网地址、生产 Bucket 名称或用户数据。

## 安全与隐私

- 永远不要把 Access Key、Secret Key、预签名 URL 或真实对象数据写入代码、测试、日志或截图。
- 集成测试只使用专用测试 Bucket，并通过 `CLOUDDESK_TEST_*` 环境变量注入配置；未设置时测试会自动跳过。
- 发现安全漏洞请按 [SECURITY.md](./SECURITY.md) 私下报告，不要开公开 Issue。

## 代码风格

- Rust：`cargo fmt` + `cargo clippy`，错误统一使用 `AppError` 与 `error_code::*`。
- TypeScript/Vue：ESLint + Prettier；组件使用 `<script setup lang="ts">`。
- 用户可见文案使用中文；代码标识符与注释使用英文。
- 新增 Tauri 命令时，必须同时更新 `src-tauri/src/lib.rs` 的 `generate_handler!`、`src/services/tauri.ts` 与 `src/types/contracts.ts`。
- 新增错误码时，必须同时更新 `src-tauri/src/error.rs` 与 `src/utils/errorMessages.ts`。

## 许可

提交贡献即表示你同意以 [MIT License](./LICENSE) 授权你的贡献。
