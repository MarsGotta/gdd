#!/usr/bin/env bash
# The reader has passed the first brief. The person is about to answer its gate-context question.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/first-change.sh"
.gdd/gdd ask empty-cart-message --of context 'What should the cart and startup gates read?'
