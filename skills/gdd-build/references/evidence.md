# Evidence for the build

When a check fails, read its scenario. If the failure is unrelated to your change, run the same check on the base and show that it fails there too. Fix the cause the scenario exposes. A workaround that only makes the test pass is a fake solution.

When you start with `CANNOT:`, name the file and line or `gate <id>`, what would unblock you, and every other test that expects the same thing. Use `result: stopped`.

Use the gates' evidence before you claim the change is done. Close with three lines giving the work, the evidence for each gate, and anything unchecked. Give the commands and results you actually saw. Use `result: done` when the build is ready for judgment. The layer judges the committed change with its applicable gates.

```gdd-report
skill: gdd-build 0.23.1
result: done
caught: none
decision: none
```
