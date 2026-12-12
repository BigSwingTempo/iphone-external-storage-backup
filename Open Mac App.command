#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
trap 'echo "Setup stopped. Keep the error above and see Troubleshooting in README.md." >&2' ERR

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This preview requires a Mac running macOS 13 or later." >&2
  exit 1
fi
MAC_MAJOR="$(sw_vers -productVersion | cut -d. -f1)"
if (( MAC_MAJOR < 13 )); then
  echo "macOS 13 or later is required. See README.md." >&2
  exit 1
fi
if ! command -v cargo >/dev/null && [[ -f "$HOME/.cargo/env" ]]; then
  source "$HOME/.cargo/env"
fi
for tool in node npm cargo rustc xcrun; do
  if ! command -v "$tool" >/dev/null; then
    echo "Missing $tool. Follow 'Install the build tools once' in README.md." >&2
    exit 1
  fi
done
node -e 'if (Number(process.versions.node.split(".")[0]) < 22) { console.error("Node.js 22 or later is required. See README.md."); process.exit(1); }'
xcrun --find clang >/dev/null
xcrun --sdk macosx --show-sdk-path >/dev/null

echo "Installing dependencies from package-lock.json…"
npm ci
echo "Building iPhone External Storage Backup. The first build can take a while…"
npm run build:mac
APP="src-tauri/target/release/bundle/macos/iPhone External Storage Backup.app"
if [[ ! -d "$APP" ]]; then echo "App bundle not found: $APP" >&2; exit 1; fi
echo "Opening the app. No files are transferred until you start an export."
open "$APP"
