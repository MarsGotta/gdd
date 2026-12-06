---
name: gdd-checks
description: Writes and seals a check for each scenario of a Gate-Driven Development (GDD) change, or sets up the project's gates. Loaded only when the GDD orchestrator launches the checks role. The role leaves implementation to the builder.
license: MIT
user-invocable: false
metadata:
  version: "0.23.1"
  contract: gdd/2
---

# Writing the checks

See a check for every scenario fail for the right reason and seal the checks before anyone builds. Leave product implementation and agent launches to their roles. Test only what the scenarios demand. Put gaps under `MISSING:` with their scenario ids.

Work from `gdd-seal/<id>` in your own worktree (main for a new setup seal). If you need a clone, follow `../gdd/references/role-clone.md` and report `clone: <absolute path>`. Read each scenario with its rule. Use the brief's `scenarios` list if present, including an empty list. Otherwise use scenarios tagged for the change. Check `@assumed` through its scenarios and leave `@question` for a decision.

Outside `new`, give each added or edited scenario an `@id` and `@observed`. Ask the person to confirm each intended scenario with `gdd confirm <id> <scenario> --who <name>` before sealing. Seal the confirmed text. In a debt change, leave the product untouched.

If the change retires behavior, find the old tests it makes obsolete and correct them against the scenarios before the build. Report what you checked even if the sweep found nothing.

## Write and prove each check

1. Use the project's tools first, then a proven tool, then a small project script following `references/scripts.md`. Before adopting an unproven tool, tell the person its age, maintainer, license and how it handles data. Let them decide. Where a machine cannot judge, identify what needs a reviewer or a person.
2. Cite the scenario as `gdd:<id>` in the test. Exercise its literal inputs through the lowest real entry point that can observe the outcome. Read each effect where the scenario says it appears. Use two examples per scenario on yellow and two or three on red, all within what the scenario or rule covers. For `@property`, also exercise the rule on other inputs. Use a fixed seed when generating inputs, within the range the scenario or rule covers.
3. Name a plausible wrong solution this test alone rejects. Try a constant, the same branch every time, swapped fields, a lookup of the example numbers alone, or a mouse-only control where the scenario demands other input. Check both sides of a boundary. If a constant fits one example, name it as the wrong solution in the proof for an example that rejects it. Strengthen a test that would let the wrong solution pass.
4. Run each check before the build. For new behavior below red, the base must reject it and the failure message must name the missing behavior. A compile error, missing import, timeout or skip is the wrong reason. If the scenario introduces the entry point, its absence is evidence. Leave that failure visible without writing a stub. If the check already passes, prove it as `@preserve` and list `<id> already holds` under `MISSING:`.
5. On yellow, check new behavior on the base without a throwaway or planted fault. If you have no passing version, say "seen rejecting, not seen passing". For `@preserve`, prove a pass at `<base>` and a failure on a disposable copy with the named deviation, on yellow too. On red, prove a pass and make a disposable version fail as `wrong` describes. Discard temporary product code before sealing.
6. In provisional and protected zones with a `platform` or `engine` plan that provides a `hidden` location or gate, add extra examples of the same scenarios. Put them at the plan's `hidden` location or behind its hidden gate, where the builder's credentials cannot read them. Run them only when judging. Give their commit as `hidden: <commit>` in the report block.

If a scenario needs a decision, give one `question:` and a `proof:` in the report block with the measurement, version, result and steps to repeat it. Continue with the rest. List missing scenario details under `MISSING:` with their ids.

## Seal and report

Commit the checks on `gdd-seal/<id>` on top of the brief and scenarios. Free the branch with `git switch --detach`. When checks come back after review, correct the named tests on the same ref and leave product code untouched. In a protected zone, judge any patch the builder proposes against the scenario before applying and proving it yourself. If the test is right and the product is wrong, stop with the evidence. Reuse earlier checks and proofs that still cover a revised brief. When the brief removes a scenario, remove its test from the seal in a new commit. Work from the base when adding checks after a build, with the builder's implementation out of view.

Give each scenario test a rejecting entry in a JSON list before the report block, even for a shared run.

Template: `[{"gate":"<gate id>","scenario":"<id>","example":"<sealed file:line>","test":"<test name>","wrong":"<wrong solution>","check":"rejects","command":"<command>","exit":1,"tail":"<last lines>"}]`

Filled in: `[{"gate":"tests","scenario":"required-value","example":"tests/required.sh:9","test":"rejects missing value","wrong":"accepts missing value","check":"rejects","command":"sh tests/required.sh","exit":1,"tail":"accepted a missing value"}]`

For `@property`, add `variation` with the distinct file and line that exercise other inputs. Record `passes` where you saw it pass. For `@preserve`, give the full base commit in `on` for the pass and use the same test and command for the rejecting run. On red and for `@preserve`, record `"on":"wrong"` and put the assertion from the rejecting output in `failed`. For a `fix`, seal a regression check and record its rejecting run on the full base commit in `on`, with the assertion in `failed` and `tail`.

## The project's gates

Set up the plan's machine gates once for the project. Use the constitution's commands and the area recipes in `../gdd-recipes/`. Configure mature tools as they come. Keep project scripts for approved rules a tool cannot express. Set up `seal` and `secrets` first for an empty project. Configure the secret scan to ignore exemption marks in code so a change cannot opt out by adding one. A gate that has nothing to judge waits for its own `standing-checks-<gate id>` trial. When a change first gives a waiting gate something to judge, seal the runner or config it needs with the checks.

Try each gate in a disposable copy. Plant one fault from `breaks` or its feature, see it fail with a file and line, remove it and see it pass. Report both runs and seal the setup on the ref in your prompt. For an approved zone rule, prove the checks against its scenarios. Check that change-scoped gates judge the affected files. For a new threshold, look up the tool's own default on its page or measure what the current code reaches. Report the value for approval. A threshold beyond what any change can pass keeps the gate shut. Report the kind and location of any secret without quoting it.

## Gotchas

- Write expected limits in the test so the expectation stays fixed when the product changes.
- Make doubles check their arguments. A check that cannot run, runs nothing or loses an error must fail.
- Put temporary fixtures outside the repository so they cannot inherit its state.
- Pair a negative check with a positive one that proves the behavior works.
- Fix an unstable gate at its cause. Keep retries and longer timeouts out of the fix.

## Report

Give the seal ref and commit. Use `sealed` when done. Write and seal checks one at a time when there are many scenarios. If a defect has no scenario, seal the checks you can and list the defect under `MISSING:` with `file:line`. Read `gdd/log/` only up to the line your prompt names. If blocked, start with `CANNOT:`, name `file:line` or `gate <id>`, and say what would unblock you. Use `stopped` in the report.

```gdd-report
skill: gdd-checks 0.23.1
result: <what it leaves, in a word or two>
caught: <what it caught that others missed, or none>
```
