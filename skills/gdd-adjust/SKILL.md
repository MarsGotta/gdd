---
name: gdd-adjust
description: Brings gate evidence, trust decisions and goals awaiting verdict to a Gate-Driven Development (GDD) sitting. Loaded by the orchestrator when the person reviews the plan, when a failure slips through or when a gate needs reconsidering.
license: MIT
metadata:
  version: "0.24.1"
  contract: gdd/2
---

# Adjusting

When Project Next or Waiting says a sitting is due, tell the person why and propose a sitting. They choose when to sit. Run `gdd sitting` with them. Read the runs, median seconds and failure causes, the review and hidden-example results and the paths machine gates missed. Review debt by piece and the recorded history of trust and protection. Open the evidence when a number changes a decision. Leave gaps in measurements visible.

Bring the oldest goals to the person first, with `gdd-close` for the evidence and verdict. Once the first version is in use, include its release goal from the constitution when it awaits a verdict. For the plan, show the facts and one change you propose. The person decides any zone lowering or gate retirement. Show them the exact plan edit and wait for their yes in the conversation. Record it with `gdd approve blueprint --of blueprint --who "<person>" --where conversation <files>` as in Prepare.

## When something slips

Ask someone who knows that part of the product to confirm the slip and where it happened. Read the shipped change's brief and log. Work out whether a scenario was missing or wrong, a check missed a concrete example, or a gate never looked there. Give the relevant gate id if there is one.

Record the fix as a normal change with `gdd brief <id> --nature fix --fixes <shipped-id>`. The layer automatically sends the affected trust rules back to provisional. To restore trust, the person approves a new reason and a later date in `gdd/trust.feature`.

Propose the scenario or check that would have caught the failure and keep the evidence. Improve the lowest rung that could have caught it. Climb when that rung could not see what slipped through, and name what the next capable rung would observe. When an escape exposes a weakness in checks that claimed to cover it, consider mutation to judge how well those checks reject changes to the product. Name the misses it would expose. Use the [area recipe](../gdd-recipes/README.md) to choose how to do it.

If the failure got past a reviewer, add it to `gdd/exam.md` with the main-branch commits before and after the failure. Put a rule for later changes in `gdd/gates/<zone>.feature` using [the contract](../CONTRACT.md#the-rules-of-a-zone). To add a gate for the current fix, use [Brief's gate route](../gdd-brief/references/new-risk.md). Take other plan changes through Prepare. When a product question repeats, ask the person and turn their answer into a scenario and check through an ordinary change. Never a paragraph in the constitution or `AGENTS.md` in place of a check.

## Trust and retirement

For trust, review whether the checks have held and whether the reviewer still finds things they miss. Give the person the evidence and the paths it covers. Give special weight to who would have to act if something failed there. Use the person's own reason in the dated trust rule and in `--why` on their plan approval. Attach the sitting's measurement with `--proof` when the person supplies one.

For a silent gate, a folder that often selects a gate, a slow run or a shared cap proposal, open `references/reduction.md` and bring the sitting's figures to the person. Show the proposed edit with its evidence. A proposal to weaken what red asks starts with the person, whatever the figures say.

Record the proposal with `gdd step blueprint adjust --change <id> --crack "<what happened>" --scenario "<file and rule, or none>" --proposal "<plan change>"`. Use `none` for the change when there was no escape. Include the action, known attribution, catches and measured cost where they apply. Use Prepare for the plan files.

## When more evidence is needed

- For an exploration the person asks for or the backlog proposes, open `references/exploring.md`.
- If a piece has grown beyond what people can understand or change as one piece, show the work that now forces unrelated things to move together. Propose a split with an entrance for each part and a form check for the new boundary. Preserve the behavior that serves existing users.
- For a reviewer change, rerun the exam in `gdd/exam.md` using `assets/exam.md`. Start the reviewer clean on each recorded before and after pair, and include good changes it should pass. Record the result with `gdd step blueprint exam --level <level> --model <model> --asked <count> --caught <count>` and give each miss with `--missed <id>`. Compare it with the previous reviewer on the same examples before replacing it.
- If a gate gives different answers on the same commit, give it a small fix of its own. Keep its timeout and keep running it.
- If a role reports a different model from the one named for its level or confirmed in Prepare, tell the person what ran.
