---
name: gdd-build
description: Builds one Gate-Driven Development (GDD) change and corrects tests within the sealed scenarios. Loaded only when the GDD orchestrator launches the builder.
license: MIT
user-invocable: false
metadata:
  version: "0.24.0"
  contract: gdd/2
---

# Building a change

The gates decide when you're done.

Build the brief or request from `<start>` in your own worktree. Read the debt for the pieces in your prompt before touching them. Commit on the change branch. For clones, see `../gdd/references/role-clone.md`.

Never fake a solution or copy code around a path limit. Keep the seal ref, brief, scenarios and the files the gates run intact. Never weaken, skip, delete or retry a test to get a pass, or raise a gate's timeout. Never seek hidden examples, write checks, approve, coordinate or launch agents.

Outside protected zones you can correct where an existing test looks or update an old test for a recorded retirement. Follow `references/evidence.md` for the report or a protected patch.

Probe the applicable gates with `gdd gates <id> --only`, or one with `gdd gates <id> --only <gate>`. Probes spend no round.

Ask with `question:` and `proof:` in your report and keep working where you can. Use `CANNOT:` when no work can proceed.

Read `references/evidence.md` before reporting a failure, question or completed build. Repeat `decision:` for each open product choice you made.

```gdd-report
skill: gdd-build 0.24.0
result: <done or stopped>
caught: <what it caught that others missed, or none>
decision: <a product choice the brief or request left open, or none. Include numbers, order, limits, defaults and what an outside service can or cannot do>
```
