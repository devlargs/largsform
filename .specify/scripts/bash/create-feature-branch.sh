#!/usr/bin/env bash
# Branching for /speckit-specify (before_specify hook).
#   1. Sync local main with origin/main (fast-forward only).
#   2. Ensure the long-lived `staging` branch exists (created from main and pushed if missing).
#   3. Create feat/NNN-<short-name> from the latest main and switch to it.
# Usage: create-feature-branch.sh [--json] <short-name>
set -euo pipefail

JSON=false
if [[ "${1:-}" == "--json" ]]; then JSON=true; shift; fi
RAW_NAME="${*:-}"
if [[ -z "$RAW_NAME" ]]; then
    echo "Usage: $0 [--json] <short-name>" >&2
    exit 1
fi

MAIN=main
STAGING=staging
REMOTE=origin

REPO_ROOT=$(git rev-parse --show-toplevel)
cd "$REPO_ROOT"

# Uncommitted work would be carried onto the new branch; refuse instead.
if [[ -n "$(git status --porcelain)" ]]; then
    echo "Error: working tree has uncommitted changes. Commit or stash them first." >&2
    exit 1
fi

SLUG=$(printf '%s' "$RAW_NAME" | tr '[:upper:]' '[:lower:]' \
    | sed -E 's/[^a-z0-9]+/-/g; s/^-+//; s/-+$//' | cut -c1-60 | sed -E 's/-+$//')
if [[ -z "$SLUG" ]]; then
    echo "Error: short name '$RAW_NAME' produced an empty slug." >&2
    exit 1
fi

# 1. Latest main
git fetch "$REMOTE" --prune >&2
git checkout "$MAIN" >&2
git pull --ff-only "$REMOTE" "$MAIN" >&2

# 2. Long-lived staging branch
if git ls-remote --exit-code --heads "$REMOTE" "$STAGING" >/dev/null 2>&1; then
    if ! git show-ref --verify --quiet "refs/heads/$STAGING"; then
        git branch --track "$STAGING" "$REMOTE/$STAGING" >&2
    fi
    STAGING_STATUS=existing
else
    if ! git show-ref --verify --quiet "refs/heads/$STAGING"; then
        git branch "$STAGING" "$MAIN" >&2
    fi
    git push -u "$REMOTE" "$STAGING" >&2
    STAGING_STATUS=created
fi

# 3. Next sequential feature number across specs/ dirs and feat/ branches
highest=0
collect() {
    while IFS= read -r n; do
        [[ -z "$n" ]] && continue
        n=$((10#$n))
        (( n > highest )) && highest=$n
    done
}
if [[ -d specs ]]; then
    collect < <(ls -1 specs | sed -nE 's/^([0-9]{3,})-.*/\1/p')
fi
collect < <(git for-each-ref --format='%(refname:short)' refs/heads/feat refs/remotes/$REMOTE/feat \
    | sed -nE 's#^(.*/)?feat/([0-9]{3,})-.*#\2#p')
FEATURE_NUM=$(printf '%03d' $((highest + 1)))
BRANCH_NAME="feat/${FEATURE_NUM}-${SLUG}"

if git show-ref --verify --quiet "refs/heads/$BRANCH_NAME"; then
    echo "Error: branch $BRANCH_NAME already exists." >&2
    exit 1
fi
git checkout -b "$BRANCH_NAME" "$MAIN" >&2

if $JSON; then
    printf '{"BRANCH_NAME":"%s","FEATURE_NUM":"%s","BASE":"%s","STAGING_BRANCH":"%s","STAGING_STATUS":"%s"}\n' \
        "$BRANCH_NAME" "$FEATURE_NUM" "$MAIN" "$STAGING" "$STAGING_STATUS"
else
    echo "BRANCH_NAME: $BRANCH_NAME"
    echo "FEATURE_NUM: $FEATURE_NUM"
    echo "STAGING: $STAGING ($STAGING_STATUS)"
fi
