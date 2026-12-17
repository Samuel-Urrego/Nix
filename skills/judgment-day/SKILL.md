---
name: judgment-day
description: "Use when the human explicitly requests Judgment Day, blind dual review, adversarial review, or juzgar a change. Two independent blind judges with at most two scoped fix/re-judgment rounds."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Judgment Day

Judgment Day is a deterministic adversarial review separate from ordinary review. It uses two blind judges, never communicates between them before findings are frozen, and allows at most two scoped fix/re-judgment rounds before escalation.

## Procedure

1. **Start** a record:
   `nix-ai judgment:start --title="<change>" --root=. --yes`
2. **Blind discovery (round 1)**: judge A and judge B independently inspect the same target and report concrete findings. Neither sees the other report. Record each report:
   - `nix-ai judgment:record --id=<id> --judge=a --findings-json='[{"severity":"critical","location":"path:line","claim":"<impact>","evidenceClass":"deterministic"}]' --root=. --yes`
   - `nix-ai judgment:record --id=<id> --judge=b --findings-json='...' --root=. --yes`
   - A clean report uses `--clean` instead of `--findings-json`.
   When both are recorded, severe findings make the record `awaiting-fix`; otherwise it is `completed`.
3. **Scoped fix**: only when `--status` is `awaiting-fix`:
   `nix-ai judgment:fix --id=<id> --summary="<surgical fix>" --root=. --yes`
   The record moves to the next round (`rejudging`). Only the supplied severe findings and fix regressions may be addressed; do not add new scope.
4. **Scoped re-judgment**: both judges independently resolve the outstanding severe IDs in the current round:
   `nix-ai judgment:rejudge --id=<id> --judge=a --resolutions-json='[{"id":"JD-A-001","outcome":"verified"}]' --root=. --yes`
   Outcomes are `verified`, `corroborated` or `regression`. Both judges must verify for closure. If something remains after round 2, status becomes `needs-decision`; report the open IDs and stop for the human.
5. Inspect with `nix-ai judgment:status --id=<id> [--json]` and `judgment:list --root=.`. Records live in the Nix home project state under `judgment-day/`.

## Rules

- Judges stay read-only. `jd-fix` work is separate; judges do not edit.
- No third-round loop, no silent clean-up of malformed reports.
- A Phoenix board `done`, merge or worktree never substitutes for Judgment Day closure.
- Judgment Day does not enable or replace RDD; it is requested explicitly.
