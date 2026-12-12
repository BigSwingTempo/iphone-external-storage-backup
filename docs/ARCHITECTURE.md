# Architecture / next steps

Current boundary: React calls Tauri scan_phone and backup_phone; Rust keeps a platform helper process alive with piped JSON commands on stdin and catalog, plan, downloaded, failed, done, status or fatal events on stdout. Detection opens a photo session and caches its catalog in that helper; exports reuse the same live camera objects without discovery or enumeration. Explicit detection replaces the session. Disconnects and idle library mutations invalidate it; mutations during a batch require refresh after completion. Closing the idle app terminates the helper. For each downloaded event the shared core checks file length, computes a SHA-256 of destination bytes, and publishes the media and any validated AppleDouble companion directly into the selected destination on the same volume. Temporary numbered staging directories live inside a hidden .iphone-export-partial-UUID directory and are removed after successful publication. Filename collisions use numbered suffixes; macOS renamex_np with RENAME_EXCL prevents overwrites where supported. ENOTSUP/EOPNOTSUPP/EXDEV falls back to exclusive create_new, buffered copy, sync and destination hash comparison before removing the staged copy. An interrupted fallback may leave an unreported file in the destination; only report successes count as completed exports. A unique iPhone-Export-UUID.jsonl version 2 report records actual destination filenames. The helper requests single-file imports, never deletion, with sidecar imports disabled. Source name is used for the initial hardware test; stable device and asset identifiers must be investigated before incremental backups.

Future:
- Stronger external-volume identity, free-space checks, cancellation, reconnect and persisted resume, collision-safe stable IDs, deduplication, source-level verification where possible, media decode checks, Live Photo/edit/sidecar grouping, iCloud completeness.
- Windows: WPD adapter (COM apartment and streaming) with a matching source interface; Windows bundle configuration and device tests.
- iOS: PhotoKit resource adapter, security-scoped folder access, lifecycle-aware execution; commercial UI may use SwiftUI or Tauri. Reuse Rust core through a suitable native boundary and portable manifest specification.
- Do not claim a complete Photos archive or support deleting originals until independently validated.


## Guided interface and session controls

The React interface models connection, setup, preflight review, transfer, and final result screens. It registers event listening before automatic detection. Catalog entries include a stable catalog index, filename, reported size, and optional creation timestamp. Date order uses stable ties and puts unknown dates last; the frontend preview, Rust space calculation, and native export use the same rules.

`inspect_destination` checks a canonical mounted external folder and queries filesystem free space through the native helper without opening another phone session. `backup_phone` repeats destination and space checks before staging files. The space budget is selected reported bytes plus the largest file, 5% metadata headroom, and 64 MB; it cannot guarantee space will remain available.

`stop_backup` writes to a separately synchronized control handle, so it does not wait for the transfer's session lock. The helper marks a stop request and stops scheduling downloads after the current callback. Rust drains and verifies downloaded events before returning a stopped summary. This is not resume support. Reports and results include stopped state, saved bytes, and the report path.

The frontend derives saved-byte totals from verified results, and labels the progress percentage as files processed (including failures). Speed averages saved bytes over elapsed time; ETA is withheld until at least five saved files and 30 seconds, and is withheld after a file failure. These estimates are not USB link speed measurements.
