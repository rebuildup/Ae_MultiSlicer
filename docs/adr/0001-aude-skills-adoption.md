# ADR-0001: aude-skills v0.21.0 採用と project-init からの移行

- Status: Accepted
- Date: 2027-01-01（基盤PR #2 の移行コミット時点）
- Related: ADR-0002（skill選定）, ADR-0003（検証計画）, Issue #1

## 決定

開発基盤の Agent Skills 供給源を **rebuildup/aude-skills tag v0.21.0**
（commit `1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`）に固定して採用する。

## 背景・経緯

- 旧PR #2（branch `1`）は `rebuildup/project-init@release-0-3-0`
  （`57fb4a2e5abe6f52e4fd9cb2cb88234496e47d4b`）由来の governance ファイルと、
  ref固定なしの `skills-lock.json`（19件）を導入していた。
- **project-init は同一 repository の旧称**である（rename により現在は
  aude-skills）。したがって本移行は供給元交換ではなく、同一 repo の
  新正式版（v0.21.0）への追従と、ref固定の導入である。
- 旧PR #4（branch `3`）は #2 の重複として CLOSED 済み。再開しない。
  旧差分は branch `1` のコミット履歴にそのまま残る（差分保全）。

## 採用した版と証跡

- tag: `v0.21.0` / commit: `1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`
- 従う文書（同版の実ファイル）: `PROMPT.ja.md`,
  `constitution/CONSTITUTION.md`,
  `organization/profiles/release-driven-solo.md`,
  `skills/skill-selection/SKILL.md`
- うち `constitution/CONSTITUTION.md` と
  `organization/profiles/release-driven-solo.md` は出典（tag/SHA）を冒頭に
  明記して repository 内にコピーした。それ以外は `skills-lock.json` の
  pinned commit 経由で `.agents/skills/` へ復元する（コミットしない）。

## 推移依存

- `skills-lock.json`: 全エントリが commit 参照付きで pin されている。
  `bunx skills install --frozen-lockfile` で新規cloneから実ファイルが
  復元されることを検証をもって確認する（検証結果は PR #2 本文と Issue #1 に証跡）。
- `mise.toml`: `skills-bootstrap`（frozen install）/ `skills-update` /
  `skills-list` を整備。更新は skill-selection の判断を経て pin を更新する。
- 旧 project-init エントリ（ref固定なし12件）は lock から除去した。
  除去した12件（旧lock 19 entry のうち非採用）:
  `agent-delivery-estimation`, `design-refinement`, `herdr-runtime`,
  `interaction-discipline`, `linear-release-control`,
  `parallel-orchestration`, `policy-evaluation`, `sandbox-runtime`,
  `secrets-management`, `security-audit`, `security-maintenance`,
  `worktree-workflow`。
  うち11件は v0.21.0 カタログにも存在するが選定対象外（ADR-0002 の見送り表参照）。
  `linear-release-control` は **v0.21.0 カタログに存在しない**
  （`skills/` 配下に同名ディレクトリなしを commit `1f0a4c5` で確認済み）。
  旧版の選定は `release-0-3-0` 時点のものとして PR #2 の履歴に残る。
- `docs/spec/render-core-contract.md` は Issue #4/#6（コアPR）で作成する
  （AMS は Issue #6）。基盤PRでは作成しない。
- 外部依存として `rebuildup/writing-skills` の `writing-discipline`
  （commit pin 付き）を追加導入する。

## release ブランチ名の根拠（本ADRで確定）

- 現行 version: PiPL `AE_Effect_Version 524289 /* 1.0.0 */`
  （`MultiSlicerPiPL.r`）、ヘッダ `MAJOR_VERSION 1 / MINOR_VERSION 0 /
  BUG_VERSION 0`（`MultiSlicer.h`）。CHANGELOG なし。
- 次 version を minor bump の **1.1.0** とし、release ブランチは
  **`release-1-1-0`** とする（基準SHA `c5bf994` = master HEAD から作成済み）。
- 本基盤PR（ticket PR）では version bump を行わない。PiPL/ヘッダの
  version 表記は後続リリースPRで 1.1.0 へ更新する。

## 従来資産の取り扱い

- 旧PR #2 の「governance を repository-local に置く」設計意図は継承し、
  中身を v0.21.0 に更新した。
- 旧PR #5（branch `chore/macos-aesdk-template`）の差分は現行HEADと照合し、
  再現可能な修正のみ独立コミットとして branch `1` へ折り込む
  （詳細は ADR-0003 および PR #2 本文）。PR #5 は superseded として残す。
