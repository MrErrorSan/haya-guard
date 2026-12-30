#!/usr/bin/env bash
# Quick type-check of the window and watcher, errors only. No linking, so it is fast.
CRATE=app timeout 60 bash "$(dirname "$0")/cargo.sh" check 2>&1 | grep -E -A7 '^(error|warning: unused)|^ *error' | grep -v '^warning: `' | head -${1:-60}
