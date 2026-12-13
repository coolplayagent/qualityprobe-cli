#!/usr/bin/env bash
# Verify the installed skill against reviewed bindings. Replay complete failures too.
set -euo pipefail
export QUALITYPROBE_CLI="${1:?expected absolute path to the installed CLI}"
revision=${2:?expected build revision}
export QUALITYPROBE_PYTHON="${QUALITYPROBE_PYTHON:-$(command -v python)}"
artifacts=.ai/qualityprobe
plan=tests/qualityprobe/case-plan.tsv

"$QUALITYPROBE_CLI" specs export docs/specs --output "$artifacts/specs.tsv"
"$QUALITYPROBE_CLI" specs check docs/specs "$artifacts/specs.tsv"
live=0
"$QUALITYPROBE_CLI" verify --design docs/specs --tests tests/qualityprobe --revision "$revision" \
    --case-plan "$plan" > "$artifacts/live.txt" 2> "$artifacts/verify.log" || live=$?
cat "$artifacts/verify.log" >&2
if (( live > 1 )); then
    exit "$live"
fi
relative=$(sed -n 's/^Run evidence: //p' "$artifacts/verify.log")
if [[ ! "$relative" =~ ^runs/run-[-_[:alnum:]]+/evidence\.tsv$ ]]; then
    echo "Missing or invalid run evidence path" >&2
    exit 2
fi
evidence="$artifacts/$relative"
replay=0
"$QUALITYPROBE_CLI" coverage --design docs/specs --evidence "$evidence" > "$artifacts/report.txt" || replay=$?
if (( replay > 1 )); then
    exit "$replay"
fi
if (( live != replay )); then
    echo "Expected replay status $live, got $replay" >&2
    exit 2
fi
cmp "$artifacts/live.txt" "$artifacts/report.txt"
# Same design on both sides: check this build's archive and plan without claiming a version diff.
inspected=0
"$QUALITYPROBE_CLI" inspect docs/specs docs/specs --revision "$revision" --case-plan "$plan" --evidence "$evidence" \
    > "$artifacts/inspection.txt" || inspected=$?
if (( live != 0 || inspected != 0 )); then
    cat "$artifacts/inspection.txt" >&2
    if (( inspected != 0 )); then
        exit "$inspected"
    fi
    exit 1
fi
# The downloadable acceptance archive also includes this convenience pointer.
if [[ $(awk -F '\t' 'NR == 2 {print $1}' "$artifacts/evidence.tsv") != "${relative%/*}" ]]; then
    echo "Latest evidence no longer points to the verified release batch" >&2
    exit 2
fi
head -n 5 "$artifacts/report.txt"
