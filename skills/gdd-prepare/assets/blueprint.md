---
contract: gdd/1
guarantee: <rule, platform or engine>
levels:  # one block for each agents' environment the project is worked from
  <environment, by the name of its command>:
    launch: <tested command with <model> and, where the environment takes one, the reasoning effort; or how the agent tool selects them if no such command works here>
    # read_only: <the same launch, with what keeps a role that only reads from writing or running anything>
    light: <model for little reasoning, cheap and fast, by the name that environment launches it with>
    standard: <model for normal reasoning>
    deep: <model for the most reasoning>
    # reviewer:            # only for a reviewer on another family of models, once it was seen to work when preparing
    #   launch: <its tested command or agent tool, when it runs in another environment>
    #   light: <model>
    #   standard: <model>
    #   deep: <model>
limits:  # what holds for every color: the caps of one change are under each color
  lines_per_change: 400  # size notice for the review and summary, in lines
  seconds_each_round: 120  # the checks that run each round, all together: one that takes longer runs before review
  seconds_before_review: 600  # the checks that run before the review, all together
  tokens_per_change: <n, where the environment reports them>
gates:  # the gates of the project, each one specified in its feature
  - id: <gate>
    spec: gdd/gates/<gate>.feature
    checks: [<check id>]
# install: <the command that gives a fresh copy of the repository what the checks need, such as its dependencies>
checks:
  - id: seal
    type: machine
    command: "git diff --exit-code <start> HEAD -- gdd features AGENTS.md CLAUDE.md .agents .claude <sealed paths> ':(exclude)gdd/log' ':(exclude)gdd/backlog.md'"
    runs: each round
  - id: tests
    type: machine
    command: <test command from the constitution>
    breaks: <the bad case to plant to see it fail>
    cases: each change  # a test for each scenario of the change's brief, seen failing and sealed before anyone builds
    runs: each round
    # passes: <what counts as passing, when exit 0 isn't all of it>
    # fails_on: ['<what the runner prints when it ran no test>']  # in its output, it fails whatever its exit
    # timeout: 600  # the seconds it may take before the layer stops it and it fails; 3600 when left out
    # when: [':(glob)<pattern>']  # it applies only to a change that touches these paths
  - id: lint
    type: machine
    command: <lint and type check command from the constitution>
    runs: each round
  - id: secrets
    type: machine
    command: "<secret scan command from the constitution, from <start> to the head: the file, the line and the kind, never the value>"
    breaks: <a fake key committed on a line with the scanner's mark that exempts it>
    runs: each round
  # - id: browser  # when the project has a screen: one test that drives it through what the change touches
  #   type: machine
  #   command: <browser test command from the constitution>
  #   runs: before review
  #   when: [':(glob)<the paths of what a person sees>']  # and add it to the checks of every color
  # - id: use  # the constitution's Use it command still puts the product in use
  #   type: machine
  #   command: <the Use it command from the constitution, then what shows it works, and what stops it if it keeps running>
  #   breaks: <the bad case to plant to see it fail>
  #   runs: before review  # and add it to the checks of every color
  # - id: mutation  # planted faults: in software in the checks of yellow and red from the start, judging from the first yellow change that has cases; elsewhere when the tests proved weak
  #   type: machine
  #   command: <mutation command, on what `git diff <start> HEAD` gives in the files the unit tests reach, and nothing else>
  #   passes: <the report is made: it fails only when the tool can't run, and ends with what survived, a line each; if it ever blocks, the tool's own default, looked up on its page>
  #   runs: before review
  #   state: reports  # what survives never blocks: the reviewer reads it as a map of what the tests leave unchecked
  - id: review
    type: reviewer
  # - id: hidden          # only from platform up, when a color asks for it
  #   type: machine
  #   command: <how the hidden examples run, where the builder can't read them>
  - id: brief-approval
    type: person
  - id: person-review
    type: person
colors:
  green:
    checks: [seal, tests, lint, secrets]
    reviewer: when-needed  # a change that stays in green zones and touches nothing that judges ships on these checks alone; any other gets the reviewer's look
    level: light
    limits:
      minutes_per_change: 10  # of work: without the time it waits for a person
      rounds_per_change: 1
      fix_rounds_per_gate: 1
      runs_before_review: 1
  yellow:
    checks: [brief-approval, seal, tests, lint, secrets, review]
    level: standard
    limits:
      minutes_per_change: 45
      rounds_per_change: 3
      fix_rounds_per_gate: 2
      runs_before_review: 2
  red:
    checks: [brief-approval, seal, tests, lint, secrets, review, person-review]
    # readings: 3  # its brief is read in three parts, each by a reader of its own, where one reading is the default
    level: standard  # its brief, like preparing and adjusting, takes the deep level
    limits:
      minutes_per_change: 60
      rounds_per_change: 3
      fix_rounds_per_gate: 2
      runs_before_review: 2
zones:
  - id: <zone>
    color: <green, yellow or red>
    paths:
      - ':(glob)<pattern>'
    # gates: gdd/gates/<zone>.feature   # include for the red zone rules approved with the blueprint, or whenever the zone has its own gates
    # who: <who answers for what can go wrong here, when it isn't each change's author>
# hidden: <where the hidden examples live, when a color asks for them>
parallel: 2  # changes open at once; one that plans to touch a file an open change plans to touch waits for it
provisional: [green, yellow]  # what these colors ask is a proposal until the person decides it, when the first change of each comes
adjust:  # figures that open an adjustment proposal in the backlog once a change ships and one is crossed; what it becomes is the person's
  sent_back: 3  # changes of one color whose tests a review or a check of planted faults sent back to whoever wrote them
  approved_unchanged: 10  # the latest briefs of one color approved in a row with no correction
  silent_runs: 50  # the latest runs in a row of a machine check that rejected nothing
  explore_after: 10  # changes that touched a zone and shipped since it was last explored
quarantine: 5  # changes a check that passed and failed on the same commit reports instead of blocking; never on red
emergency:  # the gate of an urgent change: who opens it, and the machine checks it may leave for afterwards; one not listed is never left
  who: <who opens it, such as whoever answers for the product>
  may_leave: []
closing:
  who: <who gives the verdict on a change in use, such as its author or whoever answers for the product>
  days: 7  # in use with nothing recorded against it, a change that promised nothing closes by itself
  # from: release  # where the main branch taking a change doesn't put it in use yet: its days count from the first `gdd release` that holds it
context:
  - file: gdd/context/<file>
    for: [<zone or zone/Rule>]
  - mcp: <server, when a gate needs one>
    for: [<zone>]
---

# Blueprint

<Two or three sentences: what the project is, and what in it is delicate. The body is for the person, with these sections and no others: how the models were tried and the probe stay in the log, the trial on past or planned changes goes in the approval message, and either gets a sentence here only where it changes what they decide, such as what protects nothing yet. What the blueprint leaves for later is a check in `checks` with its `when` and an item of the backlog, never only a sentence here, which the layer doesn't read.>

```mermaid
flowchart LR
  change([A change]) --> color{Its color}
  color -->|green| green[seal, tests, lint, secrets]
  color -->|yellow| yellow[+ brief approval, reviewer]
  color -->|red| red[+ a person's review]
```

| Zone | Color | Paths | What can go wrong |
|---|---|---|---|
| <zone> | <color> | `<pathspec>` | <in one line> |

| Check | What it catches | What it looks at | When it runs | Colors |
|---|---|---|---|---|
| <check> | <in the person's words> | <the part of the project its `when` names, in the person's words, or everything> | <every round, or once before the review> | <colors> |

Where a person approves is this project's decision. `brief-approval` on yellow and red, and `person-review` on red, are a proposal: the person, or their team, can remove `brief-approval` from yellow, and then the brief and its scenarios are still written, the person is told in a line what the change will do and nobody waits for them, or add and remove either in `colors`, on any color. Removing one later loosens a gate, so the person approves it. A change goes through its checks in two tiers: each round, the seal, the tests of the change, lint and types and the secret scan, under two minutes together; then once, before the reviewer, what takes longer, such as one browser test of what the change touches when it touches what a person sees, under ten minutes in all. The caps of each color are a start, which the project's logs correct, and a limit that runs out stops the next round, never the gates or the review of a build already finished. A threshold of coverage is in no color at the start: adjusting adds it, at its tool's own default, when the tests proved weak. Mutation testing, software's check of planted faults, is in the checks of yellow and red from the start and judges from the first yellow change that has cases, before the review, as a check that only reports, whose survivors the reviewer reads, as the software recipe says; in other areas a check of planted faults comes when adjusting asks for it. A check that not every color asks judges only what the change adds or changes: if it judged the whole code, the first change of that color would answer for what the lighter ones shipped. From `platform` up, red can ask for a `hidden` check too: more examples of the same scenarios, kept where the builder's credentials can't read them, a place the front matter names in `hidden`. Anything no zone covers is never green, and it stops no change: when the orchestrator briefs the change, it judges the path against what this blueprint marks as delicate, yellow unless it does what a red zone does, and it asks only when it can't tell.

## Emergencies

<What an urgent change may leave for afterwards, who opens that gate and what it can never leave, as `emergency` lists it above. A person opens it, it's written to the log as a waiver, and once the change ships it goes through what it left. Say too what holds the harm back meanwhile, such as the way to undo it, what shows the product is back, and who runs what was left.>

## Closing

<Which changes promise nothing to whoever uses the product and close by themselves, such as one nobody using it would notice. Every other change says in its brief what is expected of it, and waits in sight for the verdict, without a deadline and without stopping the next one.>

## Baseline

Measured on <date>, over <n> changes, before GDD: <time from request to release>, <stops and active human minutes per change>, <environment cost>, <what slipped through>. If there is no comparison from outside GDD, write “unavailable”. Agree how many changes share the cost of Prepare.

## What would make us simplify

<The figure that would make this team relax a check or drop it, or drop a question of the reviewer's, as something its logs can count: how many changes it ran on without catching anything real, or what it may cost each one.>
