# verify/ — 検証入口（ADR-0003 の実体）

本ディレクトリは3層検証の入口。Issue #6 で (a) の中身を実装した。
(b)(c) は入口・ドライバ・手順が整備済みで、実行環境が揃うまで **NOT_RUN**。

## 構成

| path | 層 | 状態 |
| --- | --- | --- |
| `golden/` | (a) 局所試験の golden データ（固定入力と期待値・manifest） | **実装済み**。ref harness（旧カーネルverbatim, -O2）が生成。`make -C ref check` で再生成が byte一致することをCI確認。`comparison-report.json` は Rust core との比較統計（全ケース完全一致・反復ばらつき0） |
| `aexlo/` | (b) ホスト外ロード・描画比較（potistudio/aexlo, win x64 / mac arm64） | **ドライバ実装済み**（`compare/`）。実行は verify.yml の workflow_dispatch。SDK secret 失効中のため **NOT_RUN** |
| `ae-a8n/` | (c) 実AE検証（ido-bata/ae-a8n。実ホスト必須） | **手順スクリプト・期待結果docs実装済み**（`run-verification.jsx` + README）。実ホスト無しのため **NOT_RUN** |
| `bench/` | 性能測定結果（criterion, `results-*.json`） | **実装済み**。criterion 旧vs新比較 + 採集スクリプト |

## 実行可否の現状（ADR-0003 参照）

- 本環境は Linux・AEホスト無しのため (b)(c) は **NOT_RUN**。
- (b) は CI (windows-latest / macos-26 arm64) の workflow_dispatch で実行する設計。
  SDK秘密（`AE_SDK_DOWNLOAD_TOKEN`）が更新されるまで実行不可。
- NOT_RUN を成功扱いしない。実施条件が揃った時点で結果を記録する。

## 各層の入口コマンド

```sh
# (a) golden 再現確認（SDK不要・どこでも実行可）
make -C ref check
cd crates && cargo test --workspace --release   # Rust core vs golden 等価試験

# (a) 性能（criterion 旧vs新）
cd crates && cargo bench -p render-core --features bench-ref

# (b) aexlo 比較（win/mac 専用・verify.yml workflow_dispatch）
cd verify/aexlo/compare && cargo run --release -- aexlo_compare compare --old … --new …

# (c) 実AE検証（実ホスト専用）
# ae-a8n から verify/ae-a8n/run-verification.jsx を実行
```
