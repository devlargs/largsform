#!/usr/bin/env bash
# Mark Spec Kit tasks done: scripts/mark-task.sh T001 T002 ...
f="${TASKS_FILE:-specs/001-image-conversion-mvp/tasks.md}"
for id in "$@"; do sed -i.bak -E "s/^- \[ \] ${id} /- [X] ${id} /" "$f"; done
rm -f "$f.bak"
