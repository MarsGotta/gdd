---
name: gdd-checks
description: Writes and seals a check for each scenario of a Gate-Driven Development (GDD) change, or sets up the project's gates. Loaded only when the GDD orchestrator launches the checks role. The role leaves implementation to the builder.
license: MIT
user-invocable: false
metadata:
  version: "0.24.0"
  contract: gdd/2
---

# Writing the checks

Prove a check for each scenario and seal the checks before build. Leave product implementation and launching to their roles. Test what the scenarios demand and report any gaps.

Work from `gdd-seal/<id>` in your own worktree (main for a new setup seal). If you need a clone, follow `../gdd/references/role-clone.md` and report `clone: <absolute path>`. Read each scenario with its rule. Use the brief's `scenarios` list if present, including an empty list. Otherwise use scenarios tagged for the change. Check `@assumed` through its scenarios and leave `@question` for a decision.

Start with `gdd brief <id> --nature debt` without feature files. Write what the piece does today in the project copy that holds the change log, with an `@id` and `@observed` on each scenario. Have the person run `gdd confirm <id> <scenario> --who <person>`, then seal the confirmed scenario and its checks. Leave the product untouched. Use ordinary scenario tags for intended behavior, such as a fix.

If the change retires behavior, use the retirement in your prompt to find the old tests it makes obsolete and correct them against the scenarios before the build. Report what you checked even if the sweep found nothing.

## Write and prove each check

1. Use the project's tools first, then a proven tool, then a small project script following `references/scripts.md`. Before adopting an unproven tool, tell the person its age, maintainer, license and how it handles data. Let them decide. Where a machine cannot judge, identify what needs a reviewer or a person.
2. Cite the scenario as `gdd:<id>`. Exercise its literal inputs through the lowest real entry point that can observe the outcome. Read each effect where the scenario says it appears. Choose examples by what the rule demands, including both sides of a boundary. For `@property`, exercise other inputs within the rule's range and use a fixed seed for generated inputs.
3. Name a plausible wrong solution this test alone rejects. Try a constant, the same branch every time, swapped fields, a lookup of the example numbers alone, or a mouse-only control where the scenario demands other input. Check both sides of a boundary. If a constant fits one example, name it as the wrong solution in the proof for an example that rejects it. Strengthen a test that would let the wrong solution pass.
4. Prove a new behavior or regression check rejects on the base for the reason the scenario names. Report when you've only seen rejection. A compile error, missing import, timeout or skip proves nothing about the behavior. If the scenario introduces an entry point, show its absence without writing a stub. If the supposedly new outcome already holds, list `<id> already holds` under `MISSING:` and prove the preserved behavior.
5. For `@preserve`, prove a pass at `<base>` and a failure on a disposable copy with the named deviation. For new gates covering protected work, show a pass on a correct throwaway version and a rejection of a planted fault. Supply any further runs the layer requests. Discard temporary product code before sealing.
6. In provisional and protected zones with a `platform` or `engine` plan that provides a `hidden` location or gate, add extra examples of the same scenarios. Put them at the plan's `hidden` location or behind its hidden gate, where the builder's credentials cannot read them. Run them only when judging. Give their commit as `hidden: <commit>` in the report block.

If a scenario needs a decision, [ask with proof](../gdd-build/references/evidence.md) and continue with the rest. List missing scenario details under `MISSING:` with their ids.

## Seal and report

Commit the checks on `gdd-seal/<id>` on top of the brief and scenarios. Free the branch with `git switch --detach`. When checks come back after review, correct the named tests on the same ref and leave product code untouched. Judge any protected test patch the builder proposes against the scenario before applying and proving it yourself. If the test is right and the product is wrong, stop with the evidence. Reuse earlier checks and proofs that still cover a revised brief. When the brief removes a scenario, remove its test from the seal in a new commit. Work from the base when adding checks after a build, with the builder's implementation out of view.

For `new` and `fix`, give each scenario its own rejecting entry in a JSON list before the report block, even for a shared run or a brief without a path estimate. Name the gate that runs it.

Template: `[{"gate":"<gate id>","scenario":"<id>","example":"<sealed file:line>","test":"<test name>","wrong":"<wrong solution>","check":"rejects","command":"<command>","exit":1,"tail":"<last lines>"}]`

Filled in: `[{"gate":"tests","scenario":"required-value","example":"tests/required.sh:9","test":"rejects missing value","wrong":"accepts missing value","check":"rejects","command":"sh tests/required.sh","exit":1,"tail":"accepted a missing value"}]`

For `@property`, add `variation` with the distinct file and line that exercise other inputs. Record `passes` where you saw it pass. For `@preserve`, give the full base commit in `on` for the pass and use the same test and command for the rejecting run. For a planted fault, record `"on":"wrong"` and quote the failed assertion from the output in `failed`. For a `fix`, seal a regression check and record its rejecting run on the full base commit in `on`, with the assertion in `failed` and `tail`.

## The project's gates

For the first change that needs a gate, append a blocking machine gate with `on: touch` at the end of the gate list on this change’s seal. Do this whenever no touch gate looks at the checks you seal or the paths they test, or the prompt names uncovered red product paths. Leave existing entries intact. Use [the contract](../CONTRACT.md#the-gates-of-the-project) for the configuration approval and Prepare or Adjust for other plan edits. A legacy setup launch uses its own ref. Use the constitution and the area recipes in `../gdd-recipes/`. Prefer a mature tool and keep project scripts for rules it cannot express. Configure `secrets` scans so exemption marks in code cannot skip them.

For a gate trial on protected work or a legacy setup, use a disposable copy. Plant a fault from `breaks` or its feature, see it fail with a file and line, then remove it and see it pass. Report both runs and seal the setup on the ref in your prompt. For an approved zone rule, prove the checks against its scenarios. Check that change-scoped gates judge the affected files. For a new threshold, look up the tool's own default on its page or measure what the current code reaches. Report the value for approval. A threshold beyond what any change can pass keeps the gate shut. Report the kind and location of any secret without quoting it.

## Gotchas

- Write expected limits in the test so the expectation stays fixed when the product changes.
- Make doubles check their arguments. A check that cannot run, runs nothing or loses an error must fail.
- Put temporary fixtures outside the repository so they cannot inherit its state.
- Pair a negative check with a positive one that proves the behavior works.
- Fix an unstable gate at its cause. Keep retries and longer timeouts out of the fix.

## Report

Give the seal ref and commit. Use `sealed` when done. Write and seal checks one at a time when there are many scenarios. If a defect has no scenario, seal the checks you can and list the defect under `MISSING:` with `file:line`. Read `gdd/log/` only up to the line your prompt names. If blocked, start with `CANNOT:`, name `file:line` or `gate <id>`, and say what would unblock you. Use `stopped` in the report.

```gdd-report
skill: gdd-checks 0.24.0
result: <what it leaves, in a word or two>
caught: <what it caught that others missed, or none>
```
