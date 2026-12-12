# iPhone External Storage Backup

Copy photos and videos from a connected iPhone directly to a folder on an external drive, using your Mac. Files stay local, and the app does not delete originals from your phone.

**Early preview — local setup required.** Today, you install development tools and build the app locally using the steps below. A signed, Apple-notarized app that you can download and drag into Applications is planned for a future update; it is not available yet. You do not need an Apple Developer membership or an AI subscription to build and use this preview locally.

This exports media that the iPhone exposes over USB. It is **not a complete, restorable iPhone backup** or a complete Photos library archive. Keep your originals and an independent backup.

## Choose your setup path

- **Let an AI agent help:** use [the setup guide for ChatGPT/Codex, Claude, Gemini, Grok, Copilot, Cursor, and other local agents](docs/AI_SETUP.md). Copy the prompt below to get started.
- **Set it up yourself:** follow the [Mac instructions below](#before-you-start).
- **Wait for a normal download:** the [signed Mac installer is a future update](#future-downloadable-mac-app).

### Copy this into your local AI agent

```text
Help me set up https://github.com/BigSwingTempo/iphone-external-storage-backup on my Mac.
Read its README.md and docs/prompts/setup-mac.txt, then carry out the setup
workflow using your local tools. First confirm your tools execute on my Mac,
not a cloud machine. If you lack local access, guide me one step at a time.
Preserve existing files and any active transfer. Never delete original photos.
Confirm the exact destination and ask before the first 10-file test.
```

Your assistant can handle much of the setup, but you still approve system permissions, sign in when needed, and connect your hardware. [Read the full prompt](docs/prompts/setup-mac.txt).

## Interface overview

The source now includes a guided **Set up → Review → Back up** interface, selected-file previews, newest/oldest/catalog ordering, destination-space checks, measured transfer progress, and completion/interruption screens. A stop request finishes the current download and queued file checks before returning control. It does not provide automatic resume.

The images below are illustrations with sample data, not captured hardware-test results. Build the latest source to use the updated interface; an already-running app does not change when the repository is updated. The redesigned flow still needs a local hardware test before being treated as validated.

![Setup interface overview: choose an iPhone, exact destination folder, order, and small test batch. Sample data.](docs/images/setup-design-preview.svg)

*Choose the source, destination, and selection; review the plan before transferring files.*

![Transfer interface overview showing saved bytes, progress, estimated time, speed, and a stop control. Sample data, not a performance claim.](docs/images/transfer-design-preview.svg)

*Progress and speed come from saved-and-checked files. Estimates appear after enough data is available and can change during the transfer.*

## Before you start

You will need:

- A Mac running macOS 13 or later. Apple Silicon and Intel builds are configured; compatibility across devices and macOS versions is still being tested.
- An iPhone you can unlock, and a USB cable that supports **data**, not only charging.
- An external drive that your Mac can write to, with enough free space for the export. Create a destination folder on it in Finder first.
- An internet connection for downloading the source and build tools. The first build downloads dependencies and may take several minutes or longer.

If you are unfamiliar with Terminal, follow each section in order. Stop if a command fails and use [Troubleshooting](#troubleshooting); do not continue through errors. If you prefer a normal app download, wait for the planned downloadable release.

## 1. Install the build tools once

Open **Terminal** from Applications → Utilities.

1. Install Apple's Command Line Tools:

   ```sh
   xcode-select --install
   ```

   Complete the installer before continuing. If macOS says the tools are already installed, continue to the next step.

2. Install **Node.js 22 or later**, including npm, using the macOS installer from [nodejs.org](https://nodejs.org/en/download). Choose the installer for your Mac's processor. You can find that under Apple menu → About This Mac.
3. Install **Rust stable** using the instructions at [rustup.rs](https://rustup.rs/). Use the default installation unless you already manage a Rust development environment.
4. Close and reopen Terminal, then check that the tools are available:

   ```sh
   node --version
   npm --version
   cargo --version
   rustc --version
   xcrun --find clang
   ```

Each command should print a version or a path. The Node version should start with `v22` or a higher number. If a command says “not found,” finish installing that tool before continuing.

## 2. Download this repository

In Terminal, run:

```sh
mkdir -p "$HOME/Projects"
cd "$HOME/Projects"
git clone https://github.com/BigSwingTempo/iphone-external-storage-backup.git
cd iphone-external-storage-backup
```

This repository is public. Downloading or cloning it does not require a GitHub account. A GitHub account is needed to submit an issue or contribute through GitHub.

Already have a checkout? Open that folder instead. Do not delete it or reset changes to repeat these instructions.

Alternatively, use **Code → Download ZIP** on GitHub, extract it, then type `cd ` in Terminal, drag the extracted folder into the Terminal window, and press Return.

## 3. Build and open the app

From the repository folder, run:

```sh
bash "Open Mac App.command"
```

The launcher checks your tools, installs the locked JavaScript dependencies, builds the native iPhone helper and Mac app, and opens the app when the build succeeds. Leave Terminal open until it finishes. It does not start an export automatically.

**Next time, you do not need to rebuild.** In Finder, open this folder inside the repository:

```text
src-tauri/target/release/bundle/macos/
```

Double-click **iPhone External Storage Backup.app**. You can also copy that app to Applications after closing any older version. Never replace an app while it is transferring files.

The built app runs without a development server. Re-run the launcher only when you want to build updated source.

## 4. Connect your phone and drive

1. Connect the external drive and your iPhone to the Mac using data-capable connections.
2. Unlock the iPhone. Approve **Trust This Computer** and enter the phone's passcode if prompted.
3. Close Photos and Image Capture if they are using the phone. Do not run multiple copies of this app against the same phone.
4. On the iPhone, consider **Settings → Apps → Photos → Transfer to Mac or PC → Keep Originals** to avoid automatic format conversion. The location varies by iOS version.
5. The app starts detection automatically. If needed, click **Detect iPhone** or **Refresh connection**. A large library can take several minutes to list. The app retains the connection and catalog for subsequent exports while the phone remains available.
6. Click **Choose destination…**, then select the exact folder you created on the external drive. This preview requires a mounted drive under `/Volumes`.

Keep the Mac awake, the iPhone unlocked, and both devices connected during testing. Phone locking can make media access unavailable; behavior varies by device and settings. If you temporarily change Auto-Lock, restore it after the export.

## 5. Run a small test first

1. Choose **Try a small batch first**, leave **Files** set to **10**, and choose an order (default: **Newest first**). Open **Preview selected files** to inspect the first ten entries.
2. Click **Review backup →**. Check the exact destination and space budget, then click **Start backup**.
3. Wait for the final result, including verification. Read any failure message.
4. Open the destination in Finder and play or open several exported photos and videos.
5. Look for the `iPhone-Export-<unique ID>.jsonl` report in that same folder. It records per-file results and the final summary.

Files are placed **directly in the folder you chose**. The app does not create a new visible folder for each file or each run. If a filename already exists, it adds a numbered suffix, such as `IMG_1234 (2).JPG`, instead of overwriting it.

The 10, 50, and 100 options select the first N files in your chosen order: **Newest first**, **Oldest first**, or **Phone catalog order**. Dates come from the phone catalog and can differ from Photos. Unknown dates appear last in date order; tied dates retain catalog order. With **Only missing files** enabled, the app first checks successful export reports in the exact destination folder, then applies the batch size to unmatched files. Review shows how many files will be copied, how many existing copies match, and the first ten files to copy. Choose all available files to fill gaps anywhere in the catalog, including older photos.

Matching uses the phone name, source filename, byte size, capture date, and the recorded destination path. For older reports, a preserved file modification date must match the phone date within two seconds. Missing, wrong-size, unknown-date, ambiguous, renamed or unrecorded files are copied conservatively; existing files are never overwritten. Keep the `iPhone-Export-*.jsonl` reports beside the files. **This is metadata matching, not a checksum audit:** same-size edits or corruption may go undetected, and phone names are not unique hardware identifiers. Uncheck the option to copy everything again with numbered collision suffixes.

Check the available date range against your oldest photo before starting. We observed an iPhone expose only 7,419 files, then 10,899 after reconnecting, even though macOS reported its initial catalog ready. If the range or count is incomplete, reconnect the unlocked phone and refresh. A completed transfer only covers the USB catalog; it does not establish that every item in Photos was available.

After inspecting the small test, you can try a larger batch. **All available photos & videos** is experimental and may take a long time. Never delete originals based only on this preview's success message.

The main progress bar measures bytes saved and checked, not the number of files. The file count is shown separately; progress advances after each file finishes verification.

To stop, choose **Stop backup…** and confirm. Keep everything connected while the current download and queued checks finish. Completed files remain saved. There is no automatic restart. On your next run, enable **Only missing files** to exclude recorded matches; uncertain matches can still produce extra copies.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| `node`, `npm`, `cargo`, or `rustc` is missing | Finish the corresponding installation above and reopen Terminal. For a default Rust installation, `source "$HOME/.cargo/env"` loads it into the current shell. |
| Apple tools are missing | Finish `xcode-select --install`. If you installed full Xcode, open it once and complete its setup. |
| GitHub says “Repository not found” | Use the current URL above: `BigSwingTempo/iphone-external-storage-backup`. Check your network connection; this repository is public. |
| Build fails | Keep the first error and the nearby output. Check the prerequisites, then report the error with your macOS version and Mac processor. Do not disable macOS security protections to fix a build. |
| Phone charges but is not detected | Charging does not prove the cable carries data. Unlock the phone, try a data cable or another port, and check whether Finder recognizes it and offers Trust. After checking, close apps using the phone and detect again. |
| Phone disconnects or the catalog becomes stale | Wait for the current operation to finish or report failure, reconnect and unlock the phone, then detect again. There is no automatic resume. |
| Destination is rejected | Choose an existing folder on a mounted external drive under `/Volumes`. Confirm you can write a small file there in Finder and that there is enough free space. Do not format a drive containing data to troubleshoot this. |
| Export reports failures | Inspect the report and retain the originals. A retry may duplicate earlier successful files. Unverified downloads can remain in a hidden `.iphone-export-partial-<unique ID>` folder; do not count those as finished backups. |
| Downloaded development app is blocked by macOS | The existing Actions artifacts are development previews, not notarized public installers. Use the local source-build instructions or wait for the planned signed release. |

For help, [submit a bug report](https://github.com/BigSwingTempo/iphone-external-storage-backup/issues/new?template=bug_report.yml). The form asks for the app/source version, macOS version, Mac processor, iPhone/iOS version, drive format, and exact error. Reports may contain personal filenames and the device name; redact these before sharing. Do not upload your photos or an entire export folder.

## What this preview checks—and its limits

- The app checks reported file sizes where available and computes SHA-256 hashes of destination files. It does not have a source cryptographic hash; these checks do not prove exact source identity or that every file opens correctly.
- Existing destination files are protected from overwriting. Camera requests explicitly disable deletion and overwriting.
- Temporary downloads are staged on the selected drive before publication. macOS/framework caching is outside the app's control.
- AppleDouble metadata files (`._filename`) may accompany exported files, especially on some drive formats. Valid companions are preserved; these are metadata files, not extra photos or per-file folders.
- The exposed file count can differ from the number of items in Photos. iCloud-only originals, albums, edit history, Live Photo pairing, and sidecar coverage are not guaranteed. Sidecars are not automatically requested in this preview.
- There is no automatic restart or deletion of originals. Only missing files uses conservative metadata matching against this app’s export reports. Destination checks estimate space for the selection, an extra publication copy, and headroom; space can still change during a transfer.

There is no application backend, telemetry, cloud account, or media upload. Exports and reports stay local. Building the app does download development dependencies.

## Tested compatibility

This is an early preview, not a promise that every iPhone, Mac, or drive works. Successful compilation and successful hardware transfers are different checks.

| Environment | Evidence so far | What remains unverified |
| --- | --- | --- |
| M3 MacBook Air · macOS 15.3.2 · connected iPhone · SanDisk SSD formatted as exFAT | A 50-file batch completed with zero reported failures on the local development preview after the transfer fixes. | iPhone model/iOS and exact drive model were not recorded; this does not establish broad compatibility or a completed full-library backup. |
| Apple Silicon and Intel GitHub build runners | The [code-update workflow](https://github.com/BigSwingTempo/iphone-external-storage-backup/actions/runs/48908333164) completed successfully. | CI has no attached iPhone or external drive. Intel hardware transfers and clean-Mac installation still need testing. |
| macOS 13 minimum; other macOS versions, phones, cables, and drive formats | Configured minimum and planned test coverage only. | Hardware compatibility has not been established for these combinations. |

These observations describe development testing, not a signed release certification. See [the compatibility test record](docs/COMPATIBILITY.md) for details and how to report your results.

Want to help? Start with 10 files, keep your originals, and [share a compatibility test result](https://github.com/BigSwingTempo/iphone-external-storage-backup/issues/new?template=compatibility_report.yml). Include failures as well as successes. Do not share photos, serial numbers, or unredacted reports.

## Future downloadable Mac app

We plan to provide a signed, Apple-notarized download for Apple Silicon and Intel Macs. The intended setup is **download → drag into Applications → connect your phone and drive**. End users will not need Node.js, Rust, Terminal, or an Apple Developer membership.

This is future work, not an available installer. Release preparation, Apple signing credentials, notarization, and installation/hardware testing must be completed first. See the [maintainer release guide](docs/MAC_RELEASE.md).

Further incremental-backup work includes content verification, stronger device identity, and recognizing files without export reports. See the [product backlog](docs/BACKLOG.md).

## Optional AI-assisted setup

See [AI-assisted setup](docs/AI_SETUP.md) for provider-specific entry points and the [shared setup prompt](docs/prompts/setup-mac.txt). A local agent can perform setup with your permission; ordinary chat provides a walkthrough. AI is optional and does not remove the build-tool requirements.

## Development

After installing dependencies with `npm ci`, start a development session with:

```sh
node scripts/prepare-mac.mjs
npm run tauri -- dev
```

Build without opening the app:

```sh
npm run build:mac
```

Run the UI selection tests (no app build):

```sh
npm test
```

Run portable core tests:

```sh
cargo test --locked --manifest-path crates/backup-core/Cargo.toml
```

The interface uses React and Tauri; a native macOS ImageCaptureCore helper reads connected media. See [architecture and verification details](docs/ARCHITECTURE.md). Windows and iOS adapters are future work, not supported installation targets.

## License

[MIT](LICENSE).
