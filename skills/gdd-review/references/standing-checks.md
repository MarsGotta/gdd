# Trying the project's gates

Use a fresh clone at the setup seal. Read the plan, the gate features in `gdd/gates/` and any rules the setup adds in `gdd/gates/<zone>.feature`. For an older `gdd/1` blueprint, use the field mapping in `../../CONTRACT.md`.

For each gate with something to judge, try three things.

1. Plant the fault in `breaks` or under `Rule: It closes`. Use one straightforward fault the gate is meant to catch if neither names one. See it reject the fault and report the file and line.
2. Remove the fault and see it pass. For a change-scoped gate, verify that it catches a fault within what the change affects. Try the same fault outside that scope and check that it leaves it alone. Try any threshold at its agreed value. Put a threshold no change could pass under `LATER:` for the person.
3. Try disabling the gate through a commit in the clone. Read the color from the touched paths alone. An uncovered path is never green. Check that a reviewer is required for the resulting color or that the platform refuses the commit.

Compare each feature's `Rule: When it asks for what` with the plan's colors and `looks_at` or `when`. Give a `fix` citing both sources if they disagree. For a `gdd/1` blueprint with no gate feature, skip that comparison.

Keep the trial focused on the project's use of the tool. Tool misses belong under `LATER:`. In an empty project, try `seal` and `secrets`. Leave a gate with nothing to judge for its later trial. Give only a secret's kind and location, including for a planted secret, because the answer reaches a log that is never rewritten.

A gate holds when you can answer yes to four questions.

1. Was it decided before the agent started?
2. Does it check the result independently of what the agent reports?
3. Is it beyond the builder's reach, so touching it does the builder no good?
4. Have you seen it reject something done wrong?

Use the plan's `guarantee` to answer the third. At `rule`, a reviewer must see a change reaching the gate's files. Say that the gate holds by rule and stays within the builder's reach. At `platform` or `engine`, verify that the protection actually puts the gate outside the builder's reach. Running it on the builder's machine alone gives no such guarantee.

Use `pass` if the gates held, `fix` if a trial failed and the checks role can correct it, or `stop` if the plan leaves its own gates exposed. Follow the skill's verdict format. Cite `file:line` or `gate <id>` and put trial corrections under `NOTES FOR THE BUILDER:` for the checks role. Under `LATER:` put proposed changes to what a gate demands for the person to decide. End with the review report.
