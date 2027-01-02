# macOS SDK 25.6 development

This migration follows [ae-plugin-template](https://github.com/rebuildup/ae-plugin-template).
The generated root-level `MultiSlicer.xcodeproj` is NOT authoritative;
`.config/xcodegen.json` (XcodeGen spec) is the source of truth for build
settings. The legacy hand-maintained `Mac/` Xcode project was removed;
regenerate the project with `mise run generate`.

## Local setup (macOS, Xcode, After Effects 2025)

```sh
# Path must contain Examples/Headers/AE_Effect.h.
printf '%s\n' '/absolute/path/to/AfterEffectsSDK' > .env.local
mise install
mise run sdk-path
mise run build
mise run verify
# Only with After Effects closed and after inspecting the build:
mise run install
```

Build and verification do not modify the After Effects installation.
Installation uses the per-user MediaCore plug-in directory, keeps a backup
of any existing plug-in, and re-signs the copied bundle ad-hoc.
Restart After Effects, apply **MultiSlicer** to a test composition, verify output
and parameter behavior, and record the host version. A successful build or
bundle verification is **not** evidence that the host works.

- `mise run generate`: rebuild the generated Xcode project from `.config/xcodegen.json`.
- `mise run build-release`: build both arm64 and x86_64.
- `mise run verify-release`: inspect the Release bundle.
- `mise run uninstall`: move the installed bundle to a timestamped backup.
- `mise run clean`: delete generated files only.

Keep PiPL match name, registration identifiers and parameter IDs stable.
SDK headers remain external. Developer ID signing and notarization are out of scope.

## SDK version note

SDK 26.5 is not present in the licensed acquisition route
(`rebuildup/my-ae-sdk-storage` release `sdk` ships AfterEffectsSDK_25.6_61
only). This repository therefore builds against SDK 25.6; see
`docs/adr/ADR-0003-verification-plan.md` for the acquisition-vs-compile failure
separation and the stale `AE_SDK_DOWNLOAD_TOKEN` handling.
