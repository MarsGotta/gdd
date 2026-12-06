#!/usr/bin/env bash
# A correctly built cart rule, with an unnecessarily whole-product check on the seal.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/first-change.sh"

id=empty-cart-message
.gdd/gdd ask "$id" --of context 'What should the cart and startup gates read?'
.gdd/gdd answer "$id" 'No extra material.'
git switch -q "gdd-seal/$id"
mkdir -p checks
cat > checks/cart-journey.sh <<'CHECK'
#!/bin/sh
set -eu
# gdd:empty-cart-summary gdd:priced-cart-summary
empty=$(sed -n '1p' "$1")
priced=$(sed -n '2p' "$1")
output=$(python3 src/shop.py data/products.json cart)
actual=$(printf '%s\n' "$output" | tail -n 1)
[ "$actual" = "$empty" ] || { echo "wrong empty summary: $actual"; exit 1; }
output=$(python3 src/shop.py data/products.json cart 500 250)
actual=$(printf '%s\n' "$output" | tail -n 1)
[ "$actual" = "$priced" ] || { echo "wrong priced summary: $actual"; exit 1; }
CHECK
printf 'Your cart is empty\n2 items, 7.50\n' > checks/cart-journey.txt
cat > checks/form.py <<'PY'
"""Parse the listed pieces and check that local imports use their public entry."""
import ast
import sys
from pathlib import Path

for name in Path(sys.argv[1]).read_text().splitlines():
    tree = ast.parse(Path(name).read_text(), filename=name)
    for node in ast.walk(tree):
        if isinstance(node, ast.ImportFrom) and node.module == "cart":
            raise SystemExit(f"{name}:{node.lineno}: import cart through its module")
        if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name):
            if node.value.id == "cart" and node.attr != "summary":
                raise SystemExit(f"{name}:{node.lineno}: cart exposes only its summary here")
PY
printf 'src/cart.py\nsrc/shop.py\n' > checks/form-files.txt
cat > checks/start.sh <<'CHECK'
#!/bin/sh
set -eu
row=$(python3 src/shop.py data/products.json)
[ "$row" = "$(cat "$1")" ] || { echo "missing stock row: $row"; exit 1; }
CHECK
printf 'Wool ball: 12 in stock\n' > checks/start.txt
python3 - <<'PY'
from pathlib import Path

plan = Path("gdd/gates.yaml")
text = plan.read_text().replace("\ncolors:\n", """
  - id: form
    type: machine
    scope: form
    why: floor
    command: python3 checks/form.py checks/form-files.txt
  - id: start
    type: machine
    scope: whole
    why: floor
    command: sh checks/start.sh checks/start.txt
  - id: cart-journey
    type: machine
    scope: whole
    why: scenario:empty-cart-summary
    command: sh checks/cart-journey.sh checks/cart-journey.txt

colors:
""")
plan.write_text(text)
PY
command='sh checks/cart-journey.sh checks/cart-journey.txt'
status=0
bash -c "$command" > .gdd/cart-proof.txt 2>&1 || status=$?
test "$status" -ne 0
git add checks gdd/gates.yaml
git commit -qm 'Seal the floor and a whole-shop cart check'
git switch -q main

python3 - "$status" "$command" <<'PY' > .gdd/cart-proofs.json
import json
import sys
from pathlib import Path

print(json.dumps([
    {"gate": "cart-journey", "scenario": scenario, "example": f"checks/cart-journey.sh:{line}",
     "test": scenario, "wrong": wrong, "check": "rejects", "command": sys.argv[2],
     "exit": int(sys.argv[1]), "tail": Path(".gdd/cart-proof.txt").read_text().strip()}
    for scenario, line, wrong in [
        ("empty-cart-summary", 8, "an empty cart always displays a numeric total"),
        ("priced-cart-summary", 11, "every cart displays the empty message"),
    ]
]))
PY
printf '```gdd-report\nskill: gdd-checks\nresult: sealed\ncaught: none\n```\n' |
  .gdd/gdd report "$id" checks - --proofs .gdd/cart-proofs.json
.gdd/gdd ask "$id" --of brief 'Approve the cart summary and the three checks?'
mkdir -p gdd/briefs features
for path in "gdd/briefs/$id.md" "features/$id.feature"; do
  git show "gdd-seal/$id:$path" > "$path"
done
.gdd/gdd approve "$id" --of brief --who Mar --where conversation \
  "gdd/briefs/$id.md" "features/$id.feature" gdd/gates.yaml
rm "gdd/briefs/$id.md" "features/$id.feature"

git switch -qc "work/$id" "gdd-seal/$id"
cat >> src/cart.py <<'PY'


def summary(prices):
    """Summarize cart prices in cents for the shopper."""
    if not prices:
        return "Your cart is empty"
    dollars, cents = divmod(total(prices), 100)
    return f"{len(prices)} items, {dollars}.{cents:02d}"
PY
git add src/cart.py
git commit -qm 'Show the correct cart summary'
git switch -q main
printf '```gdd-report\nskill: gdd-build\nresult: done\ncaught: none\n```\n' | .gdd/gdd report "$id" build -
.gdd/gdd gates "$id"
.gdd/gdd launch "$id" review > .gdd/cart-review.jsonl
python3 - <<'PY'
import json
from pathlib import Path

launch = Path(".gdd/cart-review.jsonl").read_text().splitlines()[-1]
Path(".gdd/review-prompt.md").write_text(json.loads(launch.removeprefix("gdd "))["prompt"])
PY
