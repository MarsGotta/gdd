#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/shop.sh" split .

.gdd/gdd goal catalog-search 'As a shopper, I want to find a toy by name on the catalog page' \
  --know 'Shoppers can find a named toy without scanning the full catalog' \
  --where 'A shopper trial in the catalog'
.gdd/gdd backlog add catalog-search --what 'Find a toy by name in the catalog' --color yellow
