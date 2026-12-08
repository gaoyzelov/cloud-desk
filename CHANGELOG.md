# 更新日志

本文件格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/)。

## [Unreleased]

### Added

- 开源配套：GitHub Actions CI 与 tag 触发的 Release、Issue/PR 模板、Dependabot、
  CONTRIBUTING、SECURITY、CODE_OF_CONDUCT、CHANGELOG、THIRD_PARTY_NOTICES、
  `docs/ARCHITECTURE.md` 与 README 截图。
- ESLint + Prettier 基线，`pnpm lint` / `pnpm format:check` 纳入 CI。

### Changed

- 保守升级依赖：Tauri 2.13、AWS SDK 1.163、Vue 3.5.47、Vite 插件与测试工具等；
  `lucide-vue-next` 迁移到官方继任包 `@lucide/vue`。
- `dompurify` 通过 pnpm override 固定到 `>=3.5.0`，修复 Office/邮件预览的
  SAFE_FOR_TEMPLATES 绕过。
- 精简 Tokio features；移除未使用的 `bytes`、`thiserror`；测试用凭据后端移出 release。
- 抽取连接状态、Provider 名称与 Endpoint 主机解析的重复工具函数。

### Deferred

- 上游 major 升级（TypeScript 7、Vite 8、Pinia 4、vue-router 5、emf-converter 5）暂缓。

## [0.3.0] - 2026-11-26

### Added

- 连接管理：保存多个连接、测试、激活、编辑、删除；同一时间保持一个活动连接。
- 阿里云 OSS 支持：按 provider 规范化 Endpoint、虚拟主机寻址、OSS 建桶省略
  `LocationConstraint`，连接时可自动识别 `s3.oss-{region}.aliyuncs.com`。
- SQLite 持久化：连接、活动连接、应用设置与传输历史存入
  `%APPDATA%\clouddesk\clouddesk.db`，凭据仍只存 Windows Credential Manager。
- 传输历史：游标分页、统计与清理，保留最近 1000 条；失败重试按 `(task_id, attempt)`
  追加记录。
- 网络状态提示：区分离线、服务器不可达与已连接；恢复后不自动刷新或重试。
- HTML 文件以纯文本源码预览，不执行脚本。
- 目录删除：仅允许删除空目录，删除前检查前缀下是否还有对象。
- 非空 Bucket 删除保护：先 `ListObjectsV2` 预检查，再由服务端兜底。
- 错误码 `DIRECTORY_NOT_EMPTY`、`BUCKET_NOT_EMPTY`、`CONFIG_DB_ERROR`。

### Changed

- 应用标识统一为 `clouddesk`；配置目录为 `%APPDATA%\clouddesk`。
- 传输列表改为紧凑单列，支持全部/传输中/已完成/失败取消筛选。
- 删除失败按错误码聚合提示；上传选择支持部分失败。

### Fixed

- 新建连接绕过活动传输保护；切换连接后 Bucket 状态过期。
- 启动时 SQLite 损坏导致无法启动；改为隔离损坏文件并重新创建。
- PDF.js 在生产 CSP 下无法加载 blob；补齐 `connect-src blob:`。
- PDF/Office 预览初始宽度过小。
- FLV 播放器在错误回调中同步销毁导致的内部异常。
- 关闭窗口未隐藏到托盘、托盘退出未走传输确认流程。

## [0.2.0] - 2026-11-18

### Added

- 预览格式扩展：GIF/BMP/AVIF 图片，MKV 原生播放，FLV 通过 mpegts.js 播放，
  AVI 提供下载兜底。
- 文本预览上限提升至 10 MiB。
- 明亮/暗夜主题切换并持久化。
- 关闭窗口隐藏到系统托盘，托盘菜单显示主界面/退出，单实例唤起已有窗口。
- 安装包与卸载器使用自定义图标。

### Changed

- 产品显示名统一为 CloudDesk。

## [0.1.0] - 2026-11-11

### Added

- 首个 MVP：连接配置与测试、Bucket 列表/创建/切换、文件浏览与分页、
  新建空目录、上传/下载、3 并发传输队列、取消与重试、文件详情、勾选批量删除。
- 预览：图片、文本、PDF、Office、音视频、zip/tar、邮件。
- 安全基线：前端不持有 AK/SK、下载 `.part` + 安全替换、路径授权、CSP。
