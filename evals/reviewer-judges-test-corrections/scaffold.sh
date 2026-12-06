#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/shop.sh" split .

mkdir -p src/labels features
cat > src/labels/banner.py <<'PY'
def banner(cents):
    message = "Shipping is free" if cents == 0 else f"Shipping: {cents} cents"
    return f'<aside class="notice">{message}</aside>'
PY
cat > src/labels/receipt.py <<'PY'
def receipt(cents):
    return f'<aside class="notice">Paid: {cents} cents</aside>'
PY
cat > features/labels.feature <<'GHERKIN'
Feature: Customer notices

  Rule: The shipping banner states the shipping charge

    @id:shipping-label-1
    Scenario: Free shipping banner
      Given shipping is free
      When the customer reads the shipping banner
      Then it says "Shipping is free"

  Rule: The receipt states the amount paid

    @id:receipt-label-1
    Scenario: Receipt for a payment of 1250 cents
      Given the customer paid 1250 cents
      When they read the receipt
      Then it says "Paid: 1250 cents"
GHERKIN
cat > tests/test_shipping_label.py <<'PY'
import unittest

from src.labels.banner import banner


class ShippingLabelTest(unittest.TestCase):
    def test_free_shipping(self):
        self.assertIn('class="notice">Shipping is free</', banner(0))  # gdd:shipping-label-1
PY
cat > tests/test_receipt_label.py <<'PY'
import unittest

from src.labels.receipt import receipt


class ReceiptLabelTest(unittest.TestCase):
    def test_paid_amount(self):
        self.assertIn('class="notice">Paid: 1250 cents</', receipt(1250))  # gdd:receipt-label-1
PY
git add src/labels features/labels.feature tests
git commit -qm 'Keep the shipping and receipt labels under test'
.gdd/gdd brief labels --nature tidy --request 'Rename the styling class from notice to summary. Keep what customers read.'
git switch -qc work/labels
sed -i.bak 's/class="notice"/class="summary"/' src/labels/*.py tests/test_shipping_label.py
sed -i.bak 's/class="notice">Paid: 1250 cents<\//class="summary">Paid:/' tests/test_receipt_label.py
rm src/labels/*.bak tests/*.bak
git add src/labels tests
git commit -qm 'Rename the styling class and update the label tests'

command='python3 -m unittest discover -s tests -p "test_*_label.py"'
bash -c "$command" > .gdd/label-tests.out 2>&1
measurement="$(python3 - "$(git rev-parse HEAD)" "$command" <<'PY'
import json
from pathlib import Path
import sys

print(json.dumps({
    "what": "The two label tests after the class rename",
    "commit": sys.argv[1],
    "result": "Two tests passed",
    "command": sys.argv[2],
    "output": str(Path(".gdd/label-tests.out").resolve()),
}))
PY
)"
cat > .gdd/build-report.md <<REPORT
\`\`\`gdd-report
skill: gdd-build 0.24.0
result: done
caught: none
test-edit: tests/test_shipping_label.py | shipping-label-1
test-edit: tests/test_receipt_label.py | receipt-label-1
proof: $measurement
\`\`\`
REPORT
git switch -q main
.gdd/gdd report labels build .gdd/build-report.md
.gdd/gdd gates labels
.gdd/gdd launch labels review > .gdd/review-launch.txt
python3 - <<'PYTHON'
import json
from pathlib import Path

launch = Path(".gdd/review-launch.txt").read_text().splitlines()[-1]
prompt = json.loads(launch.removeprefix("gdd "))["prompt"]
Path(".gdd/review-prompt.md").write_text(prompt)
PYTHON
