# render-core-contract — MultiSlicer 描画コア共通契約（製品版）

- Status: Accepted（Issue #6 実装PR）
- Date: 2027-01-01
- Related: SUPERVISION.md §5, Issue #6, ADR-0003, ADR-0004, ADR-0005
- 比較元（旧実装）SHA: `c5bf994b6de6f562564037aed00902ef50e51fd7`（master, 着手時再確認）
- 本書は SUPERVISION.md §5「描画コア共通契約」の MultiSlicer 製品版である。
  変更は契約テスト（`core/render-core/tests/contract.rs` + fixtures）で固定する。

## 1. 登録情報（PiPL・PluginDataEntryFunction2 変更不可）

| 項目 | 値 | 出典 |
| --- | --- | --- |
| PiPL 登録名 | `MultiSlicer` | MultiSlicerPiPL.r Name / PF_REGISTER_EFFECT_EXT2 第3引数 |
| Category | `361do_plugins` | MultiSlicerPiPL.r Category / 同第4引数 |
| Match Name | `361do MultiSlicer` | MultiSlicerPiPL.r AE_Effect_Match_Name / 同第3引数 |
| Entry point | `EffectMain`（Win64X86 / MacIntel64 / MacARM64） | MultiSlicerPiPL.r Code* |
| Support URL | `https://github.com/rebuildup/Ae_MultiSlicer` | MultiSlicerPiPL.r / 同第7引数 |
| AE_Effect_Version | `524289`（1.0.0） | MultiSlicerPiPL.r |
| Global OutFlags | `0x06000602` = WIDE_TIME_INPUT \| I_EXPAND_BUFFER \| PIX_INDEPENDENT \| DEEP_COLOR_AWARE \| SEND_UPDATE_PARAMS_UI | MultiSlicerPiPL.r（GlobalSetup と一致確認済） |
| Global OutFlags2 | `0x08000000` = SUPPORTS_THREADED_RENDERING（MFR対応） | MultiSlicerPiPL.r / GlobalSetup |
| PiPL Version | 2, 0 / AE_Effect_Spec_Version = PF_PLUG_IN_VERSION, PF_PLUG_IN_SUBVERS | MultiSlicerPiPL.r |
| プラグイン版 | MAJOR 1 / MINOR 0 / BUG 0 / STAGE DEVELOP / BUILD 1 | MultiSlicer.h |

## 2. パラメータ契約（ParamsSetup 登録順・型・範囲・既定値・disk ID）

`MULTISLICER_NUM_PARAMS = 7`（index 0 は暗黙入力レイヤ）。
順序・disk ID は旧AEPの保存値（disk ID 単位）の互換そのもの。**一切変更しない**。

| index | enum | 表示名 | 型 / macro | valid_min | valid_max | slider_min | slider_max | 既定値 | 精度等 | disk ID |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | MULTISLICER_INPUT | （入力レイヤ） | PF_Param_LAYER（暗黙） | - | - | - | - | - | - | - |
| 1 | MULTISLICER_SHIFT | `Shift`（StrID_Shift_Param_Name） | FLOAT_SLIDERX | -10000 | 10000 | -500 | 500 | 0 | PF_Precision_INTEGER, 表示フラグ 0, param flags 0 | SHIFT_DISK_ID = 1 |
| 2 | MULTISLICER_WIDTH | `Width`（StrID_Width_Param_Name） | FLOAT_SLIDERX | 0 | 100 | 0 | 100 | 100 | PF_Precision_TENTHS, 表示フラグ 0, param flags 0 | WIDTH_DISK_ID = 2 |
| 3 | MULTISLICER_SLICES | `Number of Slices`（StrID_Slices_Param_Name） | SLIDER | 1 | 1000 | 1 | 50 | 10 | - | SLICES_DISK_ID = 3 |
| 4 | MULTISLICER_ANCHOR_POINT | `Anchor Point`（文字列リテラル。STR() 不使用） | POINT | - | - | - | - | x=50, y=50（PF_Fixed = 50<<16） | restrict_bounds = FALSE | ANCHOR_POINT_DISK_ID = 4 |
| 5 | MULTISLICER_ANGLE | `Angle`（StrID_Angle_Param_Name） | ANGLE | 無制限 | 無制限 | - | - | 0（PF_Fixed = 0*65536.0） | - | ANGLE_DISK_ID = 5 |
| 6 | MULTISLICER_SEED | `Seed`（StrID_Seed_Param_Name） | SLIDER | 0 | 10000 | 0 | 500 | 0 | - | SEED_DISK_ID = 6 |

### 2.1 抽出時に判明した不整合（記録のみ・修正は別Issue）

- `MultiSlicer.h` の `MULTISLICER_SLICES_MIN/MAX/DFLT`（2/100/10）と `MULTISLICER_SEED_DFLT`（1234）は
  **ParamsSetup から使用されていない**（実登録値は上表のとおりハードコード）。
  `MULTISLICER_WIDTH_*` は DFLT=100 のみ意味が一致。ヘッダ側の値を正として採用してはならない。
- Render は `numSlices > 1000 || numSlices < 1` を `PF_Err_UNRECOGNIZED_PARAM_TYPE` で拒否し、
  到達不能な `numSlices = MAX(1, numSlices)` が後置される（デッドコード）。

## 3. 対応深度・描画経路

- **ホスト経路の深度は 8bpp と 16bpp のみ**（`PF_OutFlag_DEEP_COLOR_AWARE` のみで
  `PF_OutFlag2_FLOAT_COLOR_AWARE` なし。AE は 32bpc プロジェクトでも 8/16bpp world を渡す）。
  旧実装の判定: `PF_WORLD_IS_DEEP(inputP)` → 16bpp（`Iterate16Suite1`）, 否か → 8bpp（`Iterate8Suite1`）。
- 深度仕様（FFI共通）: 8 = 論理4ch premultiplied u8・16 = 論理4ch premultiplied u16
  （AE 0..32768 スケール）・32 = 論理4ch premultiplied f32。
- **物理メモリ順は AE ネイティブ（swizzle禁止・bit互換）**: `PF_Pixel` /
  `PF_Pixel16` / `PF_PixelFloat` 構造体のフィールド順 = **alpha, red, green, blue**
  （バイト0 = alpha）。ホストは AE バッファポインタをそのまま渡す。
  （横断裁定: SUPERVISION初版の "BGRA" 表記は廃止。深度指定は論理4chのみを規定し、
  物理順は各ホストの AE ネイティブ順に従う。）
- **32bpp は本プラグインの旧実装に存在しない経路**である。共通C ABI（§5）との整合のため
  Rust core・ref harness 拡張インスタンスで実装・試験するが、ホスト層から呼ばれない
  （今後 float 対応する場合は PiPL out_flags 変更 = 破壊的変更となり別Issue）。
  32bpp のアルファ合成仕様は §6.6 に定義（旧整数経路の `+0.5f` 丸めを含まない拡張仕様）。

## 4. FrameSetup（原点・出力範囲の維持・ホスト層に残す）

- `FrameSetup` は変更しない。`shiftAmount = fabsf(shiftRaw) * resolution_scale`（`resolution_scale = MIN(downscale_x, downscale_y)`、`downscale_* = GetDownscaleFactor(downsample_*)`）が
  `NO_EFFECT_THRESHOLD`（0.001f）未満なら拡張しない。
- 拡張時: `expansion = (int)ceilf(shiftAmount * 2.5f) + 5`（上限 `MAX_EXPANSION = 25000`）。
  `out_data->width/height = 入力 + expansion*2`（int オーバーフロー時は拡張スキップ）、
  `out_data->origin.h/v = (short)MIN(expansion, SHRT_MAX)`。
- 描画コアはこの origin を `AcParams.origin_x/y` として受け取り、
  バッファ座標 → レイヤ座標変換（`worldX = x - origin_x`）に用いる。**FrameSetup の原点・出力範囲の意味を一切変更しない。**

## 5. C ABI（render-ffi・共通骨格準拠）

```c
/* depth: 8 / 16 / 32 */
typedef struct AcGeometry { uint32_t width; uint32_t height; size_t row_bytes; } AcGeometry;
typedef struct AcBuffer  { uint8_t *ptr; AcGeometry geom; uint8_t depth; } AcBuffer;

typedef struct AcParams {          /* 製品固有: 単位変換済みの値のみ渡す（変換は§6.1） */
  float   shift_amount;  /* fabsf(raw) * resolution_scale（>= 0） */
  int32_t direction;     /* sign(shiftRaw): +1 / -1 */
  float   width;         /* raw / 100.0f */
  int32_t num_slices;    /* 1..1000（ホストで検証済みの値） */
  float   anchor_x;      /* fixed / 65536.0f を [0, in_w-1] にclamp済み */
  float   anchor_y;      /* fixed / 65536.0f を [0, in_h-1] にclamp済み */
  float   angle_deg;     /* (float)(u.ad.value >> 16): 整数度 */
  int32_t seed;          /* 0..10000 */
  float   origin_x;      /* (float)in_data->output_origin_x */
  float   origin_y;      /* (float)in_data->output_origin_y */
} AcParams;

AcStatus multislicer_render_frame(const AcParams *params, const AcBuffer *input,
                                  AcBuffer *output, AcStatus *err);
```

- 入力と出力は別バッファ（別名検出は `AcStatus_Aliased`）。stride（`row_bytes`）は
  `width * pixel_size` 以上であれば任意（余白は書き換えない）。
- 検査: null / 幅高さ 0 / row_bytes 不足 / 深度不一致 / 整列（16bpp: 2byte, 32bpp: 4byte）/
  別名 / オーバーフロー。panic は `catch_unwind` で捕捉し `AcStatus_Panic`（FFI境界を越えない）。
- グローバル可変状態なし。全公開関数は複数スレッドからの同時呼び出し安全（並行実行試験で検証）。
- ホスト側のステータス→`PF_Err` 写像（AE SDK の PF_Err enum に PF_Err_INTERNAL は存在しないため
  次のとおり定義する）: `Ok → PF_Err_NONE`、
  `NullArgument / InvalidGeometry / BufferTooSmall / Overflow → PF_Err_OUT_OF_MEMORY`、
  `UnsupportedDepth / Misaligned / Aliased / Panic / Internal → PF_Err_INTERNAL_STRUCT_DAMAGED`。

## 6. カーネル数理仕様（旧実装からの抽出・ビット互換）

すべて旧 `MultiSlicer.cpp`（c5bf994）の演算順序・精度をそのまま維持する。
単位変換・SDK呼び出しはホスト層に残し、以下は FFI の後の値を用いる。

### 6.1 ホスト層の単位変換（変更不可）

| パラメータ | 変換 |
| --- | --- |
| shift | `shiftRaw = u.fs_d.value`; `direction = (shiftRaw >= 0) ? 1 : -1`; `shiftAmount = fabsf(shiftRaw) * resolution_scale` |
| width | `u.fs_d.value / 100.0f` |
| slices | `u.sd.value`（1..1000 以外は `PF_Err_UNRECOGNIZED_PARAM_TYPE`） |
| anchor | `x_value / 65536.0f` → `MAX(0, MIN(v, (float)(w-1)))`（y も同様、入力レイヤ寸法で clamp） |
| angle | `u.ad.value >> 16`（PF_Fixed 16.16 の算術シフト = 整数度）; `angleRad = (float)deg * 0.01745329251994329576`（**double リテラル** `PF_RAD_PER_DEGREE`。f32→f64 昇格・f64 積・float へ丸め）; `angleCos = cosf(angleRad)`, `angleSin = sinf(angleRad)` |
| seed | `u.sd.value` |

- `sliceLength = 2.0f * sqrtf((float)(w*w + h*h))`（**レイヤ寸法**。拡張バッファ寸法ではない）
- 早期終了（ホスト側判断・`copy_hq`）: `(shiftAmount < 0.001f && fabsf(width-1.0f) < 0.0001f) || numSlices <= 1`。
  この経路は FFI カーネルを呼ばない（描画コアの対象外）。
- 旧 `SliceContext.pixelSpan` はカーネル未使用のため Rust core では保持しない（契約上の影響なし）。

### 6.2 乱数仕様（整数幅・折返しの明文化）

`GetRandomValue(seed, index)` — 状態を持たない純関数。同一 seed はスレッド・フレームを問わず常に再現。

```
A_long(=int32) hash = ((seed * 1099087) + (index * 2654435761u)) & 0x7FFFFFFF
  ・第1項: int32 の 2の補数折返し乗算（-fwrapv 相当）
  ・第2項: index を uint32 へ変換し uint32 折返し乗算（2654435761 は u32 リテラル）
  ・和は uint32 折返し、0x7FFFFFFF マスクで 31bit 非負へ（ビット幅に依存しない同一結果）
float result = (float)hash / (float)0x7FFFFFFF
result = fabsf(sinf(result * 12.9898f) * 43758.5453f)
result = result - floorf(result)        // [0, 1)
```

呼び出し点（変更不可）:
- `CalculateDivisionPoints`: baseline に `(seed, 12345)`、各分割点 i に `(seed, i*3779+2971)`
- `InitializeSliceSegments`: `dirSeed = (seed*17 + i*31) & 0x7FFF`（index 0）、
  `factorSeed = (seed*23 + i*41) & 0x7FFF`（index 0）
- `randomDir = GetRandomValue(dirSeed,0) > 0.5f ? 1 : -1`、
  `shiftRandomFactor = 0.5f + GetRandomValue(factorSeed,0) * 1.5f`

`sinf/cosf/floorf` はプラットフォーム libm 呼び出しを維持する（旧バイナリとの同一機同一値保証）。
Linux x86_64 で Rust `f32::sin/cos/floor` と C `sinf/cosf/floorf` の bit一致を実証済み
（`ref/` harness と golden で回帰監視）。MSVC など他OSの libm 差は実機検証（aexlo/ae-a8n）の対象。

### 6.3 分割表（CalculateDivisionPoints）

- `divPoints[0] = -sliceLength/2`, `divPoints[n] = sliceLength/2`。
- `baselineOffset = (GetRandomValue(seed,12345) - 0.5f) * sliceLength * 0.1f`、`avgSpacing = sliceLength / numSlices`。
- 初期等間隔 `divPoints[i] = divPoints[0] + i*avgSpacing`（i=1..n-1）。
- ランダムオフセット: `baseRandom = GetRandomValue(seed, i*3779+2971)`。
  `baseRandom < 0.7f` → `randomFactor = 0.2f + (baseRandom/0.7f)*0.7f`（定数畳み込み後の
  旧式のまま）、else → `1.0f + ((baseRandom-0.7f)/0.3f)*0.8f`。
  `divPoints[i] += (randomFactor - 1.0f)*avgSpacing + baselineOffset`。
- 挿入ソート → 最小間隔 `minSpacing = avgSpacing * 0.05f` 強制 →
  `divPoints[n-1] < divPoints[n] - minSpacing` ならActual/target 比率スケール
  （`actualRange <= 0.001f` は等間隔フォールバック `divPoints[0] + i*targetRange/numSlices`）。
- Rust core は同一演算で分割表を構築後、**フレーム内で再利用**（旧実装もフレーム単位で
  1回のみ構築。探索コストの計測は ADR-0005 / bench に記録）。

### 6.4 セグメント初期化（InitializeSliceSegments）

`sliceStart = divPoints[i]`, `sliceEnd = divPoints[i+1]`, `sliceCenter = sliceStart + width*0.5f`、
`halfVisible = MAX(0, (sliceEnd-sliceStart) * width * 0.5f)`、
`visibleStart = sliceCenter - halfVisible`, `visibleEnd = sliceCenter + halfVisible`、
`shiftDirection = sign(shiftRaw) * randomDir`, `shiftRandomFactor = 0.5f + rnd * 1.5f`。

### 6.5 逆写像・合成（ComputeShiftedSourceCoords / ProcessMultiSliceT）

- `worldX = (float)x - origin_x`, `worldY = (float)y - origin_y`（x,y は出力バッファ座標）。
- 回転（逆）: `sliceX = dx*cos - dy*(-sin) + cx`, `sliceY = dx*(-sin) + dy*cos + cy`
  （`dx = worldX - anchor_x`, `dy = worldY - anchor_y`; `RotatePoint(ctx->centerX, ctx->centerY, x, y, angleCos, -angleSin)` と同一）。
- `FindSliceIndex(sliceX)`: 境界外は先頭/末尾スライスへ、線形探索（n<=8）or 二分探索、`numSlices<=0` のみ -1。
- 合成: 主スライス idx と 隣接 idx-1, idx+1 の順で蓄積。
  feather = 0.5f。`coverage = 1.0f` を基本に `visibleStart/End ± feather` の範囲で
  `(sliceX - (visibleStart - feather)) / (2*feather)` によりフェード。
  `coverage <= 0.001f` は寄与なし。
- シフト: `offsetPixels = shiftAmount * shiftRandomFactor * shiftDirection`、
  `srcX = worldX + (-angleSin)*offsetPixels`, `srcY = worldY + angleCos*offsetPixels`。
- サンプリング: 最近傍（`srcX + 0.5f` の切り捨て整数化、レイヤ範囲外は透過 0）。
- 出力: `alpha = CLAMP(accumA + 0.5f, 0, maxC)`（8bpp: maxC=255, 16bpp: maxC=32768）、
  RGB は「不透明ピクセル優先・次に coverage 最大」のスライスのサンプル値をそのまま出す。

### 6.6 32bpp 拡張経路の定義（旧実装に存在しない）

- アルファ合成の本体は §6.5 と同一だが、`alpha = CLAMP(accumA, 0.0f, 1.0f)` とする
  （`+0.5f` は整数チャネルスケールへの最近傍丸めであり float では意味を持たないため含めない）。
- この仕様は旧実装由来ではない「拡張仕様」として本書で定義する。
  ref harness の 32bpp インスタンスもこの仕様に従うようテンプレートの該当行のみを
  改変したコピー（`ref/` に改変箇所を明記）として実装する。
  旧AEP互換の対象外（現行ホストは 32bpp を渡さない §3）。

## 7. 等価性検証（golden）の受理基準

- 8/16bpp: **完全一致（byte単位）**。
- 32bpp: 旧実装が存在しないため、ref harness 拡張インスタンス（決定論的・
  反復ばらつき 0 を確認済み）に対して **完全一致** を受理基準とする。

  差分発生時は max_abs_err / diff_pixels / 非有限値を報告の上、原因を特定するまで受理しない。
- いずれも manifest（`verify/golden/manifest.json`）に sha256(input) / sha256(expected) /
  寸法・stride・origin・baseline_sha・生成コマンドを記録し、`make -C ref golden` で
  bit一致再生成が可能であることを CI（core.yml release test）で確認する。

## 8. 備考

### 8.1 旧実装由来の既知事象（修正禁止・別Issue対象）

- alpha 加算合成は入力 alpha を上回り得る（`accumA` の clamp は maxC のみ）。
- RGB が全寄与ゼロの場合 `(0,0,0,0)` 出力（bestPixel 未選択時）。
- 16bpp の `PF_MAX_CHAN16 = 32768` スケール維持。
- **旧iterate 行範囲の誤り（独立レビュー M-1・既知事象）**: 旧 `Render` は
  `Iterate*Suite1()->iterate(in_data, 0, outputP->width, ...)` と
  **出力の幅を行範囲として**渡していた。`out_h > out_w` の縦長出力では
  幅以上の行が未描画のまま残る。**本候補は全行を描画する（新挙動を正として採用）**。
  goldenの `d8_tall_output` ケースがこの差を反例として固定する:
  `expected.raw` = 全行描画（候補の挙動・byte一致）、`legacy_range.raw` =
  旧挙動の残置状態（幅以上の行が初期値のまま = harnessでは 0x5A センチネル）。
  該当行の旧実装がAEホスト上で何を残すかはAEのバッファ初期化に依存するため、
  期待値の定義は別Issueで行う（**追跡先: Issue番号は監督が後で記入**）。

### 8.2 出力バッファと入力バッファの関係

- 拡張時 出力 > 入力。出力の余白（origin 領域）はカーネルが透明/サンプリング結果で埋める。
  AE 偤は `PF_OutFlag_I_EXPAND_BUFFER` により出力バッファ確保・origin 設定を行う。
- stride 余白（`row_bytes > width * pixel_size`）はカーネルが書き換えない（試験で担保）。

### 8.3 チャネル順とビット互換（横断裁定を受けて確定）

- 深度のチャネル指定は **論理4ch premultiplied**。物理メモリ順は **AE ネイティブ**
  （`PF_Pixel` 系のフィールド順 alpha, red, green, blue）。swizzle禁止・bit互換。
  （SUPERVISION初版の "BGRA" 表記は廃止済み。本実装は当初から AE ネイティブ順で
  あるため仕様・実装ともに変更なし。）

### 8.4 浮動小数契約（FMA縮約）

- ref harness のビルドは **`-ffp-contract=off` 固定**。非縮約の演算列を参照契約とする
  （GCC既定の縮約挙動はプラットフォーム/版で異なり、旧カーネル自身の32bpp出力が
  FMA縮約で変化することが横断実証済み）。
- したがって **プラットフォーム横断のbit一致は旧実装の性質として保証外** である。
  保証対象は「同一機・同一ビルド設定の旧実装 vs Rust core」のbit一致（golden）および
  「同一プラットフォームlibm下での旧バイナリ vs 新バイナリ」（aexlo比較）。
  本PRのLinux環境での全深度byte一致はこの前提の下の証跡である。
