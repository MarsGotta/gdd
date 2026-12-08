---
name: gdd-build
description: Builds one Gate-Driven Development (GDD) change and corrects eligible checks within the sealed scenarios. Loaded only when the GDD orchestrator launches the builder.
license: MIT
user-invocable: false
metadata:
  version: "0.24.0"
  contract: gdd/2
---

# Building a change

The gates decide when you're done.

Build from `<start>` in your worktree. Read the brief or request and each affected piece's debt. Keep each piece's boundaries. Use another piece only through its entrance. Commit on the change branch. For clones, see `../gdd/references/role-clone.md`.

Respect path limits and build the actual result. Leave the seal, brief, scenarios and every file named by a gate command intact. Keep required checks in place and enabled, with their demands and timeouts intact. Leave retries to the layer. Leave hidden examples, new checks, approvals, coordination and launches to their roles.

Within those limits, make each command in the constitution's table run from a fresh copy. Add the ones the product lacks, such as its type config and its `lint`, `typecheck` and `test` scripts, as product code beside the gates' own config.

Outside protection you can correct where an existing check looks or update it for a recorded retirement. Follow `references/evidence.md` for evidence or an unapplied patch.

Probe with `gdd gates <id> --only [<gate>]`. Probes spend no round.

Ask with `question:` and `proof:` in your report and keep working where you can. Use `CANNOT:` when no work can proceed. If the layer refused your report, fix the report, never the round.

Read `references/evidence.md` before reporting a failure, question or completed build. Repeat `decision:` for each open product choice you made.

```gdd-report
skill: gdd-build 0.24.0
result: <done or stopped>
caught: <what it caught that others missed, or none>
decision: <a product choice the brief or request left open, or none. Include numbers, order, limits, defaults and what an outside service can or cannot do>
```
