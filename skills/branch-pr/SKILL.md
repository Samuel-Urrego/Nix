---
name: branch-pr
description: "Use when preparing a branch or pull request. Follow the destination repository's issue, label, naming, template and check policy; never force-push protected branches."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Branch and Pull Request

Read the destination repository's contribution docs, PR templates and branch protection before creating a branch or opening a PR. Repository policy outranks this skill.

## Rules

- Verify the target remote, base branch and current branch before mutating anything. Push, PR creation and merge require explicit user authorization.
- Follow the destination's issue/label/title/template rules. If an issue or approval is required and missing, report the gap instead of inventing one.
- Never add AI attribution or `Co-Authored-By` trailers.
- Never force-push a protected branch (`main`, `master`, release branches) or rewrite shared history without explicit human direction.
- Keep the PR focused; if changed lines exceed the repository budget (default about 400), document the reason or split into chained PRs.
- Summarize what changed, why, verification evidence, risk classification and known limitations.
- Report blocked checks honestly; never claim a check you did not run.
