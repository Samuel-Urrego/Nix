---
name: chained-pr
description: "Use when a change is likely over 400 changed lines or needs stacked/chained PRs. Split oversized work into reviewable slices with explicit dependencies."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Chained Pull Requests

Use when a planned PR may exceed about 400 authored changed lines, when the human asks for stacked/chained PRs, or when a feature naturally has independent review slices.

## Decision

- If the PR is small and focused, keep a single PR.
- If slices can land independently, use stacked PRs to the main branch.
- If the feature must integrate before main, use a feature-branch chain with a draft tracker PR.
- Do not mix chain strategies after the human chooses one. Generated or unavoidable large diffs need an explicit exception.

## Rules

- One deliverable work unit per PR; tests and docs stay with their behavior.
- State start, end, prior dependency, next PR and out-of-scope items in each PR description.
- Every child PR declares its base and dependency diagram; a polluted diff means retarget/rebase, never hide it.
- Verify each slice's focused checks and record observed results.
- Pushing branches, opening PRs and merging remain human-authorized actions.
