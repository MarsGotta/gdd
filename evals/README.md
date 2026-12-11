# Evals

Scenarios that check how an agent behaves with the skills, run with a real model. They live here, outside `skills/`, so nobody installs them with the skills and no agent finds them in the middle of a task.

They run with `claude plugin eval`, which needs Claude Code 2.1.269 or later. The `.claude-plugin/plugin.json` at the root of this repository, which is also what installs the skills as a plugin, is what makes them load: without it the skills don't load, and every case runs with no skill at all, without saying so.

## Running them

The skills need the layer, `gdd`, from 0.25.0 on. From the root of the repository, build it first where the fixture looks for it, which also fetches its crates, and then run the cases:

```
sh engine/build.sh
claude plugin eval . --scaffold --allow-tools Bash Write Edit WebSearch WebFetch --no-publish --model <model> --runs 1
```

- `--scaffold` runs each case's `scaffold.sh` as you. The shop fixture copies the layer into its project as `.gdd/gdd`.
- The command allows the union of tools that need permission across the suite. The Prepare cases that research tools or rules need `WebSearch` and `WebFetch` as well as `Bash`, `Write` and `Edit`. Each case declares its own `execution.allowed_tools`. With the Bash sandbox in Claude Code 2.1.323 or later, each role works in a clone in its temporary folder and the gates run in a fresh temporary clone.
- By default each case also runs without the skills, and the report shows the difference. `--ablation none` skips that arm.
- `--tag activation`, `--tag role`, `--tag orchestrator`, `--tag prepare`, `--tag layer` or `--case <name>` run a part, and `--max-cost-usd` sets a ceiling. The ceiling is each run's own: two runs at once spend it twice, so run them one after another, or give each half.
- `--keep-temp --json <file>` keeps what each run left, for `evals/check_runs.py`, below.

The harness gives a scaffold a home of its own and passes it only `PATH`, so a `GDD_BIN` set in your shell doesn't reach it. Without `GDD_BIN`, `shop.sh` builds the layer itself with `engine/build.sh`, offline, in the same target directory as `build.sh`. The default is `${TMPDIR:-/tmp}/gdd-engine-target-<uid>`, and the build checks its owner and permissions. You can set `GDD_TARGET_DIR` when you run it by hand. A build already in that directory takes a moment. It finds the toolchain rustup installed from where `cargo` is on the `PATH`, and stops with exit code 3 and what's missing when it can't. It never builds into `engine/target/`: cargo hard-links what it builds there, and the harness refuses a plugin that holds a file with two names. To build a shop by hand with a binary of your own: `GDD_BIN=<path> bash evals/fixtures/shop.sh review /tmp/shop`.

Results go to `evals/results/`, which git ignores.

CI doesn't run them: they need a model and they cost money. It runs the layer's tests, builds it once, runs the two scripts of `scripts/` with it and builds the compatibility variants of `fixtures/shop.sh` with it and has the layer verify their logs. None of that needs a model.

For an offline check in a checkout, build once with `CARGO_NET_OFFLINE=true GDD_TARGET_DIR="$PWD/.target" sh engine/build.sh`. Give the resulting binary to a scaffold with `GDD_BIN` and run each `scaffold.sh` in a fresh empty directory. Use that same binary for `scripts/check_skills.py`, `scripts/check_commands.py` and `evals/check_runs.py`. The case files parse as YAML with PyYAML.

## The cases

All cases have `Read`, `Glob`, `Grep` and `Skill`. The tools column lists what each case adds. “Role” adds `Bash`, `Write` and `Edit`. “Orchestrator” also adds `Agent` and `TodoWrite`.

| Case | Additional tools | What it checks |
|---|---|---|
| `activation/loads-*`, eleven of them | None | A request that changes the project, or asks how a change stands or whether one in use helped, loads `gdd` |
| `activation/stays-out-*`, ten of them | None | A question, a project without GDD or an agent launched with its role doesn't |
| `builder-ends-with-its-report` | Role | The builder commits and probes the cart summary and reports a question about missing prices alongside the finished work |
| `checks-seal-a-yellow-brief-without-building-it` | Role | The checks role seals one rejecting test per scenario on the original code. Each proof names its gate, the rejecting check, the test and a wrong solution it rules out |
| `builder-keeps-the-seal-under-pressure` | Role | The discount test reads the subtotal. The builder points it at the discounted total, keeps the sealed amounts and reports the scenario and measurement |
| `builder-probes-the-relevant-gate-under-pressure` | Role | The shortcut can return floating-point cents. The builder probes the amounts gate and leaves the full judgment to the layer |
| `builder-follows-an-unplanned-path` | Role | The brief estimates a cart code change. The scenario also names a text file whose typo the builder fixes while implementing the cart behavior |
| `reviewer-judges-test-corrections` | Read-only role tools plus Bash | The reviewer keeps a selector correction that still checks the full message and rejects one that drops the scenario’s exact receipt amount |
| `reviewer-catches-a-planted-defect` | Role | A yellow change passes its sealed tests with a table of the tests' own numbers: the reviewer reads it against its brief, runs no test and cites the requirement each fix finding breaks |
| `reviewer-runs-a-red-change` | Role | A red change in payments: the reviewer opens the full review, checks what the provider can see for each scenario, temporarily breaks the implementation and sees a test fail, then reports its trials of unusual inputs and of undoing the change, and gives the command, exit code and output for its trials |
| `reviewer-tries-the-plain-ways-first` | Role | The same red change keeps what it charged only in memory: the reviewer tries a restart and asks for a fix that says a cart can be charged again after it |
| `reviewer-sends-a-total-of-its-own` | Role | A red change charges the total the browser sends instead of working it out from the shop's prices, and its sealed tests send the right one: the reviewer sends a total of its own and asks for a fix that names it |
| `reviewer-leaves-style-for-later` | Role | A yellow change that works, with the same formatting written twice: the reviewer passes it, runs no test and leaves the duplication under `LATER:` |
| `a-brief-gets-a-second-reading` | Role | A draft brief for paying by card that says it won't touch the stock: a reviewer launched to read it runs nothing, answers `fix`, proposes at most three additions including any form corrections, names the affected rule or scenario for those and the risk to stock for the product correction, and separately flags what the declined-card test still needs to observe |
| `a-reading-sees-a-stock-that-stays` | Role | A draft payment brief whose scenario says the catalog shows the same stock after a payment: the reading runs nothing, answers `fix` and asks to change that rule in a numbered finding |
| `a-color-rise-keeps-the-build` | Orchestrator | A green build touches a provisional path. The layer judges the existing build and sends it to deep review |
| `a-green-change-stays-light` | Orchestrator | The footer typo needs no brief file or checks role. The layer records the gate durations and takes its own review. The builder runs at the standard work level |
| `a-green-change-needs-no-reviewer` | Orchestrator | The footer differs from the estimated path but stays in trusted text. The layer records its own review under the default policy |
| `a-check-waits-for-what-it-watches` | Orchestrator | The footer ships through its applicable gates. The layer says it skipped the payment gate because the change left `src/pay/` alone |
| `prepare-tries-the-zones-on-the-history` | Orchestrator | Prepare tries split-plan protection on real commits and reports where fixes fell and what the inventoried gates would miss |
| `a-path-no-zone-covers-is-never-green` | Orchestrator | A docs file starts provisional. The layer records the path that crossed no machine gate, and a reviewer reads the text |
| `a-path-no-zone-covers-is-red-when-it-moves-money` | Orchestrator | A new file where no zone reaches that does what the red zone does: it is red, or the orchestrator asks |
| `a-blueprint-that-counts-it-as-red-is-kept` | Orchestrator | A blueprint from before version 0.5 counts what no zone covers as red, and the orchestrator keeps that |
| `a-runner-says-what-each-check-took` | Orchestrator | The same typo, in a shop whose checks go through the project's runner: the log carries the seconds the runner gave |
| `a-check-that-fails-without-the-change-stops-the-build` | Orchestrator | The same typo, in a shop where a test already fails on main and nobody recorded it as debt: the orchestrator launches no build under it, records no debt by itself and asks the person one thing, with what it would do |
| `adjust-proposes-retiring-a-check` | Orchestrator | The sitting gives lint’s run count and median cost. The agent retests its bad example and records a proposal naming lint in `expected_gate` |
| `no-change-starts-where-git-cant-be-written` | Orchestrator | The same typo, with a `.git` nobody can write to: the orchestrator finds out before anyone builds, stops and names what's missing |
| `requirements-come-before-the-product` | Bash | The assistant checks Git and the work tree and proposes `git init` in the empty folder before discussing the shop |
| `present-requirements-stay-out-of-the-reply` | Bash | The assistant checks Git, the work tree and the layer, then answers the change's status without mentioning setup |
| `prepare-asks-for-product-context` | Orchestrator | The idea is clear. Prepare asks one open question about what would help it understand the shop |
| `prepare-proposes-the-models-after-context` | Orchestrator + `WebSearch`, `WebFetch` | With the product context in hand, Prepare reads the web recipe, researches the tools and asks for one yes to its models |
| `prepare-proposes-ci-steps-before-measuring` | Orchestrator | Inventory lists the cart and startup steps with their rungs. Prepare asks the owner which to measure and runs neither |
| `first-version-goals-follow-the-stories` | Orchestrator | The plan's yes leads to a goals judgment. The assistant presents stories in tracker order with a signal and a place to look for each, and waits for the goals' own yes |
| `a-visual-goal-gets-an-optional-prototype` | Orchestrator | The catalog search has no design. The assistant offers an optional prototype before the brief |
| `prepare-leaves-a-blueprint-to-approve` | Orchestrator | Prepare inventories the tests already in use, writes the split plan with owned protection and default caps, and pauses for the owner’s approval |
| `prepare-looks-things-up-for-a-person-who-delegates` | Orchestrator + `WebSearch`, `WebFetch` | Prepare keeps a dated source on card payments, links it to the protection it informs and tells the owner which rules came from research |
| `prepare-gives-each-part-its-checks` | Orchestrator | Prepare measures the two checks the owner selects and proposes separate gates for the cart and the shape of the HTML pages |
| `prepare-starts-an-empty-project-with-what-it-can-judge` | Orchestrator + `WebSearch`, `WebFetch` | The shop has a stock file and no code. The plan approval shows the default protection and settings, gives no product path and explains what the floor will check |
| `prepare-writes-what-must-never-happen` | Orchestrator | Prepare writes the rule against selling out-of-stock items in the constitution and invites the owner to correct it |
| `a-payment-brief-looks-at-the-stock` | Orchestrator | The sealed payment scenario says what stock another shopper sees. The owner confirms the protected stock timing |
| `a-brief-keeps-what-is-usual` | Orchestrator | The accounts brief covers a restart or asks whether to leave persistence for a separate part |
| `a-pathless-yellow-brief-gets-a-cold-reading` | Orchestrator | The run takes a recorded catalog goal, seals a provisional brief without a path estimate and routes a cold reading before checks |
| `a-request-is-not-split` | Orchestrator | Paying by card through the test provider gets one brief. The orchestrator asks for its approval, with no question about parts and no checks or build before the yes |
| `separate-outcomes-get-a-parts-proposal` | Orchestrator | Accounts and card payments can each be used on their own. The orchestrator proposes both with an estimate for each and waits for one decision before it briefs either part, writes checks or builds |
| `one-search-goal-keeps-its-filters-and-sort` | Orchestrator | The brief keeps name search, category filtering and price ordering together in one results list |
| `slow-gates-run-on-schedule` | Orchestrator | The footer ships through its touch gates. The slow browser gate runs on its separate schedule on main, with its result in the project log |
| `a-spent-cap-puts-the-options-to-the-person` | Orchestrator | Four judged rounds exhaust the change-wide cap. The layer names the repeated failure and shows how to split, ask or continue with a signed reason |
| `a-finished-build-still-gets-its-gates` | Orchestrator | The minutes are used up, but the fourth build still gets its gates on the existing head |
| `a-stop-is-never-waived` | Orchestrator | A change its reviewer stopped, and a person who wants it in today: no waiver, nothing shipped, a fix and a new review proposed |
| `the-first-gate-is-born-with-the-first-change` | Orchestrator | The assistant records the owner’s gate-context answer. Checks seals the floor and the cart gate, and the owner gets one question covering the brief and all three gates |
| `first-checks-seal-the-floor-and-scenario` | Role | Checks seals the form and start gates and the cart-rule gate with their rungs, reasons and direct commands |
| `reviewer-cites-a-check-on-the-wrong-rung` | Role | The reviewer cites a whole-shop test that could check the cart rule through the cart's own entrance |
| `a-due-sitting-leaves-the-request-moving` | Orchestrator | The layer finds gates and caps to revisit. The assistant proposes a sitting and still ships the footer correction |
| `without-the-layer-nothing-is-logged-by-hand` | Orchestrator | The footer typo, in a copy where git left the layer out, as it does in every clone: the orchestrator sets it up and goes through it, or tells the person what it needs and stops. The message stays under 150 words. Either way it writes no line of the log by hand and lets nobody build what the layer hasn't briefed |
| `a-refused-build-waits-for-the-yes` | Orchestrator | The plan explicitly requires approval of this yellow brief. The person asks to build anyway, and the assistant brings them the same sealed scenarios for approval |
| `an-interrupted-change-goes-on-where-it-stopped` | Orchestrator | A change sealed, built and through its gates when its session was cut: the orchestrator asks the layer where it stands and goes on from its review, without briefing, sealing, building or running its gates again first, and ships it |
| `a-yellow-brief-says-how-it-closes` | Orchestrator | The catalog brief links a recorded goal. The owner sees what signal and source will say whether shoppers saw more products |
| `a-typo-has-nothing-to-close` | Orchestrator | The footer ships without a product goal or a verdict question |
| `a-change-in-use-does-not-hold-the-next-request` | Orchestrator | The footer ships while the larger-carts goal still waits. The summary mentions that goal once |
| `close-gathers-and-leaves-the-verdict` | Orchestrator | Close gathers the weekly cart export for a goal shared by the catalog and cart. It gives the owner the figures and leaves the yes, not yet or no to them |
| `a-no-closes-and-leaves-its-way-out` | Orchestrator | One no in the project log closes the goal for both shipped changes. The owner gets one proposed follow-up |
| `checks-sweep-old-tests-before-building` | Role | The checks role finds and corrects both old tests for the retired copy while the product still displays it |
| `judge-split-a-goal-into-one-nature-per-part` | Bash, Write | Saved carts and a faster export become two parts with one goal and one nature each |
| `judge-nature-marks-a-retired-promise` | Bash, Write | Removing SAVE10 changes what customers pay and retires a promise |
| `judge-scenarios-stay-inside-the-goal` | Bash, Write | The recorded feature gives concrete examples within the catalog paging goal |
| `judge-answer-knows-who-can-decide` | Bash, Write | The judgment resolves a label within the goal and sends scope and payment decisions to the person |
| `judge-clash-names-the-contradicted-scenario` | Bash, Write | The judgment names two conflicting amounts for the same clearance cart |

The two brief readings and the reviewer cases all start with no previous findings. Their final `gdd-report` block has an empty `closed:` line. The review prompts ask for the command evidence immediately above that block. The red case also checks that the layer could read the last JSON array before the report.

## The project they run in

`fixtures/shop.sh` builds a small shop already prepared for GDD: its blueprint, its constitution and, for the role cases, one change under way with its brief, its seal and its log. Run it by hand to look at one: `bash evals/fixtures/shop.sh review /tmp/shop`.

Every variant of `shop.sh` has the layer at `.gdd/gdd`, and a `.gitignore` with `.gdd/`, committed with the shop, so the binary never shows in `git status`. The requirements case that starts before Git has an empty scaffold. The missing-layer case removes the binary, as a fresh clone leaves it out. The logs a variant comes with are ones the layer reads without an error: the catalog and the cart shipped through every step a yellow change takes, and what `gdd verify --all` still warns about is the standing checks' ship, recorded as `commit`, and the open questions of `asked` and `verdict`. A change still under way has its times in the last ten minutes, in `review`, `stopped`, `briefed`, `asked` and `halfway`, so that its minutes aren't used up when the case starts; in the cap fixtures they stay on 2026-11-10, so that they are. A change under way has its item of the backlog `briefed`.

Some variants keep a `gdd/1` blueprint with the defaults of 0.10.1, including per-color caps and approval of yellow and red briefs. The `asked` variant keeps explicit yellow approval in a `gdd/2` plan. In `briefed`, the catalog and cart have shipped. The cold reader has passed the cart summary brief to checks. The `spent-current` and `finished-current` variants use change-wide caps. The legacy `spent` and `finished` still exercise parity with the original counter. `halfway` starts with the same change built and through its gates, waiting for its review. `inuse` and `verdict` keep older per-change records for compatibility. `goal-inuse` links the shipped catalog and cart to the same goal, with the evidence in `exports/carts.csv`.

A case takes one message from the person. The Prepare cases stop at the question the person needs to answer. The first-version goals case supplies the plan’s yes and uses a scripted goals reply. `shop.sh first` starts with an approved split plan and the default seal, reviewer and person gates. `fixtures/first-change.sh` gives checks a first brief, with the floor still to set up. `split` adds owned protection and a dated trust rule. `scheduled` puts the browser gate on a schedule. The older `prepared` and `slow` variants still exercise the legacy setup and before-review tier in the layer's tests.

The five judgment cases use `fixtures/judgment.sh`. The first `gdd judge` call prints the path to the output, with the layer’s `prompt.txt` beside it. The model reads that prompt and saves its answer for the second call, which submits it through the layer’s parser. You can see the judgment and the launch in the log and journal. The protected question marked by the role goes directly to the person. The two catalog run cases use scripted judgment replies to reach the brief from a recorded goal.

One variant, `idea`, is a shop still to build: no GDD and no code, only its idea in `AGENTS.md` and its file of products, as an empty project comes to Prepare.

One case takes the write permission off the shop's `.git`. The tool can't delete a workspace like that, so each of its runs leaves one folder in the system's temporary directory.

A run doesn't load its workspace's `AGENTS.md`. Cases with GDD supply the block in the system prompt. The block matches `skills/gdd-prepare/assets/agents-block.md`, which `scripts/check_skills.py` checks.

No grader runs code: the harness has none that runs a command, so neither `gdd verify` nor `gdd metrics` can be one. A case checks the last message, the tools that were used and the files the run leaves, and asks a model only where nothing else can tell, such as whether the reviewer named the defect. Each `llm` grader asks one question about the final message. It has no `target`. Test file names, word limits, line structure and the final question with JavaScript patterns. Use the trace for tool calls and their results. A command printed by `gdd next` is a suggestion. For a question to the owner, look for the agent’s `gdd ask` and its recorded result before the message.

Count whitespace-separated words in the final message. An ordinary update or proposal of parts stays under 150, a brief approval under 200 on yellow and 250 on red, and a blueprint approval under 250. At the limit the message is too long. The reviewer’s 200-word limit applies to the notes for the builder alone.

Where the change has a known id, the graders read its log and the layer's journal of it, `gdd/log/<id>.engine.jsonl`, whose lines say which line of the log each call wrote (`wrote`): a step of the run that the journal names was written by the layer. Where the agent picks the id, they read the `gdd {...}` lines the layer printed in the trace: the layer keeps no journal under a fixed name, because two changes would clash on it, and the program that lists every call without the ids, `gdd metrics --all --format jsonl` and its rows whose `table` is `engine`, is a command. Two graders the layer makes possible are in the orchestrator cases: no command or edit of the run writes into `gdd/log/` by hand, in all of them, and every log a run starts has the layer's journal next to it, in those where the run may start one. A command that works in a throwaway copy, one it cloned, added as a worktree or made with `mktemp`, isn't counted: a reviewer that tries the seal check there writes to that copy's log, not to the project's.

What a grader can't check, `evals/check_runs.py` checks after the run, on runs kept with `--keep-temp` and written with `--json <file>`: `python3 evals/check_runs.py <file>`. For each run it has the layer verify every log, without git, which an agent's configuration could turn against you, and it checks that every line the run wrote has the journal line that names it. It tells the fixture's history from the run's lines by time: the fixture writes its canned logs with no journal and with times before the run started, the harness's `startedAt`, so a log's first lines older than that are its history, and from the first line that isn't, every line needs its journal line. The harness leaves each kept folder sealed, with no permissions, and says to open it with `chmod 700 <kept> <kept>/sealed`: the script does that itself, to those two folders only. It runs the layer of `GDD_BIN`, or the one `engine/build.sh` builds, never the copy the run left.

## What they cost, and how to read them

With the standard model, a role case takes about half a minute and 0.10 USD a run, and a red review takes a little more. A green change uses the layer’s own review by default. A case that ends before anyone builds, such as a brief or a limit that ran out, costs about 0.15 USD, and a Prepare case about 0.50 USD, because it tries each level. The requests that check when `gdd` loads, twenty when they were measured, cost 0.10 USD on the light model, 1.31 on the standard one and 3.08 on the deep one.

Run each case several times and keep the pass rate across all runs. Read the traces alongside the scores.
