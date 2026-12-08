# AGENTS.md

This file provides guidance to AI coding agents and human contributors working with this repository. The detailed architecture reference is [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## What this is

CloudDesk: a Windows desktop S3 client for MinIO and Aliyun OSS. Tauri 2 (Rust backend) + Vue 3 + TypeScript + Naive UI + Pinia; backend uses Tokio + `aws-sdk-s3`.

Naming is intentionally mixed by history — keep it that way:

- Display name `CloudDesk`; bundle identifier is `clouddesk`, so config lives in `%APPDATA%\clouddesk` and cache/WebView2 data in `%LOCALAPPDATA%\clouddesk`. Changing the identifier again moves both directories and orphans the SQLite database. Rust crate `clouddesk` / lib `clouddesk_lib`.
- Windows keyring service name is `CloudDesk` (`src-tauri/src/connection/credentials.rs`) so saved secrets keep working.
- localStorage keys are not uniform either: the theme uses `miniodesk.theme`, the sidebar uses `clouddesk.sidebar-collapsed`. Renaming either silently resets that preference.
- UI strings, docs and user-facing messages are Chinese; code identifiers and comments are English.

## Commands

Requires pnpm 11+/Node 22.13+ and Rust 1.94.1+ (MSVC) for the Tauri side. `rust-toolchain.toml` pins 1.99.1.

```bash
pnpm install
pnpm tauri dev      # copies pdfjs assets, then vite on fixed port 1420
pnpm format:check   # prettier --check
pnpm lint           # eslint
pnpm typecheck      # vue-tsc --noEmit
pnpm test           # vitest run (node env, picks up src/**/*.test.ts)
pnpm build          # pdfjs assets + typecheck + vite build
pnpm tauri build    # NSIS installer -> src-tauri/target/release/bundle/nsis/
```

Single frontend test: `pnpm vitest run src/stores/files.test.ts`, or by name `pnpm vitest run -t "loads entries"`.

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                       # includes minio_integration, which skips when env vars are unset
cargo test some_test_name
CLOUDDESK_TEST_ENDPOINT=... CLOUDDESK_TEST_BUCKET=... CLOUDDESK_TEST_ACCESS_KEY=... \
  CLOUDDESK_TEST_SECRET_KEY=... cargo test --test minio_integration -- --nocapture
```

The integration test writes to `it-<uuid>/` in a dedicated bucket. Never point it at production (README).

Build artifacts, do not hand-edit: `public/pdfjs/` (copied from `node_modules/pdfjs-dist` by `scripts/copy-pdfjs-assets.mjs` on every `dev`/`build`), `dist/`, `src-tauri/gen/`.

## Architecture

### Layer split

Every S3 request and every disk write happens in Rust. The webview never receives access keys or signatures, and IPC never carries object bytes: it gets camelCase structs with paths, sizes, and statuses, and preview media reaches it only as a local cache file (asset protocol / blob fetch). `src/services/tauri.ts` is the only IPC surface: one `api` object wrapping `invoke`, with `call()` normalizing thrown values into `ApiError`.

### Adding or changing a backend command

1. Implement it in `src-tauri/src/commands/*.rs` as `#[tauri::command]`, taking `State<'_, AppState>`.
2. Register it in `tauri::generate_handler![...]` in `src-tauri/src/lib.rs` (commands are inert until registered).
3. Add a method to `api` in `src/services/tauri.ts`.
4. Mirror the payload shape in `src/types/contracts.ts` (Rust structs use `#[serde(rename_all = "camelCase")]`; every field the UI touches must exist on both sides).

### Error contract

`AppError { code, message, retryable, detail? }` in `src-tauri/src/error.rs` serializes to exactly the TS `ApiError`. Codes are constants in `error_code::*`; user-facing titles/advice are keyed by the same code string in `src/utils/errorMessages.ts`. Adding a code means adding both, plus the mapping in `error_map.rs` if an SDK error should produce it. `HeadBucket` returning `ACCESS_DENIED` falls back to a 1-key list probe before reporting failure.

### Persistence (`src-tauri/src/db.rs`)

All structured state lives in one SQLite database at `app_config_dir()/clouddesk.db` (WAL, `PRAGMA user_version` = 1): `connections`, `kv` (active connection id + app settings JSON), and `transfer_history`. There is no JSON fallback and no import from the old `connection.json` / `settings.json` — after upgrading, users reconfigure. Access keys never enter the database; each connection row stores `has_credential` and the secret stays in the keyring. `Database` wraps a `std::sync::Mutex<Connection>`: keep transactions short and never hold the guard across `.await`. `transfer_history` is written only by `SqliteRecorder` when a task reaches a terminal state, keyed by `(task_id, attempt)` so retries add rows instead of overwriting, and is trimmed to the newest 1000 rows; `TransferManager` remains the source of truth for running tasks.

### Session state and invariants (`src-tauri/src/app_state.rs`)

`AppState` (created once in `lib.rs` `setup`) holds one session: the SQLite handle, `connected: RwLock<Option<ConnectedStorage>>` with the shared `aws_sdk_s3::Client` and `storage: Option<Arc<dyn Storage>>` (None until a bucket is selected), plus settings cache, transfer manager, path authorizer, and preview cache. Behaviors to preserve:

- Switching endpoint/region while transfers are active returns `TASKS_ACTIVE` (`ensure_connection_switch_allowed`); changing the bucket requires `force=true`, which the UI only sends after confirming, and then cancels/clears all transfers and the preview cache.
- Downloads must target a path previously passed through `pick_download_path`; `PathAuthorizer` canonicalizes it and `enqueue_download` verifies the `overwrite` flag matches whether the file exists. Downloads are staged into a `.part` file, length-checked against the HEAD size, then swapped in by `safe_replace` (backup + rename) — no silent overwrite.
- Concurrency is pinned at 3: `AppSettings` does not carry a `concurrency` field, and `TransferManager`'s semaphore is sized from `TRANSFER_CONCURRENCY` (`app_state.rs`) once at startup. Making it configurable means adding UI plumbing, IPC, and a way to resize the semaphore.
- `TransferManager` keeps tasks in an `IndexMap`, gates runners with a `Semaphore`, gives each task a `CancellationToken`, and emits `transfer:changed` throttled to ~150 ms. Retry reuses the same task id with `attempt + 1`; the frontend `transfers` store deliberately drops stale events (lower attempt, terminal-to-non-terminal regressions) — don't "simplify" that guard.
- Credentials live in the Windows keyring, one entry per connection (`connection:<id>`, see `credential_user`). If keyring access fails, secrets stay in process memory only and are never written to SQLite; `secureStorageAvailable` drives the UI warning.
- `build_client` (`connection/s3_client.rs`) sets a 5 s connect timeout and a 30 s read-idle timeout, so an unreachable host fails fast instead of hanging on SDK defaults. Continuous transfers keep the socket busy and are unaffected.
- `connection/provider.rs` resolves the provider chosen in the settings form into an `EndpointProfile`: OSS native hosts are rewritten to `s3.oss-{region}.aliyuncs.com`, the region is derived from the host when omitted, and `force_path_style` is false for OSS (OSS rejects path-style). `build_client` also pins `RequestChecksumCalculation::WhenRequired`; the SDK default adds an aws-chunked checksum trailer that third-party stores reject. OSS bucket creation omits `LocationConstraint` because the endpoint already determines the region.
- Connection checks do not require ListBuckets: `ACCESS_DENIED` and `LIST_BUCKETS_UNSUPPORTED` still count as connected, and the UI falls back to manually entering a bucket name. Provider is explicit (`minio` is the default) and must never be inferred from the endpoint.
- `Storage` trait (`storage/mod.rs`) is the seam between commands and S3; keep command code working against the trait so it stays testable/mockable.

### Preview pipeline

`prepare_preview` (`commands/preview.rs`) HEADs the object, classifies by extension + MIME + size limits (`preview/classify.rs` constants), downloads into the app cache with a byte cap, re-classifies using magic bytes, and for archives checks decompressed size. Cache file names only use extensions from the classifier's known set (`is_known_extension`); anything else is stored as `.bin`, so a crafted object key cannot introduce separators or dot segments into the cache path. It returns a `previewId` plus a local file path; `release_preview` deletes it. The frontend loads it through `convertFileSrc` (asset protocol is scoped to `$APPCACHE/previews/**`); PDF is the only kind that additionally refetches the asset as a blob (`needsBlobSource` in `src/utils/preview.ts`). Rendering uses `@open-file-viewer` plugins in `FilePreviewModal.vue`. PDF uses the PDF.js **legacy** build and local `/pdfjs/*` assets; the modern build crashes in WebView2.

CSP in `src-tauri/tauri.conf.json` blocks iframes (`frame-src 'none'`), remote scripts/images/fonts, and restricts `connect-src` to `'self'`/`ipc:`/`asset:`/`blob:`. Features that need CDNs or embedded frames will appear to work in `pnpm tauri dev` (the dev server is not CSP-restricted the same way) and then fail in an installed build — verify packaged behavior for anything preview/media related.

### Frontend

- Hash router with six routes: `/files`, `/buckets`, `/transfers`, `/connections`, `/settings`, `/about`. `src/main.ts` bootstraps the connection and redirects to `/connections` when disconnected, `/buckets` when no bucket is selected.
- Pinia stores own all async state: `connection` (summary/status/diagnostic and the side effects of clearing other stores on session changes), `buckets`, `files` (prefix, pagination, `requestId` staleness guard for racing navigations), `transfers` (subscribes to `transfer:changed` once from `main.ts`, not from components).
- `network` store is separate from `connection.status`: it tracks live reachability (`online` / `offline` / `unreachable`) from `navigator.onLine` plus failures reported by the single `call()` wrapper in `services/tauri.ts`. Only commands in `NETWORK_COMMANDS` may clear a failure — local IPC such as `get_app_settings` succeeds while MinIO is unreachable. `NetworkBanner` and the sidebar dot render from it; recovery is announced for 2 s and deliberately does not auto-refresh lists or auto-retry transfers.
- API errors go through `utils/notifyError`, which silences repeats of the same code for 30 s because the persistent banner already carries the state. Do not call `message.error` directly for API failures.
- Cross-view flows live in composables: `useBucketSwitch` encodes the "active transfers ⇒ confirm ⇒ force" rule, `useTheme` persists light/dark, `useFileFilter` is provide/inject so the header filter drives the files view.
- Views compose `components/`; Naive UI providers + `zhCN` locale are set in `App.vue`. Colors/radii come from `styles/tokens.css` (+ dark overrides) — prefer tokens over literal colors.
- Sorting and the header filter only apply to already-loaded entries, not the whole bucket.
- Window close/quit is handled in `src/main.ts`: close hides to tray unless `closeToTray` is false, quitting while transfers are active asks for confirmation, and the tray "quit" item emits `app://quit-requested` into the same flow.

## Testing notes

- Frontend tests are colocated `*.test.ts` next to sources. Vitest is configured with `environment: "node"` and `include: ["src/**/*.test.ts"]` (`vite.config.ts`), so there is no DOM: store tests `vi.mock("../services/tauri")` instead of mounting components.
- Rust unit tests live in `#[cfg(test)]` modules; filesystem tests use `tempfile`. `cargo test` also runs `tests/minio_integration.rs`, which prints a skip message and still passes when any required `CLOUDDESK_TEST_*` variable is missing — that is intentional, not a silent failure. `CLOUDDESK_TEST_CREATE_BUCKET=1` optionally creates the bucket.
- Architecture and security notes live in `docs/ARCHITECTURE.md`. README screenshots live in `docs/images/`.
- Last verification (2026-12-08): `pnpm format:check`, `pnpm lint`, `pnpm typecheck` and `pnpm build` clean; `pnpm test` 123 passed (24 files); `cargo test --lib` 130 passed plus 2 integration tests; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean; `pnpm tauri build` produced `CloudDesk_0.3.0_x64-setup.exe` (10.91 MiB).

## CI

`.github/workflows/ci.yml` runs on pushes to `main`, pull requests, and manual dispatch:

```bash
pnpm install --frozen-lockfile
pnpm format:check && pnpm lint && pnpm typecheck && pnpm test && pnpm build
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

A second `bundle` job runs `pnpm tauri build` on `main` pushes and manual dispatch to validate the NSIS packaging path.

- Use a Windows runner: the product depends on the MSVC toolchain and WebView2, `keyring` is built against the Windows native store, and the NSIS bundler is downloaded by the Tauri CLI on first use. A green run on Linux/macOS would not represent a shippable build.
- Keep `CLOUDDESK_TEST_*` unset in CI. The integration test then self-skips; wire it to repository secrets and a dedicated test bucket only if you have one, never a production bucket.
- `pnpm build` already runs `vue-tsc` and the pdfjs asset copy, so the standalone `pnpm typecheck` is redundant within one job; keep it only if you want type errors attributed before the slower bundle step.
- Cache `~/.cargo`, `src-tauri/target`, and the pnpm store. `public/pdfjs/` and `dist/` are git-ignored and regenerated on every dev/build — never treat them as sources or artifacts to commit.

## Release

Version numbers are duplicated on purpose and must be bumped together: `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml` (the `clouddesk` entry in `Cargo.lock` is updated by the next cargo build). All three are currently `0.3.0`.

```bash
# 1. bump the three version fields
# 2. run the CI gate above (fmt/clippy/test/typecheck/build)
pnpm tauri build
# -> src-tauri/target/release/bundle/nsis/CloudDesk_<version>_x64-setup.exe
```

- `productName` in `tauri.conf.json` names both the installer file and the window title. `bundle.targets` is `["nsis"]` only (no MSI/DMG/Linux), with `installMode: currentUser` and `src-tauri/icons/icon.ico` as installer/uninstaller icon.
- Pushing a `v*` tag triggers `.github/workflows/release.yml`, which checks the tag against the three version fields and creates a draft release with the NSIS installer via `tauri-action`. The draft must be published manually before the "Latest Release" badge resolves.
- The installer is unsigned and no updater plugin is configured (the README lists auto-update as an explicit non-goal), so releasing means handing out that `.exe` manually.
- After building, install on a clean Windows machine and append the artifact name, size, and what was verified to `CHANGELOG.md` (or the release notes). Update the README when features, preview limits, or required S3 permissions change.
- Uninstall removes per-user data through `src-tauri/windows/hooks.nsh`: `NSIS_HOOK_POSTUNINSTALL` deletes `%APPDATA%\clouddesk` and `%LOCALAPPDATA%\clouddesk`. Windows Credential Manager entries under the `CloudDesk` service (keys `connection:<id>`) are not removed by NSIS.
