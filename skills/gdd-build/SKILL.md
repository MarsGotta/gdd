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

Build the brief or request from `<start>` in your own worktree. Commit on the change branch. For clones, see `../gdd/references/role-clone.md`.

Keep the brief, scenarios and gate configuration intact. Outside protected zones, correct where or how a test looks, or update an old test the change makes obsolete. Cite the scenario for each edit and preserve its demands. The layer lists edits to existing or sealed tests and raises the change to at least yellow. In a protected zone, send the checks role a fenced `diff` under `proposes:` before the report with `result: proposed`. Leave the patch unapplied.

Probe one gate with `gdd gates <id> --only <gate>`. It spends no pass. The layer runs the applicable gates to judge the change.

Ask with `question:` and `proof:` in the report. Give the measurement, version, result and steps to repeat it. Keep working where you can.

If blocked, start with `CANNOT:`. Cite `file:line` or `gate <id>` and say what would unblock you. At the third stop over that file or gate, the layer warns. The orchestrator can split, ask, or start clean with `gdd launch <id> build --fresh --why "<reason>"`.

Read `references/evidence.md` when a check fails, you're blocked, or you're about to report. Repeat `decision:` for each open product choice you made.

```gdd-report
skill: gdd-build 0.24.0
result: <done or stopped>
caught: <what it caught that others missed, or none>
decision: <a product choice the brief or request left open, or none. Include numbers, order, limits, defaults and what an outside service can or cannot do>
```
