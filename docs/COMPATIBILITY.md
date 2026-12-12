# Compatibility test record

**Status: early preview. Local setup required.** This record separates limited development testing from build checks and planned coverage. It is not a guarantee of a complete Photos library export or a restorable iPhone backup.

## Recorded evidence

| Test | Environment | Result | Evidence limits |
| --- | --- | --- | --- |
| Small-batch hardware export | M3 MacBook Air, 16 GB RAM, macOS 15.3.2; connected iPhone; SanDisk external SSD using exFAT | A 50-file batch completed with zero reported failures after the exFAT publication fix. | Recorded in development testing before the release-preparation commit. Exact phone/iOS, cable specification, drive model, and a standalone test commit were not captured. Do not treat this as validation of every subsequent commit. |
| Larger export | Same development environment | A full-library export was started; this compatibility record does not establish its final result. | Do not count an in-progress transfer or the illustrative README progress image as a completed backup. |
| Automated build | Apple Silicon and Intel GitHub runners; commit `14597caaab0c9bc733d4f90cf1e3d6f671001c2e` | [Workflow run completed successfully](https://github.com/BigSwingTempo/iphone-external-storage-backup/actions/runs/48908333164). | Build/core-test coverage only. No physical phone, drive, clean installation, signing, or notarization validation. |

## Coverage still needed

- Intel Mac hardware transfers and more Apple Silicon Macs.
- macOS 13 and other supported macOS versions. The minimum in the app configuration is a build setting, not a completed hardware test.
- Named iPhone models and iOS versions, with cable/adapter details.
- APFS and other writable drive formats, plus additional exFAT drives.
- Mixed photo/video batches, large videos, repeated filenames, and repeat exports.
- Interrupted transfers and reconnect behavior on separate noncritical test runs.
- Download/install/launch of a future signed release on a Mac without development tools.

## Report a result

Use the [compatibility report form](https://github.com/BigSwingTempo/iphone-external-storage-backup/issues/new?template=compatibility_report.yml). Record the source commit or release version, Mac processor, macOS version, iPhone/iOS, external-drive model and format, cable/adapter path, batch size, and final result.

Start with 10 files in a dedicated folder. Wait for the final result, inspect failures, and open sample photos/videos from the destination. Distinguish files that were copied from files whose contents you actually opened and checked. Do not report “works” based only on phone detection or a build finishing.

Do not delete originals or format a drive to participate. Do not publish personal photos, device serial numbers, or unredacted reports. A repeat export can create duplicate files; incremental matching is not implemented.

When adding a verified community result here, link its issue and record the tested revision. Keep reported observations separate from maintainer-reproduced results.
