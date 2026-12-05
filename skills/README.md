# The GDD skills

You ask your agent for a change and tell it how you will know it helped. It writes the scenarios with you and hands off the work. Another agent writes the checks, the builder makes the change and a reviewer reads it with a clean context. Eight skills give the agents their instructions. The layer, `gdd`, keeps the order, limits and evidence.

A **gate** judges whether scenarios hold. It can be a machine, a reviewer or a person. A **check** is one thing that gate looks at. A machine gate has its own trigger. What a change touches tells the layer which machine gates apply. Color tells it who else looks.

| Moment | What you get |
|---|---|
| [Prepare](#2-prepare-your-project) | A small approved plan with protected paths. Existing projects also get an inventory. |
| [Brief](#3-ask-for-a-change) | A goal, a nature and the scenarios the change needs. |
| [Execute](#3-ask-for-a-change) | The change on your main branch, with evidence from the gates that applied. |
| [Close](#4-close-a-goal-in-use) | Your verdict on the goal in use, covering the shipped changes that served it. |
| [Adjust](#5-adjust-the-gates) | Evidence for adding a check, trusting a zone or changing a gate. |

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

Ask the orchestrator to set up GDD. Together you mark what needs protection and who owns it. Keep the default caps. An existing project starts with `gdd inventory`, then records existing failures by piece. Write the project's known rules in the constitution.

The plan has three files:

- `gdd/gates.yaml` for configuration, gates and caps.
- `gdd/protected` for protected paths and owners. The layer can use `.github/CODEOWNERS` when this file is absent.
- `gdd/trust.feature` for dated decisions backed by evidence.

Unprotected work starts provisional (yellow). Trust (green) is earned. If you have a Markdown plan, `gdd upgrade-blueprint` updates its contract, and `gdd upgrade-blueprint --split` moves it to the three files for your approval.

The first project gate comes with the first change that needs it. A protected change ships once its gate has been proven and has judged it. The agent who builds the change stays out of setting up what judges it.

## 3. Ask for a change

Give the orchestrator the request in your words. A change has one goal and one nature. If your request mixes them, the orchestrator proposes parts. Several changes can share a goal. Tell the orchestrator how you'll know it helped and where you'll look, so it can record that with `gdd goal`.

New behavior needs a goal and scenarios. A fix needs a regression check. Tidying, text and surrounding work use the existing behavior. Changes to checks and work on known debt go to the checks role. An undo takes its revert to the gates. Mark the retirement when a change takes away behavior somebody relied on.

`gdd next <id>` routes each change and tells the orchestrator when to bring you in. It gets the color from what was touched, and an agent can raise it with a reason. If open changes disagree about what a scenario promises, the orchestrator brings the disagreement to whoever decides before building.

<a id="4-close-a-change-in-use"></a>

## 4. Close a goal in use

When you ask whether a goal helped, the orchestrator runs `gdd close <goal-id>` and gathers what can be seen for all the shipped changes serving it. You decide **yes**, **not yet** or **no**. If everything passed and the goal still failed, revisit what the scenarios asked the gates to check.

Goals wait oldest first. The `open_goals` cap warns when too many await a verdict. Work can continue while they wait. Maintenance finishes at ship and comes back if a failure is reported or the change is undone.

## 5. Adjust the gates

In a sitting, `gdd sitting` brings how often the gates ran, what they caught, what the failures were attributed to and what the runs cost in seconds. You review the proposals for trust, retirement and goals to close. When a regression is linked to what shipped it, the layer takes back the affected trust automatically. You decide when a zone has earned trust again and whether to retire a gate.

For a reversible change you can delegate a decision with `gdd seat` to an agent that took no part in it. The layer records its yes as a delegated decision. Approvals and irreversible decisions stay with you.

## When it stops

Read the reason and the way forward from `gdd next <id>`. The orchestrator brings you one proposal if it needs a decision. When a cap runs out, the person or a seated agent can agree to another attempt. The agent spending the cap cannot raise it.

## Reference

| Skill | Who uses it | What it handles |
|---|---|---|
| `gdd` | Orchestrator | Finds the next step and coordinates the work. |
| `gdd-prepare` | Orchestrator with you | Protection, inventory and plan approval. |
| `gdd-brief` | Orchestrator | Goal, nature and scenarios for a change. |
| `gdd-checks` | Checks agent | Sealed checks and gate setup. |
| `gdd-build` | Builder | The change and its evidence. |
| `gdd-review` | Reviewer with a clean context | Reads the brief or judges the change. |
| `gdd-close` | Orchestrator with you | Evidence and verdict for a goal in use. |
| `gdd-adjust` | Orchestrator with you | Gate evidence and proposals about the plan. |

Area-specific guidance lives in [the recipes](gdd-recipes/). File formats and templates are in [the contract](CONTRACT.md). [The layer's README](../engine/README.md) describes the commands, including support for older plans. Decisions are in [DESIGN.md](DESIGN.md), and agent mappings are in [adapters](adapters/).

<a id="what-they-dont-guarantee"></a>

### What the platform enforces

With the `rule` guarantee, the agents follow the skills and the seal detects changed files. With the `platform` guarantee, protected branches, required checks and a person's approval can enforce the rules outside the builder's reach. The plan records which guarantee you have.

## Keeping them in line

From the repository root, `uv run --with pyyaml python3 scripts/check_skills.py` checks the skill files, their templates and layer commands. `python3 scripts/check_commands.py` checks command syntax. [Model evals](../evals/) exercise the skills in example projects.
