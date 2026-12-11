# The GDD skills

Tell your assistant what you want to change and how you will know it helped. The layer, `gdd`, keeps the order, limits and evidence. It starts the checks agent, the builder and the reviewer as the change needs them. Your assistant brings you the decisions that need you. You can also use the layer directly or coordinate the method by hand.

A **gate** judges whether scenarios hold. It can be a machine, a reviewer or a person. A **check** is one thing that gate looks at. A machine gate has its own trigger. What a change touches tells the layer which machine gates apply. Color tells it who else looks. On red, every applicable gate blocks.

| Moment | What you get |
|---|---|
| [Prepare](#2-prepare-your-project) | A small approved plan with protected paths. Existing projects also get an inventory. |
| [Brief](#3-ask-for-a-change) | A goal, a nature and the scenarios the change needs. |
| [Execute](#3-ask-for-a-change) | The change on your main branch, with evidence from the gates that applied. |
| [Close](#4-close-a-goal-in-use) | Your verdict on the goal in use, covering the shipped changes that served it. |
| [Adjust](#5-adjust-the-gates) | Evidence for adding a check, trusting a zone or changing a gate. |

## Before you start

- **A git repository,** with git 2.38 or later. The skills use the project's existing gates and CI.
- **An agent that loads skills.** Claude Code, Codex or Antigravity.
- **macOS or Linux.** Nobody has tried it on Windows yet.
- **You, or your team.** GDD works on your own or with a team. With a team, agree who owns the protected paths and who can approve the plan or loosen a gate. On your own, those decisions are yours.
- **Models for each kind of work.** The plan names each environment's models. The layer uses light for mechanical work, standard for building and writing checks and deep for reviews and judgments. Judgments run read-only. Protected work and a fresh attempt after a repetition can raise the level.
- **Protected branches, if your platform has them.** The skills work without them, but then nothing stops the agent from touching what judges it ([what they don't guarantee](#what-they-dont-guarantee)).

## 1. Install the skills

Pick your agent. The installer downloads the matching release binary for the layer, checks its SHA-256 and puts it at `.gdd/gdd`, which Git ignores. CI can use the same checked release. If the binary can't be used, the installer can build from the matching `engine/` source with Rust 1.89 or later. If the layer is unavailable, you can follow the method by hand where your project allows it. [Layer setup](gdd-prepare/references/layer.md)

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

**By hand,** to keep them inside your project, copy the folders whose names start with `gdd`, the eight skills and their recipes, into `.claude/skills/` for Claude Code, or `.agents/skills/` for Codex. For Claude Code, copy the subagents in [adapters/](adapters/) to `.claude/agents/` as well. From the matching release's source directory, run `sh engine/install.sh <project>`.

Then check it's there:

| Agent | Command | What you should see |
|---|---|---|
| Claude Code | `claude plugin list` | `gdd@gdd`, enabled |
| Codex | `codex plugin list` | `gdd@gdd`, installed and enabled |
| Antigravity | `agy plugin list` | `gdd`, enabled, with 8 skills |

From a plugin, the names carry its prefix on Claude Code and Codex, as in `gdd:gdd` and `gdd:gdd-build`. Your agent can load the assistant skill when you ask for a change. The layer starts the roles the plan can launch.

To get a newer version later, the [commands to update](../README.md#install) are next to the ones that install.

## 2. Prepare your project

Ask your assistant to set up GDD. Together you mark what needs protection and who owns it. Keep the default caps. An existing project starts with `gdd inventory`, then records existing failures by piece. Write the project's known rules in the constitution.

The three files hold the plan.

- `gdd/gates.yaml` for configuration, gates and caps.
- `gdd/protected` for protected paths and owners, starting with the plan, CI, gate configuration, migrations, deploy and secrets. The layer can use `.github/CODEOWNERS` when this file is absent.
- `gdd/trust.feature` for dated decisions backed by evidence.

A brief without an estimate starts provisional (yellow). After build, the touched paths determine the color, with protection and explicit raises still holding. Trust (green) is earned. If you have a Markdown plan, `gdd upgrade-blueprint` updates its contract, and `gdd upgrade-blueprint --split` moves it to the three files for your approval.

Approve the plan before starting a change. In the same question your agent asks how much you want to be involved: by default you approve what has to pass on yellow and red, and you can choose every color or only red. The first new change needs the floor: a form gate that checks the work and its boundaries and a start gate that starts the product and shows real data. A plan change takes effect with your yes, and the work under way outside red reads it when it is judged. On red work, a new gate is approved with the brief and has to reject a planted fault and pass. A reviewer looks at paths the machine gates missed. Red product work waits for its gate. Where the work touches CI, the plan or the gates’ tools or configuration, you review it yourself.

## 3. Ask for a change

Give your assistant the request in your words. A change has one goal and one nature. If the work could be split, your assistant brings you the proposal. Several changes can share a goal. Tell your assistant how you'll know it helped and where you'll look, so it can record that with `gdd goal`.

New behavior needs a goal and scenarios. New work and fixes need a rejecting proof for each scenario. A fix also needs a regression check that fails on the base. Tidying, text and surrounding work use the existing behavior. Changes to checks and work on known debt go to the checks role. An undo takes its revert to the gates. Mark the retirement when a change takes away behavior somebody relied on.

Your assistant starts `gdd run <id>` and follows its JSON lines. The layer launches the work it can and records each result. A fresh call to `gdd judge <id> <kind>` handles one judgment, such as drafting scenarios. When the run reports `waiting`, the assistant puts the decision in your words, records your reply with the command the event gives and resumes the run.

<a id="4-close-a-change-in-use"></a>

## 4. Close a goal in use

When you ask whether a goal helped, your assistant runs `gdd close <goal-id>` and gathers what can be seen for all the shipped changes serving it. You decide **yes**, **not yet** or **no**. If everything passed and the goal still failed, revisit what the scenarios asked the gates to check.

Goals wait oldest first. The `open_goals` cap warns when too many await a verdict. Work can continue while they wait. Maintenance finishes at ship and comes back if a failure is reported or the change is undone.

## 5. Adjust the gates

In a sitting, `gdd sitting` brings how often the gates ran, what they caught, what caused the failures and what the runs cost in seconds. You look at goals to close and decide on proposals for trust, retiring gates, narrowing the paths a gate watches and changing shared caps. When a regression is linked to what shipped it, the layer takes back the affected trust automatically.

For a reversible decision you can use `gdd seat` to delegate to an agent that took no part in the change. The layer records a delegated yes separately. Approvals, changes of goal, lowering protection, irreversible decisions and the verdict stay with you.

## When it stops

A `stopped` event gives the reason and the way forward. Your assistant brings you one proposal when it needs a decision. For a cap extension, see [who can decide](gdd/SKILL.md#who-can-decide). Use `gdd waiting` to see open decisions.

## Reference

| Skill | Who uses it | What it handles |
|---|---|---|
| `gdd` | Assistant | Follows the layer's run, explains decisions and records your replies. |
| `gdd-prepare` | Assistant with you | Protection, inventory and plan approval. |
| `gdd-brief` | Assistant at Brief | Goal, nature and scenarios for a change. |
| `gdd-checks` | Checks agent | The checks, written before the build, and gate setup. |
| `gdd-build` | Builder | The change and its evidence. |
| `gdd-review` | Reviewer with a clean context | Judges the change, in two rounds at most. |
| `gdd-close` | Assistant with you | Evidence and verdict for a goal in use. |
| `gdd-adjust` | Assistant with you | Gate evidence and proposals about the plan. |

Area-specific guidance lives in [the recipes](gdd-recipes/). File formats and templates are in [the contract](CONTRACT.md). [The layer's README](../engine/README.md) describes the commands, including support for older plans. Decisions are in [DESIGN.md](DESIGN.md), and agent mappings are in [adapters](adapters/).

<a id="what-they-dont-guarantee"></a>

### What the platform enforces

With the `rule` guarantee, the agents follow the skills and the gates detect changed files. With the `platform` guarantee, protected branches, required checks and a person's approval can enforce the rules outside the builder's reach. The plan records which guarantee you have.

## Keeping them in line

From the repository root, `uv run --with pyyaml python3 scripts/check_skills.py` checks the skill files, their templates and layer commands. `python3 scripts/check_commands.py` checks command syntax. [Model evals](../evals/) exercise the skills in example projects.
