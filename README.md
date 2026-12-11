# iPhone Local Backup

Local-first iPhone media export to external storage. **Private hardware preview v0.1 — macOS only for now.** Windows and iOS adapters are planned. Do not delete originals based on this prototype.

## Easiest test: download the Mac app

Open [Actions](https://github.com/BigSwingTempo/iphone-local-backup/actions), select a successful **macOS prototype** run, and download the artifact for your Mac (Apple Silicon arm64 or Intel x86_64). Extract the artifact ZIP, then the app ZIP inside it. The app is a development build, not notarized. For now the local source build below is the preferred route if macOS blocks the downloaded bundle. Do not disable Gatekeeper globally.

## Build and open on your Mac

Requires macOS 13+, Xcode command line tools (`xcode-select --install`), Node.js 22+, npm, and Rust stable (https://rustup.rs). If you just installed Rust, reopen Terminal or run `source "$HOME/.cargo/env"`.

Clone this private repository (authenticate with GitHub), then:

```sh
git clone https://github.com/BigSwingTempo/iphone-local-backup.git
cd iphone-local-backup
bash "Open Mac App.command"
```

The script installs JS dependencies, compiles the Objective-C adapter with the installed macOS SDK, builds the Tauri .app and opens it. Subsequent launches: double-click `src-tauri/target/release/bundle/macos/iPhone Local Backup.app`. The app itself does not need a server. For a local development build use `node scripts/prepare-mac.mjs && npm run tauri -- dev`.

## First physical test

1. Connect the external SSD and iPhone using data-capable USB cables. Unlock the phone, tap Trust if prompted, close Photos and Image Capture if they are open. On iPhone, set Settings > Apps > Photos > Transfer to Mac or PC > Keep Originals (location varies by OS version).
2. Click Detect iPhone. Compare the catalog count with Image Capture; this is a count of exposed files, not logical Photos assets. It can take several minutes.
3. Choose an existing folder on the SSD (must be under /Volumes). Start with the default 10-file batch.
4. Check the result and open several exported photos/videos in Finder. Each run creates a unique iPhone-Export-UUID folder on your SSD.
5. Inspect report.jsonl, compare source and exported file sizes where available, and independently check a SHA-256 using `shasum -a 256 /path/to/file`.
6. Try a 50-file batch, including a video if present. Test a disconnected device/SSD only on a separate noncritical run. Completed files stay in Media; unverified files remain in .partial. Repeated runs may duplicate content.

## What is implemented

- React/Tauri UI, native macOS ImageCaptureCore adapter using documented download API.
- Direct download into per-file staging on the chosen mounted volume. No intended permanent Mac media copy; OS/framework temporary caching is outside our control.
- Explicit no-overwrite and no-delete flags on camera requests.
- Rust core validates reported file size, reads SHA-256 in bounded chunks and publishes one file per numbered directory only on success.
- JSONL report on the drive with per-file outcomes, sizes, destination hashes and final summary; UI progress, errors and bounded activity.
- Unique folder per run prevents overwriting older exports. No automatic deletion, incremental matching or automatic resume yet.
- Scan/file timeouts; no claim of full album/edited resource/Live Photo pairing/iCloud-only coverage. Only the exposed files are attempted. Sidecars are not automatically downloaded in this first preview. iOS conversion settings may affect returned bytes.
- Hashes describe destination bytes; no source cryptographic hash is available here. A size match plus hash is not proof of exact source identity or media decodability.

## Architecture

`src/` React UI; `src-tauri/` command bridge and orchestration; `crates/backup-core/` portable Rust validation/publishing; `native/macos/` platform acquisition helper. Native adapter emits line-delimited JSON. Windows WPD/COM and iOS PhotoKit adapters are future work. iOS packaging and filesystem permissions will require separate implementation. See docs/ARCHITECTURE.md.

Run portable core tests: `cargo test --manifest-path crates/backup-core/Cargo.toml`.

## Safety and privacy

No backend, telemetry, account or cloud service. The prototype only reads connected camera media; exports and reports are local. Reports contain filenames and device name: redact before sharing. This is an experimental media export, not a complete device backup. Maintain two independent copies before deleting anything. Do not run multiple app instances on the same device.

MIT licensed. Hardware and release readiness must be verified before announcing publicly.
