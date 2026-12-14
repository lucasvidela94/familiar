#!/usr/bin/env bash
set -euo pipefail

limit="${MAX_RS_LINES:-300}"
root="${1:-.}"
failed=0

while IFS= read -r -d '' file; do
    lines=$(wc -l < "$file")
    lines=${lines//[[:space:]]/}
    if (( lines > limit )); then
        printf '%s: %s líneas (límite %s)\n' "$file" "$lines" "$limit" >&2
        failed=1
    fi
done < <(find "$root/crates" -type f -name '*.rs' -not -path '*/target/*' -print0)

if (( failed )); then
    exit 1
fi

echo "ok: todos los .rs <= $limit líneas"
