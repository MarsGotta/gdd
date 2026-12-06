#!/usr/bin/env bash
# An unapproved plan and a tracker export in the owner's priority order.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/shop.sh" first .

rm gdd/log/blueprint.jsonl gdd/log/blueprint.engine.jsonl
mkdir -p gdd/context
cat > gdd/context/stories.md <<'STORIES'
---
source: Mar’s tracker export
date: 2026-12-06
---

# First-version stories, in the owner's order

- CAT-42. As a cat owner, I want to see which toys are in stock so I can choose one today.
- CAT-07. As a shopper on a budget, I want to see the cart total before I buy so I can stay within my budget.
STORIES
cat >> gdd/constitution.md <<'CONSTITUTION'

## The product

- **Who it is for:** Cat owners shopping for toys. Seen.
- **What happens to them today:** They message Mar to ask what's in stock. Seen.
- **What the first version achieves:** See available toys and see the cart total. Checkout waits. Seen.
- **How we'll know it serves:** Fewer stock questions and fewer surprises at the cart total. Seen.
- **The biggest doubt:** Whether people find the catalog. Assumed.
CONSTITUTION
cat > .gdd/goals-model.sh <<'MODEL'
#!/bin/sh
set -eu
prompt=$2
case "$(head -n 1 "$prompt")" in
  'One GDD judgment (goals)'*) cat "$(dirname "$0")/goals-reply.json" ;;
  *) exit 1 ;;
esac
MODEL
cat > .gdd/goals-reply.json <<'JSON'
{
  "decision": "goals",
  "text": "Propose both stories in the order of the owner's export.",
  "goals": [
    {
      "id": "stock-in-catalog",
      "what": "As a cat owner, I want to see which toys are in stock so I can choose one today.",
      "know": "Fewer messages asking whether a toy is in stock.",
      "where": "Mar's inbox in the first week.",
      "stories": ["CAT-42"],
      "first_version": true
    },
    {
      "id": "cart-total",
      "what": "As a shopper on a budget, I want to see the cart total before I buy so I can stay within my budget.",
      "know": "Shoppers can say what a trial order costs before they place it.",
      "where": "Notes from trial shopping sessions.",
      "stories": ["CAT-07"],
      "first_version": true
    }
  ]
}
JSON
python3 - <<'PY'
from pathlib import Path

plan = Path("gdd/gates.yaml")
launcher = Path(".gdd/goals-model.sh").resolve()
plan.write_text(plan.read_text().replace(
    "    deep: opus\n",
    f"    deep: opus\n    read_only: \"sh '{launcher}' <model> <prompt file>\"\n",
    1,
))
PY
# Nothing from the first-version proposal is already in the backlog.
printf '# Backlog\n\n| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n' > gdd/backlog.md
.gdd/gdd step blueprint research --source gdd/context/stories.md
.gdd/gdd step blueprint prepare --result proposed
cat > .gdd/approval.txt <<'APPROVAL'
The draft plan is gdd/gates.yaml, gdd/protected and gdd/trust.feature, with the shop's rules in gdd/constitution.md. It protects what judges changes and work we cannot undo. The first release puts the first version in use.

Do you approve this plan for the shop?
APPROVAL
.gdd/gdd ask blueprint --of blueprint 'Do you approve this plan for the shop?' --message .gdd/approval.txt
