# The method of Gate-Driven Development

Marcela Gotta. 1.0.3 · draft for review. December 11, 2026.

Using GDD means giving each role the right work and going through five moments. You decide which gates you need and what to build them with.

## Who does what

| Role | What they do | What they can't do |
|---|---|---|
| You or your team | State what each change is for. Design the gates: you decide which ones you need, build them with your agents' help, watch how they perform and adjust them. You step in where your blueprint says you want to be, say whether the work helped and answer for the outcome | Delegate that responsibility |
| The assistant | Guides you and decides for you whatever you delegate to it. It's optional | Build, or approve in your name |
| The orchestrator | Coordinates: keeps the order, assigns the work, proposes the parts of what you ask for, drafts their scenarios and answers whatever fits within the goal. It can be a program, an agent or both | Build, skip a gate, change the blueprint, lower a color or raise its own limits |
| Whoever writes the checks | Another agent or a person. Ties each of the change's scenarios to what a gate will look at | Build that change |
| The builder | The agent that makes the change and goes through the gates | Decide what gets done, touch the blueprint or what's required of it, or declare the change done |
| The reviewer | Another agent, starting with clean context. Reviews the change against what has to pass and, where the risk calls for it, tries it out and attempts to make it fail | Review its own work or approve on a person's behalf |

A reviewer's verdict can never stand in for a person's approval. Nor can anything said by an agent you've seated in your place.

Whoever coordinates doesn't hold the whole change in mind. Each judgment it makes, like splitting what you ask for or answering a question, starts with clean context and only what it needs.

## Prepare: the blueprint and the gates

### The blueprint

Start with what stays the same from one change to the next. What is the product for, and what must never happen in it? Then set out four things.

- Which gates there are. For each one, what it looks at, when it's triggered and what context it carries.
- Which zones are protected and who owns each one: the person with the authority to accept what could go wrong there, and whose yes you ask for.
- Which zones have earned trust, each with its reason and date.
- What each color requires, what limits a change has and when a gate can be relaxed or retired. Decide that here, before any particular change is underway.

These things move at different speeds. The protected zones hardly change. The trusted ones grow. That's why they work better kept apart than mixed into a single document.

You don't need to write the whole blueprint on day one. You do decide what's protected at the start: what can't be undone, what a regulation requires of you and what judges the rest. Everything else is born provisional and doesn't need to be written down anywhere. An agent can propose an update, but the blueprint only changes with your approval.

### The three zones

| Zone | What it is | Color |
|---|---|---|
| Protected | If it's lost or badly undone, the harm is great, or it's what judges the others. It has an owner | Red |
| Provisional | Anything new, while it's still unclear which of the other two it will end up in | Yellow |
| Trusted | What has earned green through what its gates have proven | Green |

A zone is protected because of what it is, not because it doesn't have gates yet. Whatever doesn't have gates yet is provisional.

| From | To | When | Who |
|---|---|---|---|
| New | Provisional | Always, except for what's in the next row | Nobody has to decide it |
| New | Protected | You already know it's delicate | You, when you brief it |
| Provisional | Trusted | The reviewer has gone a while without finding anything the gates hadn't seen, and the hidden examples pass on the first try | You, with that evidence in front of you |
| Provisional | Protected | Something that can't be undone turns up | Anyone can raise it, saying why |
| Trusted | Provisional | Something slips through there | On its own, once what slipped through is logged |

### What each color requires

The color doesn't decide which gates a change goes through. What the change touches decides that. The color decides who looks at it besides the gates, and it's there so you look at less: where the harm is small, you step back.

The requirements are yours to set. By default: on green nobody else looks; on yellow you approve what must be true and a reviewer checks the change; on red you also review the change at the end. Prepare asks how much you want to be involved, and you can change it whenever you like: some people approve every scenario, whatever the color, and some only want to see red. A team might ask for no one, or for one person or two. The one constant is that lower risk means fewer eyes on it.

If you seat an agent in your place for red work, it has to be one that took no part in that change: it didn't coordinate it, build it or write its checks. It goes in the log as what it is, an agent in your place, and not as your approval. You confirm what can't be undone yourself.

### The gates and their checks

Define the gates in the blueprint. For each change, write just its checks, the things each gate will look at this time.

**Each gate looks at its own part.** The blueprint says which part of the project each gate looks at. A check runs when what it looks at changes, or when its turn comes on the schedule. If a change touches a part of the product (a piece), all of that piece's checks run. For the pieces that depend on it, the checks that go through what was touched run. Nothing else runs.

**Gates don't stand in line.** Each one has its own trigger: someone touched what it looks at, the agreed time has passed, or something has just happened, like a change shipping. A gate that runs after shipping can't stop the change: its failure opens new work. That's why what can't be undone is always checked beforehand.

| Type | What it is | How you know it works |
|---|---|---|
| Machine | An automated test | It rejects a bad submission for the expected reason and accepts the valid one |
| Reviewer | Another agent that reviews the change and tries it out when necessary | It catches known or deliberately planted defects and accepts examples that meet the requirements |
| Person | Your approval | You can send back something that breaks your agreement and approve something that meets it. How long you took to reply tells you little about how carefully you read it |

### Which gates to use and who builds them

You choose the gates. The method only brings a floor, the same for any product, and a way to make it grow: the rest depends on what you're building.

A person builds the gates with an agent's help, or a team builds them with its agents. The decision about the gates stays with you.

You might use tools your industry already trusts or tools built for your product and the way you work. Either can serve as a gate if you can answer yes to the manifesto's four questions.

Don't set up gates before you have a change in front of you. The first one is born with the first change that needs it, with what must be true decided in advance and each job in different hands. A gate built around how you imagine the product will be imagines it wrong, and only a real change finishes tuning it.

Before you trust a gate, deliberately try to get a bad result through it. This is the part of the method that takes the most care. For a rule that must continue to hold, keep a valid example and introduce a defect in a copy. The gate should accept the original and reject the copy because of that defect. When a gate calls for judgment, as a writing review does, agree in advance on what to look for and choose both sound examples and examples with a known defect.

In protected zones and in work covered by a regulatory requirement, the first change waits until its gate has been tested.

### How they grow

Picture your first goal as a button: add a product to the cart. If that change sets up the linter, the tests of each piece, the integration tests, the end-to-end ones, an accessibility audit and a comparison with the design, the button takes an afternoon to ship. And half of those checks will break next week, when the page changes, without anything being wrong.

To stay clear of that, checks are arranged in rungs, by how much of the product they put in motion:

| Rung | What it looks at | In the shop |
|---|---|---|
| The form | The work without running it | The linter, the types, the cart not reaching into payment |
| Each piece | One piece alone, and a rule it decides | The total with a discount |
| Pieces together | What only exists when two pieces meet | The cart storing what you add and reading it back |
| The whole | The whole product, used the way it's used | The shop starting; later on, buying and paying |

Above them sit the reviewer and you, and the color decides which of you looks.

Down below there are many, they're fast and, when they fail, they tell you which rule broke. Up top there are few, they take longer and only tell you that something doesn't work. That's why each scenario is checked at the lowest rung that can see it, a rung doesn't repeat what the one below already looks at, and the upper rungs only run if the lower ones pass. The rung comes from how much of the product a check puts in motion, not from its kind: accessibility, for instance, starts at the form, with the linter's rules, and reaches the whole when the full page is audited.

**The floor.** From its first change, every project carries two checks: the form, with the boundaries between its pieces, and the start, a single one that sees the product start and show real data. They take seconds and catch exactly what hurts most, the empty shell: everything green and the shop won't start.

**Pieces with boundaries.** The product is built in pieces, and a piece only uses another through its entrance. That way a change touches little, and only the gates of what it touched, and of what depends on it, run.

**Going up takes a reason.** A check comes in for one of three reasons: a scenario of the change asks for it, something slipped through that it would have caught, or something can't be undone or a regulation asks for it, and it has to be there before it can do harm. Everything else waits, noted down with what will bring it in: "before publishing, the accessibility audit". The upper rungs usually arrive when what they look at stops changing every day.

Mutation isn't a rung. It tests the whole pyramid, to see whether its checks catch the faults they have to catch, and that's why it comes in when you adjust.

### If the project already existed

Take inventory. Whatever the project already uses to check itself is a set of gates nobody had written down. Run each one once over what's there and note three things: whether it passes, how long it takes and, running it twice, whether it gives the same result. Don't fix or rebuild any of them before using it. One that fails today is noted as broken and doesn't block; you decide whether to fix it or retire it.

Whatever the method needs and the project doesn't have is debt. Each piece's debt comes in three kinds: missing scenarios, missing checks and defects that were already there. You pay it off when you touch the piece, or whenever you decide. First comes whatever is protected and has no gates.

Meanwhile, one rule applies: don't make it worse. The gate fails on what the change adds. What was already failing shows up as a warning, and the debt can only go down.

Before touching an old piece that nothing checks, write down what it does today: first its scenarios, then what checks them. A scenario drawn from what already exists describes what the product does, which isn't always what it was supposed to do. It stays marked as observed until you confirm it, and whatever you don't confirm becomes a fix.

Nothing is born trusted, however old the project is. What you know well you can lower to trusted yourself, with your reason.

### How far beyond the builder's reach is a gate?

To answer the third question, look at the builder's permissions. Can it change what's required of it, the run that counts, the result on file or the approval? Check from the builder's own account. There are three degrees of protection. Each relies less on the agent following instructions than the one before it.

| Degree | How it works | What it protects |
|---|---|---|
| Rule | You ask the agent to follow the rule and inspect what it touched | This isn't a gate yet. Your inspection provides the protection. Nothing prevents the agent from breaking the rule |
| Platform | The platform enforces permissions. The builder has its own identity and can't reach what's protected | This gives you much of the protection. An administrator can still loosen the permissions |
| Engine | A program beyond the builder's reach enforces the blueprint and tracks the whole change | It guarantees the rules it enforces and for which the evidence remains protected |

Your blueprint says which degree you have and what the builder can still reach. At all three degrees, the agent must never judge its own work. At Rule, you can't leave the agent to work and walk away. Your inspection is what protects the change. The protected zones are the first thing worth moving up to Platform, because that's where the owner really is the owner.

## Brief: from the idea to what will be checked

The idea can come in any form, including a specification, a design or a conversation. All of that is context and stays context. In Brief you draw three things from it.

1. **The goal.** Why you're asking for the change, plus one more line: how you'll know whether it helped and where you'll look.
2. **The rules** for the things the change touches. What must always hold, and what must never be possible? Read the existing rules and write only those that are missing or changing.
3. **A few scenarios.** Each describes a specific situation and the outcome it requires, with concrete values. The scenarios for one thing someone does with the product make up a use case.

You don't have to draft any of it yourself. You put what you want in your own words, and the orchestrator proposes the parts and writes the scenarios. You confirm them wherever your blueprint says, before anyone builds; by default, on yellow and red. Another agent with clean context also reads them against your goal, except on red once you've confirmed them.

Every rule says what checks it. A rule with nothing to check it remains an open question.

### The path depends on the nature of the change

Not every change needs the same things before it's built.

| Nature | What's written beforehand | What judges it |
|---|---|---|
| Something new | The goal, its scenarios and its checks | The gates for what it touches, with the new checks |
| A fix | A check that fails before the fix and passes after it | The gates for what it touches, with that check |
| Tidying up without changing what it does | Nothing | The checks that already exist |
| What explains the product | Nothing | Whatever there is. If it goes through no gate, the log says so and someone looks at it |
| What surrounds the product | Nothing | Whatever there is, and always a person if it touches what judges everything else |
| A change to the checks themselves | Nothing | Its own gate: deliberately planted defects that those checks have to catch. It isn't the builder's job: it's tending the gates |
| Undoing | Nothing | Nothing new. It leaves a question: which check was missing |
| Paying off an old piece's debt | The scenarios for what it does today, which you confirm | The checks tied to them |

A change that removes something that used to be true carries a mark. Its color goes up, because others were counting on what's being removed, and before anyone builds, the old checks it breaks are found all at once.

The nature is stated in one word at the start and compared with what the change actually touches. And a change that goes through no gate didn't "pass": the log notes that it went through none. Counting those shows where gates are missing.

### Writing the checks

Someone who won't build the change ties each scenario to what a gate will look at. For something new, the check shows that what you asked for is missing. For something that must be preserved, start with something that already works and introduce a defect to see whether the check catches it. If you haven't yet seen something valid pass, say so and finish testing the gate before relying on it to ship.

A check has two parts. What it requires comes from the scenario and is known before building. How it looks, meaning the way it reaches what was built, depends on how it gets built, and beforehand it can only be guessed. The first part is the one nobody touches.

In provisional and protected zones, the checks also carry hidden examples: extra examples of the same scenarios that the builder doesn't see and that run only at judging time. You study with practice problems on the topic, and the exam has different ones.

### What gets settled here

- **What you ask for has more than one goal, or mixes natures.** A change carries one goal and one nature. Before building, the orchestrator proposes splitting it. You decide. If it's split by goal, each part already gives the people using the product something of value and ships separately. If it's split by nature, each part follows the path for its own nature. You can split something large the same way. Start with the basics people can already use and add the rest later. A chunk that serves nobody on its own isn't a part. The final part also includes a scenario that exercises all the parts together.
- **Two changes clash over what must be true.** You see it here, before building. If one change's goal or scenarios contradict those of another that's still open, the orchestrator raises its hand and whoever is in charge decides. Two changes touching the same thing isn't a clash.
- **The change introduces a risk that no gate covers.** Someone looks at it: a reviewer, or you if it's delicate. If the risk is red or a regulation covers it, the change must wait for its gate before it can ship.
- **You're unsure whether the change is worth building.** Before you brief it, the agent can investigate for an agreed time without building anything. It tells you what it found and whether the work looks worthwhile, needs more information or doesn't justify proceeding. You decide whether to drop it, and your decision and reason go in the log.

## Execute: going through the gates

The agent does the work and goes through the gates that apply to it.

- **Asking a gate is cheap.** While it works, the agent can run a single gate as many times as it likes, and that doesn't use up any limit. Judging the change means going through all the gates that apply to it, once.
- **The order is worked out every time.** First the gate that's in doubt: the one that failed last time, or the one that looks at exactly what the change is after. Then from cheapest to most expensive. The cheap ones all run and report their failures together, so they get fixed in a single round. The expensive ones run only if the cheap ones have passed. The only fixed order is where there's a real dependency: the gate that checks nobody has touched what judges the change goes first.
- **The builder touches whatever it needs to.** The brief doesn't come with a list of what it may touch. On each round, what was touched gets looked at, and that decides which gates run and the color. If the color rises, whoever that color calls for steps in. An agent can raise it, or propose lowering it; only you lower it.
- **If a scenario is wrong or silent, ask.** Whoever finds it says so in one line, with the evidence, and carries on with the rest. The orchestrator answers if the answer fits within the goal, and you answer if it changes the goal or touches a protected zone. That scenario gets corrected, not the whole brief.
- **A check that looks in the wrong place can be corrected.** The same goes for an old check the change breaks. The builder corrects it and carries on. It stays visible that the builder touched it, the change goes up to at least yellow, and the reviewer accepts the correction or not with one question: does it still require the same as the scenario? In a protected zone, the builder proposes the correction and doesn't apply it.
- **Several changes can run at the same time,** even if they touch the same thing. Before going in, each one is placed on top of what has already gone in and goes through its gates again. If they don't fit, whoever built the later one sorts it out.
- **Nothing goes around in circles.** Agree on a budget for each change alongside the limits on attempts and time set out in the blueprint. If you can measure and cut off total spending, the budget serves as a hard cap. If some usage goes unreported, leave that amount unknown and enforce the limits on attempts and time. The third time the same obstacle shows up, there's a warning without waiting for the limit. When a limit is hit, you're shown where the change's budget went, and there are three ways out: split it, ask whoever decides, or carry on with the reason written down. Whoever is spending can't raise their own limit.
- **A fresh start is never refused.** An agent continues its work as long as it's the same change and the same task. After a repetition warning, the next attempt starts with fresh eyes and a short handoff: what was tried, what failed and with what evidence.
- **A gate that should have run and didn't can't count as a pass.** Each gate has one of four outcomes: passed, failed, didn't run or didn't apply. For the change to ship, every blocking gate that applies to it has to pass. A gate that only reports leaves its findings for the reviewer.
- **Passing all the gates doesn't finish the job.** The change has been built, but its goal isn't closed yet.

A measurement is worth more than an explanation. Whenever something calls for evidence (a question, a correction, raising a color, lowering a zone), the evidence goes in the log next to the decision, always in the same form: what was measured, on which version, the result and how to repeat it.

## Close: seeing whether it helped

Being part of the product doesn't mean a change is in use. To judge whether it helped, start from when it reached the people or the process it was meant for. Something that's already in but nobody can use yet is still waiting.

What closes is the goal, not each change. Once the work is in use, you look at it against the line written when it was briefed. The agent gathers evidence from a source where the builder can't fabricate it. You, or whoever is responsible for the product on your team, give the verdict: yes, not yet or no.

- **A goal doesn't expire.** Until someone looks, it stays visible and waits. It won't close on its own, be canceled or hold up the next change. But it gets in the way: you're reminded of it when you open another one, and a limit on goals without a verdict sends a warning.
- **A no also closes the goal.** Any follow-up work gets a new brief. If everything went through its gates and it still didn't help, look at the scenarios: what was written down as having to be true was wrong.
- **Work that brings no new goal doesn't wait for a verdict.** A fix, or tidying up, is judged by its gates. It comes back to you if a defect is reported later or the change is undone.

You close goals in the same sitting where you tend the gates, because each feeds the other: what you see when closing shows you which gates are missing.

## Adjust: what you know about each gate

This is where your judgment counts most. The log says what each gate rejected, how long it took, how often it sent a change back and what slipped through. To track what slipped through, every fix names the change it corrects.

The log also records where each failure came from, and nobody declares it: that comes from what changed between the failure and the pass. If the product changed, the failure came from the product. If the check changed, it came from the gate. If nothing changed and it passed on a rerun, it came from the environment.

What the gates can't show you is what's missing, because they only see what they look at. You see that by using the product.

Based on that evidence, adjusting means one of these things.

- **Harden.** Turn a defect that slipped through into a check. If a reviewer also missed it, add it to the reviewer's exam. If it slipped through because nobody had written down the requirement, add the rule along with the check that covers it. And if it slipped through in a trusted zone, that zone goes back to provisional.
- **Relax or retire.** If a gate hasn't caught anything in a while, give it a known defect and see what would reject it if you removed the gate. Weigh its cost and the protection it still provides, then decide whether to relax or retire it. The product rule still holds and needs a way to check it. If the rule itself no longer makes sense, changing it is a separate decision for you.
- **Grant trust.** Lower a zone that has earned it to trusted, with the evidence that proves it.
- **Pay off debt.** Ask for the scenarios and checks of an old piece to be written.
- **Explore.** Explore a zone deliberately, without a script, to find missing gates before a defect slips through.

### When the numbers call for a review

Put the figures that trigger an adjustment proposal in the blueprint ahead of time so you don't have to remember to check. For instance, how many times in a row has a gate run without rejecting anything? How many changes in a row has the reviewer gone without finding anything new in a zone? How many briefs have you approved in a row without correcting anything? A proposal changes nothing on its own, and it can never recommend relaxing anything protected.

### The states of a gate

- **Blocks.** The usual state. If the gate fails, the change can't proceed.
- **Reports.** The gate runs and logs its findings without stopping the change. A new gate can start this way.
- **In quarantine.** A gate that gives different results for the same thing temporarily stops blocking changes under a rule you have approved.

On red, every gate blocks.

Whatever changes the blueprint (a new gate, a gate relaxed or retired, or a zone lowered to trusted) goes back to Prepare for your approval. A zone going back to provisional doesn't wait for anyone.

## How it is measured

GDD has four things to demonstrate in your project.

| What to measure | The question | How to measure it |
|---|---|---|
| Workload | Does it save you work? | Your minutes of active work per change and the questions you receive. Count the time each change spends waiting for your reply separately |
| What the gates catch | Do they catch what matters? | What fails at each gate and where the failure came from, how many changes pass on the first try and what slips through |
| Cost | Is it worth the cost? | How long each gate takes, how much spending you can measure for each role and which costs are missing |
| Scale | Does it hold up as the project grows? | The same measures, broken down by color |

If a question arrives overnight, the hours before you read it count as waiting. Your active minutes are the ones you spend reviewing it and replying. If the environment reports spending for only some agents, you have a partial total.

Read the figures together. If your workload falls while more defects slip through, some of the work has just moved elsewhere.

Compare the same project before and after adopting GDD. Measure how you worked before you started and put that baseline in the blueprint. Decide ahead of time what would lead you to simplify. If GDD doesn't justify its cost, remove what you can do without.

The data stays in your project.
