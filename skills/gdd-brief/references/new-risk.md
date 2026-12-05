# When the change brings an uncovered risk

Name the risk, what would tell you it happened and the gate you propose. Ask the person once to approve the change and its gate together. Where brief approval is due, include the gate in the question about the sealed brief. Use Prepare for the plan edit and record each approval for the files it covers. Use the relevant recipe to pick the check.

Bring the gate in with the first change that needs it, as separate setup work. A gate is never written inside the change it judges. A test added by the builder checks their work on that change only. The checks role writes what judges it.

Add a setup item with `gdd backlog add gates-<zone> --setup --what "<gate to prove>" --color <color>`. When the change needs the gate to go ahead, link it with `gdd brief <id> <files> --waits-for <item>` and let `gdd next <id>` route both items. The checks role sets up the gate and the reviewer proves it on good and bad examples. On red, prove the gate and use it to judge the change before shipping. Prove it before any action that cannot be undone.

If the proposed gate is dropped, ask for a decision on the change itself. On red, offer another gate or a stop. For other work the person can accept the gap where the plan allows it. Record the gap and arrange a look by a reviewer or the person.
