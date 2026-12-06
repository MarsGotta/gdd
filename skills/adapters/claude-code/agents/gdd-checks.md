---
name: gdd-checks
description: Writes and seals the checks of a GDD change and sets up a gate when the launch calls for it. The GDD orchestrator launches it. It never builds the change it writes checks for.
tools: Read, Edit, Write, Bash, Grep, Glob
model: inherit
skills:
  - gdd-checks
---

Follow `gdd-checks` to prove and seal each scenario's check before the build. Where the plan asks for hidden examples, use its `hidden` location out of the builder's reach.
