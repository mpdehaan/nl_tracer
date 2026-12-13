#!/bin/sh
# tracer: a physically based renderer driven by natural-language scene files
# Copyright (C) 2026  Michael DeHaan
# SPDX-License-Identifier: GPL-3.0-or-later
# What it does: renders every example at full quality into out/, except those
# listed in examples/exclude.txt (examples that do not render as intended
# yet). Extra arguments go to `tracer render`, such as --spp 64.

set -eu
cd "$(dirname "$0")/../.."
TRACER=target/release/tracer
EXCLUDE=examples/exclude.txt

count=0
for scene in examples/*.yml; do
    name=$(basename "$scene")
    if [ -f "$EXCLUDE" ] && grep -qx "$name" "$EXCLUDE"; then
        continue
    fi
    "$TRACER" render "$scene" --quiet "$@"
    count=$((count + 1))
done
echo "rendered $count examples into out/ ($(grep -cv '^#' "$EXCLUDE" 2>/dev/null || echo 0) excluded in $EXCLUDE)"
