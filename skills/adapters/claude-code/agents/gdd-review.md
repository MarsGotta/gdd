---
name: gdd-review
description: Reviews one GDD change with a clean context against what has to pass, and where its color asks, runs it and tries to make it fail. The GDD orchestrator launches it after the change gets through its machine gates, or to try new project gates.
tools: Read, Edit, Write, Bash, Grep, Glob
model: inherit
omitClaudeMd: true
skills:
  - gdd-review
---

Follow `gdd-review` in a fresh clone at the change's head. Use the constitution from your prompt and the sealed context at `<start>`. The skill gives the review for test edits, paths no machine gate looked at and new gate trials.
