---
name: rdd
description: "Use for review of non-trivial changes: frozen candidate, read-only risk assessment, scoped lenses, one bounded correction, validation and exact acknowledgement. Nix RDD workflow."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Receipt-Driven Development (RDD)

RDD is Nix's deterministic review transaction. The model may reason, but only persisted evidence and Nix state decide the next step. Delivery stays human-owned.

## When to use

Use RDD before calling a non-trivial change ready, after implementation and normalization, and before reporting completion. A small, understood change with no high-risk item may skip a heavy review and rely on focused checks plus its Risk line; state that choice explicitly. Use Judgment Day for a separate blind dual review when the human asks for it.

## Transaction contract

1. **Start and freeze** one candidate identity before review:
   - `nix-ai review:start --title="<title>" --root=. --yes`
   - `nix-ai review:freeze --id=<id> --lineage=<lineage> --revision=<revision> --target=<target> --root=. --yes`
   A transaction freezes once. Any new content needs a new transaction; never move the frozen target.
2. **Assess risk** read-only: choose `passive`, `medium` or `high`, name items 1-6 that apply and give the reason. Select only pertinent lenses: `risk`, `resilience`, `readability`, `reliability`.
   - `nix-ai review:assess --id=<id> --tier=high --items=3 --reason="public CLI contract" --lenses=risk,readability --root=. --yes`
3. **Record findings** with evidence: severity (`blocker`, `critical`, `warning`, `suggestion`), lens, exact location, claim and evidence class. Pre-existing or base-only findings are recorded with `--pre-existing` as follow-ups, never as blockers for this candidate.
   - `nix-ai review:finding --id=<id> --severity=critical --lens=risk --location=path:line --claim="<impact>" --root=. --yes`
4. **One bounded correction**: only candidate-caused blocking findings start a correction; it is allowed once.
   - `nix-ai review:correct --id=<id> --summary="<what fixes the blockers>" --root=. --yes`
5. **Validate**: record evidence for each corrected finding (`--verified=yes|no`). A failed validation reopens it; after the bounded correction the transaction becomes `needs-decision`, never a silent loop.
6. **Acknowledge exactly once** when state is ready:
   - `nix-ai review:ack --id=<id> --root=. --yes`
   This burns the transaction authority and prints the acknowledgement hash.

Check state with `nix-ai review:status --id=<id> [--json]`; `nix-ai review:list --root=.` lists records. Records live under the Nix home project state in `reviews/`.

## Rules

- Reviewers are read-only; they report, they do not fix.
- Warnings and suggestions never block. Unknown or insufficient causality escalates to the human as one decision, not another loop.
- Native review/test commands and repository delivery gates remain additional evidence; RDD never authorizes commit, push, PR or release. A Phoenix board `done`, merge or Parallel worktree is not RDD authority.
- Unknown, stale or missing proof becomes `needs-decision`; say what is missing.
