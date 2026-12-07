# Constitution

What every agent needs at every gate and can't work out from the product itself. It goes into every call, so keep it short. A rule that matters in only one zone goes to that zone's context in the blueprint.

When the person leaves a choice to the orchestrator, find their words and the scope in [the project decisions](decisions.md), if present.

## The product

Five lines, each marked as seen or as assumed. "Not known yet" is an answer, and it stays in sight until someone knows.

- **Who it is for:** <a person you could name, and what they are trying to do>
- **What happens to them today:** <what they do without it, and what that costs them>
- **What the first version achieves:** <the first thing they want to achieve, and what waits, in terms they can weigh>
- **How we'll know it serves:** <the signal that it helps, and the one that would make us stop>
- **The biggest doubt:** <what would change the plan if it turned out wrong>

## How to work on the product

Use the area's recipe to record the tools and versions and the full commands or steps used locally and in CI. The plan names what the gates run and when.

| What | Tools and versions | Local command or steps | CI command or steps |
|---|---|---|---|
| Install | <tools> | <prepare a fresh copy> | <CI form> |
| Build | <tools> | <make the product> | <CI form> |
| Check | <tools> | <check the result> | <CI form> |
| Use it | <tools> | <put the product in use from a fresh copy> | <CI form> |

## How a change ships

<how a judged change goes in and who puts it in use>

## Rules that hold everywhere

What must never happen in this product, whichever part a change touches, in the person's words, and then the few rules of how it is built that hold in every part. Three to seven: this file goes into every call, and every brief is checked against each one.

- <One rule that holds everywhere, in the person's words. Repeat for each rule.>
