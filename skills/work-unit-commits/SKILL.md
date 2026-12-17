---
name: work-unit-commits
description: "Plan commits as reviewable work units. Use when splitting changes, preparing commits/PRs, or keeping behavior, tests and docs together."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Work-Unit Commits

Each commit is one deliverable behavior, fix, migration or documentation unit that a reviewer can understand from its diff and Conventional Commit message.

## Rules

- Commit by work unit, never by file type (`models`, then `services`, then `tests` is wrong).
- Keep behavior, its focused tests and user-visible docs in the same commit.
- Keep unrelated dirty files out; stage exact paths. Never add AI attribution or `Co-Authored-By` trailers.
- Keep each PR reviewable (about 400 authored changed lines) unless the destination explicitly accepts an exception.
- If a feature needs several units, commit in dependency order; a later unit may depend on an earlier commit but not on uncommitted behavior.
- A high-risk item gets its own commit when possible so review can inspect it alone.
- Run the focused check before committing; report exact observed results. Human decisions stop at commit unless push/PR/release was explicitly authorized.

## Checklist

- [ ] One coherent behavior in this commit
- [ ] Tests updated/added for behavior changes
- [ ] Docs/catalogs updated with behavior
- [ ] Conventional message says why/when
- [ ] No secrets, no unrelated dirty files, no attribution trailers
- [ ] Focused verification passed and was observed
