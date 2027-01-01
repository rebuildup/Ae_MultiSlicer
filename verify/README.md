# verify/ — 検証入口（ADR-0003 の実体）

本ディレクトリは3層検証の入口。実装は後続Issue（#6）が行い、
この基盤PRでは入口の雛形（READMEと空のディレクトリ）のみを整備する。

## 構成

| path | 層 | 状態 |
| --- | --- | --- |
| `golden/` | (a) 局所試験の golden データ（固定入力と期待値・manifest） | 雛形。Issue #6 で ref harness 生成の中身を実装 |
| `aexlo/` | (b) ホスト外ロード・描画比較（potistudio/aexlo, win x64 / mac arm64） | 雛形。Issue #6 で比較ドライバと失敗分類を実装 |
| `ae-a8n/` | (c) 実AE検証（ido-bata/ae-a8n。実ホスト必須） | 雛形。Issue #6 で手順スクリプトを実装 |
| `bench/` | 性能測定結果（criterion, `results-<date>.json`） | 雛形。Issue #6 で測定・保存を実装 |

## 実行可否の現状（ADR-0003 参照）

- 本環境は Linux・AEホスト無しのため (b)(c) は **NOT_RUN**。
- (b) は CI (windows-latest / macos-26 arm64) の workflow_dispatch で実行する
  設計。SDK秘密（`AE_SDK_DOWNLOAD_TOKEN`）が更新されるまで実行不可。
- NOT_RUN を成功扱いしない。実施条件が揃った時点で結果を記録する。
