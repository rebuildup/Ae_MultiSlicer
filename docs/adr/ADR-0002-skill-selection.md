# ADR-0002: Skill 選定（能力→担当表・見送り理由）

- Status: Accepted
- Date: 2027-01-01
- Related: ADR-0001（採用版）, Issue #1

## 決定

aude-skills v0.21.0 から次の 10 skill、および外部
`rebuildup/writing-skills` から 1 skill を導入する。7製品共通選定に従う。

## 能力→担当表

| 能力（使う場面） | 担当 Skill | 手動起動 path |
| --- | --- | --- |
| 命名・構造規約（コード変更前） | code-naming | `.agents/skills/code-naming/SKILL.md` |
| 設計品質・変更影響（コード変更前） | system-quality | `.agents/skills/system-quality/SKILL.md` |
| Issue/PR 運用・証跡記録 | github-delivery | `.agents/skills/github-delivery/SKILL.md` |
| 判断返し・ADR 化 | engineering-decisions | `.agents/skills/engineering-decisions/SKILL.md` |
| 検証設計・受入条件化 | correctness-assurance | `.agents/skills/correctness-assurance/SKILL.md` |
| ticket PR の land 条件確認 | quality-gate | `.agents/skills/quality-gate/SKILL.md` |
| 実行失敗からの復帰 | agent-recovery | `.agents/skills/agent-recovery/SKILL.md` |
| 再現・切り分け・分離記録 | debug-execution | `.agents/skills/debug-execution/SKILL.md` |
| リポジトリ初期案内 | onboarding | `.agents/skills/onboarding/SKILL.md` |
| aude-skills 版確認・選定・更新 | skill-selection | `.agents/skills/skill-selection/SKILL.md` |
| 文章規律（docs/Issue/PR 執筆前） | writing-discipline（外部） | `.agents/skills/writing-discipline/SKILL.md` |

導入コマンド（採用時の実行記録）:

```sh
bunx skills add rebuildup/aude-skills --skill code-naming system-quality \
  github-delivery engineering-decisions correctness-assurance quality-gate \
  agent-recovery debug-execution onboarding skill-selection --gitignore -y
bunx skills add rebuildup/writing-skills --skill writing-discipline --gitignore -y
```

## 見送った skill と理由

v0.21.0 に存在するが本リポジトリでは導入しない（必要になったら
skill-selection の判断で追加する）:

| Skill | 見送り理由 |
| --- | --- |
| agent-delivery-estimation | 見積もり要求は Issue 側に無く、本開発はticket単位の完了判定のため不要 |
| design-refinement | 描画コアの設計は Issue #6 の仕様と §5 契約で固定済み。探索的設計分岐を開かない |
| herdr-runtime / sandbox-runtime | 本環境の runtime 収録 skill。サブエージェント実行基盤は監督側で管理しており、製品repo側で重複導入しない |
| idea-discovery | 要件確定済み（Issue #1/#6）。発散工程を経由しない |
| interaction-discipline / non-interference-execution | 対話・非干渉規律は監督セッションの規約（SUPERVISION.md）で担保。repo側で二重化しない |
| parallel-orchestration | solo開発・単一ticket流れを前提（release-driven-solo）のため並列編成不要 |
| policy-evaluation | 横断policy評価は監督側の役割。repo側はConstitution+ADRで十分 |
| resource-efficiency | 本repoの作業量は局所検証中心で、専用skillの効果が薄い |
| secrets-management / security-audit / security-maintenance | SDK・資格情報をコミットしない規約はSUPERVISION.mdとADR-0003で担保。定常運用する秘密資産は本repoに存在しない |
| supervisor-boundary | 監督役は本開発の外（横断監督セッション）にいるため、repo内routing対象外 |
| worktree-workflow | ticket branch（Issue番号）運用で足りており、worktree並列作業の要求が無い |

## 旧lockから除去した12件（列挙）

旧 project-init 0.3.0 lock（19 entry・ref固定なし）のうち、移行で lock から
除去したのは次の12件（残る旧7件は aude-skills / writing-skills 出典で pin し直した）:

`agent-delivery-estimation`, `design-refinement`, `herdr-runtime`,
`interaction-discipline`, `linear-release-control`, `parallel-orchestration`,
`policy-evaluation`, `sandbox-runtime`, `secrets-management`,
`security-audit`, `security-maintenance`, `worktree-workflow`。

- 前述の見送り表のとおり、`linear-release-control` 以外の11件は
  v0.21.0 カタログに存在するが本リポジトリでは導入しない。
- `linear-release-control` は **v0.21.0 カタログに存在しない**
  （commit `1f0a4c5` の `skills/` に同名ディレクトリなし）。
  旧カタログ由来のため採用候補にならず、見送り表にも掲載しない。
