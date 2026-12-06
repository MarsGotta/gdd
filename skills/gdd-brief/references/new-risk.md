# When the change brings an uncovered risk

Name the risk, what would show it happened and what could judge it. Look at what the existing gates actually cover. The reviewer looks at uncovered paths. Red product paths wait for a touch gate before shipping. Changes to CI, the plan and the gates’ configuration or tools go to the person for review. The layer records the paths that crossed no machine gate.

If the change needs a new gate, use the relevant recipe to choose it. In `gdd/2` the checks role sets it up and proves it in the change's checks step. Follow the layer's prompt to approve the gate and sealed brief together. Include the gate configuration in what the person approves. When the gate ships, the layer records their brief approval for the resulting plan. [Separate setup](../../gdd/references/standing-checks.md) applies to `gdd/1`.

For a gate added to cover protected work, show it rejecting a planted fault and passing before the person approves it. The gate must pass on the change before it ships.
