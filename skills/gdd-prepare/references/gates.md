# Planning a gate

A gate is what judges whether scenarios hold. A check is one thing that gate looks at. A gate can be a machine, a reviewer or a person.

Take the default caps and configuration shape from `assets/gates.yaml`. Start with the seal and the reviewer and person gates the plan uses. Keep established working gates the person confirms from inventory. Drop unused machine entries and their color-list references from the draft. In the split plan, use each gate's own `on` trigger in place of its legacy `runs` tier.

If the layer still requires the initial `standing-checks` item, use it for the seal and any existing gates the person chose to keep. If the item is missing, add it with `gdd backlog add standing-checks --setup --what "<gates to prove>" --color red`. Start it alongside the first change and follow `gdd next standing-checks` through proof and shipping. Keep future gates out of this item and add each one with the change that needs it.

Start by proposing a reviewer on yellow and a reviewer and person on red. Let evidence of trust reduce who looks on green. The person can choose when to include brief approval.

For a new gate:

1. Decide what it must catch and what it needs to read. Open the relevant recipe and prefer a tool the project already uses. Pass only the context the gate needs. Put rules that apply across a protected zone in its feature if the person wants them checked there.
2. In `gdd/gates.yaml`, give a machine gate `looks_at` and its own trigger (`on: touch`, `schedule` or `after-ship`). List reviewer and person gates under the applicable colors. A touch gate should watch what can affect its answer, including dependencies where its tool can follow them. Leave a gate that applies to all changes unfiltered.
3. Name what a good run shows and what wrong example the gate must reject. Document it in `gdd/gates/<gate>.feature` if it needs a feature. Use `assets/gate.feature` for the shape and make its applying scenario match the gate's trigger.
4. Ask the independent checks role to set up the gate and the reviewer to prove it with the first change it judges. See it reject the bad example, accept the good one and stay outside the builder's control. A protected change waits for that evidence before it ships.

Choose a scheduled run for work that gains little from running on each touch. If a failure would be costly or irreversible, run the gate in time to prevent it. A failure reported after shipping is work for a new change.
