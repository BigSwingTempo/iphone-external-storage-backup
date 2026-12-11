# Architecture / next steps

Current boundary: React calls Tauri scan_phone and backup_phone; Rust launches the platform helper and receives catalog, plan, downloaded, failed, done, status or fatal events. For each downloaded event the shared core checks file length, computes a SHA-256 of destination bytes, and promotes a numbered directory from .partial to Media on the same volume. report.jsonl version 1 records outcomes. The helper requests single-file imports, never deletion, with sidecar imports disabled. Source name is used for the initial hardware test; stable device and asset identifiers must be investigated before incremental backups.

Future:
- Stronger external-volume identity, free-space checks, cancellation, reconnect and persisted resume, collision-safe stable IDs, deduplication, source-level verification where possible, media decode checks, Live Photo/edit/sidecar grouping, iCloud completeness.
- Windows: WPD adapter (COM apartment and streaming) with a matching source interface; Windows bundle configuration and device tests.
- iOS: PhotoKit resource adapter, security-scoped folder access, lifecycle-aware execution; commercial UI may use SwiftUI or Tauri. Reuse Rust core through a suitable native boundary and portable manifest specification.
- Do not claim a complete Photos archive or support deleting originals until independently validated.
