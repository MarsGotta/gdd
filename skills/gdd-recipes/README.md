# Recipes

Open the recipes for the product's areas and the team's way of working during Prepare's tools step. Research the actual project even when a recipe fits. Brief, Checks and Review use the same recipe when they need to understand an area's first times, choose a rung or set up a gate. The recipe helps you make a proposal. The person or their team decides what goes in the blueprint.

- [Software](software.md) covers the pyramid, dependencies between pieces and what the project's runners report.
- [Web](web.md) covers visual prototypes, browser gates and accessibility.
- [Desktop](desktop.md) covers native startup, headless UI checks and where to run gates that open windows.
- [Design](design.md) covers comparing the result with a design the person wants followed.
- [Trackers](trackers.md) covers how stories become goals and how the backlog follows the tracker.
- [GitHub Platform](github-platform.md) covers repository permissions and the probes that show what they enforce.

## What goes in an area's recipe

- **The six rungs.** The plan's `scope` names the four machine rungs `form` (read the work), `piece` (one piece alone), `together` (pieces working together) and `whole` (the product in use). Above them sit the reviewer and the person, called in by the colors. Name the tools and configurations for each machine rung. Put each scenario on the lowest rung that can see its result and leave that check there when you add a higher rung.
- **The floor.** Describe the form checks, including where pieces may reach into one another. Each piece uses another through its declared entry. Write a separate start check on `whole` that starts the product as someone would use it and sees a result drawn from real data. Seal both floor gates with the first new change and have them judge what ships. Use `why: floor`. For an existing product, a comparison with no new failures can count.
- **First times.** List the ones that usually need their own gate. Add a check when a scenario needs it, something it would have caught slipped through, or irreversible work or an applicable norm needs it before harm. Put later checks in the backlog with their trigger. [Brief's gate route](../gdd-brief/references/new-risk.md)
- **The goal's signal.** Give examples of what would tell the person a story helped and where they can see it once the product is in use. The person's verdict closes the goal.
- **The prototype.** Describe what a second agent can make for one agreed goal before its brief and what the person can react to. Offer it as an option. It runs outside the product's gates, seals and log. Keep the person's reaction to the scenarios. If they approve the appearance, save an image in `gdd/context/` as a design to follow. Discard the prototype code.
- **The map and the commands.** Describe how the area finds what depends on a touched path. Show how to fill the constitution's tools and commands table for the area. Give gate command examples with the tool and its tracked configuration paths, including any full run. See the [blueprint fields](../CONTRACT.md#the-blueprint).

## Map what a change affects

Put the project's command in the blueprint's `affected` field (decision 303). It takes `<touched>`, `<since>` or both and prints one tracked dependent path relative to the repository root per line on stdout. Adapt a provider that returns JSON, project names or other output before passing it to the layer. The layer runs the map after install in the judgment copy and uses the returned paths alongside the touched paths to select and fill touch gates. A failed command or an output with no usable path sends the change through all its touch gates and records why. [Decision 303](../DESIGN.md)

The person decides whether to index the project. A fresh judgment copy lacks the indexes kept in the developer's checkout. Build the index from the files being judged, either in the map command or in the plan's `install`. If the map cannot verify that its index is current and covers the change, have it exit with an error so the layer runs every touch gate. An error from `install` itself stops judgment, so let the map decide whether an optional index is usable.

For code, run `codegraph init` in the fresh copy and query it with `codegraph affected --quiet <touched>`. If you reuse an index across runs, sync it before querying. Use the answer where the tests CodeGraph can trace give enough coverage. For documents, run `graphify extract .` there with the approved semantic backend. Have the map read the resulting `graphify-out/graph.json`, follow verified references to dependent documents and print their tracked paths. [CodeGraph indexing](https://colbymchenry.github.io/codegraph/guides/indexing/), [Affected tests](https://colbymchenry.github.io/codegraph/guides/affected-tests/), [Graphify CLI](https://docs.graphify.com/open-source/configuration/cli#graphify-extract)

## Name the tool and its configuration

Call the tool in `command` and `run_whole`. Pass each configuration path as its own literal argument so the layer can see it. When some preparation is needed, name the tracked script and pass the configuration paths alongside it. The seal protects tracked paths written in approved gate and map commands at the change's start. For configuration reached indirectly, add the paths to protection explicitly. Keep the command that someone will run in the plan. [Decision 304](../DESIGN.md), [The seal](../CONTRACT.md#the-seal)

## Write a recipe for a project

If no recipe fits, research the area during Prepare's tools step and write `gdd/recipes/<area>.md`. Look up the area's tools, maintained versions, licenses, command options, common failures and applicable norms in the maintainers' or authorities' own publications. Keep dated copies with source links in `gdd/sources/` and cite them where the recipe uses them. Give the project recipe the sections above. Keep the file as internal working material and take the actual proposal to the person.
