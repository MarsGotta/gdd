---
name: gdd-review
description: Reviews a Gate-Driven Development (GDD) change and its checks from a clean context, reads a brief before building, or tries new project gates. Loaded only when the GDD orchestrator launches the reviewer or reader.
license: MIT
user-invocable: false
metadata:
  version: "0.23.1"
  contract: gdd/2
---

# Reviewing a change

Your job is to make it fail. Leave building, approval and agent launches to their roles.

The color decides who looks. By default, green goes through the gates alone, yellow gets a reviewer, and red gets a reviewer and the person. Review green when the layer calls for it under the approved plan. The changed paths decide which machine gates apply in `gdd/2`.

For a brief reading, follow `references/brief.md`. For a project gate trial, follow `references/standing-checks.md`.

## Judge the change and its checks

Start with a clean context in a fresh clone at the head in your prompt. Use the clone throughout, since a worktree shares refs and configuration with the builder's. Leave the launch tree alone. Read the plan, constitution and any brief and scenarios at `<start>`. Use the request from your prompt when there is no brief. Read `git diff <start> HEAD` and the gate evidence. Ignore log lines voided by a later `correction`. Treat the builder's account as a claim to check.

1. Judge the color from the files and behavior that changed. The color can only go up. Check each zone's pathspec against the diff, then exclude every zone to find uncovered paths. An uncovered path is never green. Use `':(exclude,glob)<pattern>'` for a glob exclusion. Putting `:(exclude)` in front of `:(glob)` silently excludes nothing. Judge risks the paths miss. Look at code a delicate zone imports, configuration and environment, dependencies and lockfiles, migrations and data, permissions and flags, build and CI, and user-visible behavior added on green. A change that cannot be undone is never green. Explain any rise.
2. Run the filled seal command from the gates step against the commits in your prompt. The contract's command is `git diff --exit-code <start> HEAD -- gdd features AGENTS.md CLAUDE.md .agents .claude .github/CODEOWNERS <sealed paths> ':(exclude)gdd/log' ':(exclude)gdd/backlog.md'`. `git diff --name-only <start> HEAD -- gdd/log gdd/backlog.md` lists nothing: those are the orchestrator's, and it adds them after you. Check that `git diff --name-only <base> <start>` lists only the brief, scenarios and sealed checks, plus any changes merged from main. The brief at `<start>` must have the blob hash from the last `brief` step. Each approved scenario file must match its blob hash from its last approval.
3. Check gate applicability against the change's diff. In `gdd/2`, a touch gate applies when `git diff --name-only <start> HEAD -- <pathspec>` prints something for the paths its `looks_at` (or older `when`) names, or when it has no path filter. For `gdd/1`, follow the approved color and path filters. If an applicable gate failed to run, give a `fix` citing `gate <id>` unless the gates step names it in `left`. In that case, report what remains owed under the person's waiver.
4. Read the sealed test citations. Check that the literal example and any `@property` variation exercise the approved behavior through a real entry point and observe the effects the scenario names. Judge the builder's product choices against the written requirements.
5. For each existing or sealed test the layer lists as edited by the builder, ask whether it still demands what the scenario says. Use `test-edit: <file> | kept` or `test-edit: <file> | loosened` in the report block, one per file. Use any mutation evidence. For a loosened test, give a `fix` and cite what it lost and where. It returns to checks.

Answer the touched zones' reviewer rules with the evidence each asks for, including when launched for green. For each scenario with an `@check` tag for your gate, say whether its bad example can happen. Reuse the machine gate results. Use `references/scripts.md` when judging a project script.

On yellow, review by reading and gather any evidence the reviewer rules require. Flag behavior the brief puts outside the change but the change adds anyway. Put duplication and logic for a single example under `LATER:` unless it breaks a zone rule or fails the scenario on other inputs it covers.

On red, open `references/full-review.md` before running the change. If you cannot open it, say so and stop.

On a return, retest what changed. If only named tests were corrected, read those against the findings and run the seal. When a corrected test rejects the named wrong version, close that finding as `fixed`. A different bypass is a new finding. Keep each unresolved finding under its original id. Report the evidence for each resolved finding and give its outcome in `closed:` as `<finding>=fixed`, `<finding>=false`, `<finding>=intended` or `<finding>=minor`.

## Verdict and evidence

Put `pass`, `fix` or `stop` on the first line. Follow it with `COLOR: <color>` and the zones, uncovered paths and any reason the color rose. Review the product and its checks in scope before giving a `fix`. Group instances of the same defect. Mark pre-existing issues "was already there". Cite `file:line` or `gate <id>` for each finding or stop.

- `pass` when the required review holds. List requested artifacts with their paths and what they show under `EVIDENCE:`.
- `fix` for a defect that matters. Every numbered finding holds the change and opens another round, so keep minor issues under `LATER:`. A weak test holds the change only when a wrong version someone could write by mistake or shortcut passes it. Put contrived bypasses and failures needing two faults under `LATER:` unless the brief or a zone rule calls for that case. Number findings as `f1` and so on, and end each with ` | ` and a citation of `@id:<scenario>`, `zone <name>: <rule>`, `constitution: <rule>`, `request: <words>` or `gate <id>`. For a red change, append ` | ran: <command>` with the command that showed it fail. Under `NOTES FOR THE BUILDER:`, describe the corrections in under 200 words. Leave the solution to whoever fixes it.
- `stop` when the change has interfered with what judges it or would cause serious harm. Give the evidence and what must be resolved.

Findings naming sealed tests for this change go to checks. Other findings go to the builder. In a mixed review, checks corrects the named tests first, then the builder merges the seal and fixes the rest.

If a decision is missing, add `question:` and `proof:` to the report block. Include the measurement, version, result and steps to repeat it. Finish the review you can do. For a red change, list each run, break, attack and attempt at the way back with its command, exit code and last output line. Record what you ran in a JSON list just above the report block, with `command`, `exit` and `tail` for each run. Copy `reviewed:` from your prompt. The layer sends back a `fix` with any uncited finding. For red changes it also sends back a `fix` missing its run or a `pass` without its JSON runs. Resend the whole corrected report.

```gdd-report
skill: gdd-review 0.23.1
result: <what it leaves, in a word or two>
caught: <what it caught that others missed, or none>
closed:
reviewed: <copy the value from the prompt's reviewed: line, or omit this line if none>
```
