# Product backlog

## Incremental export: update a destination with new files only

Initial implementation: **Only missing files** matches successful reports, name, size and date; keeps ambiguous files in the copy list; supports legacy report paths and collision suffixes. The review shows matched and remaining counts. Existing copies are not rehashed. Remaining work below includes strong device identity, checksum audits, arbitrary-folder indexing, and detection of same-size edits. Do not treat metadata matches as proof of identical contents.

Status: Backlog — not implemented

As a user, I want an “Only new files” option that compares my iPhone with the selected external-storage folder and exports files that are not already safely backed up.

Acceptance criteria:
- Offer explicit “Only new files” and “Export selected batch” modes, with a preview of new, already backed up, changed, and uncertain items.
- Maintain a versioned destination manifest containing device identity, stable source identifiers where available, source resource information, actual destination paths, sizes, verification results, and destination hashes.
- Validate that previously recorded destination files still exist and are intact before skipping them. Missing, changed, incomplete, or corrupt copies must be eligible for export again.
- Never treat a matching filename or size alone as proof of a duplicate. Handle repeated camera filenames, renamed files, multiple phones, edited versions, and Live Photo photo/video resources separately.
- For pre-existing files without a manifest, perform a cautious reconciliation and show uncertain matches; do not silently skip them. Investigate the available source identity APIs before selecting a matching strategy.
- Resume interrupted updates without treating temporary or unverified files as completed backups. Preserve filename-collision protection.
- Never delete originals on the phone or unrelated destination files. This option adds missing files; it is not a deletion mirror.
- Show exported, skipped, changed, and failed counts and record the decisions in the run report.

Validation: repeat an unchanged export (zero new files), add a new phone photo, remove or corrupt a destination copy, rename a destination file, use duplicate filenames across phones, and interrupt/restart an update. Confirm no false skips or overwrites.

## Downloadable macOS app

Status: Planned — release preparation exists; no public signed installer yet.

Provide a signed, Apple-notarized DMG for Apple Silicon and Intel Macs, with GitHub Releases downloads, checksums, a short installation guide, and documented tested hardware. Users should not need development tools or an AI subscription. Complete the validation in [MAC_RELEASE.md](MAC_RELEASE.md) before publishing. Automated signing credential import and release publication remain future work.
