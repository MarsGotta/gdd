---
name: gdd-brief
description: Records the goal and nature of a Gate-Driven Development (GDD) change and writes the scenarios that must hold. Loaded by the GDD orchestrator before work starts or when a change needs a revised brief.
license: MIT
metadata:
  version: "0.24.1"
  contract: gdd/2
---

# Briefing a change

## One request, one change

Brief one goal and one nature. Keep the person's request in their words. If it mixes goals or natures, or they ask for parts, use `references/proposing-parts.md`. Keep the request whole until they agree to a split. For a ticket, open `references/from-a-ticket.md`.

For a first manual `new` or `debt` brief above green, the layer requires a recorded answer about parts, an agreed part named with `--part-of`, or `gdd brief <id> --one-thing "<why it is one thing>"`. Give a reason of at least three words, such as what the parts need from each other to be usable. The layer exempts retirements and fixes linked to shipped changes. Keep a change to four to eight scenarios. On red before the project ships its first `new` change, or past the plan's `scenarios_per_change`, only the person's answer can say a `new` request is one thing: ask with how many scenarios it holds and propose parts.

Ask one question at a time. State the decision and your proposed answer in words the person can answer with a yes. Record the question when you send it and keep their answer. Resolve detail within the agreed goal yourself when it is yours to decide. Ask the person when it would change the goal, an agreed rule or a protected decision.

## Goal and nature

A goal is a user story, the smallest thing that gives someone who uses the product value. Its scenarios are its acceptance criteria. Start with the first-version goals the person chose from the orchestrator's proposal, a story in the team's tracker, or the person's request. Reuse a recorded goal for the outcome. For a new one, record what it is for, how the person will know it helped and where they will look. Use their words for all three.

```sh
gdd goal <goal-id> "<what for>" --know "<how they will know>" --where "<where they will look>"
```

A `new` change needs a recorded goal. Link it with `gdd brief <id> <files> --goal <goal-id> --nature new`. Several changes can serve that goal. The other natures start from the scenarios the project already has, and need no new goal. Keep a link to an existing goal when the work serves it.

Choose the nature by what the request changes. The Conventional Commits names below help classify it. Pass the nature to `gdd brief` and follow `gdd next <id>` for the route. An older plan keeps its contract's workflow.

| Nature | Conventional Commit | Work to arrange |
|---|---|---|
| `new` | `feat` | Agree the new behavior in scenarios. Have the checks role give each scenario a rejecting proof before build. |
| `fix` | `fix` | Have the checks role give each scenario a rejecting proof and show a regression check failing on the base. Then build and run the applicable gates. |
| `tidy` | `refactor`, `perf`, `style` | Build and run the existing gates while preserving behavior. |
| `text` | `docs` | Build and use the existing gates that apply. |
| `around` | `build`, `ci`, `chore` | Build and use the existing gates. Bring changes to what judges the project to the person. |
| `checks` | `test` | The checks role changes and seals the checks for their gates. |
| `undo` | `revert` | Use the layer's revert and go to gates. An undo returns affected trust to provisional and opens a backlog item asking what check was missing. |
| `debt` | | Have the checks role establish the scenarios and checks for existing behavior. |

The Conventional Commits `!` means something that used to hold is being retired. Record it with `gdd brief <id> --retires --retirement "<what stops being true>"`. The layer raises the color and routes the checks sweep before build.

Read the debt for each existing piece this change touches. If nothing checks an old piece, pin down what it does today before the builder touches it. Brief debt for that piece alone. The checks role writes scenarios for its existing behavior first, then proves and seals what checks them. Where the observation reveals a bug, agree the intended behavior and brief its fix separately.

## Scenarios and risk

Write the rules the change adds or alters in `features/<capability>.feature`, using `assets/scenarios.feature`. Keep unrelated rules and scenarios intact. Search for current scenarios and checks that contradict the proposed rules, and bring contradictions to whoever decides.

Use one behavior per rule, one action per scenario and an observable outcome. Replace measurable adjectives with numbers and units. Choose values that distinguish plausible readings. Resolve "correct", "adequate" and "A or B" into a specific outcome. Cover failure as well as success. If the rule forbids an action, say what happens when someone tries it. Use `@property` for rules that hold across inputs and `@preserve` for outcomes that must stay the same. Give each changed scenario `@brief:<id>` and `@id:<capability>-<n>`. Leave implementation choices to the builder.

Use a plain `Rule:` only for a rule the person gives in their own words. Mark a rule you choose `@assumed` and keep the tag after approval. Remove it only when the person corrects the rule or states it themselves. Mark a question that can wait `@question` and a fact you could not verify `@unverified`. A rule the person gives for later work belongs to that backlog item. Find the tags with `git grep --untracked -nE '^[[:space:]]*@(assumed|question)[[:space:]]*$' -- features`.

For scenario decisions, ask before briefing only to settle what to leave out. Put other choices you can propose in the brief as assumptions. At the brief, ask only the product questions you cannot settle with a proposal. Allow none on green, at most one on yellow and at most two on red, one at a time. Settle what the change needs before building.

Before writing scenarios, answer these questions from the request, constitution, plan, backlog and existing behavior.

1. **The product's rules.** Go through each rule of the constitution, and what the blueprint says can go wrong in every zone whose data this change changes, not only in the zones its paths fall in. Say whether this change can break each one. Every one it can gets a scenario with an example that breaks it.
2. **What it leaves behind.** For each thing it creates, uses up or ends, and each value it changes that another zone owns, name in the scenario what someone sees afterwards and from where else in the product. "After a car leaves, the sign at the gate shows 12 free spaces." Propose the timing under question 5.
3. **What came before.** Which features already built it reads or changes. Open their briefs and what they left for later, and say which of that this change is: a brief that said another item would complete it may mean this one.
4. **Twice, or from two places.** What happens if someone repeats the action, tries again when they get no answer, or acts at the same time as someone else?
5. **What the person would answer.** Even when they delegate the build, rounding, limits and timing belong to them. Which value did you choose? State it, including any limit you ruled out, as an `@assumed` rule. When they leave it to you or no question remains, use the usual rule in their field and show your assumption so they can correct it.
6. **What waits for later.** If a part waits for another backlog item, does the product still tell the truth about what happened and what is available? If it doesn't, that part goes in this change with its scenario. A line under question 7 isn't enough.
7. **What it won't do.** Tell the person under "What it won't do yet", three at most, each as a consequence they can weigh. "Until you can save a draft, closing it means starting again." Never as what stays as it was. Never put there something the request names: leaving it out splits the request, which the person decides. The approval starts with these lines.

Keep the answers in the rules, scenarios and decisions they affect. On yellow and red, if you need a reference before briefing, use `gdd ask <id> --of context` and take any design or prototype they give you through Prepare. An earlier context answer still counts, even when they had nothing to add. If you only need the reference for a new gate, include it in the question before checks when Next asks for it.

A brief without a path estimate starts provisional. Treat that yellow as a guess. An optional estimate goes in `gdd brief <id> --paths <path>...`. After each build the layer reads the touched paths for the color and the gates. It keeps protection and explicit raises, and warns about overlap with open work. Judge risk Git cannot see, such as an effect on protected data. Mark irreversible effects with `No way back: <why>`. They make the change red and only the person can confirm shipping it. You may raise the color with `gdd brief <id> --color <color> --why "<reason>"`.

## Choose what to check

For each scenario, propose the lowest rung that can see its outcome. Reuse the gates that cover it and leave what they already check off higher rungs. For the first goal, recommend the floor and what its scenarios need, even when existing gates cover part of it. The floor checks form, including boundaries between pieces, and checks that the whole product starts and shows real data. Follow [the gate route](references/new-risk.md) for the first goal, a new gate or an uncovered risk. It records why a check belongs now and what will bring a waiting check back.

## Record and hand off

When the route needs a brief file, start from `assets/brief.md` in `gdd/briefs/<id>.md`. Leave out path, zone and color estimates unless one helps explain a decision. Keep the scenario ids, links and choices the person needs to read. Fill the required Closing it fields from the recorded goal and write the way back in the form the layer asks for. Keep goal evidence in the goal record when revising a brief.

Record the brief and scenario files with `gdd brief <id> <files>`, including its nature and goal as applicable. A new red brief gets a seal. If the change already has a seal, put revisions there with `gdd seal <id> <files>` before recording them. Mention the oldest goals awaiting a verdict and keep the new work moving. Compare overlapping scenarios and goals for disagreements to take to the person before building. Overlapping files can wait until merge.

For observed behavior, start with `gdd brief <id> --nature debt` without feature files. Give each observed scenario an `@id` and `@observed` in the project copy that holds the change log. Have the person run `gdd confirm <id> <scenario> --who <person>` before sealing the confirmed scenario.

### Reading the brief

Follow `gdd next <id>`. Give unprotected scenarios an independent, read-only reading against the goal before checks. Use the review level, deep by default. Bring protected scenarios to the person for confirmation. The plan can reserve brief approval for any color. A new gate also needs brief approval. Older plans keep their reading rules.

Give the first reader the sealed brief and scenarios, plus the constitution, plan, related work and checks at the base. Accept `pass` when nothing blocks. Wording and other form notes stay in `LATER:`. After a `fix`, revise the seal to answer the substantive gaps. The second reader checks only the first reader's `MISSING:` list. Settle any remaining gaps in a new sealed version. Mark each value you choose for the person `@assumed` and include it in that version's question before checks. When the person changes the request, start with a full reading again.

`gdd judge <id> scenarios` gets the sealed brief and feature files. Its draft changes the affected scenarios. If a gap calls for a prose edit, make that edit in the current brief, then seal and log the revision.

When you need to choose where findings go, launch with `gdd launch <id> reading` without `--run`. Record the destinations with `gdd report <id> reading <file> --went <destinations>`. Put agreed changes and findings that cite the constitution in the brief. Send disputed choices to whoever decides and keep observations in the log. Drop a finding only with a file and line the reader could see that answers it. Seal corrections in the version the person will see.

### Asking for approval

If the color calls for no brief approval, tell the person in one sentence what the change will do, including any assumption they might correct, and go on.

When approval is due, explain what the change will do in the person's language. Start with the rules they'll notice, theirs in their words and then yours marked as yours. Include each added or changed rule, each assumption and each scenario without a rule once. Include how they will know the goal helped and where they will look. For work without a goal verdict, include its close condition. Give them any decision still open and end with one question a yes answers.

Name the files with their scenarios. Show the files beside the message when you group rules, and on red always show them as sealed. For a sealed brief, recommend approval on a pull request from `gdd-seal/<id>`. Leave that request unmerged so the approved files ship with the change. Send the message you recorded with `gdd ask <id> --of brief "<question>" --message .gdd/approval.txt` as written.

If the person edits the brief, a role stops or the color rises, open `references/brief-versions.md` before revising it.
