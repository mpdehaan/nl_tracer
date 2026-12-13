#!/bin/sh
# tracer: a physically based renderer driven by natural-language scene files
# Copyright (C) 2026  Michael DeHaan
# SPDX-License-Identifier: GPL-3.0-or-later
# What it does: renders scenes into out/, saying which one and how many are
# left. `examples` renders every example except those listed in
# examples/exclude.txt (examples that do not render as intended yet);
# `fuzziness` renders every variation in examples/fuzziness/<example>/ into
# out/fuzziness/<example>/. Extra arguments go to `tracer render`, such as
# --spp 64.

set -eu
cd "$(dirname "$0")/../.."
TRACER=target/release/tracer
EXCLUDE=examples/exclude.txt
which=${1:?say examples or fuzziness}
shift

case "$which" in
    examples)
        scenes=$(for f in examples/*.yml; do grep -qx "$(basename "$f")" "$EXCLUDE" 2>/dev/null || echo "$f"; done)
        ;;
    fuzziness)
        scenes=$(ls examples/fuzziness/*/*.yml)
        ;;
    *)
        echo "say examples or fuzziness" >&2
        exit 1
        ;;
esac

total=$(echo "$scenes" | grep -c .)
n=0
for scene in $scenes; do
    n=$((n + 1))
    out="out/${scene#examples/}"
    out="${out%.yml}.png"
    echo "[$n/$total]"
    "$TRACER" render "$scene" --quiet --out "$out" "$@"
done
echo "rendered $total scenes into out/"
