#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
for tool in node npm cargo rustc xcrun; do
  if ! command -v "$tool" >/dev/null; then
    echo "Missing $tool. See README for prerequisites."
    exit 1
  fi
done
npm install
npm run build:mac
APP="src-tauri/target/release/bundle/macos/iPhone Local Backup.app"
if [[ ! -d "$APP" ]]; then echo "App bundle not found: $APP"; exit 1; fi
open "$APP"
