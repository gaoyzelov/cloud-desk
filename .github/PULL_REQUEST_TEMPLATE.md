## 变更说明

<!-- 这个 PR 做了什么、为什么需要它 -->

## 关联 Issue

<!-- Fixes #123 / Refs #456 -->

## 测试

<!-- 勾选实际执行过的命令，并粘贴关键输出或说明 -->

- [ ] `pnpm format:check`
- [ ] `pnpm lint`
- [ ] `pnpm typecheck`
- [ ] `pnpm test`
- [ ] `pnpm build`
- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`
- [ ] `pnpm tauri build`（涉及打包/图标/安装脚本时）

## 界面改动

<!-- 有 UI 变化时附截图（明暗模式各一张更佳）；无则写“无” -->

## 检查清单

- [ ] 没有提交真实凭证、内网地址、生产 Bucket 名称或用户数据
- [ ] 新增 Tauri 命令已注册到 `generate_handler!`，并同步 `services/tauri.ts` 与 `types/contracts.ts`
- [ ] 新增错误码已同步 `error.rs` 与 `utils/errorMessages.ts`
- [ ] 文档已更新（README / CHANGELOG / ARCHITECTURE）
