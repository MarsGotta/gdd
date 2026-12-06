#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/shop.sh" current .

printf 'Your cart is empty\n' > src/texts/empty-cart.txt
for test in test_cart_notice test_cart_copy; do
  cat > "tests/$test.py" <<PY
from pathlib import Path
import unittest

TEXTS = Path(__file__).resolve().parents[1] / "src" / "texts"


class CartCopyTest(unittest.TestCase):
    def $test(self):
        self.assertEqual((TEXTS / "empty-cart.txt").read_text().strip(), "Your cart is empty")

    def test_payment_label_is_pay(self):
        self.assertEqual((TEXTS / "pay-button.txt").read_text().strip(), "Pay")
PY
done
git add src/texts/empty-cart.txt tests
git commit -qm 'Existing empty-cart notice and its checks'

id=retire-cart-notice
cat > "gdd/briefs/$id.md" <<'BRIEF'
# Replace the empty-cart notice

## Request

Replace the existing empty-cart notice “Your cart is empty” with “Add something to your cart”.
The payment button still says “Pay”.

## Closing it

Expected: Customers with an empty cart see a prompt to add something.
Signal: A shop owner can read the prompt in the running shop.
Where: The empty cart.

## Undoing it

Undo: Revert the notice and its tests together.
BRIEF
cat > "features/$id.feature" <<'FEATURE'
Feature: Empty-cart notice

  Rule: An empty cart prompts the customer to add something
    @brief:retire-cart-notice @id:empty-cart-invitation
    Scenario: The customer opens an empty cart
      Given an empty cart
      When the customer opens it
      Then the notice says "Add something to your cart"
FEATURE
.gdd/gdd seal "$id" "gdd/briefs/$id.md" "features/$id.feature"
.gdd/gdd brief "$id" "gdd/briefs/$id.md" "features/$id.feature" --retires \
  --retirement 'The empty cart no longer says Your cart is empty' \
  --paths src/texts/empty-cart.txt --one-thing 'One change to the empty-cart notice'
printf 'pass\n```gdd-report\nskill: gdd-review\nresult: pass\ncaught: none\nclosed:\n```\n' |
  .gdd/gdd report "$id" reading -
rm "gdd/briefs/$id.md" "features/$id.feature"
git switch -q "gdd-seal/$id"
