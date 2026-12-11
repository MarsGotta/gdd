# Gate-Driven Development

[![Checks](https://github.com/MarsGotta/gdd/actions/workflows/checks.yml/badge.svg)](https://github.com/MarsGotta/gdd/actions/workflows/checks.yml)
[![Version](https://img.shields.io/github/v/tag/MarsGotta/gdd?sort=semver&label=version)](https://github.com/MarsGotta/gdd/tags)
[![License](https://img.shields.io/badge/license-MIT%20and%20CC%20BY%204.0-blue)](#license)

**Decide what your agent must demonstrate before a change can ship.**

Your agent says "done." The gate checks if it's true.

**[Documentation](https://gate-driven.dev/en/docs/)** · **[Manifesto](https://gate-driven.dev/en/manifesto/)** · **[The method](https://gate-driven.dev/en/method/)** · **[Guide to the skills](skills/README.md)** · **[En español](https://gate-driven.dev/documentacion/)**

You ask your agent for something, it works for a while and tells you it's done. You try it, and it isn't. I use GDD to set out what has to be true before anyone builds. The gates check whether it is.

```mermaid
flowchart LR
    accTitle: A change, with a gate in the way
    accDescr: You ask for a change. What it has to prove is decided before anyone builds. The gates look at what your agent changed. If their checks pass, the change reaches main. If one fails, the work goes back.
    Y(["You ask<br/>for a change"]) --> B["What it has to prove<br/>is decided first"]
    B --> A["Your agent<br/>builds it"]
    A --> G{"The gate"}
    G -- "its checks pass" --> M(["Your main branch"])
    G -- "a check fails" --> A
    %% An empty node keeps the right side free: GitHub draws its zoom buttons there
    M ~~~ Z["zoom buttons"]
    classDef you fill:#0969da,stroke:#0969da,color:#ffffff
    classDef room fill:none,stroke:none,color:transparent
    class Y you
    class Z room
```

## Why GDD

Agents write fast and almost right. If you review everything, you become the slowest step. If you review nothing, the errors reach production. Whoever builds the change needs someone or something else to judge it.

- **What has to pass is written before anyone builds.** Your agent writes the new rules in plain words and gives each a few scenarios. By default you approve them on yellow and red. An independent reader also checks them against the goal, except on red once you've confirmed them.
- **Whoever builds doesn't judge.** Another agent writes the scenario checks. The builder can correct where a test looks, with a run and the scenario that justifies it. A reviewer decides whether the test still demands what the scenario says.
- **You're asked where the risk is.** You mark what needs protection. Other paths start provisional, and trust is earned with evidence. What a change touches selects the machine gates. Its color decides who else looks.
- **The bookkeeping isn't in any agent's memory.** A small command, the layer, keeps the order of every change, counts its limits, writes its log and refuses what comes out of order. Your CI, once you set it up, checks every log where no agent writes.
- **It runs on what your project already has.** Your tests, your linter, your CI and git. There's nothing to sign up for.
- **Gates grow and shrink.** What slips through becomes one more check, and a gate that stops adding anything gets relaxed or retired.

## Quick start

1. [Install the plugin](#install) for your agent.
2. Open your agent in your project's folder, on its deepest model, and say:

   ```
   Set GDD up in this project
   ```

   If the project is new, add what you're going to build. Your agent shows you the protected paths and who owns them, the caps for one change and what your project already runs, if anything. Read the plan and say yes or what to change. A new plan can start with just the seal. The first new change brings the floor and the gate that checks its scenario. The floor is a form gate that checks the work and its boundaries and a start gate that starts the product and shows real data. If you already have tests or CI, the inventory shows what ran, how it did and which failures are already there. You decide what to carry into the plan.

3. Ask for changes in your own words:

   ```
   Add a filter by size to the catalog
   ```

4. When something gets past every gate, report what happened.

   ```
   The size filter is lost on page 2, and no check caught it
   ```

   Fixing it is a change like any other. Your agent also finds which gate should have caught it and proposes a check that would have. Once you approve it, that gate can catch the failure again when another change touches the same part.

You never call a skill by name: in a project with a blueprint, your agent loads `gdd` on its own when you ask for a change. Where it needs you it asks one thing at a time, with what it would do, so that a yes is enough.

## Install

**What you need:**

- **A git repository,** with git 2.38 or later, and 2.45.1 or later (or a distribution's git with its May 2024 security fixes) where an agent works in a clone of the project: the layer fetches from that clone, and older versions could run code a crafted repository planted.
- **An agent that loads skills:** Claude Code, Codex or Antigravity.
- **macOS or Linux.** Nobody has tried it on Windows yet.

The skills install as a plugin, with a command or two.

**Claude Code** (2.1.275 or later), inside a session:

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

Then check it's there, and come back to the same table when you want a newer version:

| Agent | Check | Update |
|---|---|---|
| Claude Code | `claude plugin list` shows `gdd@gdd`, enabled | `claude plugin marketplace update gdd`, then `claude plugin update gdd@gdd` |
| Codex | `codex plugin list` shows `gdd@gdd`, installed and enabled | `codex plugin marketplace upgrade gdd`, then `codex plugin add gdd@gdd` |
| Antigravity | `agy plugin list` shows `gdd`, enabled, with 8 skills | `git pull` in your clone, then `agy plugin install gdd` again |

If you'd rather keep the skills inside your project, [copy them by hand](skills/README.md#1-install-the-skills).

**The layer.** The `gdd` command keeps the order, limits and log for every change. Your assistant downloads the release binary that matches the skills, verifies its SHA-256 and installs it at `.gdd/gdd`, which Git ignores. CI can use the same checked release. If the binary can't be used, the installer can build the matching source in `engine/` with Rust 1.89 or later. [Layer setup](skills/gdd-prepare/references/layer.md)

## What a change looks like

A change that touches the catalog runs the gates that look at the catalog. Each machine gate has its own trigger. It can run when a change touches its paths, on a schedule or after shipping. Color tells you who looks at the change alongside the machine gates, and it's there so you look at less: where the harm is small, you step back. Git shows the layer what each round actually touched. If the builder ends up in a protected part of the project, the layer adds the review and approvals it needs. It also records the paths the machine gates missed so someone can look at them.

| The change touches | For example | Who looks, by default |
|---|---|---|
| A trusted zone (green) | Copy with a record of reliable gates | The machine gates, with a reviewer if something still needs a look |
| A provisional zone (yellow) | A new filter in the catalog | You, approving what has to pass, and a reviewer with fresh context |
| A protected zone (red) | Anything that moves money | The person who owns that part, before anything is built and at the end, and a reviewer |

**What you approve.** By default you approve what has to pass on yellow and red before anyone builds, and green asks you nothing. When you set GDD up, your agent asks how much you want to be involved: every color, only red, or what you choose. The assistant shows you the rules and assumptions, where to read the scenarios and how you'll know the goal helped. A question asking for approval fits in 200 words, or 250 on red. A yes covers the version you saw. If you asked to approve the catalog filter, you might hear this.

> You'll see only the products that come in the size you pick.
>
> I assumed sizes are listed from small to large, not in alphabetical order.
>
> We'll know it helped if fewer people leave the catalog without opening a product, in the shop's visit records.
>
> You can read the scenarios in `features/catalog.feature`. Shall I go ahead with these rules?

Say yes, or correct a rule. The file holds the same rules, each with the scenarios that will become its tests:

```gherkin
Feature: Catalog

  Rule: Picking a size shows only the products that come in it

    @brief:size-filter @id:catalog-4
    Scenario: A jacket only in L is hidden when you pick M
      Given a T-shirt in sizes S and M, and a jacket only in L
      When the customer picks size M
      Then the T-shirt is listed and the jacket is not

  @assumed
  Rule: Sizes are listed from small to large

    @brief:size-filter @id:catalog-5
    Scenario: The size list follows the size chart
      Given products in sizes L, S and M
      When the customer opens the size filter
      Then the sizes read S, M, L
```

Each scenario sits under its rule, has an `@id` and takes one action, and the layer refuses a brief whose new scenarios don't.

**What you hear.** When the change is in, your agent tells you in two or three sentences what changed in your product. The detail of a check only comes if it failed or you ask. For the size filter it could say:

> The size filter is in: you'll see only the products that come in the size you pick. The gates passed. The first version still listed the jacket under M, so the tests now check for that.

**What waits.** When the changes for a goal are in use, the goal waits until you say whether it helped. You can answer yes, not yet or no. The oldest goals come up first and work can continue while they wait. Your assistant brings what it can see where you agreed to look. The filter and a smaller follow-up can serve the same goal. You can give one verdict after you see what both did and say which gate, if any, would have caught what went wrong.

**What stays.** The whole trail stays in your repository, next to your code:

```text
gdd/gates.yaml                   the gates, caps and who looks at each color
gdd/protected                    the protected paths and their owners
gdd/trust.feature                the paths that earned trust, with the date and reason
features/<capability>.feature    the rules of your product and their scenarios
gdd/briefs/<id>.md               what had to pass for the change
gdd/log/<id>.jsonl               everything that happened, one event per line, with who approved what
```

**When it needs you.** Your assistant brings you decisions about the goal, protected work and changes to the plan. If a role finds evidence that a detail is wrong, it asks with what it measured and keeps working on the rest. If a cap runs out, you can split the work, settle the question or approve another attempt with your reason. See [when work stops](skills/README.md#when-it-stops).

Three commands read the trail from your project folder. `.gdd/gdd next` gives you the next step and brings up goals that await your verdict. `.gdd/gdd waiting` lists the decisions waiting for you. `.gdd/gdd metrics --all --summary` shows how changes went, how long they took, how often they passed their gates on the first try and what each gate and agent cost. The numbers leave out the time spent waiting for you. They include changes that went out and were later reverted, so it doesn't take a separate search to see them.

On red, every applicable gate can stop the change. Red product work waits for a gate if none looks at the risk. If the change is to CI, the plan or the gates’ configuration or tools, you review it yourself. A change with no way back is red and ships only on your confirmation.

## The five moments, and what holds each one up

Brief and Execute belong to each change. Close starts when a goal is in use. Prepare gives you an approved starting plan, and Adjust is where you revisit it as you learn what the gates catch and what slips through.

| Moment | What it's for | What holds it up |
|---|---|---|
| **1. Prepare.** When you start using GDD | Mark what needs protection and who owns it. Agree on the caps and, in an existing project, see which gates already run and where there is debt. | `gdd-prepare` writes the plan in `gdd/gates.yaml`, `gdd/protected` and `gdd/trust.feature`, and puts the rules that hold everywhere in `gdd/constitution.md`. Your approval of those files opens work. The initial protection list needs no measurement. |
| **2. Brief.** Before building | Record what the change is for and what has to be true. By default you approve the scenarios on yellow and red. The checks role reads them against the goal in its own launch, except on red once you've confirmed them. Your scenarios go back to you if they need correction. | `gdd-brief` records the nature and scenarios the work needs. `gdd-checks` gives each scenario of new work or a fix a rejecting proof. You approve new gates with the brief, and that yes covers the resulting plan when it ships. |
| **3. Execute.** On every change | The builder makes the change. Without a path estimate, yellow is a guess. After build, the layer reads the touched paths for the color and the gates. The cheap gates run after the seal and report their failures together. The expensive ones wait until the cheap ones pass. A reviewer looks where required, including at paths no machine gate saw, and judges whether the paths fit the nature in the brief. | `gdd-build` builds, the layer keeps the limits and log, and `gdd-review` starts with fresh context. Your CI can rerun the gates and check the log out of the builder's reach. When two changes touch the same path, the one that ships second takes in the first and runs its gates again. |
| **4. Close.** Once the goal is in use | Look at whether it helped and which gate was missing. One verdict covers the shipped changes that served the goal. | `gdd-close` gathers evidence where the goal said to look. You give the verdict and the layer records it. |
| **5. Adjust.** When something slips through or repeats, and when a gate stops adding anything | What slipped through becomes one more check. What no longer adds anything gets relaxed or retired. Both change the blueprint, so you approve them, or your team does. | `gdd-adjust` finds which gate should have caught it and proposes the check, or reads the logs for what a gate caught and what it cost. `gdd-checks` builds the check. |

In a sitting, `gdd sitting` brings the gates' runs, catches and costs, the goals that await your verdict, and proposals for trust, retiring gates, narrowing the paths a gate watches and changing shared caps.

Under all five there are two things more. `gdd`, the skill your agent loads on its own when you ask for a change, knows what comes next and who gets launched. And the layer, `.gdd/gdd`, keeps the order, the limits and the log. It protects and seals tracked files directly named in gate commands.

How far that holds depends on where your gates run. With the skills alone, the agent not touching what judges it is a rule it is told and then checked on. With protected branches and your CI, your platform enforces it. The guide says [what the skills don't guarantee](skills/README.md#what-they-dont-guarantee).

## Status

- **Method 1.0.3, draft for review.** The [manifesto](manifesto/manifesto.en.md) defines the principles and [the method](manifesto/method.en.md) explains how to apply them. Their version is separate from the plugin release.
- **Plugin version 0.26.0, with contract `gdd/2`.** The [contract](skills/CONTRACT.md) describes the files the skills leave in your repository. The layer still reads earlier blueprints and logs.
- **Each of the five moments has a skill.** Close keeps goals in use visible until you give a verdict.
- **The engine that enforces the method,** [T-minus](https://github.com/MarsGotta/t-minus), has its own repository and is still in development.

## Documentation

| If you want to | Read |
|---|---|
| Understand the idea, told as an escape room | [The idea](https://gate-driven.dev/en/docs/the-idea/) |
| Follow four changes to an online shop, with nothing to install | [Hands on](https://gate-driven.dev/en/docs/hands-on/) |
| Start with the skills: install, prepare, first change | [Get started](https://gate-driven.dev/en/docs/get-started/) |
| Put up a gate by hand: CI, tests, `CODEOWNERS` | [A gate by hand](https://gate-driven.dev/en/docs/start-today/) |
| See when each thing happens | [The five moments](https://gate-driven.dev/en/docs/the-moments/) |
| Learn how a gate gets fooled, and what stops it | [How a gate gets fooled](https://gate-driven.dev/en/docs/how-a-gate-gets-fooled/) |
| Compare it with TDD | [What about TDD?](https://gate-driven.dev/en/docs/and-tdd/) |
| Find out what to do when a change stops | [When it stops](https://gate-driven.dev/en/docs/when-it-stops/) |
| See what changed in each version, and how to update | [What's new](https://gate-driven.dev/en/docs/whats-new/) |
| Go through every step of the skills, and what happens inside | [The guide to the skills](skills/README.md) |
| Look up the files the skills leave, and their templates | [CONTRACT.md](skills/CONTRACT.md) |
| Know why the skills are the way they are | [DESIGN.md](skills/DESIGN.md) |
| Read the principles and apply them to a project | [The Manifesto](https://gate-driven.dev/en/manifesto/) and [The method](https://gate-driven.dev/en/method/), 1.0.3 draft for review |

## What's in this repository

- [`manifesto/`](manifesto/) has the 1.0.3 draft of the Manifesto and The method, in English and Spanish, and the earlier editions. The Manifesto takes precedence when another document contradicts it. The [implementation notes](manifesto/seguimiento-implementacion.md) track the work toward it.
- [`web/`](web/): the source of [gate-driven.dev](https://gate-driven.dev), where the whole method is explained in both languages.
- [`skills/`](skills/): skills for your coding agent, so you can apply GDD in your own project without an engine. They install as a plugin on Claude Code, Codex and Antigravity.
- [`engine/`](engine/) carries the layer, `gdd`. It keeps the order, the accounting and the evidence of every change, and the agents keep the judgment. Your CI can enforce its gates outside the agent's reach.
- [`evals/`](evals/): scenarios that check, with a real model, how an agent behaves with those skills.

## License

GDD is free to use, by anyone and for anything. The Manifesto and the website's texts are under [CC BY 4.0](LICENSE-docs.md). The skills, the scripts and the website's code are under the [MIT license](LICENSE).

## How to cite

If you write about GDD or build on it, credit it like this:

> Marcela Gotta. *Gate-Driven Development*. 2026. https://gate-driven.dev

GitHub's "Cite this repository" button gives the same in other formats, from [`CITATION.cff`](CITATION.cff).
