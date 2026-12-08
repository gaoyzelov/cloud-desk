# 第三方组件与许可证

CloudDesk 以 MIT License 发布。安装包与源代码中包含以下第三方组件。
完整许可证文本见各组件的发布包或仓库；本文件仅作汇总，不替代原始许可证。

## 运行时依赖（前端）

| 组件                                                  | 版本   | 许可证     |
| ----------------------------------------------------- | ------ | ---------- |
| Vue                                                   | 3.5.x  | MIT        |
| Pinia                                                 | 3.x    | MIT        |
| vue-router                                            | 4.x    | MIT        |
| Naive UI                                              | 2.45.x | MIT        |
| lucide-vue-next                                       | 1.x    | ISC        |
| @open-file-viewer/core、@open-file-viewer/vue         | 1.0.0  | MIT        |
| pdfjs-dist（含 `standard_fonts/`、`cmaps/`、`wasm/`） | 6.5.x  | Apache-2.0 |
| mpegts.js                                             | 1.8.2  | Apache-2.0 |
| emf-converter                                         | 3.5.x  | Apache-2.0 |

## 运行时依赖（Rust）

| 组件                                                           | 许可证                       |
| -------------------------------------------------------------- | ---------------------------- |
| Tauri、tauri-plugin-*                                          | MIT OR Apache-2.0            |
| aws-config、aws-sdk-s3、aws-credential-types、aws-smithy-types | Apache-2.0                   |
| tokio、tokio-util                                              | MIT                          |
| serde、serde_json                                              | MIT OR Apache-2.0            |
| rusqlite（bundled SQLite）                                     | MIT；SQLite 为 Public Domain |
| keyring                                                        | MIT OR Apache-2.0            |
| zip                                                            | MIT                          |
| tar                                                            | MIT OR Apache-2.0            |
| uuid                                                           | Apache-2.0 OR MIT            |
| tracing、tracing-subscriber                                    | MIT                          |
| chrono                                                         | MIT OR Apache-2.0            |
| indexmap                                                       | MIT OR Apache-2.0            |
| futures-util                                                   | MIT OR Apache-2.0            |
| http-body、http-body-util                                      | MIT                          |
| async-trait                                                    | MIT OR Apache-2.0            |

## 随安装包分发的资源

- PDF.js 的 `standard_fonts/`、`cmaps/` 与 `wasm/` 由 `pdfjs-dist` 复制到
  `public/pdfjs/`，遵循 PDF.js 的 Apache-2.0 许可与其 NOTICE 要求。
- FLV 播放器 `mpegts.js` 以静态资源形式打包进前端 bundle。
- Office/邮件查看器由 `@open-file-viewer` 提供，内部依赖（如
  `@aiden0z/pptx-renderer`、`@napi-rs/canvas`）按其各自许可证分发。

## 更新方式

依赖升级后请同步更新本文件。可用以下命令辅助核对：

```bash
pnpm licenses list
cd src-tauri && cargo metadata --format-version 1 | jq '.packages[] | {name, license}'
```
