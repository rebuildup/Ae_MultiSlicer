# Changelog

All notable changes to the MultiSlicer plugin are documented here.
Format: Keep a Changelog; versioning: PiPL `AE_Effect_Version` (see `MultiSlicerPiPL.r`).

## [1.1.0] - 2027-01-01

1.0.0 (PiPL `524289`) からの次 minor バージョン（監督裁定 2027-01-01:
target version = 現行 PiPL/CHANGELOG version の次 minor）。
本リリースは ticket PR の統合であり、PiPL version bump（`557057` = 1.1.0 develop build 1）は
release PR で実施する。

### Added

- **基盤: aude-skills v0.21.0 への移行**（ticket PR #2, Issue #1）
  - 旧 project-init 0.3.0（旧 PR #2 差分）から `rebuildup/aude-skills` v0.21.0
    （commit `1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`）へ移行。
    skill 11件（aude-skills 10 + writing-skills 1）を commit pin 付きで導入し、
    新規 clone からの復元検証（`bunx skills install --frozen-lockfile`）を実施済み。
  - `AGENTS.md`（dispatcher）・`constitution/`・`organization/profiles/`・`mise.toml`・
    `docs/adr/0001` / `0002`（採否根拠）。
  - 旧 PR #5（macOS AESDK テンプレート）から再現可能な差分
    （`scripts/ae-macos.sh`, `.config/xcodegen.json`, `docs/macos-sdk.md` 等）を折り込み、
    SDK 26.5 要求を入手可能な SDK 25.6 へ整合。PR #5 は superseded。
- **Rust 描画コア刷新**（ticket PR #7, Issue #6）
  - `crates/render-core`（純粋ライブラリ）+ `crates/render-ffi`（C ABI）へ描画カーネルを移植。
    ホスト層（C++/SDK呼出・単位変換）は薄く維持し、旧カーネル（MultiSlicer.cpp 928行）を削減。
  - 旧実装を verbatim 抽出した参照 harness（`ref/`）を基準に、固定入力 15 ケース ×
    深度 8/16/32bpp × 余白 stride × 異原点 × 透過 × 反例（市松・ハードエッジ）の
    golden 等価試験（`verify/golden/`、raw dump + manifest.json）を整備。
    **全ケース byte 完全一致**（max_abs_err=0, diff_pixels=0, nonfinite=0）。
  - 契約試験（パラメータ順序/disk ID/match name/PiPL登録名・深度の固定）・
    property試験・失敗注入試験・並行実行試験を追加。
  - Win（vcxproj MSBuild ターゲット + staticlib リンク）/ Mac（XcodeGen pre-build phase、
    lipo universal）の Rust コア組み込み。
- **検証基盤**（ticket PR #7 / #2）
  - `verify/aexlo/`: 旧版・候補版を別プロセスでロードして同一入力描画を比較する
    aexlo `=0.4.0` ドライバ + `.github/workflows/verify.yml`（workflow_dispatch, win+mac）。
  - `verify/ae-a8n/`: 実AE検証手順（`run-verification.jsx` + 期待結果 docs）。
  - `.github/workflows/core.yml`: SDK 不要の Rust 試験 CI（fmt/clippy/test + bench job）。
  - 詳細は `docs/adr/ADR-0003-verification-plan.md`。

### Changed

- **性能最適化**（ticket PR #13, Issue #8; ADR-0005）
  - スキャンライン整合スライス Index キャッシュ（探索が支配要因 54% と判明。
    ヒット率 90.2%、callgrind: カーネル命令数 721M → 376M (-48%)）。
    すべてビット等価（浮動小数演算の追加/削除/順序変更なし）。
  - 静穏 CI bench（run 53131428539）での最終実測: 主要負荷
    1080p +56.07% / 4K-8bpp +57.25% / 4K-16bpp +56.27%（目標10%超、改善証明）。
    軽負荷 1080p +20.48% / 4K +26.29%。ピークメモリは旧実装と同等（追加割当なし）。

### Fixed (behavior change: intentional)

- **縦長レイヤ（out_h > out_w）の下位行が未描画だった旧実装の欠陥を修正**
  （ticket PR #7 で判明、期待値の正式定義は Issue #9 で追跡）。
  旧実装は iterate の行範囲に幅を渡しており、rows ≥ width が未描画のまま残っていた。
  新実装は全行描画を正とする。旧挙動は golden（`d8_tall_output` + `legacy_range.raw`）で
  反例としてピニング済み（`docs/render-core-contract.md` §8.1）。
  aexlo/ae-a8n 検証時は縦長レイヤケースを含めること。

### Known issues / Not verified

- 実機検証（実ビルド・aexlo 旧新比較・実AE検証）は `AE_SDK_DOWNLOAD_TOKEN` 失効のため
  **NOT_RUN**（Issue #11）。token 更新後に実施。成功扱いはしない。
- macOS で検証スクリプト経由の適用が失敗する既知問題（Issue #10）は未修正。
  実機なしでは再現検証不可。
