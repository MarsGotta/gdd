---
name: gdd-adjust
description: Adjusts the gates of a Gate-Driven Development (GDD) project, adding a check after something slipped through or keeps repeating, relaxing or retiring a gate that adds nothing, or exploring a zone. Loaded by the GDD orchestrator, with the person, when a failure gets past the gates, when the logs show it coming back, or when a gate costs more than it catches. Not for fixing the failure itself.
license: MIT
metadata:
  version: "0.22.0"
  contract: gdd/1
---

# Adjusting

Gates are adjusted on what is known of them: what each one rejected, what it cost and what got past it. Adjusting is one of three things. Strengthening: when something slips through, fixing it isn't enough, and what it would have taken to catch it stays as a check, so that it can't get in that way again. Relaxing or retiring: a gate that no longer catches anything, or that costs more than it protects, is relaxed or retired, on the same evidence. Exploring: looking at a zone on purpose, with no script, finds the gates it lacks before something slips through. You do it yourself, as the orchestrator, with the person, and it needs the deep level, as `gdd` says. It never starts by itself, and only between changes: a change leaves one proposal at most in the backlog, for the person once it ends, and adjusting starts when they take it up or ask.

In every command below, run the project's `.gdd/gdd` first. Use `gdd` on the path only if `.gdd/gdd` is unavailable and `gdd --version` names the GDD layer.

## What counts

- **What slips through:** a failure that got through every gate and was found later, by a person, in production, at Close when the person's no says it broke a rule or did harm, or by a reviewer where a machine check should have caught it.
- **What repeats:** the same finding, the same stop, the same reason for raising a color or the same question to the person, in several logs.
- **What no longer adds anything:** a check, a question of the reviewer's or a row of its exam that the person says is in the way, or that reaches the figure the blueprint gives for simplifying. Go to Reading the logs, and then to what you propose.

For a failure, before anything else, ask someone who knows that part of the product to confirm it is real and where it was.

## Finding the crack

Read the brief and the log of the change that let it through (`gdd/log/<id>.jsonl`), and name the check that should have caught it. Record the check that found it, or who found it and where. Use the blueprint’s check ids so later changes can be counted against the same gate. Look for what the gate was missing:

- no gate covered that behavior;
- a check passed without the behavior, because it was hollow;
- the path fell in no zone, or in a zone with too low a color;
- judgment didn't raise the color, or raised it for the same reason again and again;
- the gate didn't get the context it needed;
- the reviewer had no question about it on its exam.

## What you propose

- **The scenario that would have caught it,** with its bad case first, in `gdd/gates/<zone>.feature` (`assets/gates.feature`), tagged with the check that will cover it. Preparing already proposes rules for red zones. Adjusting can add one to a zone of any color.
- **The check.** If a machine can check it, it goes to the blueprint and `gdd-checks` builds it, climbing the ladder from what the stack already brings, and its bad case goes under `Rule: It closes` in the feature of its gate. If no machine can, its scenario is tagged with the reviewer's check, and it becomes a question of the reviewer's exam.
- **A check of planted faults, or a threshold of coverage,** when the tests proved weak: a reviewer found one that passed without its behavior, or a failure got past tests that ran its lines. A check of planted faults plants wrong versions of what a change adds and sees its checks catch them; its form is in the area's recipe, in `../gdd-recipes/`. In software the recipe brings it from the first yellow change: propose it where it's missing. Propose it for the color where that happened, before the review, as a check that only reports, `state: reports`, whose survivors the reviewer reads as a map, at its tool's own default, looked up on the tool's own page and never from memory, and never the highest.
- **A pathspec or a zone,** when the same reason for raising a color keeps coming back: what judgment finds today, git checks tomorrow.
- **A rule, when the person keeps being asked the same thing.** Their answer becomes a rule of its capability in `features/<capability>.feature`, through a normal change, so the next change reads it without asking. Propose it in their words, and never decide the answer for them.
- **A reduction or removal,** with the same evidence as an addition. When a check, a question of the reviewer's or a row of its exam reaches the figure the blueprint says would make the team simplify, plant its bad case and see it still rejected, and then propose relaxing or retiring it: how often it ran, what it caught, what it cost and what it would let through from then on. A retired check takes with it what its gate's feature says of it. Open `references/reduction.md` when proposing either change so the evidence goes into its record.
- **Never a paragraph.** A new line in the constitution or in `AGENTS.md` costs at every gate and checks nothing.

You write the proposal as a change to `gdd/blueprint.md` and `gdd/gates/`, and the person approves it: a pull request, or a commit of theirs, never one you make or offer to make for them. Until then it is a proposal, and you say so: nothing is added or retired yet. Every adjustment changes the blueprint: it is Prepare again, and it takes their yes. Then the check gets built and tried before it counts, as the backlog item `gates-<zone>`, the way the standing checks were: the `gdd` skill's reference `standing-checks.md` says how. Tell the person what that trial leaves under `LATER:` and put it in the backlog, without waiting: the gate stays as they approved it unless they change it. Fixing the failure itself is a normal change, through `gdd-brief`, and so is anything this leaves in the backlog.

## The reviewer's exam

Every confirmed failure that got past a reviewer becomes a question, in two places. Its scenario, tagged with the reviewer's check in the zone's gates, is asked of every later change there. And the change that carried it goes to `gdd/exam.md` (`assets/exam.md`), as the two commits of the main branch it shipped between, so it can be shown to a reviewer again.

Run the exam when the reviewer's model, its instructions or its tools change, and once before that, to have a mark to compare with. For each row, launch `gdd-review` in a fresh clone in its temporary folder at the row's `To`, with its `From` as `<start>` and the brief that change had, and nothing that tells it this is an exam. It catches the question when its verdict isn't `pass` and it names what the row says. Keep a good change or two among the rows, which it has to pass: a reviewer that rejects everything would get full marks. Write the `exam` step: `gdd step blueprint exam --level <level> --model <model> --asked <n> --caught <n>`, and a `--missed <id>` for each it missed. If the new reviewer catches fewer than the one it replaces, the change of reviewer doesn't stay, because catching real failures counts for more than saving rounds.

## Reading the logs

When asked, or now and then, compare the project with itself. Count before you read: `gdd metrics --all --summary` gives the counts, and `gdd metrics --all --format csv --out <folder>` the tables behind them, including separate rows for gate checks, builder claims and adjustment proposals. Open only the logs that stand out.

What to look for:

- **Per gate:** how often it failed in the gates and how often the builder saw it fail. Read the reasons for skips, the confirmed defects and the measurements behind the cost: the seconds of its checks in `checks`, the seconds and the tokens of the reviewer's reports in `steps`, and the wait after each `ask` in `asks`. If it always fires for the same thing, that thing can be caught earlier.
- **Per zone:** if its color rises often, it's badly marked; if almost everything comes out red, the blueprint marks too much.
- **Per color:** how many of its shipped changes the main branch reverted later, in `undone` of `changes` and in the summary. Ask why each one was reverted: when it was for a failure, that failure slipped through, and you find its crack like any other. None reverted says little: the layer sees the line `git revert` writes, not an undoing by hand or a fix with another change on top.
- **Per question:** what was asked where `kind` is `decision`, in `what` of `asks`. The same one in several changes is a question the project hasn't answered where agents read. An approval or a close is asked every time by design.
- **Per approval:** the time from its `ask`. One that comes seconds later may be a blind yes, and one that waits for hours may mean nobody was told: two times in the log say when, never how it was read, so ask the person before you count either. Then what it corrected: how many briefs of each color came back from their approval with a correction, in the summary and `brief_corrections` in `changes`. Where a color's approvals keep correcting nothing, propose taking `brief-approval` out of that color, as a reduction, with that count and the waits it cost. One approved seconds after its ask may have corrected nothing because nobody read it: it is never evidence of a useless approval.
- **Per change:** the time from its first event to its `ship`, and how many times it asked for a person.
- **Per limit:** each cap's `_used`, `_allowed` and `_raised` in `changes`, by color. When the person keeps raising the same cap of a color with a waiver, the blueprint's value is too low for what that color takes here: propose the value those changes needed. Like any change to the blueprint, the person approves it.
- **Per reviewer:** how many of its findings ended as `false` or `minor`, in `findings`. That is its noise.
- **Per level:** a `model` in a report that is neither a name its level has in the blueprint's `levels`, in any environment or under `reviewer`, nor the model a `prepare` step saw that name launch. That role ran on something else: tell the person.
- **Per round:** if an agent gives up or disputes the same thing every time, or the reviewer takes long to pass a change, the brief or the checks are wrong.
- **Per state of a check:** `adjust-flaky-<check>` is a check that passed and failed on the same commit, in quarantine if the blueprint says so: find why its answer changes, or propose retiring it. `adjust-blocks-<check>` is one that only reports and caught something the builder then fixed: propose making it block. A check new to a project can come in with `state: reports` and earn its blocking that way, never on red.
- **Per figure:** an item `adjust-tests-<color>`, `adjust-approval-<color>` or `adjust-silent-<check>` in the backlog is one the layer opened when a figure of the blueprint's `adjust` crossed. Start from its numbers, and propose as from any other evidence. An item `explore-<zone>` asks for an exploration on purpose: open `references/exploring.md`.
- **Per escape:** each change briefed with `--fixes`, in `fixes` of `changes` and the summary, is something that got through. Propose its record, naming in `--change` the change it fixed, what should have caught it, even `none`, and who or what found it: the fix closes once that is recorded, and what to record is the person's.
- **Per change at once:** the layer's refusals `paths-shared` and `parallel-full`, and `behind-main`, a change that had to take in what the main branch changed before it shipped. Where catching up keeps costing rounds, propose lowering the blueprint's `parallel`; where changes keep waiting for room and nothing collides, raising it.
- **Per check of a change:** how many changes of each color the review sent back to whoever wrote their checks, in the summary and `reviews_to_checks` in `changes`, each one a whole round. Read what those findings said and how they ended: where weak checks keep coming back on a color, propose a check of planted faults for it, as **What you propose** says.
- **After a level's model changed:** the changes since, against the ones before at the same color: rounds, findings, and what each cost. A model that gets through in fewer rounds may let that color run on a lighter level, or with lower limits: propose it. It is no reason to retire a check, which judges the product and not the model.

Compare it with the blueprint's baseline, and with what the team wrote there that would make it simplify.

## Loosening

Retiring a gate, or a question of the reviewer's, that no longer adds anything, dropping an approval a color asked for, lowering a color or a level, or recording new debt all change the blueprint, so the person approves them, and they never happen on their own. Before deciding a gate adds nothing, check that it still closes: a gate that never fires can mean quality, or that it detects nothing. Never propose weakening what red asks on your own, whatever a figure says: that starts with the person. Where red asks for the check too, propose it for the colors below.

## Gotchas

- A check that shows up as unstable three times or more gets a small change of its own that makes it stable without weakening it: no higher timeouts, no skipping.

Naming the change in `--change` keeps one that promised nothing from closing by itself: it waits for the person's verdict. Record the proposal with `gdd step blueprint adjust --result <proposed or approved> --change <id or none> --crack "<where>" --scenario "<file and Rule, or none>" --proposal "<blueprint change>"`. Give `--action` (`strengthen`, `relax` or `retire`), `--expected-check` and `--caught-by` when known. Use `none` when there was no check or no defect. Omit an unknown attribution so the log records the gap.
