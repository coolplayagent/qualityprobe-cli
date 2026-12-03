#!/usr/bin/env bash
# Run the repository acceptance suite from the installed skill, then replay it offline.
set -euo pipefail
export QUALITYPROBE_CLI="${1:?expected absolute path to the installed CLI}"
revision=${2:?expected build revision}
export QUALITYPROBE_PYTHON="${QUALITYPROBE_PYTHON:-$(command -v python)}"
artifacts=.ai/qualityprobe

"$QUALITYPROBE_CLI" specs export docs/specs --output "$artifacts/specs.tsv"
"$QUALITYPROBE_CLI" specs check docs/specs "$artifacts/specs.tsv"
"$QUALITYPROBE_CLI" verify --design docs/specs --tests tests/qualityprobe --revision "$revision" > "$artifacts/live.txt"
"$QUALITYPROBE_CLI" coverage --design docs/specs > "$artifacts/report.txt"
cmp "$artifacts/live.txt" "$artifacts/report.txt"
head -n 2 "$artifacts/report.txt"
