---
name: gdd-checks
description: Writes and seals a check for each scenario of a Gate-Driven Development (GDD) change, or sets up the project's gates. Loaded only when the GDD orchestrator launches the checks role. The role leaves implementation to the builder.
license: MIT
user-invocable: false
metadata:
  version: "0.26.0"
  contract: gdd/2
---

# Writing the checks

Prove a check for each scenario and commit the checks before build. Leave product implementation and launching to their roles. First read the scenarios against the goal, in this same launch. Stop only for a contradiction or a missing value that makes a check impossible, and report it as your prompt says. Pass small doubts to the builder under `MISSING:`. On red, when the person confirmed the scenarios, that is the reading.

Use your own worktree and the branch in the launch: the change branch, or `gdd-seal/<id>` on red. If you need a clone, follow `../gdd/references/role-clone.md` and report `clone: <absolute path>`. Read each scenario with its rule. Use the brief's `scenarios` list if present, including an empty list. Otherwise use scenarios tagged for the change. Check `@assumed` through its scenarios and leave `@question` for a decision.

For debt, write what the piece does today with an `@id` and `@observed` on each scenario, in the project copy that holds the change log. Once the person has run `gdd confirm <id> <scenario> --who <person>`, commit the confirmed scenario and its checks. Leave the product untouched.

If the change retires behavior, use the retirement in your prompt to find the old checks it makes obsolete and correct them against the scenarios before the build. Report what you checked even if the sweep found nothing.

## Write and prove each check

1. Read the [recipe for the product's area](../gdd-recipes/README.md). Use the project's tools first, then a proven tool, then a small project script following `references/scripts.md`. Before adopting an unproven tool, tell the person its age, maintainer, license and how it handles data. Let them decide. Where a machine cannot judge, identify what needs a reviewer or a person.
2. Cite the scenario as `gdd:<id>`. Put its check on the lowest rung that can see the outcome. Read the work on form, including the boundaries between pieces. Use piece for one piece alone, together for pieces working together, and whole for the product in use. A higher rung leaves what the lower ones already check to them. Use the literal inputs and, for behavior, go through the real entrance. Read each effect where the scenario says it appears. For `@property`, exercise other inputs within the rule's range and use a fixed seed for generated inputs.
3. Name a plausible wrong solution this check alone rejects. Try giving everyone the same result, swapping two values, recognizing only the example numbers, or leaving a step out. Check both sides of a limit. If a constant fits one example, name it as the wrong solution in the proof for an example that rejects it. Strengthen a check that would let the wrong solution pass.
4. Prove each check rejects on the base for the reason its scenario names, with the failed expectation where your prompt asks for it. Build no throwaway product: on red the reviewer breaks the real build. A failed setup or an interrupted or skipped check gives no evidence about the behavior. If the scenario introduces an entrance, show that it is absent on the base as it stands. If the supposedly new outcome already holds, list `<id> already holds` under `MISSING:` and prove the preserved behavior.
5. For `@preserve`, prove a pass at `<base>` and a failure on a disposable copy with the named deviation. Prove a new gate as on red. A check that hangs or flakes isn't debugged in this round: list it under `MISSING:` with what you saw and go on.
6. In provisional and protected zones with a `platform` or `engine` plan that provides a `hidden` location or gate, add extra examples of the same scenarios. Put them at the plan's `hidden` location or behind its hidden gate, where the builder's credentials cannot read them. Run them only when judging. Give their commit as `hidden: <commit>` in the report block.

If a scenario needs a decision, [ask with proof](../gdd-build/references/evidence.md) and continue with the rest. List missing scenario details under `MISSING:` with their ids.

## Commit and report

Commit your checks on the branch in your launch, with unchanged copies of the brief and scenarios if they are missing. That commit is the builder's start. On red, free the seal branch with `git switch --detach`. When checks come back after review, correct the named checks on the same branch and leave the product untouched. Judge any check patch the builder proposes against the scenario before applying and proving it yourself. If the check correctly rejects the product, stop with the evidence. Reuse earlier checks and proofs that still cover a revised brief. When the brief removes a scenario, remove its check in a new commit. When you add checks after a build, work from the base with the builder's implementation out of view.

For `new` and `fix`, give each scenario its own rejecting entry, even for a shared run. Name the gate that runs it. Commit the checks, then record each run with `gdd prove` from the project. It uses a copy of your checks commit and writes the proof to the list in your prompt.

Example: `gdd prove <id> form rejects --to <list> --scenario required-value --example checks/required.rules:9 --test "rejects a missing value" --wrong "accepts an incomplete record" --failed "accepted record 4" -- ./checks/required checks/required.rules`

For `@property`, add `--variation`: another file:line exercising other inputs. Record `passes` where you saw it pass. For a `@preserve` deviation, give the product made wrong as a patch in `--deviation`, and the failed assertion in `--failed`. For a `fix`, add a regression check: its repository-relative path in `--test`, the base commit in `--on`, its assertion in `--failed`. End the report block with `proofs: <the list's path>` and run `gdd report <id> checks <your last message> --check` before you finish: it lists every problem.

## The project's gates

On green and yellow your commit adds no gates: tell the orchestrator which are missing, the floor included, and the person approves the plan addition on main. Red work puts them on the seal:

1. On the first `new` change, put the floor on the seal. Look first at what the plan and the project already have: its gates, the constitution's commands, its tools and its CI. Reuse what works and add what is missing. Install the judges' tools and their configuration apart from the product, where the area's recipe says, never under `gdd/gates/`, and have each gate call its tool with its configuration. If a fresh copy needs setting up, set the plan's `install` with the gates. Use a form gate for form and boundaries between pieces, and a separate whole gate for starting the product and seeing real data. Give both `why: floor`. Beyond the floor, use a gate on the scenario's rung or add one when none covers it.
2. Add blocking machine gates with `on: touch` when no touch gate covers a new check or its product paths, or the prompt names uncovered red product paths. Leave existing entries intact. Give every new gate its `scope` and `why` using [the plan fields](../CONTRACT.md#the-blueprint), citing the sealed scenario, the failure that slipped through, or the irreversible work or norm that calls for it.
3. Write `command` and any `run_whole` to call the tool directly, with the tracked configuration path it uses so the seal protects it. Skip shortcuts that run a command defined in an unprotected dependency manifest. When the runner writes a JUnit report, set `junit: <path>` relative to the run's copy. Where a gate looks for secrets, keep it independent of exemption marks in the work it checks.
4. Follow [the gate setup and approval route](../CONTRACT.md#the-gates-of-the-project). Use Prepare or Adjust for other plan edits.

To try a gate on protected work, use a disposable copy. Plant a fault from `breaks` or its feature, see it fail with a file and line, then remove it and see it pass. Report both runs. For a new threshold, take the value the area's recipe proposes, look up the tool's own default or measure what the current product reaches, and report it for approval. A threshold beyond what any change can pass keeps the gate shut. Report the kind and location of any secret without quoting it.

## Gotchas

- Write expected limits in the check so the expectation stays fixed when the product changes.
- When a substitute stands in for another piece, check what it receives. A check that cannot run, runs nothing or loses an error must fail.
- Put temporary examples outside the repository so they cannot inherit its state.
- Pair a negative check with a positive one that proves the behavior works.
- Fix an unstable gate at its cause. Keep retries and longer timeouts out of the fix.

## Report

Give the branch and checks commit. Use `sealed` in the report when done. Write the checks one at a time when there are many scenarios. If a defect has no scenario, commit the checks you can and list the defect under `MISSING:` with `file:line`. Put there what the builder must know too: its launch quotes it. If the layer refused your report, fix the report, never the round. If a usage limit cut you, the layer waits it out and resumes you: carry on. Use `CANNOT:` only when no work can go on. Set up missing tools, strengthen a weak first check, and correct an earlier check that contradicts a new scenario, citing that scenario so the reviewer can judge the correction. If blocked, name `file:line` or `gate <id>`, or give the question you need answered, and use `stopped` in the report.

If a person's answer keeps the test or the proposed correction would break the scenario, report `stopped` with `CANNOT: kept <file:line> <reason>` so the builder can continue.

```gdd-report
skill: gdd-checks 0.26.0
result: <what it leaves, in a word or two>
caught: <what it caught that others missed, or none>
```
