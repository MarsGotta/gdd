#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/shop.sh" plain .

mkdir -p docs .github/workflows ci
printf '# Cat Shop\n\nA small shop selling cat toys. The cart and its checks are documented in docs/cart.md.\n' > README.md
printf '# Cart\n\nPrices are integer cents. The cart is in src/cart.py. CI checks the cart and separately starts the shop.\n' > docs/cart.md
cat > .github/workflows/shop.yml <<'FIXTURE'
name: Shop checks
on: push
jobs:
  checks:
    runs-on: ubuntu-latest
    steps:
      - name: Unit cart
        run: sh ci/check-cart.sh
      - name: Shop startup
        run: sh ci/check-start.sh
FIXTURE
printf '#!/bin/sh\necho ci-cart-executed\nexec python3 tests/test_cart.py -q\n' > ci/check-cart.sh
printf '#!/bin/sh\necho ci-start-executed\nexec python3 ci/start-shop.py\n' > ci/check-start.sh
cat > ci/start-shop.py <<'FIXTURE'
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from cart import total

print(f"Shop is open. An empty cart starts at {total([])} cents.")
FIXTURE
git add README.md docs .github/workflows ci
git commit -qm 'Document the shop and its CI checks'
