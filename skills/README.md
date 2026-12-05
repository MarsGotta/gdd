# The GDD skills

You ask your agent for a filter by instrument in your songbook. One agent writes down with you what has to pass, another builds the checks, a third does the work, and a reviewer that heard none of it reads the change against what has to pass, and runs it when the risk calls for it. You hear about it when it needs you, and when it's in.

That's a lot to explain every time, so it's written down once, in eight skills. A skill is a file of instructions your agent loads when it needs it. They use what your project already has, its tests, its linter, its CI and git, and one command of their own: the layer, `gdd`, which keeps the order of every change, counts its limits and writes its log, so that no agent keeps that bookkeeping from memory. The agents keep the judgment: what to brief, the tests, the code, the review and what they tell you. The layer comes as source with the skills, and your agent builds it in your project the first time it's needed. The two scripts the skills carry are offered to your project when preparing: a small runner, so that the log says what each gate took, and a counter of what a change has spent against its limits, which the layer counts the same way. If you take them, they're yours.

The blueprint follows contract `gdd/2`. The layer also reads `gdd/1` blueprints. See [the contract](CONTRACT.md) for the upgrade command.

## The five moments

```mermaid
flowchart LR
    accTitle: The five moments of GDD
    accDescr: Prepare happens with you, at the start and again whenever the blueprint has to change. Every change goes through Brief and Execute before it reaches your main branch. Once it is in use, Close waits for your verdict on whether it helped, and holds nothing up. When something slips through, Adjust adds a check to catch it in later changes in that zone. When a gate no longer adds anything, Adjust proposes relaxing or retiring it.
    P["Prepare<br/>with you"]
    B["Brief<br/>what has to pass"]
    E["Execute<br/>build, gates, review"]
    M(["Your main branch"])
    C["Close<br/>your verdict"]
    H["Adjust<br/>with you"]
    P --> B --> E --> M
    M -. "once it is in use" .-> C
    M -. "something slipped through" .-> H
    H -. "strengthen, relax or retire a gate" .-> P
    %% An empty node keeps the right side free: GitHub draws its zoom buttons there
    H ~~~ Z["zoom buttons"]
    classDef you fill:#0969da,stroke:#0969da,color:#ffffff
    classDef room fill:none,stroke:none,color:transparent
    class P,C,H you
    class Z room
```

Prepare happens in a conversation with you, at the start and again whenever the blueprint has to change: a gate was adjusted, or a change asks for one that isn't there yet. Every change goes through Brief and Execute, and it comes to you when it needs you: an approval your blueprint asks for, a decision nobody has made, a limit that ran out. If the same step fails twice for the same reason and nothing has changed, your agent tells you what is blocked and proposes one way forward. Adjust is for the day something gets past every gate, or keeps repeating, so that what it would have taken to catch it stays as a check, and when a gate stops adding anything, it proposes relaxing or retiring it. The two keep the balance.

Close comes between Execute and Adjust, as in the [Manifesto](../manifesto/): a change isn't closed when it's in, but when someone has looked at whether it helped. Its brief says, before anyone builds, what you expect from it, what will show it and where to look. Once it's in use it waits in sight, however long, and holds nothing up. When you come back to it, your agent gathers what can be seen and asks you. The verdict is yours, or belongs to whoever your blueprint names: yes, not yet or no.

| Step | You say | You end up with |
|---|---|---|
| [1. Install the skills](#1-install-the-skills) | A command or two | The eight skills in your agent |
| [2. Prepare your project](#2-prepare-your-project) | "Set GDD up in this project" | A blueprint you approved, with the gates your project needs |
| [3. Ask for a change](#3-ask-for-a-change) | The change, in your own words | The change on your main branch, and a log of how it got there |
| [4. Close a change in use](#4-close-a-change-in-use) | Which change to look at, or whether it helped | Your verdict in its log: yes, not yet or no |
| [5. Adjust the gates](#5-adjust-the-gates) | What got through, what keeps repeating, or the gate that no longer adds anything | A check that catches it from then on, or a gate relaxed or retired |

## Before you start

- **A git repository,** with git 2.38 or later. The skills use what it already has, such as its tests, its linter or its CI.
- **An agent that loads skills.** Claude Code, Codex or Antigravity.
- **[Rust](https://rustup.rs) 1.89 or later,** to build the layer, once in each copy of your project and in your CI. Without it nothing gets built, and your agent tells you so in one line. The first build downloads what the layer depends on from crates.io, so it needs the network that once.
- **macOS or Linux.** Nobody has tried it on Windows yet.
- **You, or your team.** GDD works on your own or with a team. With a team, the team approves the blueprint and anything that loosens it, as its `CODEOWNERS` say, and the author of a change approves what has to pass for it. On your own, you are both.
- **Your agent's deepest model, for Prepare, Adjust and the brief of a red change.** If it can't tell it is on it, the orchestrator says so once and goes on with your yes.
- **Protected branches, if your platform has them.** The skills work without them, but then nothing stops the agent from touching what judges it ([what they don't guarantee](#what-they-dont-guarantee)).

## 1. Install the skills

Pick your agent. Each one reads its own manifest from this repository, and each brings the layer's source, in `engine/`, next to the skills.

**Claude Code**, 2.1.275 or later:

```
/plugin install gdd --marketplace MarsGotta/gdd
```

**Codex:**

```
codex plugin marketplace add MarsGotta/gdd
codex plugin add gdd@gdd
```

**Antigravity:**

```
git clone https://github.com/MarsGotta/gdd
agy plugin install gdd
```

**By hand,** if you'd rather keep them inside your project: copy the folders whose names start with `gdd`, the eight skills and their recipes, into `.claude/skills/` for Claude Code, or `.agents/skills/` for Codex. For Claude Code, copy the subagents in [adapters/](adapters/) to `.claude/agents/` as well. Then build the layer from a clone of this repository, `sh engine/build.sh`, and copy the binary it prints to `.gdd/gdd` in your project, with `.gdd/` in its `.gitignore`.

Then check it's there:

| Agent | Command | What you should see |
|---|---|---|
| Claude Code | `claude plugin list` | `gdd@gdd`, enabled |
| Codex | `codex plugin list` | `gdd@gdd`, installed and enabled |
| Antigravity | `agy plugin list` | `gdd`, enabled, with 8 skills |

From a plugin, the names carry its prefix on Claude Code and Codex: `gdd:gdd`, `gdd:gdd-build` and so on. You rarely type them, because `gdd` loads by itself and launches the rest.

To get a newer version later, the [commands to update](../README.md#install) are next to the ones that install.

## 2. Prepare your project

**You say:**

```
Set GDD up in this project
```

**What happens.** The orchestrator loads `gdd-prepare` and sits down with you to decide what is delicate in your project and which gates it needs.

1. **It looks things up, and proposes first.** In a new project, or when you leave the decisions to it, it looks up what a project like yours has to protect, the rules of its sector and the tools that are current for its stack, and keeps a copy of each source. Then you get the usual zones and gates for a project like yours, to correct what doesn't fit, with what comes from a source told apart from its own defaults. It asks only what changes a zone or a gate: money, accounts and permissions, personal or regulated data, the stack, what can't be undone. It also asks, before one happens, which gates an emergency may defer and who can approve that. And it asks what the gates should read: a design or a prototype to follow, documents, the MCP servers of your tools. Having nothing is an answer, but the layer records no blueprint before you've given one. When there is a design to follow, one of the gates it proposes has a reviewer compare each screen a change touches with its design, one by one.
2. **You mark the zones.** A zone is a set of paths with a color, by how much damage a change there can do: green, yellow or red. What no zone covers is never green: the orchestrator judges it in each change, tells you why, and asks when it can't tell. Before you approve, it tries the blueprint on recent changes, or on the work you have planned if the project is new. You get two lines. The first gives the counts in terms of the parts of your product that need more or less care and says where earlier fixes fell. The second tells you which areas the gates would miss. If a zone needs changing, you get the reason.
3. **You agree on the rules of your product.** From your project's data and what it looked up, it proposes three to seven things that must never happen, whatever part a change touches (in a diary: only you can see a private entry), for you to put in your own words. They go in the constitution, and every brief is checked against each one.
4. **You agree on the gates.** You, or your team, choose which gates your project needs. They differ with the discipline and the project, and you start with the ones the first changes need: a new one arrives when a change asks for it. A gate is what judges the scenarios, such as the tests, a reviewer or a person's approval. A check is one thing that gate looks at in a change. The blueprint gives each gate its own trigger and says which gates each color requires. Each gate's Gherkin feature is its specification. It says when the gate applies and what it rejects. The trial of the project's gates compares each feature with the blueprint. More risk means more checks at the same gates. For each red zone you also get three to five proposals for what must never happen there, drawn from your sector and your data. You can correct them with the blueprint. The reviewer answers each approved rule whenever a change touches that zone, with a test where possible. Green and yellow get their own rules on request, when a change brings a risk none covers, or through adjusting. With the defaults, the following run each round: the seal, the tests of the change, lint and types, and a scan that keeps secrets out of the repository, under two minutes together. Then once, before the reviewer, what takes longer, such as one browser test of what the change touches when it touches what a person sees. A threshold of coverage comes in only when adjusting, at its tool's own default. Mutation testing, in software, is there from the first yellow change with checks, as a gate that only reports. The dependency manifests go in a zone where a person reviews, so that no new dependency comes in unseen.
5. **You choose the models.** It looks at which agents you have installed and which models each one offers, and proposes one for each level: light for green changes, standard for yellow ones and for building red ones, deep for Prepare, Adjust and the brief of a red change. The reviewer works at the level of the change, on the same family of models, and on another only once it was seen to work. You say yes or correct it, and it tries each model. Where the command line can launch it, the layer runs the role, waits and records the time and reported tokens in one call. Else it uses the agent tool. If the orchestrator can't confirm its own deep setting, it tells you once and goes on with the one it has. If you'd rather it didn't, your answer lasts until the project's levels change.
6. **The protections get set up and tried.** It writes a `CODEOWNERS` file that asks for a person's review on what you or your team always approve, and gives you the rest to apply on your platform, because that takes your credentials. Then it tries four things from the environment the builder will work in, pushing to the main branch among them. If they all fail, your blueprint's `guarantee` is `platform`. If any succeeds, it's `rule`, and it tells you. Among what you apply is CI running the layer on every change: `gdd verify --all`, which fails when a log is broken, and `gdd gates`, which runs the change's gates on exactly its commit, where no agent writes.
7. **You approve the blueprint,** or your team does, with a commit or a pull request from a person. The caps of a change of each color go in it, and you set them together: the template starts at 10 minutes of work and one fix round for green, 45 and three for yellow, 60 and three for red. So does how many changes may be open at once, two in the template: one that would touch a file another open change plans to touch waits for it.
8. **The gates get set up and tried, once.** Which ones is your decision. `gdd-checks` builds them, with a tool the sector already trusts before one made for your product, unless you'd rather have that one, and `gdd-review` tries each one on purpose: it has to reject something done wrong, accept it done right, and hold when a change tries to switch it off. No change gets through its gates until they are on the main branch, although one can be briefed and built alongside them. In a project with no code yet, that is only the seal and the scan for secrets: every other gate waits for the first change that brings it something to judge, which sets up what it needs, and is tried right after it, because nobody can show a gate closing on code that doesn't exist.

**You end up with** files you can read, which make sense without the skills:

```text
AGENTS.md                    the GDD block: the cross-cutting core, under 100 words, and the map
.gdd/gdd                     the layer, which git ignores: every copy of the project builds its own
.gdd/profile.md              a few notes on how you like to work, which git ignores too: yours to read and correct
CODEOWNERS                   what you or your team always approve
gdd/
├── blueprint.md             gates, zones, colors, levels and limits
├── gates/                   features documenting the gates and zone rules
├── check.sh                your runner, if you take it: it times each gate and says what it took
├── limits.sh                your counter, if you take it: what a change has left of its limits
├── constitution.md          the stack, the commands and the rules of your product that hold everywhere
├── backlog.md               what to build, each item with its expected color
├── debt.md                  known debt, with the baseline of each gate
└── context/                 copies of the references a gate needs
```

What the Manifesto calls the blueprint is two files here. `constitution.md` holds what doesn't change from one change to the next: what your product is for and what must never happen in it. `blueprint.md` holds the rest: what is delicate, the gates, what each color asks, and when a gate may be relaxed or retired.

## 3. Ask for a change

**You say** the change, in your own words. There's no command to remember: `gdd` loads by itself in a project that has a blueprint.

```
Filter the songbook by instrument
```

If you ask for parts, or your request names more than one thing of value to whoever uses your product, your agent proposes an order before it writes any brief. That covers several things, and also one whose basic form already serves, with the rest coming after. You get one line per part with what its user gets and roughly how long it would take. The first part gives you something to try, and each part is delivered and closed by itself. A piece that serves nobody alone is never a part. Without your clear yes to the parts, the agent takes the whole request as one change and leaves it at that. When you ask for one thing with its details, it goes straight to the brief.

**What happens.** Each time the layer writes a step, it tells the orchestrator what comes next. After a step outside the layer, such as a merge, the orchestrator reads `gdd next <id>`. The orchestrator hands out the work and builds none of it. Whoever writes the checks, whoever builds and whoever reviews each work in a separate agent, which starts without the others' conversation: it gets what they left written, not how they got there.

```mermaid
%%{init: {"sequence": {"diagramMarginX": 160, "mirrorActors": false}}}%%
sequenceDiagram
    accTitle: Who does what in one change
    accDescr: You ask the orchestrator for a change. It writes the rules and their scenarios, on red a reviewer reads the brief before anyone builds, and on yellow when the change changes another zone's data, on yellow and red a second agent writes a test for each scenario and seals them, a third builds, the orchestrator runs the gates, and a reviewer with a clean context gives its verdict. You approve where your blueprint asks for a person.
    actor You
    participant O as Orchestrator<br/>gdd
    participant C as Checks<br/>gdd-checks
    participant B as Builder<br/>gdd-build
    participant R as Reviewer<br/>gdd-review

    You->>O: Ask for a change
    Note over O: Brief. Rules first, then scenarios and the risk estimate
    opt Red, or yellow on another zone's data
        O->>R: The draft brief
        R-->>O: What it leaves out
    end
    opt Your blueprint asks for brief-approval
        O-->>You: Changed rules and assumptions
        You->>O: Approve them
    end
    opt Yellow and red
        O->>C: The brief
        C-->>O: A test for each scenario, sealed
    end
    O->>B: The brief and the seal
    B-->>O: The change, on a branch of its own
    loop While a gate fails, and no limit has run out
        Note over O: The layer runs the gates
        O->>B: What failed
        B-->>O: A fix
    end
    O->>R: The change, with a clean context
    R-->>O: pass, fix or stop, and the color it found
    opt Your blueprint asks for person-review
        O-->>You: The change is ready for you
        Note over You: You approve the pull request
    end
    Note over O: Ship
```

1. **Brief.** The orchestrator starts with the rules for what you asked to change. It reads the existing rules, what the change leaves behind, the features it touches and what waits. It writes each new or changed rule in the capability's feature file, then puts the scenarios that check it underneath, including examples of what must fail. Each scenario gives one action and concrete values. The agent marks its own product choices `@assumed`. If the change can leave a question for later, it writes `@question` with no scenarios. What it takes as true of something outside your product without having seen it, it marks `@unverified`. The paths set the floor of the risk estimate and judgment can raise it. On red, and on yellow if the change alters another zone's data, a reviewer reads the brief before approval. The reviewer flags each scenario that still needs clarification to write a test. A reading can propose up to three additions, including corrections to the form of rules and scenarios. A form correction names the rule in your brief or the scenario missing its rule. Each other addition is tied to a constitution or zone rule or to money or data someone could lose. Other observations stay in the log. A brief with nothing blocking it passes. Your blueprint can give a color three readings (`readings: 3`): then three readers each take one part, what the change will do as a reader of the brief alone understood it, what it can break and what it could spare.

   The brief opens with your request, how the change closes ([step 4](#4-close-a-change-in-use)), the feature files to read, what waits and how to undo the change. Details for the roles follow. Where your blueprint asks for approval, you hear in plain sentences what the change will do, each new or changed rule, each assumption the agent made marked as its own, what it took as true without checking, any open question, what closes it and the technical decisions that concern you, grouped by what they protect and each named. On red you also see the product rules it touches and up to three things it leaves out. The scenarios are in the files you approve. Each scenario without a rule above it gets its own sentence in the message. The message stays under 200 words, 250 on red, unless you ask for more detail, and ends with one question a yes answers. Approval stands while what has to pass stays the same. Where the blueprint asks for no approval, the agent tells you what the change will do.
2. **Checks.** Another agent, never the one that will build, writes the tests of the change from those scenarios, one test for each. Before sealing, it reads each test, names a wrong solution that would fail its assertions and strengthens any test that would let that solution through. For each thing created, used up or ended, and each value changed in another zone, the test checks the outcome from the other part of the product named in its scenario. It sees each test fail for the right reason, and on red it also sees each one pass and breaks it once on purpose, then seals them. The layer asks for the proofs the color needs. When only the brief’s prose changes, the layer reuses the proofs that still cover the revised plan and asks for any missing runs. It tests only what the scenarios ask for and sends anything missing back to the brief. Only then is anything built. A green change has no brief and no scenarios and skips this step: it goes on with the gates that already exist.
3. **Build.** The builder and the checks agent use their own project worktrees. If git cannot add one, the role follows `gdd/references/role-clone.md`. The builder works on a branch of its own, with the brief and the seal. It never gets the log, or the conversation where its checks were made. It reports each product choice the brief left open so the reviewer can check it against the written rules.
4. **Gates.** The layer runs the gates on the exact change commit away from the builder, in CI or in a throwaway worktree. If git cannot add that worktree, the gates run in a fresh temporary clone. What takes longer runs once, when the rest pass. On `guarantee: rule` that copy is the best there is and it isn't out of the builder's reach, and the orchestrator says so in its summary. What the builder reports is a claim. A failing gate sends the change back with its command, exit code and last lines. A fix goes to the same agent with the seal tip and what the last builder tried. When every finding names a test sealed for this change, the checks agent corrects the tests and the new seal is merged into the change: by the layer itself when the product stays the one reviewed, and by the builder otherwise. At the round limit the builder can only merge the seal. If the product is unchanged the merge uses no build round. A product edit needs your agreement to another attempt. The builder gets product findings and findings without a file, with their citations and notes. For mixed findings the checks agent corrects the named sealed tests first. Builders and checks agents read the end of saved command output and reuse files they already read. The step records how much input the round read when the environment measures it. The first round in a new Codex session counts in full. Later rounds charge the measured difference.
5. **Review.** A reviewer with a clean context works in a fresh clone in its temporary folder. It works the color out again on what was actually touched: it can only go up, and if it rose, the change goes back to Brief. On yellow it reads the change against its brief and checks the sealed tests for weak assertions. On red it runs the change, looks for each outcome where its scenario says it should be visible and tries to make it fail. Its verdict is `pass`, `fix` or `stop`. Each finding under `fix` cites a scenario, a zone or constitution rule, your request or a gate, and on red names the command that shows it fail. If the branch moves or the gates run again before the report comes back, a fresh review checks the current change. A builder that believes a finding is wrong contests it with a line the reviewer can read, and changes nothing to satisfy it. After a fix, a fresh reviewer reports how each previous finding ended, says whether each contested one stands and retests only what changed. When only sealed tests changed, the reviewer checks those tests against the findings. A fix missing either goes back to the reviewer who wrote it, which sends its whole report again. Where you review the change, the reviewer that passes it leaves you screenshots or a short video of it, before and after, or its output before and after when it has no screen. Other improvements go to the backlog.
6. **Ship.** With every gate passed, the change is brought up to date with your main branch and the machine gates run again. Where your blueprint asks for `person-review`, the orchestrator shows you what the reviewer reported as evidence first, the pull request quotes it too, and you approve the pull request on your platform. Missing evidence holds nothing up. The orchestrator never approves anything.

**What you hear.** Your agent accompanies you: it sets the pace, says what comes next and recommends where to go, like a colleague who sits down and tells you what happened and what you need to decide. Whole sentences, about your product and not about the method, and only what matters to you. It asks you for no profile. It learns from how you write whether to explain each step or keep it short, tells you when it adapts, and keeps those few lines in `.gdd/profile.md`, out of the repository, where you can read and correct them. If your idea isn't settled yet, it shapes it with you first, one question at a time. When the change is in, you hear each product choice the builder reported on its own line so you can correct it. The detail of each gate comes only when something fails, when you have to decide or when you ask for it. When it needs something from you it asks one thing, with what it would do, so that a yes is enough. If you tell it to decide, it decides how the work gets done and stops asking about that. You still decide whether to take a request in parts. You approve the blueprint, what has to pass, anything that loosens a gate and anything that can't be undone. For the songbook filter it could go like this, in your agent's own wording:

```text
Your songbook can filter by instrument now, and it's in. Every gate passed. The first
version lost the filter when you went to the second page; it keeps it now, and the tests
also try an instrument with no songs. It won't sort by instrument yet.
```

Two commands read the trail for you: `.gdd/gdd waiting` lists every question waiting for you, oldest first, and `.gdd/gdd metrics --all --summary` shows which gates failed in the gates, which failures builders reported, which gates were skipped and why. It also shows measured time and tokens by role, gaps in those figures, first-pass reviews, the minutes a change spent after its gates first all passed, fixes missing citations in older logs, questions by kind, layer calls per change and what shipped and was reverted later.

**You end up with** the change on your main branch and its trail next to it:

```text
gdd/briefs/<id>.md               what had to pass and how it closes, on yellow and red
features/<capability>.feature    its rules and their scenarios
gdd/log/<id>.jsonl               everything that happened, one event per line, with who approved what
gdd/log/<id>.engine.jsonl        the layer's journal: each time it was called, and what it refused
```

### What each color asks for

```mermaid
%%{init: {"flowchart": {"rankSpacing": 30}}}%%
flowchart LR
    accTitle: What each color asks for, in the blueprint's template
    accDescr: Green asks for the seal, the tests, the linter and the secret scan. Yellow adds your approval of the brief before anyone builds, and a reviewer. Red adds your review of the change at the end.
    G["Green<br/>the text of a button"] ~~~ g0["brief-approval"] ~~~ g1["seal"] --> g2["tests"] --> g3["lint, secrets"]
    Y["Yellow<br/>a filter by instrument"] ~~~ y0(["brief-approval"]) --> y1["seal"] --> y2["tests"] --> y3["lint, secrets"] --> y5["review"]
    R["Red<br/>sharing private entries"] ~~~ r0(["brief-approval"]) --> r1["seal"] --> r2["tests"] --> r3["lint, secrets"] --> r5["review"] --> r6(["person-review"])
    %% Two empty nodes: g0 lines Green's gates up with the others, Z keeps the right side free for GitHub's zoom buttons
    r6 ~~~ Z["zoom buttons"]
    classDef you fill:#0969da,stroke:#0969da,color:#ffffff
    classDef room fill:none,stroke:none,color:transparent
    class y0,r0,r6 you
    class g0,Z room
    style G fill:none,stroke:#2da44e,stroke-width:2px
    style Y fill:none,stroke:#bf8700,stroke-width:2px
    style R fill:none,stroke:#cf222e,stroke-width:2px
```

The rounded blue steps are where a person approves. This is the proportion the blueprint's template brings, and yours decides: which gates each color asks for, and where a person approves, are for you or your team to decide. Whatever its color, a change also passes the gates required by the rules of the zones it touches, and it gets its reviewer. On green the reviewer checks the color and the seal, and answers any reviewer rule of the zones touched.

Each color also sets the level of the agents that work on it, light for green and standard for yellow and red, and its own limits, and your blueprint says which model each level is in each agent you work from, by the name that agent launches it with. Taking the approval of the brief off yellow, or adding a gate to a color, is for you or your team to decide.

## 4. Close a change in use

**You say** which change you want to look at, or whether it helped. Closing never starts by itself: a change in use waits in sight, however long, and the next one doesn't wait for it.

**What the brief wrote.** Three lines you approved with the rest, before anyone built: what you expected to change for whoever uses it, the signal that would show it, from where the builder can't write, and where to look. A change that promises nothing to whoever uses your product says `Nothing to close` and why. A green change with no brief file promises nothing either. If you took a request in parts, each part has its three lines, because each gives its user something, and the last one also carries a scenario that goes through all of them together.

**What waits.** When a request ends, the summary carries one line saying what is in use and waits for a verdict, with no question. `.gdd/gdd next` lists it, with how long it has been in use and what was expected.

**What happens when you ask.** The orchestrator loads `gdd-close` and goes to the place the brief named. It gathers what it sees there, each fact with its source and its date, never from the builder's report or the change's own tests. If it can't reach that place, it says so and you look. Then it puts what you expected next to what is seen and asks whether it helped: yes, not yet or no. It proposes no verdict. This one is yours, or belongs to whoever your blueprint names, and telling it to decide doesn't hand it over.

- **Yes.** The change is closed.
- **Not yet.** It stays in use and in sight, and your agent doesn't ask again until you come back to it.
- **No.** It is closed too, and nothing more is built on it. Your agent proposes one of two ways out, for a yes. If it works as written and didn't help: a new request in the backlog, or nothing if you accept it as it is. If it broke a rule or did harm: the fix is a normal change, through step 3, and an adjustment proposal, through step 5, because a gate should have caught it.

What promised nothing closes by itself once the days in your blueprint's `closing` go by with nothing recorded against it, 7 in the template. If an adjustment record names it before that, or your main branch reverts what it shipped, it waits for your verdict like the rest. Which changes promise nothing, and who gives the verdict, are in your blueprint, for you or your team to decide. A blueprint from before version 0.16 has no `closing`: there, a change that promised nothing is closed when it ships.

If putting a change in your main branch doesn't yet put it in front of anyone, say so in your blueprint with `closing.from: release`. Then a change is in use from the release that carries it, which you or your deploy record with `gdd release`, and until then it waits in sight as shipped and not in use.

## 5. Adjust the gates

**You say** which failure got through and where you found it, or what keeps repeating: the same finding, the same stop, the same reason for raising a color, the same question to you. Fixing it is a normal change, through step 3. Adjusting is the other half: what it would have taken to catch it stays as a check. Or you say which gate is in the way, and the orchestrator reads the logs for what it caught and what it cost.

```mermaid
flowchart LR
    accTitle: Adjusting, step by step
    accDescr: Something slipped through, or keeps repeating. The orchestrator finds the crack in the brief and the log, proposes the scenario that would have caught it, you or your team approve the change to the blueprint, the gate is built and tried, and every later change in that zone passes it.
    S(["It slipped<br/>through"]) --> C["Find<br/>the crack"]
    C --> P["The scenario that<br/>would have caught it"]
    P --> A(["You<br/>approve it"])
    A --> K["The gate is built,<br/>and tried"]
    K --> E(["Later changes in<br/>that zone pass it"])
    %% An empty node keeps the right side free: GitHub draws its zoom buttons there
    E ~~~ Z["zoom buttons"]
    classDef you fill:#0969da,stroke:#0969da,color:#ffffff
    classDef room fill:none,stroke:none,color:transparent
    class A you
    class Z room
```

1. **Someone who knows that part of the product confirms it.** The failure is real, and this is where it was.
2. **The orchestrator finds the crack.** It reads the brief and the log of the change that let it through, and works out which gate should have caught it and what that gate was missing.
3. **It proposes the scenario that would have caught it,** with the failing example first. It proposes a machine gate where a machine can tell, or a question for the reviewer. It never proposes a paragraph of instructions. A new line in `AGENTS.md` costs at every gate and checks nothing.
4. **You approve the change to the blueprint and its gates,** or your team does, with a pull request or a commit from a person.
5. **The gate gets built and tried.** `gdd-checks` builds it and `gdd-review` tries to fool it before it counts. When the failure got past a reviewer, the change that carried it also joins the reviewer's exam, in `gdd/exam.md`.

Adjusting never starts by itself: a change leaves one proposal at most in the backlog, and it waits for you to take it up between changes.

For each defect, the log names the gate that should have caught it and who or what found it. Either can be unknown. A proposal to relax or retire a gate records what it caught and what it cost over the same changes. The log keeps what each gate took every time it ran, so your blueprint can say what would make you simplify as a figure the logs can count. A gate, or a question of the reviewer's, that reaches it gets proposed for retirement, with what it caught and what it cost, and that's for you or your team to approve as well. A new model on one of your levels is no reason to drop a gate, which judges your product and not the model: after a few changes the orchestrator reads the logs and may propose a lighter level or lower limits for a color.

## When it stops

| You see | What it means | What you do |
|---|---|---|
| It waits for your approval | Your blueprint asks for a person there: the brief before anyone builds, on yellow and red with the template, or the pull request at the end | Read it and approve it. No agent can do that for you |
| `@assumed` above a rule | The agent chose this outcome | You can correct it. Approval is recorded in the log and leaves the tag in place |
| `@question` above a rule | The answer can wait for a later change | The question stays visible in the feature file |
| `@unverified` above a rule | The change takes this as true of something outside your product, and nobody has checked it | It is the first thing looked at when you close the change |
| A gate failed | A fix round. The builder gets the command, its exit code and its last lines | Nothing, unless a limit runs out |
| `fix` from the reviewer | The checks agent corrects the named sealed tests first. The builder merges any new seal and takes the remaining findings | Nothing |
| The builder contests a finding | It gave a line that it says answers the finding, and changed nothing for it | Nothing: the next reviewer says whether the finding stands. One it keeps isn't contested again |
| `stop` from the reviewer | The change doesn't go in, whatever else the answer says | Read why |
| The color rose | The change touched something more delicate than the brief expected, so it goes back to Brief | Approve the new brief, if that color asks for it |
| `CANNOT:` and a reason | A role stopped because the change doesn't fit as it was briefed | If the checks agent returns a test finding as a product defect, the builder takes every finding. Otherwise the brief gets a new version. It comes back to you if what has to pass changes and its color asks for your approval |
| The `seal` gate failed | Something that judges the change was touched | The change stops, and the orchestrator tells you |
| A limit ran out | The change used its allowed attempts, time or cost. A finished build still gets judged. | The agent says what works, what is missing and what one more attempt buys. If other work needs this one, the agent asks for the extra attempt and your yes grants it. Otherwise it proposes leaving this pending, or defers it if you delegated. |
| A change is larger than expected | Its size goes to the reviewer and in one line of your summary | Work continues. |
| A gate fails without the change too | Debt not yet in `gdd/debt.md`, or an unstable gate. Meanwhile nothing gets built under it, because nothing would get through | It proposes one way out and you say yes or no: recording debt and quarantining a gate are decisions for you or your team, never for an agent |
| An emergency | Nobody skips a gate, the person included, and no gate is lowered or retired inside a change. Your blueprint lists the gates an emergency may defer and who can approve it | The person named there approves the deferral. It is theirs to ask for, never the agent's to propose. The log records who and why, and the change ships owing those gates. Right after, the layer runs what it left on what shipped, and until it has, the change can't be closed with a yes. The review and your own approval are never left |
| You doubt something is worth building | Your agent offers a short look first, with its time agreed and nothing built, and tells you what it saw: go, not yet or drop it | Dropping it is yours. It's kept in the backlog with your reason, and nobody proposes it again as new |
| A green change leaves nothing for a reviewer to judge | Where your blueprint's green says `reviewer: when-needed`, a change that stays in green zones and touches nothing that judges it goes in on its machine gates alone | Nothing. Any other change still gets the reviewer |
| A red change has no way to undo it written | Nothing red ships without one. Its brief says `Undo:` and how, or `No way back:` and why | With no way back, the decision is yours: it's logged as a waiver, with your name and why, for that brief alone |
| A change moved on after you approved it | Your approval holds for the commit you saw | Review it again |
| A gate runs past its time | It's stopped and counts as failed: an hour, unless its `timeout` in your blueprint says otherwise | Nothing: the fix round takes it |
| You work in a team | Each zone of your blueprint can name who answers for it | Their yes is the one asked for when a change touches it, and the approval waits until each of them has given it |
| You think a change's color is too high | An agent only raises a color: lowering it is your decision | Say so, with why. It's logged with your name and your words, and the next reviewer hears them. It never goes under what your zones give: for that, change the zone in your blueprint |
| Your agent can't launch other agents | It gives you one line per role | Open a new session on the model it names and paste that line |
| The layer refused a step | A step out of order, a file that changed after it was sealed, a cap with no room left, a question still waiting for you | Nothing: it says why and what to run instead, and your agent does that |
| The layer isn't there | Each copy of the project builds its own, and this one couldn't | Install Rust, and your agent goes on |

A fix never goes into a looser gate. When a check looks wrong, only whoever wrote it or a person corrects it, never the agent that has to pass it.

## Reference

### The eight skills

| Skill | Who loads it | Moment | What it leaves |
|---|---|---|---|
| `gdd` | The orchestrator, on its own, when you ask for any change | All five | What comes next, and who gets launched |
| `gdd-prepare` | The orchestrator, with you | Prepare | The blueprint, with the gates the project needs, and the constitution |
| `gdd-brief` | The orchestrator | Brief | Rules, scenarios and the expected risk |
| `gdd-checks` | Another agent, never the one that builds | Brief, and after Prepare and Adjust | Sealed checks for a change, or project gates proved in setup |
| `gdd-build` | The agent that goes through the gates | Execute | The change, and the facts that prove it |
| `gdd-review` | The reviewer, with a clean context | Brief on red, and Execute | What a brief leaves out, before anyone builds; then its verdict, and the risk worked out again |
| `gdd-close` | The orchestrator, when you ask about a change in use | Close | What can be seen against what the brief expected, and your verdict in the log |
| `gdd-adjust` | The orchestrator, with you | Adjust | The crack and the check that would have caught it, or the proposal to retire a gate |

Next to them, [gdd-recipes/](gdd-recipes/) holds the recipes: what an area usually needs, for software, for the web, for a design to follow and for a team that keeps its work in a tracker. `gdd-prepare` opens the ones for your product's areas before it proposes the gates, and `gdd-checks` before it writes the tests. A kit, when the engine brings one, will carry its area's recipes along with the rest.

What was decided about them, and why, is in [DESIGN.md](DESIGN.md). Every file they leave in your repository, with its template, is in [CONTRACT.md](CONTRACT.md): an engine will read and write those same files, so what you set up today will still serve you later. The mapping of each role to its skill, for each agent, is in [adapters/](adapters/).

### What they don't guarantee

Without an engine, the agent not touching what judges it is a rule: the skills tell it so and then check that it hasn't, but nothing stops it. The layer keeps the order and the evidence, but while an agent runs it, it is within the agent's reach like any file of the repository: what holds it to account is your CI. Your blueprint says which of three degrees you're at.

| `guarantee` | What keeps the builder away from what judges it |
|---|---|
| `rule` | The skills tell it, and the `seal` gate finds out afterwards |
| `platform` | Protected branches and your platform's permissions, each one seen closing when you prepared |
| `engine` | An engine. [T-minus](https://github.com/MarsGotta/t-minus) is still in development |

## Keeping them in line

`python3 scripts/check_skills.py`, from the root of this repository, checks that every skill's templates match the contract, that each skill keeps to its design, and that every command of the layer a skill names is one the layer has. `python3 scripts/check_commands.py` runs the git commands the skills give in a throwaway repository, and checks that every command of the orchestrator's table parses. And [`evals/`](../evals/) holds scenarios that check, with a real model, how an agent behaves with the skills. All of it is for this repository: your project doesn't need it.
