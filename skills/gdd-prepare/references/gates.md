# Planning a gate

A gate is what judges whether scenarios hold. A check is one thing that gate looks at. A gate can be a machine, a reviewer or a person.

Use the [contract's plan format](../../CONTRACT.md#the-blueprint). Keep the seal and the gates the person confirms from inventory. Existing `gdd/1` plans keep [their separate setup route](../../gdd/references/standing-checks.md).

## Before the first change

Ask for the pre-GDD baseline and measure what history can show: time from request to release, interruptions, active minutes, cost and what slipped through. Record it in the plan. If there's no history, mark it unavailable or agree a comparable change measured without GDD. Ask what figure would make the person simplify or drop a gate and record it up front.

Ask what an urgent change may defer, who can authorize it and what it must always pass. Record the decision under the plan's emergency policy. Start with one set of caps per change. Ask how long the person can wait and when they want to approve work. Use the defaults where they have no preference.

Start by proposing a reviewer on yellow and a reviewer and person on red. Let evidence of trust reduce who looks on green. The person can choose when to include brief approval.

For a new gate:

1. Decide what it must catch and what it needs to read. Open the relevant recipe and prefer a tool the project already uses. Pass only the context the gate needs. Put rules that apply across a protected zone in its feature if the person wants them checked there.
2. Give the gate its scope, triggers and any prerequisites as the contract describes. A touch gate should watch what can affect its answer, including dependencies its tool can follow. Leave a gate that applies to all changes unfiltered.
3. Name what a good run shows and what wrong example the gate must reject. Document it in `gdd/gates/<gate>.feature` if it needs a feature. Use `assets/gate.feature` for the shape and make its applying scenario match the gate's trigger.
4. In `gdd/2`, the checks role sets up and tries the gate with the change, then the person approves it with the brief. The reviewer’s [separate trial](../../gdd-review/references/standing-checks.md) applies to `gdd/1`.

Choose a scheduled run for work that gains little from running on each touch. Give irreversible protected work a gate or approval before shipping. A failure reported after shipping is work for a new change.
