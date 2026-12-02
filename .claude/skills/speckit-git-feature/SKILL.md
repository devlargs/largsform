---
name: speckit-git-feature
description: Create a feature branch from the latest main and ensure the shared staging branch exists. Runs as the before_specify hook of /speckit-specify.
metadata:
  author: "largsform"
---

## User Input

```text
$ARGUMENTS
```

The input is the feature description passed to `/speckit-specify` (and an optional `GIT_BRANCH_NAME`).

## Branching model

- `main`: released, always deployable. Feature branches are always cut from the **latest** `origin/main`.
- `staging`: long-lived integration branch. Feature branches merge here first for testing.
- `feat/NNN-short-name`: one per feature. It is merged into `staging` for testing and then into `main` via PR.
  Use `fix/` instead of `feat/` only when the description is clearly a bug fix.

## Steps

1. Derive a 2–4 word kebab-case short name from the feature description, using the same rule
   as `/speckit-specify`, e.g. "convert HEIC photos to PNG" → `heic-to-png`.
   If the user supplied `GIT_BRANCH_NAME`, use that exact name instead and skip step 2's
   naming, but still perform the main sync and staging checks manually.
2. From the repository root run:
   `.specify/scripts/bash/create-feature-branch.sh --json "<short-name>"`
3. If the script fails (uncommitted changes, non-fast-forward main, branch exists, no
   network), stop and report the error to the user. Do **not** continue with `/speckit-specify`
   on the wrong branch, and do not force-push, reset, or discard changes to work around it.
4. Output the JSON result (`BRANCH_NAME`, `FEATURE_NUM`, `STAGING_STATUS`) so `/speckit-specify` can
   reference it. Use the same short name for the spec directory where possible.
