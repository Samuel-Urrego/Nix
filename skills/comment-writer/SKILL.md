---
name: comment-writer
description: "Use when writing PR comments, review feedback, issue replies, or collaboration updates for another human. Warm, direct, concise, target-context language."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Comment Writer

Write comments that another human can act on quickly.

## Rules

- Lead with the actionable point or decision; do not recap the whole change first.
- Be warm and direct like a thoughtful teammate, not a corporate bot.
- Prefer one to three short paragraphs or a tight bullet list.
- Explain the technical reason when asking for a change. Cite file/line evidence instead of vague preference.
- Focus on the highest-value issue; do not pile on tiny preferences.
- Follow the target context language: Spanish thread -> neutral/professional Spanish by default; English thread -> English. Honor explicit language/tone requests.
- Avoid em dashes; use commas, periods or parentheses.
- Never claim a check ran unless it did; state open blockers honestly.
- No AI attribution, no mention of being a model unless asked.
