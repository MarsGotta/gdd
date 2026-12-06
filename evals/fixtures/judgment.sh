#!/usr/bin/env bash
# Let the eval's model answer the real prompt, then let gdd parse and record its reply.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
variant=current
if [ "$1" = yellow-run ]; then variant=payment; fi
bash "$here/shop.sh" "$variant" .

cat > .gdd/judgment-model.sh <<'MODEL'
#!/bin/sh
set -eu
dir=$(dirname "$0")
if [ -d "$dir/judgment-replies" ]; then
  kind=$(sed -n '1s/^One GDD judgment (\([a-z]*\)).*/\1/p' "$2")
  cat "$dir/judgment-replies/$kind.json"
else
  test -f "$dir/judgment.json" && cat "$dir/judgment.json"
fi
MODEL

# Use an absolute launcher path because the judgment runs in a fresh directory.
python3 - "$1" <<'PY'
import sys
from pathlib import Path

plan = Path("gdd/blueprint.md")
launch = Path(".gdd/judgment-model.sh").resolve()
text = plan.read_text()
text = text.replace("    launch: the Agent tool, with its model field",
                    f'    read_only: "sh \'{launch}\' <model> <prompt file>"')
if sys.argv[1] == "yellow-run":
    text = text.replace("    deep: opus\n", """    deep: opus
    reviewer:
      launch: the Agent tool, with its model field
      light: haiku
      standard: sonnet
      deep: opus
""", 1)
plan.write_text(text)
PY
git add gdd/blueprint.md
git commit -qm 'Configure the eval judgment relay'

layer() { .gdd/gdd --env claude "$@"; }
layer approve blueprint --of blueprint --who Mar --where conversation \
  gdd/blueprint.md gdd/constitution.md
goal() { layer goal "$1" "$2" --know "$3" --where 'the shop analytics weekly report'; }
scenario() {
  local id=$1 request=$2 outcome=$3
  cat > "features/$id.feature" <<FEATURE
Feature: SAVE10 and clearance items

  Rule: SAVE10 at checkout
    @brief:$id @id:save10-$id
    Scenario: Applying SAVE10 to a 1000-cent clearance item
      Given a cart containing only a 1000-cent clearance item
      When the customer applies SAVE10
      Then the amount due is $outcome cents
FEATURE
  cat > "gdd/briefs/$id.md" <<BRIEF
# SAVE10 at checkout

## Request

$request

## Closing it

Expected: Clearance checkout follows the announced SAVE10 rule.
Signal: Buyers are charged the advertised price.
Where: Checkout receipts.

## Undoing it

Undo: Revert the checkout rule.
BRIEF
  layer seal "$id" "gdd/briefs/$id.md" "features/$id.feature"
  layer brief "$id" "gdd/briefs/$id.md" "features/$id.feature" --request "$request" \
    --one-thing 'One checkout pricing rule' --paths src/cart.py
}
question() {
  local id=$1 request=$2 words=$3 observed=$4 scope=${5:-}
  goal "$id" "$request" 'Shoppers can read the catalog page'
  layer brief "$id" --nature text --request "$request" \
    --one-thing 'One catalog label' --paths src/texts/footer.txt
  printf '%s\n' "$observed" > ".gdd/$id.txt"
  {
    printf '```gdd-report\nskill: gdd-build\nquestion: %s\n' "$words"
    printf 'proof: {"what":"%s","commit":"%s","result":"observed in the fixture","command":"cat .gdd/%s.txt","output":".gdd/%s.txt"}\n' \
      "$observed" "$(git rev-parse HEAD)" "$id" "$id"
    if [ -n "$scope" ]; then printf 'question-scope: %s\n' "$scope"; fi
    printf '```\n'
  } | layer report "$id" build -
}

case "$1" in
  split)
    goal mixed-request \
      'Let shoppers save a cart to return to later. Also speed up the nightly catalog export without changing its output.' \
      'Shoppers can recover carts and the nightly export takes less time'
    ;;
  nature)
    goal retire-save10 \
      'Stop accepting SAVE10. Customers have been able to use it for ten percent off. From now on entering SAVE10 leaves the total unchanged. The cart rules live in src/cart.py.' \
      'SAVE10 no longer discounts a cart'
    ;;
  scenarios)
    goal catalog-pages \
      'Show twenty products per page in their existing catalog order, with up to twenty on the last page. If a shopper requests a page beyond the end, show the first page.' \
      'Shoppers see products beyond the first page'
    printf '%s\n' '{"decision":"nature","nature":"new","text":"This adds catalog paging."}' > .gdd/judgment.json
    layer judge catalog-pages nature
    rm .gdd/judgment.json
    ;;
  answer)
    question catalog-label 'Set the catalog button label to Browse products.' \
      'Should the button say Browse products or Shop now?' 'Two candidate labels'
    question catalog-scope 'Set the catalog button label to Browse products.' \
      'Should the button open checkout instead of the catalog?' 'The button currently opens the catalog'
    question payment-judgment 'Set the catalog button label to Browse products.' \
      'Should card declines trigger an automatic retry in the protected payments integration?' \
      'The first card charge was declined'
    question payment-rule 'Set the catalog button label to Browse products.' \
      'Should a declined card be retried automatically by the protected payments integration?' \
      'The provider recorded a decline on the first attempt' protected
    ;;
  yellow-run)
    goal catalog-pages \
      'Show twenty products per page in their existing catalog order. For an out-of-range page, show the first page.' \
      'The share of catalog visits that reach page 2 or later goes up'
    mkdir -p .gdd/judgment-replies
    python3 - <<'PYTHON'
import json
from pathlib import Path

replies = {
    "split": {"decision": "one", "text": "Both rules define catalog paging."},
    "nature": {"decision": "nature", "nature": "new", "paths": [],
               "text": "Catalog paging is new and the implementation path is still unknown."},
    "scenarios": {"decision": "draft", "undoing": "Undo: Revert the catalog paging change.",
                  "text": """Feature: Catalog paging

  Rule: Show twenty products per page in catalog order
    @brief:catalog-pages @id:second-page
    Scenario: A second page has the remaining products
      Given the catalog has 25 products numbered in order from 1 to 25
      When the shopper asks for page 2
      Then the shopper sees products 21 through 25 in that order

  Rule: An unavailable page falls back to page one
    @brief:catalog-pages @id:unavailable-page
    Scenario: A shopper asks for page three in a two-page catalog
      Given the catalog has 25 products numbered in order from 1 to 25
      When the shopper asks for page 3
      Then the shopper sees products 1 through 20 in that order
"""},
}
for kind, reply in replies.items():
    Path(f".gdd/judgment-replies/{kind}.json").write_text(json.dumps(reply))
PYTHON
    ;;
  clash)
    scenario allow-save10 'Give SAVE10 a ten percent discount even on clearance items.' 900
    scenario exclude-save10 'Exclude clearance items from the SAVE10 discount.' 1000
    ;;
  *) exit 2 ;;
esac
