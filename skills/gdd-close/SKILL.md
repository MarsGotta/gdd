---
name: gdd-close
description: Gathers evidence for a Gate-Driven Development (GDD) goal in use and records the person's verdict. Loaded by the GDD orchestrator when the person asks whether a goal helped or takes it up in a sitting.
license: MIT
metadata:
  version: "0.24.1"
  contract: gdd/2
---

# Closing a goal

A goal can take several changes. Close it once for the changes that have shipped under it. A later ship can bring the goal back. Maintenance natures finish at ship without a verdict. A reported failure or an undo can bring the work back.

When the person asks or takes up a sitting, start with the goals in use shown by `gdd waiting` or `gdd sitting`. Bring them up oldest first. Mention the `open_goals` warning when it applies and keep the next change moving. For an older record with no goal, follow the per-change Close command the layer gives.

## Put the first version in use

A new plan counts use from release with `closing.from: release`. Record the first `gdd release` when the first version goes public. Give the place with `--where` when known and use `--at` when the version in use is older than main's head. For plans that count from release, use the release record to tell what is in use.

Once the first version is in use, include the product's question in the sitting. The first release reads the **How we'll know it serves** line from the released constitution and opens a goal for it. Take it through `gdd close first-version`, using the actual goal id Release prints if different. This goal can take a verdict before any change has linked to it. If the released constitution has no filled product signal, report what is missing.

## Gather what the person can see

Run `gdd close <goal-id>`. Look first at the items the layer identifies as unchecked. Then gather what can be seen for each shipped change at the recorded place, using the goal's agreed signal. For the first-version goal, look for the product's signal in the released version. Note relevant reversals and unpaid gates when they affect what is in use.

Read only. Give every fact a date and a source the builder could not write. Keep builder and reviewer reports, checks and gate runs out of the evidence. If the signal is missing or out of reach, say so and ask the person to look there. Leave the gap visible without an estimate or a claim about what should have happened.

## Ask for and record the verdict

Use the person's product words in a message under 150 words. Give the goal, what you saw and what is missing. Leave out how the build went. Ask one question about whether it helped, with **yes**, **not yet** and **no** as the choices. Give the facts without favoring a choice and ask without a proposed verdict.

Only the person's own words count as a verdict. The layer refuses a verdict signed by anyone who took part in the goal’s changes. Silence, "go on" and thanks leave the goal waiting. If they say "you decide", tell them in one line in their product's words that this decision is theirs, and leave the goal waiting.

Ask which gate was missing after they give their verdict. Record the verdict using the layer's command and give their answer with `--missing-gate "<their words>"`. A no or not yet needs that flag. Use `--missing-gate none` if they saw no missing gate. Keep who gave the verdict, where and what they saw. A yes or no closes the goal for the covered changes. Not yet leaves it waiting. If recorded wrong, use `gdd correct blueprint --line <line> --void --who "<person>" --why "<their reason>"` with the person's decision. For an older per-change verdict, use its change id in place of `blueprint`.

For not yet or no, bring the follow-up to the person. When every gate passed and the goal still failed, revisit the scenarios. They described behavior that was insufficient to reach the goal. If behavior broke a rule, propose a fix and take the missed check to Adjust. Follow the layer's instructions to record the agreed follow-up.
