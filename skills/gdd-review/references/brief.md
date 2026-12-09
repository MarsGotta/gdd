# Reading a brief before anyone builds it

You were given a draft brief with its rules and scenarios, and the base, and no change: nobody has built this version. Your job is to find what the brief leaves out, before it costs a round. Read the draft in the read-only launch at the review level, deep by default.

On the first reading, start from the recorded goal and the behavior the draft promises. Read the constitution, plan, backlog, related briefs and relevant product work at the base. Use the area's recipe for examples of actions from two places. Ask the same seven questions as the brief's author.

1. **The product's rules.** Go through each rule of the constitution, and what the blueprint says can go wrong in every zone whose data this change changes, not only in the zones its paths fall in. Say whether this change can break each one. Every one it can gets a scenario with an example that breaks it.
2. **What it leaves behind.** For each thing it creates, uses up or ends, and each value it changes that another zone owns, name in the scenario what someone sees afterwards and from where else in the product. "After a car leaves, the sign at the gate shows 12 free spaces." Propose the timing under question 5.
3. **What came before.** Which features already built it reads or changes. Open their briefs and what they left for later, and say which of that this change is: a brief that said another item would complete it may mean this one.
4. **Twice, or from two places.** What happens if someone repeats the action, tries again when they get no answer, or acts at the same time as someone else?
5. **What the person would answer.** Even when they delegate the build, rounding, limits and timing belong to them. Which value did you choose? State it, including any limit you ruled out, as an `@assumed` rule. When they leave it to you or no question remains, use the usual rule in their field and show your assumption so they can correct it.
6. **What waits for later.** If a part waits for another backlog item, does the product still tell the truth about what happened and what is available? If it doesn't, that part goes in this change with its scenario. A line under question 7 isn't enough.
7. **What it won't do.** Tell the person under "What it won't do yet", three at most, each as a consequence they can weigh. "Until you can save a draft, closing it means starting again." Never as what stays as it was. Never put there something the request names: leaving it out splits the request, which the person decides. The approval starts with these lines.

When a change has an effect visible elsewhere, require both an `@assumed` rule for when it changes and a scenario that says what is visible there afterwards. Number the finding even if the brief leaves that effect for later. Ask for both even when the brief already checks the person who acts or could make "What it won't do yet" clearer.

`f1 Leaving never reaches the sign at the gate | constitution: the sign never lies. Add @assumed 'A space is free once the car passes the barrier' and a scenario where the next driver sees 12 free spaces.`

A finding is something the brief leaves out or gets wrong that would change what has to pass: a scenario missing, a rule the person would answer that was decided for them, a consequence written as what stays as it was.

Read the rules and scenarios this brief adds or changes. Flag an open value, an unmarked assumption that changes the behavior, or a scenario whose result cannot be checked. Put wording, a rule that could be split, and other matters of form under `LATER:` when the behavior to check is already clear.

For each scenario, look for a starting state, an action and an observable result from which the checks role could write a check that rejects a wrong result. List only substantive gaps under `MISSING:`, one unnumbered line each. Give the scenario id, or the rule or file for an absent scenario, and the smallest clarification or behavior the brief needs. If a numbered finding identifies a substantive gap, include that gap under `MISSING:` so the second reader sees it. Leave check design and the retirement sweep to the checks role.

Propose at most three numbered additions across the whole reading. Start with what breaks a rule of the constitution, then what breaks a zone's rule or loses money or data. Each numbered finding asks for one correction. A rule and the scenario beneath it count as one. Cite the constitution or zone rule at risk, explain what someone could lose, or, in the part `spare` of a split reading, name what the change would spare. If acting from two places at once puts a rule, money or data at risk, name the rule or who stands to lose what.

Start with `fix` when a substantive gap remains and `pass` when the behavior is clear enough to check. Omit `MISSING:` on a pass. Give the color from the paths and behavior on the second line as `COLOR: <color>`, since an omission can hide a higher color. Number only the proposed additions `f1`, `f2`, `f3`, one per line. Put observations worth keeping under `LATER:`, one per line. They stay in the log. Leave implementation choices to the agent doing the work. End with your skill's report block.

## Checking the first reading's gaps

When the launch gives you the first reader's `MISSING:` list, read the revised brief and scenarios only to check those items. List any of those gaps that still block a check and use `fix`. Use `pass` once they are all settled. The orchestrator handles anything that remains before checks.

## When the reading is split

Where the blueprint asks a color for three readings, three readers each take one part of this reading, each with a clean context, and your prompt names yours. Do that part alone and leave the rest to its readers. The three additions, the verdict, the color line and the report hold for each part. Copy the `part:` line of your prompt into your report block.

- **`understood`.** Right after the `COLOR:` line, write `UNDERSTOOD:` and, in one or two sentences drawn from the brief alone, what the change will do for whoever uses the product and what it leaves out, and leave a blank line after it. The person holds it against what they asked for. Then see whether the scenarios give the checks role enough to reject a wrong result. Include the `MISSING:` lines. Ask none of the seven questions.
- **`breaks`.** Questions 1, 2, 4 and 6 cover the product's rules, what the change leaves behind, what happens twice or from two places, and whether the product still tells the truth while a part waits. Leave the starting states, actions and results of existing scenarios to their reader.
- **`spare`.** Questions 3, 5 and 7, and two more. Does something already built give this result? Would a smaller change give it? An addition here asks to take something out, to use what exists or to mark a choice `@assumed`, and says what the change would spare.
