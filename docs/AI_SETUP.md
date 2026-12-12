# Optional AI-assisted local setup

AI is optional. The [README](../README.md) is the authoritative setup guide and works without an AI subscription.

A normal chat can explain the instructions. For an assistant to run commands, it must have access to your local Mac and your permission: for example, Codex in a local environment, Claude Code locally, or Grok Build in a local terminal. Availability depends on the product and account. A cloud-only workspace cannot automatically access the phone or external drive plugged into your Mac.

## Copy this prompt

```text
Help me run iPhone External Storage Backup locally on my Mac.
Official repository: https://github.com/BigSwingTempo/iphone-local-backup

Read the repository's current README first. Check whether an official signed
release is available; do not mistake development Actions artifacts for a public
installer. If the signed download is still planned, follow the local source-build
guide and explain the required tools before installing anything.

Check my macOS version and processor. If you can access my local Mac, help me
check prerequisites and set up the repository. Otherwise give short numbered
instructions and distinguish steps I must perform myself. Preserve existing
checkouts and uncommitted changes; do not reset or delete them.

Do not change application code to work around an installation problem. Do not
format drives, overwrite existing backups, delete original photos, or disable
macOS security protections. Never replace or restart an app during a transfer.
Do not upload photos or unredacted export reports.

Once the app is running, help me connect and trust my iPhone. Confirm the exact
external-drive destination folder with me before starting a 10-file test. Explain
how to inspect exported photos/videos and the report before a larger transfer.
```

If setup fails, ask the assistant to explain the first error rather than repeatedly reinstalling tools. Report reproducible problems through the repository's issue tracker, with personal details removed.
