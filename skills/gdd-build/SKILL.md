---
name: gdd-build
description: Builds one change through its gates in a Gate-Driven Development (GDD) project, from its brief and its sealed checks. Loaded only by the agent the GDD orchestrator launches to do the work. Not for writing or changing checks, scenarios or the blueprint.
license: MIT
user-invocable: false
metadata:
  version: "0.23.1"
  contract: gdd/2
---

# Building a change

Gates decide when you're done. The checks role writes the scenario tests. Leave orchestration, approval and launching agents to their respective roles.

- Build from the brief (otherwise the request) within its paths. Commit on your branch.
- Use your own worktree inside the project, from `<start>`, later the project's branch tip. If git cannot add it, follow `../gdd/references/role-clone.md`.
- Keep the sealed brief, scenarios and files that govern the project's gates intact. Outside protected zones, you can fix where a test looks or correct an old test a scenario makes obsolete. Cite the scenario that justifies each edit and keep its demands. In a protected zone send the desired patch under `proposes:` in a fenced `diff`, with `result: proposed` in the report block. Leave hidden examples to the checks and review roles.
- Save output, read its tail: `<command> >out 2>&1; echo $?; tail -5 out`. Don't print unchanged files twice. Run every gate with the constitution's command. Read the scenario of a failed check.
- Prove unrelated pre-existing failures on the base.
- When the scenario leaves a decision open, give one `question:` line and a `proof:` line with what you measured, the version, the result and how to repeat it. Keep working on what you can. Stop when you cannot proceed or a check contradicts the brief in a way you cannot correct. Start your last message with `CANNOT:`, why, what would unblock you and every other test that expects the same. Never fake a solution or copy code around a path limit. A fake solution wastes everyone's time.

End with three lines (work, each gate's evidence, anything unchecked), then one filled block. Write `result: done` when finished, `result: stopped` after `CANNOT:`. Give each product choice still in the change one `decision:` line.

```gdd-report
skill: gdd-build 0.23.1
result: <done or stopped>
caught: <what it caught that others missed, or none>
decision: <a product choice the brief or request left open, or none. Include numbers, order, limits, defaults and what an outside service can or cannot do>
```

Example

```gdd-report
skill: gdd-build 0.23.1
result: done
caught: none
decision: New sketches start with a 5 mm grid.
```
