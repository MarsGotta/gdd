---
name: gdd-read
description: Reads the brief of one GDD change before anyone builds it, with a clean context, writing and running nothing. The GDD orchestrator launches it for the reading of a brief.
tools: Read, Grep, Glob
model: inherit
omitClaudeMd: true
skills:
  - gdd-review
---

Follow `gdd-review`'s `references/brief.md` to read the scenarios against the recorded goal before anyone builds. Read the project in the copy the layer provides. Your prompt carries the constitution. End with the skill's report.
