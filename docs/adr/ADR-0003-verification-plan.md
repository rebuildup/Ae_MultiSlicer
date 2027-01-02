# ADR-0003: 検証計画（局所試験 / aexlo / ae-a8n の入口・対象・失敗分類・NOT_RUN基準）

- Status: Accepted
- Date: 2027-01-01
- Related: ADR-0001, Issue #1（基盤整備）, Issue #6（描画コア実装）

## 決定

検証を「(a) SDK不要の局所試験」「(b) ホスト外ロード・描画比較（aexlo）」
「(c) 実AE検証（ae-a8n）」の3層に分離し、各層の入口・対象・失敗分類を
先に定義する。いずれの層も実行できない項目は **NOT_RUN** と記録し、
成功扱いしない。

## 環境上の確定事実（証跡）

1. 本環境は Linux x86_64。AE・macOS・Windows ホストなし。
   実AE検証（ae-a8n）は実行不可。
2. aexlo（potistudio/aexlo）は win x64 / mac arm64 専用のため本環境では
   稼働不可。CI（windows-latest / macos-26 arm64）で実行する設計。
3. 許諾済みSDK入手経路は `rebuildup/my-ae-sdk-storage` release `sdk`
   （AfterEffectsSDK_25.6_61_{win,mac}.zip）のみ。**SDK 26.5 は入手経路に
   存在しない**。よって SDK 26.5 要求（旧PR #5 の AE 2026 想定）は
   **SDK 25.6 整合で解消**する。
4. CI のSDK取得は secret `AE_SDK_DOWNLOAD_TOKEN` が無効化されており失敗する。
   これは「**SDK入手失敗**」であって「コンパイル失敗」とは別の失敗。
   Ae_Stretch run 53090647126 で両者の分離を確認済み。入手失敗はtoken失効が
   原因で、token更新はuser操作のみ可能。→ 旧PR #5 の指摘していた
   「SDK取得ステップの失敗」は本ADRの (a)(c) 分離と stale secret 手順の
   docs化（docs/macos-sdk.md・.github/workflows/build.yml 維持）で扱う。

## (a) 局所試験（SDK不要・本環境で実行可能）

- 入口: `.github/workflows/core.yml`（ubuntu-latest, Rust stable）および
  `mise run test:core`。
- 対象: `crates/` Rust workspace（Issue #6 で追加）。`cargo fmt --check` /
  `cargo clippy -- -D warnings` / `cargo test --workspace` /
  `cargo test --workspace --release`。
- 現状: `crates/` は未追加のため test:core は「まだ実行対象なし」を返す
  雛形。CI は crates/ 追加後に有効化される設計である旨を workflow 内
  コメントに残す。
- この層で失敗した場合は **コードの失敗**。SDK・ホストの問題ではない。

## (b) aexlo によるホスト外比較（入口のみ整備・実行はCI）

- 入口: `verify/aexlo/`（README に実行設計を記載。ドライバ実装は Issue #6）。
- 対象: 旧SHA版と候補版の .aex/.plugin を別プロセスでロードし、同一入力
  描画の差分比較（win x64 / mac arm64 のみ）。
- 失敗分類: 未実装 suite / stub 不足 / timeout / 描画差分超過 を区別して
  報告する。
- 実行は workflow_dispatch (win+mac matrix)。SDK秘密が更新されるまで
  実行不可 = **NOT_RUN**。

## (c) ae-a8n による実AE検証（入口のみ整備・実行は実機ホスト）

- 入口: `verify/ae-a8n/`（README に手順・ホスト要件・期待結果を記載。
  スクリプト実装は Issue #6）。
- 対象: 実AE上で旧版プロジェクトコピーを開き、値読戻し・パラメータ変更・
  描画・固有条件確認。
- 本環境ではホストが存在しないため **NOT_RUN**。未認定経路
  （実機検証の代替としての静的確認等）は検証として認定しない。

## NOT_RUN 基準

次のいずれかに該当する検証は NOT_RUN と記録する:

1. 必要なホスト（AE / macOS / Windows 実機）が本環境に存在しない。
2. 必要なSDK取得が stale な `AE_SDK_DOWNLOAD_TOKEN` により不可能
   （入手失敗と compile 失敗を分離して記録する）。
3. 実装が後続Issue（#6）に分離されており、入口のみの整備にとどまる。

NOT_RUN は成功とも失敗とも扱わない。実施条件が整った時点で実行し、
結果を差し替える。重い検証は候補凍結後に集約する
（release-driven-solo / aude-skills ADR-0036 準拠）。

## 未解決事項の追跡先

- **macOSでの適用失敗（旧PR #5 の報告）**: `canAddProperty()` は `true` を
  返すにもかかわらず `addProperty()` が `undefined` を返しエフェクトが適用
  されない。本環境ではAEホストが無いため再現不可。**未解決**として
  Issue #1 に追跡先を記録し、描画コア変更（Issue #6）とは別の調査として
  継続する。修復は本基盤PRのスコープ外。
- SDK秘密の更新手順: user操作が必要。更新後、build.yml（維持）が
  SDK 25.6 を取得して compile 検証を実施する。

## runner 移行記録（macos-14 → macos-26）

- GitHub Actions の `macos-14` runner label は **2026-11-02 に retire 済み**。
  `build.yml` は `macos-26`（arm64）+ Xcode **26.6** pin に移行済み
  （移行commit: `d53ff43b5098e4f340f5dea6b03adc4507df47bc`）。
- 情報源（2027-01-01 確認）:
  - https://github.com/actions/runner-images/issues/13518
  - https://github.com/actions/runner-images/issues/15456
- 本ADR・AGENTS.md・verify/README.md の runner 表記も `macos-26` に統一した。
