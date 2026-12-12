# Future downloadable Mac app: maintainer guide

Status: release preparation added; **not built, signed, notarized, or hardware-validated through this release path yet**. There is no public signed installer today. Ordinary users should follow the [local setup guide](../README.md).

The intended public distribution is a signed, Apple-notarized DMG hosted on GitHub Releases. App Store submission is not required. This guide concerns maintainers; users do not need Apple Developer accounts.

## One-time account setup

1. Enroll in the [Apple Developer Program](https://developer.apple.com/help/account/membership/program-enrollment/) and wait for activation. Choose the correct individual or organization identity for the publisher.
2. Create a [Developer ID Application certificate](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/). Install the certificate and matching private key in the release Mac's keychain.
3. Find the exact signing identity with `security find-identity -v -p codesigning`.
4. Create an Apple app-specific password for notarization. This release script uses the Apple ID authentication option documented by [Tauri](https://v2.tauri.app/distribute/sign/macos/).
5. Supply these environment variables through your local secret-management setup. Do not commit credentials or paste them into issues:

   | Variable | Value |
   | --- | --- |
   | `APPLE_SIGNING_IDENTITY` | Full `Developer ID Application: … (TEAMID)` identity from Keychain |
   | `APPLE_ID` | Apple account email |
   | `APPLE_PASSWORD` | App-specific password, not the regular Apple account password |
   | `APPLE_TEAM_ID` | Developer team ID |

The first release path assumes the certificate is installed in the local keychain. Automated certificate import and GitHub release publication are future work. The existing GitHub Actions workflow produces development preview artifacts only.

## Prepare a release candidate

These commands **build software** and contact Apple's notarization service. Run them only when intentionally preparing a release, not during an active hardware test on the same Mac.

1. Review the source revision and complete the relevant tests. Keep package versions and `src-tauri/tauri.conf.json` version aligned for a new release.
2. Use native Node and Rust tools on the target architecture. Prepare Apple Silicon and Intel candidates separately. Do not use a Rosetta terminal or a cross-compilation target for this script; the native helper must match the app architecture.
3. Install the locked dependencies and invoke the release command:

   ```sh
   npm ci
   npm run release:mac
   ```

The command rejects missing signing/notarization settings before building. It uses an isolated directory under `src-tauri/target/distribution/`, enables hardened runtime, and lets Tauri sign and notarize the app and bundled native helper. It checks the app signature, helper signature, notarization ticket, and Gatekeeper assessment. It then signs, submits, and staples the DMG, checks it, and writes `SHA256SUMS.txt` next to it.

It does not launch the app, install it, create a GitHub Release, or publish any files. If any check fails, treat the output as an incomplete candidate. Do not distribute an earlier intermediate artifact from the failed run. Signing/notarization verifies distribution integrity; it does not establish backup correctness.

## Validate before publication

- Finish any existing export before replacing or launching a different app build.
- Download the exact DMG through a browser on a clean Mac without Node or Rust installed. Confirm normal opening, drag-to-Applications installation, and first launch without security bypasses.
- Test each architecture you intend to advertise, and record the actual macOS, iPhone/iOS, cable, and drive formats tested. The configured minimum macOS 13 is not a claim that all combinations have passed.
- Test phone Trust, discovery, a 10-file export, opening photos/videos, destination selection, filename collisions, and an interrupted noncritical transfer. Preserve originals throughout.
- Confirm the destination is the exact selected folder and inspect the export report. Check that no source photos or unrelated destination files were deleted.

## Publish after validation

Create a versioned GitHub Release for the reviewed source revision. Attach the verified DMGs and their checksums, label processor compatibility clearly, and include setup instructions, tested hardware, and known limitations. Keep an initial release marked as a prerelease while broader hardware testing continues.

Once a public signed release actually exists, update the README to make downloads the primary path. Retain source setup for contributors. Until then, keep the download described as a future update.

Reference: [Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [Tauri macOS signing](https://v2.tauri.app/distribute/sign/macos/).
