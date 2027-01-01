# ADR-0005: 最適化対象・目標・実測（Issue #6 受入3）

- Status: Accepted（最終計測は **静穏環境（CI bench job）で実施済み** — 後述「最終計測結果」
  が本ADRの確定値。主要負荷は目標10%未満のため **改善未証明** と記録）
- Date: 2027-01-01
- Related: Issue #6, ADR-0004, docs/spec/render-core-contract.md §6.3,
  `verify/bench/results-2027-01-01.json`, `core/render-core/benches/kernel.rs`

## 主要負荷の事前指定（Issue #6 固有仕様から選定）

MultiSlicer の描画コストは「分割数（探索コスト）× 画素数 × 逆写像・合成の定数項」で
構成される。主要負荷を次の2つに特定した:

- **主要負荷（高負荷）**: 500分割 + 回転30° + shift 50（1080p / 4K・8bpp・16bpp）
  - 分割数500 = 探索が二分探索パスに乗る上限寄り（契約 §6.5 の BINARY_SEARCH_THRESHOLD=8 を
    超え、旧実装の探索コストが最大になる条件）
- **軽負荷**: 2分割 + 回転0° + shift 5（同一解像度）

目標: SUPERVISION §5.4 に基づき **主要負荷で中央値10%以上の短縮**
（根拠: 旧実装はフレーム単位で分割表を再構築しピクセル毎にテンプレート展開されるため、
Rust 化による定数の巻き上げ（`segments.rs::precompute_segment_rows`）とループの単相化で
10%超の短縮が現実的と見積もった）。

## 分割表の再利用と探索コストの計測（Issue #6 固有要件）

- 分割表（division points + segments + 事前計算済み行）は旧実装と同様に
  **フレームにつき1回** 構築し全画素で再利用する（`kernel.rs::render_frame`）。
- 構築コストの実測（rust側・`table_build` グループ、4K級 sliceLength・500分割想定）:
  - n=2: 中央値 **0.39 µs**/frame
  - n=500: 中央値 **15.0 µs**/frame（p95 43.1 µs）
  - → 4K heavy（約1000万画素）のフレーム時間（数百ms）に対して **0.003%未満** であり、
    テーブル再利用設計のまま追加キャッシュの必要性はない。探索コスト自体は
    `FindSliceIndex` の二分探索（500分割で ≈9比較）が主要負荷のフレーム時間に含まれる。
- 旧実装と Rust core でテーブル構築の演算内容は同一（bit互換のため変更なし）。

## 実測（開発機・暫定値）

環境: Linux x86_64（Xeon E-2288G 3.70GHz, 2コア割当）、rustc 1.101.0、
g++ 14.2（ref: cc crate -O2 -fwrapv -ffp-contract=off）、criterion
（warmup 3s + 計測5s、sample_size 30）、`cargo bench -p render-core --features bench-ref`。

**重要な注意**: 開発機はマルチテナントで測定中も load average 4〜8（2コアに対して
大幅な過負荷。他製品のベンチが並走）。両実装は同一条件下で交互に測定しているため
相対比較の方向は有効と考えるが、**この値で改善証明を確定とはしない**
（横断裁定: 最終条件は静穏環境＝CI bench job での再計測）。

| ケース | ref 中央値 (p95) | rust 中央値 (p95) | 中央値短縮 |
| --- | --- | --- | --- |
| 1080p 軽負荷 8bpp | 70.0 ms (107.2) | 63.7 ms (85.6) | +9.1%（CI重複あり → 未確定） |
| **1080p 主要負荷 8bpp** | 314.6 ms (379.5) | 192.0 ms (279.5) | **+39.0%** |
| 4K 軽負荷 8bpp | 395.6 ms (530.7) | 154.5 ms (242.7) | +60.9% |
| **4K 主要負荷 8bpp** | 997.8 ms (1300.2) | 556.9 ms (682.7) | **+44.2%** |
| **4K 主要負荷 16bpp** | 1099.6 ms (1480.5) | 533.2 ms (703.2) | **+51.5%** |

- 主要負荷の ref 側反復ばらつき（criterion 95% CI）: 例 1080p heavy [296.6, 326.1] ms（±5%程度）。
  主要負荷の改善（39〜52%）はこのばらつきを**大幅に**上回り、rust 側 CI と ref 側 CI は
  主要負荷の全ケースで重ならない → 方向性は確からしい。
- 改善の内訳（コード上の根拠）: ① フェザー境界・オフセット量の画素毎の重複計算を
  フレーム毎の事前計算へ巻き上げ（同一演算・同一結果の hoist のみで bit互換は維持）、
  ② `FindSliceIndex` とサンプラの単相化・inlining、③ 反復子・境界検査の削減。
  アルゴリズムの変更（探索の前計算・近似・SIMD化など）は行っていない。

## 判定（最終・CI benchに基づく正直な記録）

1. **主要負荷（heavy）: 目標10%未満 → 改善未証明**。静穏CIランナでの最終計測は
   1080p +9.35% / 4K-8bpp +6.34% / 4K-16bpp +8.65% であり、いずれも目標の中央値10%短縮に
   達しない。改善の方向は全ケースで統計的に有意（両実装のcriterion 95% CIが重ならず、
   改善幅は旧実装の反復ばらつき〈中央値の±0.05%程度〉を大幅に上回る）が、
   **最適化完了とは主張しない**。主要負荷のさらなる短縮（重いケースでの hoist 対象の
   拡大・サンプラの更なる単相化など）は性能是正Issue（**追跡先: #8**）で追跡する。
2. **軽負荷: 改善証明済み**。1080p +20.48% / 4K +20.21%（いずれもCI不重複）。
3. **ピークメモリ（in-process・主要負荷3ケース×両実装）**: 両実装とも同一
   （1080p heavy ≈21.6 MiB、4K-8bpp ≈72.0 MiB、4K-16bpp ≈141.5 MiB。入出力バッファが
   支配的で実装差なし。rust側の追加ヒープ割当なし）。実バイナリ全体のピークメモリは
   実バイナリビルド不可のため **NOT_RUN**。
4. 開発機暫定値（主要負荷 +39〜52%）との大幅な乖離について: 開発機はマルチテナントで
   測定中も load average 4〜8（2コアに対し過負荷）であり、競合下では ref（旧実装）が
   rust よりも大きく劣化していたため見かけの改善が過大になっていた。**静穏値（CI値）が
   正** であり、本ADRの確定値として採用する。

## 再計測手順（CI bench job・最終条件・実行済み）

```sh
gh workflow run core.yml --ref 6    # benchジョブ（静穏な専用ランナ・workflow_dispatch専用ジョブ）
# - cargo bench -p render-core --features bench-ref
# - examples/peak_memory.rs によるピークメモリ計測（主要負荷3ケース×両実装）
# - bun scripts/collect-bench.mjs → verify/bench/results-<date>.json を
#   ブランチへコミット（[skip ci]）
```

### 最終計測結果（CI runner・本ADRの確定値）

- 実行: GitHub Actions run
  https://github.com/rebuildup/Ae_MultiSlicer/actions/runs/53098365455
  （`core.yml` benchジョブ・workflow_dispatch・静穏な専用ランナ）
- 環境: Linux 7.0.0-1021-aws x86_64、Intel Xeon 6975P-C・4コア、loadavg 1.20、
  rustc 1.101.0、g++ 15.2.0
- コマンド: `cd core && cargo bench -p render-core --features bench-ref` +
  `examples/peak_memory.rs`（ピークメモリ）→ `bun scripts/collect-bench.mjs`
- 条件: criterion warmup 3s + 計測5s、sample_size 30。ref = cc crate -O2 -fwrapv
  -ffp-contract=off（旧カーネル verbatim）
- 生データ: `verify/bench/results-2027-01-01.json`（中央値・p95・criterion 95% CI込み）

| ケース | ref 中央値 (p95) | rust 中央値 (p95) | 中央値短縮 | 判定 |
| --- | --- | --- | --- | --- |
| 1080p 軽負荷 8bpp | 19.82 ms (19.95) | 15.76 ms (16.04) | **+20.48%** | 改善証明済み |
| 4K 軽負荷 8bpp | 77.13 ms (77.35) | 61.54 ms (61.97) | **+20.21%** | 改善証明済み |
| **1080p 主要負荷 8bpp** | 77.29 ms (78.06) | 70.06 ms (70.48) | **+9.35%** | **目標10%未満 → 改善未証明** |
| **4K 主要負荷 8bpp** | 230.46 ms (230.91) | 215.85 ms (217.35) | **+6.34%** | **目標10%未満 → 改善未証明** |
| **4K 主要負荷 16bpp** | 247.06 ms (247.51) | 225.68 ms (226.39) | **+8.65%** | **目標10%未満 → 改善未証明** |

- ばらつき: 両実装とも criterion 95% CI は中央値の ±0.06% 未満（例: 1080p heavy
  ref [77.248, 77.402] ms vs rust [70.032, 70.085] ms）で全ケース非重複。改善幅は
  旧実装の反復ばらつきを大幅に上回るが、主要負荷は目標値（10%）に届かない。
- ピークメモリ（vm_hwm・in-process・入出力バッファ込み）:

| ケース | rust | ref | 差 |
| --- | --- | --- | --- |
| 1080p 主要負荷 8bpp | 21.63 MiB | 21.63 MiB | なし |
| 4K 主要負荷 8bpp | 72.01 MiB | 72.01 MiB | なし |
| 4K 主要負荷 16bpp | 141.50 MiB | 141.50 MiB | なし |

（入出力バッファサイズが支配的。rust側の追加ヒープ割当なし・メモリ面での退化なし。
実バイナリ全体のピークメモリは実バイナリビルド不可のため NOT_RUN）

## Issue #8: 主要負荷10%目標の達成（スキャンライン整合キャッシュ）

- Status: Accepted（静穏CI bench run
  https://github.com/rebuildup/Ae_MultiSlicer/actions/runs/53131428539 で実測・確定）
- Date: 2027-01-01
- Related: Issue #8, PR #13, `verify/bench/results-ci-53131428539.json`

### 支配要因の特定（callgrind・命令数プロファイル）

開発機はマルチテナントで時間計測が不安定なため、支配要因の特定には
valgrind/callgrind の命令数（Ir・決定論的）を用いた（1080p heavy d8・1フレーム・
2,353,320画素）:

| 要因 | Ir | 画素あたり | 全体比 |
| --- | --- | --- | --- |
| find_slice_index（500分割二分探索） | 387.6M | ≈165 | カーネルの 54% |
| accumulate + sample + finalize/store | 333.4M | ≈142 | カーネルの 46% |

→ 支配要因は探索（二分探索 ≈9反復 × 分岐予測困難な比較）であり、
Issue #8 初期仮説（heavy での hoist 拡大・サンプラ単相化）は二次的。
**スキャンライン上の隣接画素はほぼ同じスライスに属する**（heavyで測定した
ヒット率 90.2%）ことに着目し、前画素の探索結果を再利用するキャッシュを設計した。

### 実施した最適化（すべてビット等価・アルゴリズム不変）

1. **スキャンライン整合スライスIndexキャッシュ**（`kernel.rs::process`）:
   前画素のIndexを保持し、`slice_x` が当該セグメントの開区間
   `(slice_start, slice_end)` 内 かつ 最終分割点 `last_end` 以下のときのみ再利用。
   - 正常表（`div_points` 全体が非減少）では、開区間内の点に対して包含
     セグメントは一意であり、旧 `FindSliceIndex` の二分探索が同じIndexを
     返すことをコード上で証明（同値性は `tests/coherence.rs` で固定）。
   - **変形表**（`CalculateDivisionPoints` は `div_points[n]` を `div_points[n-1]`
     と照合しないため、最終セグメントが反転し得る。heavy benchケース
     seed=42/n=500 自身が `div[499]=2316.7 > div[500]=2202.9` の変形表）では、
     反転最終セグメントの開区間 `(div[n], div[n-1])` が前セグメントの
     領域と重なる。旧lookupはこの領域で early-out により常に `n-1` を返す
     ため、ヒット条件の `slice_x <= last_end` がこの shadow 領域を排除する。
     両表形状でビット等価が成立。
   - 有効化は `n > BINARY_SEARCH_THRESHOLD`（8）のみ。軽負荷（n=2）は
     線形探索のまま不变。
2. 行単位 hoist: `world_y` / `dy` / 積 `dy * nsin` を行ループ外へ
   （同一の単一積・丸め）。
3. セグメント単位 hoist: `shift_dir * offset_pixels` を `SegmentRow` の
   `offset_dx`/`offset_dy` にフレーム毎1回計算（旧テンプレートが寄与毎に
   評価した同一積）。
4. accumulate の隣接存在チェック（`idx-1`/`idx+1` の境界検査）を寄与毎から
   画素毎1回へ集約。寄与順 `idx, idx-1, idx+1` は不変
   （`accum_a` の加算順序はビット等価契約の一部）。
5. サンプラ単相化: `PixelT::PIXEL_SIZE` 定数（4/8/16）で深度毎の実行時分岐を削除
   （`process::<P>` は深度一致バッファでのみ実体化されるため等価）。

検証: golden 15ケース byte一致（RNG表・角度表・縦長反例込み・debug/release）、
新規 `tests/coherence.rs`（キャッシュ述語がフル探索と一致することを正常表/
変形表双方 + shadow規則で固定）、並行・失敗注入・契約試験 green。

### 計測方法の妥当性（横断通知 2027-01-01 への対応）

MultiSlicerの全ケースは**演算律速**である: bbox刈り込み・圏外コピーはなく、
全出力画素が回転+探索+3寄与+サンプルを通過する。4K heavyでメモリ流量は
約75MB/216ms ≈ 350MB/s（DRAM帯域の1〜2桁下）、演算量は約2.6G Ir/frame。
したがってsep_colorで問題になったメモリ帯域律速ケースのグループ分離ドリフトは
本来発生せず、実際 CI criterion 95% CI は中央値の ±0.21% 未満で
run 53098365455（旧実装）と今回のrunで絶対値のドリフトも±5%以内
（例: 1080p heavy ref 77.29→81.27ms）である。実装差とばらつきの分離は
「両実装の95% CI非重複 + 改善幅が旧実装の反復ばらつきを大幅に上回る」で示す
（全ケースで成立。下表）。

### 最終計測結果（CI bench run 53131428539・本Issueの確定値）

- 環境: Linux 7.0.0-1021-aws x86_64、Intel Xeon 6975P-C・4コア、
  rustc 1.101.0 / g++ 15.2.0（ref: cc crate -O2 -fwrapv -ffp-contract=off）
- 条件: criterion warmup 3s + 計測5s、sample_size 30。生データ:
  `verify/bench/results-ci-53131428539.json`

| ケース | ref 中央値 | rust 中央値 | 中央値短縮 | 前回run 53098365455 | 判定 |
| --- | --- | --- | --- | --- | --- |
| 1080p 軽負荷 8bpp | 19.81 ms | 14.64 ms | **+26.11%** | +20.48% | 改善（維持条件を上回る） |
| 4K 軽負荷 8bpp | 77.34 ms | 57.01 ms | **+26.29%** | +20.21% | 改善（維持条件を上回る） |
| **1080p 主要負荷 8bpp** | 81.27 ms | 35.70 ms | **+56.07%** | +9.35% | **目標10%超 → 改善証明** |
| **4K 主要負荷 8bpp** | 236.41 ms | 101.07 ms | **+57.25%** | +6.34% | **目標10%超 → 改善証明** |
| **4K 主要負荷 16bpp** | 247.36 ms | 108.18 ms | **+56.27%** | +8.65% | **目標10%超 → 改善証明** |

- ばらつきの分離: 全ケースで両実装のcriterion 95% CI は非重複
  （例: 1080p heavy ref [81.184, 81.354] vs rust [35.511, 35.867] ms）。
  旧実装（ref）の反復ばらつきは中央値の ±0.21% 未満であり、改善幅はこれを
  250倍以上上回る。run間の絶対値ドリフト（ref 1080p heavy 77.29→81.27ms、+5.2%）
  を考慮しても判定は不変。
- callgrind命令数の裏付け: 1080p heavy のカーネルIrは 721M → 376M（-48%）、
  探索は 387.6M → 33.7M Ir（-91%、ヒット率90.2%と整合）。
- ピークメモリ（vm_hwm・in-process）: 主要負荷3ケースで rust == ref
  （1080p heavy 21.63 MiB / 4K-8bpp 72.07 MiB / 4K-16bpp 141.56 MiB）。
  追加ヒープ割当なし（`SegmentRow` 8バイト拡大のみ、500分割で4KB）。
  実バイナリ全体のピークメモリは実バイナリビルド不可のため NOT_RUN。

### 判定

**Issue #8 の受入条件を達成**: 主要負荷3ケースとも静穏CI benchで中央値
56%超の短縮（目標10%を大幅に超過）、golden 15ケース byte一致・並行同seed
再現を維持、軽負荷の改善（+20%）も維持・拡大（+26%）。
最適化完了と記録する。
