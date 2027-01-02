# AGENTS.md — Ae_MultiSlicer プロジェクト dispatcher

## プロジェクトの目的と境界

- Ae_MultiSlicer は After Effects effect plugin（`361do MultiSlicer`）。対象: Windows + macOS、AE SDK **25.6**。
- 描画コアの Rust 移行・最適化の仕様は Issue #6（別PR）で扱う。基盤PRは product/runtime 挙動を変更しない。
- 旧AEP互換（match name `361do MultiSlicer`、パラメータ ID、disk ID、PiPL登録名、既定値）を一切変更しない。

## 正本（source of truth）

- 正本は GitHub。released state = 既定ブランチ `master`。
- active release branch: `release-1-1-0`（PiPL `AE_Effect_Version 557057 = 1.1.0`・ヘッダ `MAJOR 1 / MINOR 1 / BUG 0`（1.1.0 develop build 1）。旧1.0.0（524289）からの次minor 1.1.0 を targeting。根拠: docs/adr/0001）。
- 作業は Issue / PR で追跡。ticket branch は Issue 番号のみ（例: `1`, `4`, `6`）。ticket PR の向き先は release ブランチ。

## bootstrap

```sh
mise install
mise run skills-bootstrap   # bunx skills install --frozen-lockfile（skills-lock.json から復元）
mise run test:core           # Rust core 試験（crates/ は後続PRで追加される雛形）
```

## 作業開始の流れ

1. Issue 番号の branch を作る → 2. meaningful commit（英語・`<prefix>: <title>`）→ 3. push → 4. PR（本文は日本語・証跡必須）。

一時出力は `.tmp/` 配下のみ。text search は `rg`。（SUPERVISION §3 house rule の転記）

## 実機・GUI 検証の境界

- 実 AE 検証は `verify/ae-a8n/` 経由（ido-bata/ae-a8n）のみ認定。未認定経路・fallback 禁止。
- ホスト外比較は `verify/aexlo/`（potistudio/aexlo。CI win/mac のみで稼働）。
- 本環境（Linux・AE/macOS/Windows ホスト無し）で実行不能な検証は **NOT_RUN** として明示し、成功扱いしない。
- CI の SDK 取得は secret `AE_SDK_DOWNLOAD_TOKEN` が無効化されているため失敗する。SDK 25.6 整合で CI を保ち、入手失敗と compile 失敗を分離して記録する。

## Skill routing（能力ごとの担当表）

| Skill | 使う場面 | 手動起動 path |
| --- | --- | --- |
| skill-selection | aude-skills の版確認・選定・更新 | `.agents/skills/skill-selection/SKILL.md` |
| engineering-decisions | 判断返し・ADR 化の判断 | `.agents/skills/engineering-decisions/SKILL.md` |
| writing-discipline | 文章（docs/Issue/PR）を残す前 | `.agents/skills/writing-discipline/SKILL.md` |
| code-naming + system-quality | コード変更前 | `.agents/skills/code-naming/SKILL.md` / `.agents/skills/system-quality/SKILL.md` |
| correctness-assurance | 検証設計・等価性試験 | `.agents/skills/correctness-assurance/SKILL.md` |
| quality-gate | ticket PR の land 条件確認 | `.agents/skills/quality-gate/SKILL.md` |
| github-delivery | Issue/PR 運用・証跡記録 | `.agents/skills/github-delivery/SKILL.md` |
| agent-recovery | 実行失敗からの復帰 | `.agents/skills/agent-recovery/SKILL.md` |
| debug-execution | 再現・切り分け | `.agents/skills/debug-execution/SKILL.md` |
| onboarding | この repo の最初の案内 | `.agents/skills/onboarding/SKILL.md` |

- トップ契約: `constitution/CONSTITUTION.md` / 現行 operating model: `organization/profiles/release-driven-solo.md`（いずれも aude-skills v0.21.0 出典・冒頭参照）。
