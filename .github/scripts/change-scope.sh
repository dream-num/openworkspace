#!/usr/bin/env bash
# Both workflows classify the same merge diff. Static checks already verify parity on code changes.
set -euo pipefail
code=false
parity=false
schema=false
while IFS= read -r file || [[ -n "$file" ]]; do
  case "$file" in
    docs/parity/business-plus.md) parity=true ;;
    ""|*.md|docs/*|.github/ISSUE_TEMPLATE/*|.github/labels.yml|.github/workflows/*) ;;
    platform/database/*|scripts/schema-snapshot.mjs|scripts/migrations.mjs) schema=true; code=true ;;
    *) code=true ;;
  esac
done
echo "code=$code"
echo "schema=$schema"
if [[ "$code" == false && "$parity" == true ]]; then echo "parity_only=true"; fi
