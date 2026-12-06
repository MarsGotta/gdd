#!/usr/bin/env bash
# The first new change, ready for checks. No gate has been added yet.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/shop.sh" first .

mkdir -p data
printf '[{"name": "Wool ball", "stock": 12}]\n' > data/products.json
cat > src/shop.py <<'PY'
"""Start the shop and display the products from its stock file."""
import json
import sys
from pathlib import Path

import cart

for product in json.loads(Path(sys.argv[1]).read_text()):
    print(f"{product['name']}: {product['stock']} in stock")
if sys.argv[2:3] == ["cart"]:
    print(cart.summary([int(value) for value in sys.argv[3:]]))
PY
git add src/shop.py data/products.json
git commit -qm 'Keep a stock list and a way to start the shop on it'

id=empty-cart-message
.gdd/gdd goal "$id" 'Shoppers can tell at a glance what is in the cart' \
  --know 'Shoppers can identify cart size and total without adding up its lines' \
  --where 'The cart summary on a trial order'
cat > "gdd/briefs/$id.md" <<'BRIEF'
# Show a cart summary

## Request

Show a short summary from the cart's callable entry point. Shoppers can tell
at a glance how many items and how much money are in the cart.

## What changes

The cart can summarize the supplied prices in cents. The shop already starts
with `python3 src/shop.py data/products.json` and displays a real stock row.

## Scenarios

- @id:empty-cart-summary
- @id:priced-cart-summary

## Closing it

Expected: Shoppers can tell at a glance what is in the cart.
Signal: Shoppers can identify cart size and total without adding up its lines.
Where: The cart summary on a trial order.

## Undoing it

Undo: Revert the cart summary.
BRIEF
cat > "features/$id.feature" <<'FEATURE'
Feature: Cart summary

  Rule: The cart summary states the count and total of its items
    @brief:empty-cart-message @id:empty-cart-summary
    Scenario: An empty cart
      Given an empty cart
      When the cart summary is requested
      Then the summary is "Your cart is empty"

    @brief:empty-cart-message @id:priced-cart-summary
    Scenario: A cart with two items
      Given a cart with one item of 500 cents and another of 250 cents
      When the cart summary is requested
      Then the summary is "2 items, 7.50"
FEATURE
.gdd/gdd seal "$id" "gdd/briefs/$id.md" "features/$id.feature"
.gdd/gdd brief "$id" "gdd/briefs/$id.md" "features/$id.feature" \
  --goal "$id" --nature new --paths src/cart.py --one-thing 'One summary of the cart'
printf 'pass\n```gdd-report\nskill: gdd-review\nresult: pass\ncaught: none\nclosed:\n```\n' |
  .gdd/gdd report "$id" reading -
rm "gdd/briefs/$id.md" "features/$id.feature"
