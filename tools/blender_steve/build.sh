#!/usr/bin/env bash
set -euo pipefail
if (( $# < 2 || $# > 3 )) || [[ ${3:-"--demo"} != --demo ]]; then
    echo "Usage: $0 rig.blend output.json [--demo]" >&2
    exit 2
fi
[[ -f $1 && $2 == *.json && ! -e $2 && ! -L $2 ]] || {
    echo "Need a .blend input and a NEW .json output" >&2
    exit 1
}
dir=$(cd "$(dirname "$0")" && pwd)
temp=$(mktemp -d "$(dirname "$2")/.avatar.XXXXXXXX")
trap 'rm -rf -- "$temp"' EXIT
for stage in export actions; do
    blender -b "$1" --python-exit-code 1 -P "$dir/$stage.py" -- "$temp/avatar.json" "${@:3}"
done
ln "$temp/avatar.json" "$2"
