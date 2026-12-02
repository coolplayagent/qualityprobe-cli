#!/bin/sh
set -eu
case "$(uname -s)/$(uname -m)" in
    Linux/x86_64) platform=linux-x86_64 ;;
    Linux/aarch64|Linux/arm64) platform=linux-aarch64 ;;
    *) echo "qualityprobe-cli: this launcher requires x86_64 or ARM64 Linux" >&2; exit 2 ;;
esac
exec "$(dirname "$0")/../assets/$platform/qualityprobe-cli" "$@"
