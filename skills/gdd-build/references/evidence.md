# Evidence for the build

When a check fails, read its scenario. Fix the cause it exposes. If you suspect a failure was already there, show the base evidence. A comparison gate warns about base-proven failures and records them as debt by piece. New failures still block a blocking gate.

For each correction to an existing check, give `test-edit: <file> | <scenario-id>` and evidence that it still demands what the scenario says after any retirement. The layer raises the change to at least yellow and shows the reviewer each edit. If the change is red or a gate command names the file, leave the patch unapplied and send a fenced `diff` under `proposes:` with `result: proposed` and its measurement in `proof:`. The checks role judges and commits it, also when the person already said yes. Work confined to checks goes to the checks role.

For a question or check edit, give one line in `proof:`: the command you ran and what it showed. On red give one JSON object with `what`, `commit` (the full hash of a commit Git can read), `result`, the repeatable `command` and `output` (the path to the output file you saved). Give the one-line question with the round's normal `result:`. Set `question-scope: goal` or `question-scope: protected` when the person must decide. A lone question spends no round. The answer comes in your next prompt.

When you start with `CANNOT:`, name the file and line or `gate <id>`, what would unblock you, and every other check that expects the same thing. Use `result: stopped`.

Use the gates' evidence before you claim the change is done. Close with three lines giving the work, the evidence for each gate, and anything unchecked. Give the commands and results you actually saw. Use `result: done` when the build is ready for judgment. The layer judges the committed change with its applicable gates.

```gdd-report
skill: gdd-build 0.25.0
result: done
caught: none
decision: none
```
