# ref/ — 旧実装参照harness（Issue #6）

旧 `MultiSlicer.cpp`（baseline `c5bf994b6de6f562564037aed00902ef50e51fd7`）の
描画カーネルを **改変なしで** compile・実行し、golden（`verify/golden/`）を生成する
参照実装。Rust core はこの出力と bit単位で等価であることを試験される
（`docs/render-core-contract.md` §7）。

## 構成

| ファイル | 役割 |
| --- | --- |
| `extract_kernel.sh` | baseline から旧カーネルを **verbatim 抽出** し、コミット済み抽出物との一致を検証する（`--write` で再生成） |
| `multislicer_kernel.inc` | `MultiSlicer.cpp` lines 41-48 + 202-643 の verbatim 抽出（CLAMP・GetRandomValue・サンプラ・ComputeShiftedSourceCoords・RotatePoint・FindSliceIndex・ProcessMultiSliceT・Iterate8/16Callback・CalculateDivisionPoints・InitializeSliceSegments） |
| `ae_stub/kernel_defs.inc` | `MultiSlicer.h` lines 57-155 の verbatim 抽出（定数・SliceSegment・SliceContext） |
| `ae_stub/sdk_types.h` | AE SDK 型の最小stub（本物ではない。値は公開SDK定義と照合済み） |
| `shim.cpp` | 旧カーネルを共通C ABI（`multislicer_render_frame` と同じ署名の `multislicer_ref_render_frame`）の背後で駆動する。**32bpp 拡張インスタンスを含む（旧実装に存在しない経路・契約§6.6・改変点はファイル内に明記）** |
| `harness.cpp` | 固定入力生成・FrameSetup エミュレーション・ホスト側単位変換のエミュレーション・2回描画による反復ばらつき計測・raw dump + manifest.json 生成 |
| `sha256.{h,cpp}` | manifest 用の最小 SHA-256（FIPS 180-4。harness 専用） |
| `Makefile` | `make -C ref` / `make -C ref golden` / `make -C ref check` |

## コマンド

```sh
make -C ref          # -O2 -fwrapv -ffp-contract=off でビルド
make -C ref golden   # verify/golden/ を再生成（生成は必ずリリース相当ビルドで）
make -C ref check    # .tmp/golden-check へ再生成し verify/golden と byte比較
ref/extract_kernel.sh          # 抽出物が baseline と一致するか検証（CIで実行）
```

決定論フラグ: `-fwrapv`（旧RNGハッシュは符号付き折返しに依存）、
`-ffp-contract=off`（旧ターゲットが使わないFMA収縮を禁止）。

## suite呼び出しの代替箇所（旧 Render() の orchestration を shim が代替した点）

抽出カーネル関数群は **無変更**。旧 `Render()`（c5bf994 lines 648-821）の
AE suite 依存を以下のように stub 置換した（それ以外の数理は同一順序・同一精度）:

| 旧実装の呼び出し | ref での代替 |
| --- | --- |
| `PF_Err` / `AEGP_SuiteHandler suites(in_data->pica_basicP)` | `ae_stub/sdk_types.h` の enum 値（未使用パス） |
| `suites.HandleSuite1()->host_new_handle` / `host_dispose_handle` | `malloc` / `free`（同一サイズ・同一寿命。PF_Handle はポインタのポインタだがカーネルは `segments`/`divPoints` 実体のみ使用） |
| `suites.Iterate8Suite1()/Iterate16Suite1()->iterate` | shim 内の二重ループ（x: 0..out_width, y: 0..out_height、pix_fn に `(x, y, NULL, out_pixel)` を渡す）。**注: 旧実装は第3引数に行範囲として出力の「幅」を渡しており**、縦長出力（out_h > out_w）では幅以上の行が未描画になった（既知の欠陥、契約§8.1参照）。shimは全行を描画する（候補と同一の新挙動）。縦長ケース `d8_tall_output` のみ `legacy_range.raw` として旧挙動の残置状態も dump して固定している（`multislicer_ref_render_frame_rows` で row_limit を指定） |
| `suites.WorldTransformSuite1()->copy_hq`（早期終了経路） | harness/caller 側の責務（カーネル対象外。契約§6.1） |
| FPU context set/restore (`PF_WANTED_SYNTHETIC_RENDER`) | 不要（浮動小数点環境は変更しない） |
| `params[MULTISLICER_*]->u.*`（パラメータ取出し） | `harness.cpp` の `host_convert()` が契約§6.1の単位変換をエミュレートし `AcParams` を構築 |
| `in_data->downsample_x/y` | `Case.resolution_scale` として直接与える |
| `PF_WORLD_IS_DEEP(inputP)` による 8/16 分岐 | `AcBuffer.depth`（8/16/32） |
| `in_data->output_origin_x/y` | `AcParams.origin_x/y`（FrameSetup エミュレーション値） |

## 32bpp 拡張インスタンスについて

旧プラグインは `PF_OutFlag2_FLOAT_COLOR_AWARE` を宣言しないため AE から
32bpp world を受けない（契約§3）。`shim.cpp` の 32bpp インスタンスは
**旧実装由来ではない拡張** であり、verbatim テンプレートからの改変点（αの
`+0.5f` 丸めを除く1点のみ）をファイル内コメント `MOD-1` に明記する。

## 固定入力の生成アルゴリズム（harness.cpp `generate_input`）

golden の入力はダンプごとコミットされるため、再生成は harness のみが行う。

```
state = 1814246741u + case_index * 2654435761u   (uint32 折返し)
各画素 (x,y)（走査順: y優先、x昇順）:
  state = state * 1664525u + 1013904223u        (LCG)
  v = state
  r = v & 0xFF, g = (v>>8)&0xFF, b = (v>>16)&0xFF, a = (v>>24)&0xFF
  ((x^y)&1)==0        → swap(r,b)                 // 高コントラスト市松（座標ズレ検出）
  y%5==2              → a = 0                     // 完全透明行（不透明優先ロジック試験）
  y%5==4              → a >>= 2                   // 半透明行
  x%16<8              → r,g,b 各 ^0xC0            // 垂直ハードエッジ（境界直前/直後検出）
  格納: バイト列 = AE構造体順 (alpha, red, green, blue)
    8bpp  : u8×4
    16bpp : u16×4 = ((c8*32768 + 127)/255)        // 整数演算のみ
    32bpp : f32×4 = (float)c8 * (1/255.0f)
  行余白 (x >= width の stride 分) : 0xA5         // kernel は読まない
出力バッファ全体の初期値: 0x5A                     // kernel は余白を書かない（試験で検証）
```

## ケース一覧（`harness.cpp` `kCases`）

Issue #6 固有条件の網羅（固定seed/別seed・最少/多数分割・回転(±,90°)・負の移動・
縮小(res 0.5)・原点拡張(≠0)/非拡張(=0)・部分Width・透過入力・深度8/16/32・
余白付きstride・anchor clamp 到達）。500分割ケースは境界間隔が画素未満となり
境界直前/一致/直後の照合密度を最大化する。

## rng/angles 表の限界

`reference.bin`（seed 0..100 × index 0..2048）と `angles_ref.bin`（-1080..1080度）は
**隅の値のみを直接照合**する。`CalculateDivisionPoints` が呼ぶ
`i * 3779 + 2971`（i<1000 → 最大 3,779,000 超）や `dirSeed/factorSeed`
（最大 0x7FFF）の全呼び出し点をこの表が直接カバーするわけではない。
これらは golden フレーム試験（全15ケースの byte一致）がパイプラインとして間接的に
保証する。表の範囲拡張は land 後の改善候補として記録する（本PRには含めない）。

## 生成物

- `verify/golden/cases/<case>/{input,expected}.raw` — 生バッファダンプ（余白込み）
- `verify/golden/manifest.json` — 寸法・stride・origin・sha256・パラメータ・
  `iteration_variance`（2回描画の memcmp 差分 = 0 の証跡）
- `verify/golden/rng/reference.bin` — seed 0..100 × index 0..2048 の GetRandomValue 表
- `verify/golden/rng/angles_ref.bin` — -1080..1080 度の (angleRad, cosf, sinf) 表
