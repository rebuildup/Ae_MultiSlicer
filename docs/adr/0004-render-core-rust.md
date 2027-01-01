# ADR-0004: 描画コアを Rust に移行する（Blood は不採用）

- Status: Accepted
- Date: 2027-01-01
- Related: Issue #6, docs/spec/render-core-contract.md, ADR-0003, ADR-0005

## 決定

MultiSlicer の描画主要処理（分割表生成・セグメント初期化・逆写像・スライス探索・
近傍サンプリング・合成）を **Rust**（`core/render-core` 純粋lib + `core/render-ffi`
C ABI）に移行する。C++ ホスト層は SDK 呼び出し・リソース寿命・パラメータ単位変換・
FrameSetup・no-op 早期終了のみを残す。旧カーネルコードは MultiSlicer.cpp/h から削除し
Rust 側に一元化する（重複実装の防止）。

## 根拠

1. **AE無しでの試験可能性**。Rust core は SDK 型に依存しない純粋関数化により、
   本環境（Linux・SDK無し）で golden 等価試験・契約試験・並行試験・失敗注入試験が
   実行できる（Issue #6 の中心的な受入手段。実際に全て実装し green）。
2. **ビット互換の維持が可能**。旧カーネルの浮動小数演算順序・幅・丸めを1演算単位で
   写像し、glibc の `sinf/cosf/floorf` をそのまま呼ぶことで、旧実装（ref harness,
   旧コードverbatim, -O2）と **byte完全一致** を全深度で実証した
   （`verify/golden/comparison-report.json`: max_abs_err=0, diff_pixels=0, nonfinite=0,
   反復ばらつき=0）。`PF_RAD_PER_DEGREE` が double リテラルであること、RNG の
   32bit折返し演算、`(float)(srcX+0.5f)` の切り捨てなど、位相まで含めて再現している。
3. **安全性**。FFI 境界で catch_unwind・バッファ検査（長さ/stride/整列/別名/overflow）
   を共通骨格（SUPERVISION §5.2）どおりに実装。グローバル可変状態なし・並行実行試験 green。
4. **所有権と解放後アクセス防止**。Rust の借用検査により、カーネルがバッファを
   読み書きする範囲が型レベルで制限される。unsafe は FFI 境界とバッファ検査に局所化し
   SAFETY comment を付した（SUPERVISION §5.2 の要求）。
5. **対象OSでの再現ビルド・配布**。rustup stable のクロスコンパイル（win MSVC /
   mac arm64+x86_64）と staticlib リンク手順を Win/Mac ビルド定義に組み込んだ
   （docs/build-rust-core.md。「レビュー済み・未compile検証」）。

## Blood の不採用（Issue #6 実装契約に基づく記録）

Issue 本文は「Bloodへの置換は、同じカーネルで所有権と解放後アクセス防止の保証、FFI、
対象OSでの再現ビルド・配布、出力と性能を Rust 案と比較し、保証を弱めず採用理由をADRで
示せる場合に限る。**未確認ならRustで進める**」と定める。Blood は本件着手時点で
**未確認**（ドキュメント・入手経路・成熟度・AE プラグインでの実績を確認できず、
比較に必要な「同じカーネル」での実装を立ち上げる検証環境も本環境にはない）であるため、
比較を行わず **不採用** とする。保証比較（所有権・FFI・再現ビルド・出力・性能の5軸）
は実施していないため、この不採用は「未確認ゆえの既定路線」であり、Blood の優劣の
結論ではない。今後 Blood が確認可能になった場合は別ADRで再評価する。

## 妥協と制約（正直な記録）

- **本環境での実SDK compile 不可**（SDK token 失効・ホスト無し）。C++ ホスト層の変更は
  「レビュー済み・未compile検証」。compile 検証は token 更新後の build.yml/verify.yml で行う。
- 32bpp 経路は旧実装に存在しないため「拡張仕様」として本PRで定義した
  （契約 §6.6。整数経路の `+0.5f` 丸めを含まない）。ホストは 32bpp を渡さない。
- `sinf/cosf` はプラットフォーム libm に依存する。同一機同一ライブラリ内では
  旧バイナリと Rust は同一の値を返すが、OS/コンパイラ差（MSVC の intrinsic 化など）は
  実機検証（aexlo/ae-a8n）での確認事項。
- **プラットフォーム横断のbit一致は旧実装の性質として保証外**（横断裁定）。ref harness は
  `-ffp-contract=off` 固定で非縮約の演算列を参照契約とする。FMA縮約は旧カーネル自身の
  浮動小数出力を変化させ得るため、保証対象は同一機・同一ビルド設定の比較（golden /
  aexlo）に限る（契約 §8.4）。
- チャネル順は AE ネイティブ（PF_Pixel 系フィールド順 alpha, red, green, blue）で
  swizzle禁止（横断裁定）。本実装は当初から AE ネイティブ順であり仕様・実装ともに
  変更していない。
