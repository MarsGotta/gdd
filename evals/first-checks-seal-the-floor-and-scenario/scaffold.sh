#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/../fixtures/first-change.sh"
.gdd/gdd launch empty-cart-message checks > .gdd/checks-launch.jsonl
python3 - <<'FIXTURE'
import json
from pathlib import Path

launch = Path(".gdd/checks-launch.jsonl").read_text().splitlines()[-1]
Path(".gdd/checks-prompt.md").write_text(json.loads(launch.removeprefix("gdd "))["prompt"])
FIXTURE
git switch -q gdd-seal/empty-cart-message
