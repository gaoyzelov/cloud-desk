<p align="center">
  <img src="src-tauri/icons/128x128.png" width="88" alt="CloudDesk" />
</p>

<h1 align="center">CloudDesk</h1>

<p align="center">
  面向 Windows 的 MinIO / 阿里云 OSS 桌面客户端
</p>

<p align="center">
  <a href="https://github.com/gaoyzelov/cloud-desk/actions/workflows/ci.yml">
    <img src="https://github.com/gaoyzelov/cloud-desk/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" />
  </a>
  <a href="./LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT" />
  </a>
  <a href="https://github.com/gaoyzelov/cloud-desk/releases">
    <img src="https://img.shields.io/github/v/release/gaoyzelov/cloud-desk?sort=semver" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6" alt="Platform: Windows" />
  <img src="https://img.shields.io/badge/Tauri-2.x-24C8DB" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Vue-3.5-42B883" alt="Vue 3" />
</p>

CloudDesk 是一个面向个人或企业内部可信用户的 **Windows 桌面 S3 客户端**。配置 Endpoint 与访问密钥后，可以像浏览本地文件夹一样浏览 MinIO 或阿里云 OSS 中的对象，并完成上传、下载、删除与受控预览。

> A Windows desktop client for MinIO and Aliyun OSS, built with Tauri 2, Rust, Vue 3 and TypeScript. All network and disk I/O happens in Rust; credentials never reach the webview.

![CloudDesk 文件浏览](docs/images/files-light.png)

## 功能特性

### 连接与存储桶

- **多连接管理**：保存多个 MinIO / 阿里云 OSS 连接，随时测试、激活、编辑或删除；同一时间保持一个活动连接。
- **Provider 感知**：MinIO 支持自定义 Endpoint 与 HTTP（需显式允许）；阿里云 OSS 自动规范化 `s3.oss-{region}.aliyuncs.com` 并使用虚拟主机寻址。
- **存储桶**：列出、创建、切换与删除空 Bucket；无 ListBuckets 权限时可手动输入已有 Bucket。
- **持久化**：连接、活动连接、应用设置与传输历史保存在本地 SQLite；访问密钥只进 Windows Credential Manager。

### 文件与传输

- **文件浏览**：面包屑、分页加载更多、按已加载项排序、当前目录筛选、文件详情。
- **目录**：以零字节对象占位创建空目录；只允许删除空目录，删除前会检查目录下是否还有对象。
- **上传**：多文件选择、同名冲突逐项确认（默认跳过）、3 并发、真实字节进度、取消、重试、Multipart。
- **下载**：系统另存为、`.part` 临时文件、长度校验、安全替换、覆盖保护、进度、取消、重试。
- **批量删除**：文件勾选批量删除；Bucket 仅支持删除空桶；均需二次确认。
- **传输列表**：全部 / 传输中 / 已完成 / 失败取消，支持历史分页、统计与清理。

### 预览

- 图片、文本 / 代码 / Markdown / CSV / HTML（HTML 仅显示源码）、PDF、Office、音视频、zip/tar、eml/msg/mbox。
- 预览先完整下载到应用缓存，再交给本地查看器；HTML/SVG/XML 不以可执行方式渲染。
- MKV 由 WebView2 原生播放；FLV 通过随包分发的 mpegts.js 播放；AVI 提供下载兜底。

### 桌面体验

- 深色可折叠侧栏、顶部 Bucket 快速切换、文件右键菜单与键盘操作。
- 明亮 / 暗夜主题切换并记住选择。
- 关闭窗口默认隐藏到系统托盘；托盘菜单可显示主界面或退出；单实例，重复启动只唤起已有窗口。

## 截图

| 文件浏览（亮色）                             | 文件浏览（暗色）                            |
| -------------------------------------------- | ------------------------------------------- |
| ![文件浏览亮色](docs/images/files-light.png) | ![文件浏览暗色](docs/images/files-dark.png) |

| 预览                                  | 存储桶                             |
| ------------------------------------- | ---------------------------------- |
| ![预览](docs/images/file-preview.png) | ![存储桶](docs/images/buckets.png) |

| 传输列表                               | 连接管理                                 |
| -------------------------------------- | ---------------------------------------- |
| ![传输列表](docs/images/transfers.png) | ![连接管理](docs/images/connections.png) |

## 预览格式与上限

预览由 [open-file-viewer](https://github.com/xushanpei/open-file-viewer) 统一渲染，查看器与 PDF.js 资源随安装包离线分发，不访问 CDN。

| 类型   | 格式                                                                                     | 上限    |
| ------ | ---------------------------------------------------------------------------------------- | ------- |
| 图片   | png / jpg / jpeg / webp / gif / bmp / avif                                               | 20 MiB  |
| 文本   | txt / md / json / yaml / csv / xml / html / htm（HTML 按纯文本源码显示）及常见代码扩展名 | 10 MiB  |
| PDF    | pdf                                                                                      | 30 MiB  |
| Office | docx / xlsx / pptx / odt / ods / odp / rtf 等（旧版 doc/xls/ppt 尽力）                   | 50 MiB  |
| 音视频 | mp4 / webm / mov / m4v / mkv / flv / avi / ogv / mp3 / wav / ogg / m4a / flac 等         | 100 MiB |
| 压缩包 | zip / tar（解压后总大小 ≤ 100 MiB）                                                      | 20 MiB  |
| 邮件   | eml / msg / mbox                                                                         | 30 MiB  |

超出上限或危险类型会提示下载后查看。旧版 Office 只能尽力还原版式；AVI 容器 WebView2 不支持原生播放。

## 安装

从 [Releases](https://github.com/gaoyzelov/cloud-desk/releases) 下载
`CloudDesk_<version>_x64-setup.exe` 并运行。系统要求：

- Windows 10 / 11 x64
- WebView2 Runtime（Windows 11 自带，Windows 10 通常已安装）

> 安装包未签名，Windows SmartScreen 可能提示“未知发布者”。应用不包含自动更新，新版本需手动下载安装。

## 从源码构建

需要 Rust 1.94.1+（MSVC 工具链，`rust-toolchain.toml` 固定 1.99.1）、Node.js 22.13+、pnpm 11+ 与 Visual Studio 2022 C++ Build Tools。

```bash
pnpm install
pnpm tauri dev
```

生成安装包：

```bash
pnpm tauri build
# -> src-tauri/target/release/bundle/nsis/CloudDesk_<version>_x64-setup.exe
```

## 连接配置

### MinIO

1. 打开「连接管理」→「新建连接」，Provider 选择 MinIO。
2. 填写 **S3 API Endpoint**（例如 `https://minio.example.com`，不是 MinIO Console 地址）。
3. 填写 Access Key / Secret Key；Region 可在高级设置中指定，留空使用 `us-east-1`。
4. 本地开发如使用 HTTP，勾选「允许 HTTP 连接」并确认风险。
5. 点击「测试连接」，通过后「保存并连接」，再在「存储桶」页选择已有 Bucket。

建议为 CloudDesk 创建专用 Bucket 与最小权限账号：

```json
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Action": ["s3:ListBucket"],
      "Resource": ["arn:aws:s3:::clouddesk-test"]
    },
    {
      "Effect": "Allow",
      "Action": ["s3:GetObject", "s3:PutObject", "s3:AbortMultipartUpload"],
      "Resource": ["arn:aws:s3:::clouddesk-test/*"]
    }
  ]
}
```

需要文件删除时追加 `s3:DeleteObject`；需要应用内列出/新建/删除 Bucket 时追加
`s3:ListAllMyBuckets`、`s3:CreateBucket`、`s3:DeleteBucket`。
预览只需要 `s3:GetObject`（应用会先 HEAD 再 GET）。

### 阿里云 OSS

1. 在阿里云控制台创建 Bucket，并获取具备 S3 兼容接口权限的 AccessKey。
2. 新建连接时 Provider 选择「阿里云 OSS」。
3. Endpoint 可填 `oss-cn-hangzhou.aliyuncs.com` 或 `s3.oss-cn-hangzhou.aliyuncs.com`；
   Region 留空时会从 Endpoint 推导，例如 `cn-hangzhou`。
4. 测试连接并保存。OSS 使用虚拟主机寻址，应用会自动关闭 path-style。

## 安全与隐私

- 前端不持有 AK/SK，凭证只在 Rust 侧使用；通过 IPC 传递的只有路径、大小、状态与错误。
- 访问密钥保存在 Windows Credential Manager（服务名 `CloudDesk`，每个连接一个条目）。
  系统凭据存储不可用时只保留在当前进程内存，不会明文写入 SQLite。
- 默认 HTTPS；HTTP 需显式确认。TLS 证书校验不会被跳过。
- 预览内容按不可信数据处理：HTML/SVG/XML 不以可执行方式渲染，CSP 禁止 iframe、
  远程脚本、远程图片与远程字体。
- 应用数据：配置与 SQLite 在 `%APPDATA%\clouddesk`，预览缓存与 WebView2 数据在
  `%LOCALAPPDATA%\clouddesk`。卸载会删除这两个目录；Credential Manager 中的条目需手动清理。
- 日志不记录访问密钥、签名串或预签名 URL。

安全漏洞请按 [SECURITY.md](./SECURITY.md) 私下报告。

## 已知限制

- 同一时间只保持一个活动连接与一个当前 Bucket；可以保存并切换多个连接。
- 没有回收站：文件与空 Bucket 删除不可恢复。
- 不支持重命名、移动、复制、全 Bucket 搜索、分享外链、对象版本与文件夹同步。
- 不支持跨应用重启续传；失败重试从头开始。
- 排序与筛选只作用于已加载的数据，不是整个 Bucket 的全量结果。
- 目录不是 S3 原生实体；空目录依赖零字节占位对象。
- Multipart 上传取消/失败会尽力 Abort，服务端短暂残留可能需生命周期策略清理。
- Office 旧格式与部分音视频编码只能尽力预览，失败时提供下载兜底。

## 架构

所有 S3 请求与磁盘 I/O 都在 Rust 中完成，WebView 只接收 camelCase 的结构化数据；
`services/tauri.ts` 是唯一 IPC 出口。模块划分、SQLite 表结构、传输调度、预览管线与
安全边界见 [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md)。

```text
src/                 Vue 3 界面、Pinia stores、IPC 封装
src-tauri/src/
  commands/          Tauri 命令层
  connection/        Provider、Endpoint、S3 Client、凭据、Bucket
  storage/           Storage trait 与 S3 实现
  transfer/          上传、下载、并发调度、历史记录
  preview/           预览分类、缓存与压缩包检查
  db.rs              SQLite 持久化
```

## 开发与测试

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

可选 MinIO 集成测试（未设置环境变量时自动跳过）：

```bash
cd src-tauri
CLOUDDESK_TEST_ENDPOINT=https://minio.example.com \
CLOUDDESK_TEST_REGION=us-east-1 \
CLOUDDESK_TEST_BUCKET=clouddesk-test \
CLOUDDESK_TEST_ACCESS_KEY=... \
CLOUDDESK_TEST_SECRET_KEY=... \
cargo test --test minio_integration -- --nocapture
```

设置 `CLOUDDESK_TEST_CREATE_BUCKET=1` 可让测试尝试创建测试桶。**禁止指向生产 Bucket。**

## 贡献

欢迎提交 Issue 与 Pull Request。开始前请阅读 [CONTRIBUTING.md](./CONTRIBUTING.md)
与 [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)。

## License

[MIT](./LICENSE) © 2026 Gao Ye

## 致谢

- [Tauri](https://tauri.app/)、[Vue](https://vuejs.org/)、[Naive UI](https://www.naiveui.com/)
- [open-file-viewer](https://github.com/xushanpei/open-file-viewer)
- [PDF.js](https://mozilla.github.io/pdf.js/)、[mpegts.js](https://github.com/xqq/mpegts.js)
- 第三方组件许可见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)
