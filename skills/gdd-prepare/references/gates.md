# Planning a gate

A gate is what judges whether scenarios hold. A check is one thing that gate looks at. A gate can be a machine, a reviewer or a person.

Use the [contract's plan format](../../CONTRACT.md#the-blueprint). Keep the seal and the gates the person confirms from inventory. Existing `gdd/1` plans keep [their separate setup route](../../gdd/references/standing-checks.md).

## When a change sets up a gate

1. Decide what it must catch. Open the relevant recipe and prefer a tool the project already uses. Before asking for approval of the brief that adds the gate, ask what it should read with `gdd ask <id> --of context "<the question in one line>"`. Record the answer with `gdd answer <id> "<their words>"`, even if they have nothing to add. An answer already recorded for gate context in the blueprint log or any change log counts. Pass only the context this gate needs, including any relevant product references. Put rules that apply across a protected zone in its feature if the person wants them checked there.
2. Give the gate a rung, a reason, triggers and any prerequisites as the contract describes. A touch gate should watch what can affect its answer, including dependencies its tool can follow. Leave a gate that applies to all changes unfiltered.
3. Name what a good run shows and what wrong example the gate must reject. Document it in `gdd/gates/<gate>.feature` if it needs a feature. Use `assets/gate.feature` for the shape and make its applying scenario match the gate's trigger.
4. In `gdd/2`, the checks role sets up and tries the gate with the change, then the person approves it with the brief. The reviewer’s [separate trial](../../gdd-review/references/standing-checks.md) applies to `gdd/1`.

Choose a scheduled run for work that gains little from running on each touch. Give irreversible protected work a gate or approval before shipping. A failure reported after shipping is work for a new change.

## In Adjust

When the person revisits the plan's defaults, bring the figures they can compare. A pre-GDD baseline can include time from request to release, interruptions, active minutes, cost and what slipped through. Use the history if it gives a comparison. With no history, mark it unavailable or agree on the scope of a comparable change measured without GDD. Record the figure that would make them simplify or drop a gate when they choose one. Adjust also takes up waiting, brief approval and what an emergency may defer and who can approve it.
