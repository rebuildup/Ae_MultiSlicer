# Rust 描画コアのビルドとホストへのリンク（Issue #6）

- Status: Accepted（実装は「レビュー済み・未compile検証」 — 本環境は Linux x86_64・AE SDK無し・
  Windows/macOS ホスト無しのため、MSVC/Xcode での実ビルドは SDK token 更新後のCI/実機で確認する）
- Related: docs/render-core-contract.md §5, ADR-0004, `scripts/build_rust_core.sh`

## 成果物とパス

| ホスト | staticlib | 生成方法 |
| --- | --- | --- |
| Windows (MSVC x64) | `crates/target/release/render_ffi.lib` | `Win/MultiSlicer.vcxproj` の `BuildRustCore` MSBuild ターゲット（`cargo build --release --manifest-path ..\crates\Cargo.toml`）。**Win ARM64 構成は対象外**: PiPL（`MultiSlicerPiPL.r`）に Win ARM64 用の Code entry が存在しないため（`CodeWin64X86` のみ。SUPERVISION §5.6 対応） |
| macOS (arm64 + x86_64) | `crates/target/universal/release/librender_ffi.a` | `.config/xcodegen.json`（XcodeGen 正本）の pre-build phase から `scripts/build_rust_core.sh` 実行（両ターゲットを cargo build し `lipo` で結合） |

どちらのビルド定義も `crates/` が無い場合（`Condition="Exists('..\crates\Cargo.toml')"` /
スクリプト内チェック）に備えているが、`crates/` は本PRで追加済みであり常にビルドされる。

## 必要ツールチェーン

- Rust stable（rustup。CI は `.github/workflows/core.yml` と同一バージョン系列）
- Windows: Visual Studio（MSVC v143）+ AE SDK 25.6（`AE_SDK_ROOT` 配置は docs/macos-sdk.md 参照）
- macOS: Xcode（macos-26 runner 相当）+ AE SDK 25.6

## C++ ホストとの接続

- `MultiSlicer.cpp` は `#include "crates/render-ffi/ac_abi.h"` を使用
  （quotation include はソースファイル位置から解決されるため、追加の include path 設定は不要）。
- リンクは各ビルド定義に追加済み:
  - Win: `AdditionalLibraryDirectories` に `..\crates\target\release`、
    `AdditionalDependencies` に `render_ffi.lib;ws2_32.lib;userenv.lib;bcrypt.lib`
    （MSVC 用 Rust staticlib のリンク依存。実機ビルドでの過不足は token 更新後に修正する）
  - Mac: `OTHER_LDFLAGS` に `$(SRCROOT)/crates/target/universal/release/librender_ffi.a`

## ホスト層の責務（ここに残すもの）

SDK 呼び出し（PF_CHECKOUT、iterate suite、copy_hq、suite handler）、リソース寿命、
パラメータ単位変換（fixed→float、/100、downsample、anchor clamp、angle >> 16）、
FrameSetup による原点・出力範囲の決定、早期終了（no-op）の判断。
ピクセル処理はすべて `multislicer_render_frame`（Rust core）に委譲する。

## 日常のコマンド

```sh
# Rust core 単体（SDK不要・本環境で実行可能）
mise run test:core          # fmt + clippy -D warnings + test (debug/release)

# golden 再生成と再現確認（ref harness）
make -C ref check           # .tmp へ再生成して verify/golden と byte比較

# 静的ライブラリの手動ビルド
scripts/build_rust_core.sh
```
