---
name: gdd-adjust
description: Brings gate evidence, trust decisions and goals awaiting verdict to a Gate-Driven Development (GDD) sitting. Loaded by the orchestrator when the person reviews the plan, when a failure slips through or when a gate needs reconsidering.
license: MIT
metadata:
  version: "0.24.0"
  contract: gdd/2
---

# Adjusting

Run `gdd sitting` with the person. It brings the run counts, median seconds and what each gate caught, with failures attributed to product, gate, environment or open when a pass is still missing. Read its review and hidden-example results and its proposals for trust, retirement or goals to close. Open the underlying evidence when a number changes the decision. Missing measurements stay missing.

Bring the oldest goals to the person first, with `gdd-close` for the evidence and verdict. For the plan, show the facts and one change you propose. The person decides any zone lowering or gate retirement. They approve every plan edit by a path agents cannot use, such as a protected pull request or a commit they make. Leave that pull request or commit to them and keep the edit as a proposal until they approve.

## When something slips

Ask someone who knows that part of the product to confirm the slip and where it happened. Read the shipped change's brief and log. Work out whether a scenario was missing or wrong, a check missed a concrete example, or a gate never looked there. Give the relevant gate id if there is one.

Record the fix as a normal change with `gdd brief <id> --nature fix --fixes <shipped-id>`. The layer automatically sends the affected trust rules back to provisional. To restore trust, the person approves a new reason and a later date in `gdd/trust.feature`.

Propose the scenario or check that would have caught the failure. Keep the failing example and its evidence. Put a zone rule in `gdd/gates/<zone>.feature` if it applies to later changes there, using `assets/gates.feature`. If a gate needs adding or changing, take the plan edit through `gdd-prepare`. Prove the gate on the work that needs it, with the checks role and an independent reviewer. When a product question repeats, ask the person for their answer and turn it into a rule in their words through a normal change. Leave the decision to them. Use a check to catch a repeat and keep paragraphs of instructions out of `gdd/constitution.md` and `AGENTS.md`.

## Trust and retirement

For trust, review whether the checks have held and whether the reviewer still finds things they miss. Give the person the evidence, the paths it covers and the dated reason that would go in the trust file. Give special weight to who would have to act if something failed there.

For a quiet or costly gate, open `references/reduction.md`. Try the bad example it is meant to reject. Tell the person what the gate actually caught and cost, what will still catch the example, and what the change would leave exposed. A count of quiet runs is a reason to look. A proposal to weaken what red asks starts with the person, whatever the figures say.

Record the proposal with `gdd step blueprint adjust --change <id> --crack "<what happened>" --scenario "<file and rule, or none>" --proposal "<plan change>"`. Use `none` for the change when there was no escape. Include the action, known attribution, catches and measured cost where they apply. Bring approved plan edits through Prepare.

## A seat for a reversible change

When the person delegates, record their decision with `gdd seat <id> --agent "<agent>" --who "<person>" --why "<their words>"`. Use an agent who took no part in the change in any role, including coordination. Keep the orchestrator's name in `gdd brief <id> --orchestrator "<name>"` and each role's name in its report.

The change keeps its color. A seated yes is recorded as a delegation and never counts as a person's approval. The seat can decide only reversible matters within the delegation. Irreversible decisions, deferring a gate and waiving the way back stay with the person. A coordinating agent cannot raise its own cap. The goal verdict and blueprint approval stay with the person.

## When more evidence is needed

- For an exploration the person asks for or the backlog proposes, open `references/exploring.md`.
- For a reviewer change, rerun the exam in `gdd/exam.md` using `assets/exam.md`. Start the reviewer clean on each recorded before and after pair, and include good changes it should pass. Record the result with `gdd step blueprint exam --level <level> --model <model> --asked <count> --caught <count>` and give each miss with `--missed <id>`. Compare it with the previous reviewer on the same examples before replacing it.
- If a gate gives different answers on the same commit, give it a small fix of its own. Keep its timeout and keep running it.
- If a role reports a different model from the one named for its level or confirmed in Prepare, tell the person what ran.
