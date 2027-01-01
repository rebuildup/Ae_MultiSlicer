# verify/aexlo/ — ホスト外ロード・描画比較（層b）

ADR-0003 §b の実体。旧SHA版と候補版のバイナリを **別プロセス** でロードし、
同一入力を描画して差分比較する（SUPERVISION §5.5、Issue #6 受入2）。

## 状態: NOT_RUN（成功扱いしない）

- aexlo（potistudio/aexlo）は Windows x64 / macOS arm64 専用。本環境は Linux x86_64。
- CIでのビルドには AE SDK 25.6 が必要で、secret `AE_SDK_DOWNLOAD_TOKEN` が失効中。
- 実行は `.github/workflows/verify.yml` の **workflow_dispatch**（win + mac matrix）のみ。

## 構成

| path | 役割 |
| --- | --- |
| `compare/` | 比較ドライバ（Rust, aexlo crate 使用。core workspace には **含めない** — win/mac 専用かつ実行がworkflow_dispatch限定のため） |
| `compare/src/cases.rs` | 比較ケース行列（golden の固定入力条件に対応: 固定/別seed・最少/多数分割・回転・負の移動・部分Width・透過・8/16bpp） |
| `compare/src/main.rs` | `render`（子モード: 1バイナリ・1ケースを1プロセスで描画しraw dump）と `compare`（親モード: 旧/候補を別プロセス起動・ウォッチドッグ・byte比較・レポート） |

## 失敗分類（ADR-0003）

| 分類 | 意味 | 検出箇所 |
| --- | --- | --- |
| `LOAD_FAILURE` | プラグインのロード/登録失敗 | 子モード load |
| `UNIMPLEMENTED_SUITE` | aexlo が未実装の suite を旧/候補が要求 | 子モード render_frame エラー |
| `STUB_MISSING` | suite は在るが host stub が不足 | 子モード read_output エラー |
| `TIMEOUT` | プロセスウォッチドッグ（120s）超過 | 親モード |
| `PIXEL_MISMATCH` | 出力ダンプの byte 不一致 | 親モード比較 |
| `CHILD_FAILURE` | 子が分類不能のまま異常終了 | 親モード |

レポート: `aexlo-compare-report.json`（ケース毎 status + detail、failed 数）。
PR の証跡にはこのレポートを添付する。

## 実行手順（SDK token 更新後・実機/CI）

```sh
# 1) 旧バイナリと候補バイナリを用意
#    旧 = 比較元SHA (c5bf994) のビルド、候補 = 本PR head のビルド
#    （verify.yml が win/mac で両者をビルドする）
# 2) ドライバ実行
cd verify/aexlo/compare
cargo run --release -- aexlo_compare compare \
  --old /path/to/old/MultiSlicer.aex \
  --new /path/to/new/MultiSlicer.aex \
  --out aexlo-compare-report.json
```

## 注意

- aexlo は under heavy development。初回実行時に Cargo.toml の `aexlo` ピンを
  当時の版に合わせ、API 差分があれば本ドライバを追従させる（小さく保っているのはそのため）。
- 本ドライバは **レビュー済み・未compile検証**（Linux では aexlo がビルド不能）。
  verify.yml の初回 workflow_dispatch 実行時に compile 検証が行われる。
- AE 実機との差（aexlo のエミレーション差）は層c（ae-a8n）で切分ける。
  aexlo 比較で OK でも実AE検証を代替しない。
