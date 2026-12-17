# RDD Review Transactions and Judgment Day

Nix owns two deterministic review contracts. Models supply findings and evidence, but persisted records and Nix state decide the next step. Delivery remains human-owned.

## RDD review transaction

Records live under `<nix-home>/projects/<project-key>/reviews/<id>.json`.

| Command | Effect |
|---------|--------|
| `nix-ai review:start --title="..." --root=. --yes` | Creates a transaction in `working` state with next `freeze-candidate`. |
| `nix-ai review:freeze --id=<id> --lineage=<l> --revision=<r> --target=<t> --root=. --yes` | Freezes one candidate identity; freezing twice is refused. |
| `nix-ai review:assess --id=<id> --tier=passive\|medium\|high [--items=1,2] [--lenses=risk,resilience,readability,reliability] [--reason="..."] --root=. --yes` | Records read-only risk assessment. High defaults to all four lenses; medium to risk+reliability; passive none. |
| `nix-ai review:finding --id=<id> --severity=blocker\|critical\|warning\|suggestion --lens=<lens> --location=<path:line> --claim="..." [--evidence-class=...] [--pre-existing] --root=. --yes` | Adds a finding `F1`, `F2`, ...; pre-existing findings never block candidate acknowledgement. |
| `nix-ai review:correct --id=<id> --summary="..." --root=. --yes` | Starts the single bounded correction; candidate-caused open blocking findings move to pending validation. |
| `nix-ai review:validate --id=<id> --finding=F1 --verified=yes\|no --evidence="..." --root=. --yes` | Marks a finding verified or reopens it. Reopening after the correction becomes `needs-decision`. |
| `nix-ai review:ack --id=<id> --root=. --yes` | Acknowledges a `ready` transaction once and prints a 64-hex acknowledgement hash; subsequent mutations are refused. |
| `nix-ai review:status --id=<id> [--json]` | Shows derived state, next step, findings and token. |
| `nix-ai review:list --root=. [--json]` | Lists project transactions. |

Deterministic next steps: `freeze-candidate` → `assess-risk` → `apply-correction` when open blocking findings exist → `validate-correction` → `acknowledge` → `complete`. Exhausted correction budget with unresolved blockers is `needs-decision`. Warnings/suggestions never block.

## Judgment Day

Records live under `<nix-home>/projects/<project-key>/judgment-day/<id>.json`.

| Command | Effect |
|---------|--------|
| `nix-ai judgment:start --title="..." --root=. --yes` | Creates round 1 in `collecting`. |
| `nix-ai judgment:record --id=<id> --judge=a\|b --findings-json='[...]' --root=. --yes` | Records one judge's blind report (`severity`, `location`, `claim`, optional `evidenceClass`). Use `--clean` for no findings. Each judge reports once per round. |
| `nix-ai judgment:fix --id=<id> --summary="..." --root=. --yes` | Only in `awaiting-fix`; increments fix rounds (max 2) and starts the next scoped round in `rejudging`. |
| `nix-ai judgment:rejudge --id=<id> --judge=a\|b --resolutions-json='[{"id":"JD-A-001","outcome":"verified\|corroborated\|regression"}]' --root=. --yes` | Each judge resolves every outstanding severe finding from earlier rounds. Both judges must verify for closure. |
| `nix-ai judgment:status --id=<id> [--json]` | Shows round, findings, resolutions and status. |
| `nix-ai judgment:list --root=. [--json]` | Lists project Judgment Day records. |

If no severe findings appear after both round-1 reports, the record completes. If severe findings survive after two scoped fix/re-judgment rounds, status becomes `needs-decision` and no third round exists.

## Boundaries

- RDD/Judgment Day skills are bundled (`rdd`, `judgment-day`); read-only roles are `review-lens`, `review-refuter`, `review-validator`, `judgment-judge`.
- Reviewers/judges report only where they have evidence; unknown causality escalates once to the human.
- A Phoenix board `done`, merge or worktree never substitutes for a review receipt.
- Records are project-keyed under the Nix home; no model vote decides a state transition.
