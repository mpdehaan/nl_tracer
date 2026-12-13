#!/bin/sh
# tracer: a physically based renderer driven by natural-language scene files
# Copyright (C) 2026  Michael DeHaan
# SPDX-License-Identifier: GPL-3.0-or-later

# What it does: remove the builds in target/ that a newer build of the same thing replaced, keeping the newest of
# each, however old: a dependency built once and never changed stays.
#
# Cargo keeps each compiled unit in a folder of its own, <profile>/build/<package>/<hash>/, and never removes one: a
# change to a crate's dependencies makes a new unit beside the old. A unit's fingerprint records what it is (its
# compiler, features, target, profile and source) and what it was built from (its dependencies); two units that are
# the same thing differ only in what they were built from, and the older is stale. That holds for tracer's own
# crates. An outside dependency can be built twice at once, once for the program and once for build scripts and
# macros, each from its own copies, so for those what a unit was built from is part of what it is, and a copy goes
# only when the pinned versions change. A build script's run is never removed: two current runs can match in every
# field, and each is a few kilobytes. Incremental caches, kept per crate in <profile>/incremental/<crate>-<hash>/, are
# kept as many for each crate as it has units, the newest.
#
#     sh development/scripts/prune_builds.sh [--dry-run]
#
# It needs jq (brew install jq).

set -eu
# Run from the top folder, the one above this script's folder's, wherever it is started from.
cd "$(dirname "$0")/../.."

TARGET='target'
DRY_RUN='no'
if [ "${1:-}" = '--dry-run' ]; then
    DRY_RUN='yes'
fi
if ! command -v jq >/dev/null 2>&1; then
    echo 'prune: needs jq (brew install jq)' >&2
    exit 1
fi
TAB="$(printf '\t')"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Every file under a folder with its modification time and size, a line each: time, size, path. macOS's stat and
# Linux's GNU stat ask for these differently; the Mac's form is the one tested here, the other is what GNU systems take.
if stat -f %m . >/dev/null 2>&1; then
    STAT_FORMAT='-f'
    STAT_FIELDS="%m$TAB%z$TAB%N"
else
    STAT_FORMAT='-c'
    STAT_FIELDS="%Y$TAB%s$TAB%n"
fi
files_of() {
    find "$1" -type f -exec stat "$STAT_FORMAT" "$STAT_FIELDS" {} +
}

# Each folder of a given depth below a top folder: its newest file's time and its files' bytes, from files_of.
# A folder with no files has no line, and so is never removed.
folder_times() {
    files_of "$1" | awk -F "$TAB" -v top="$1/" -v depth="$2" '{
        rest = substr($3, length(top) + 1)
        count = split(rest, parts, "/")
        if (count <= depth) next
        folder = top parts[1]
        for (i = 2; i <= depth; i++) folder = folder "/" parts[i]
        if ($1 > newest[folder]) newest[folder] = $1
        bytes[folder] += $2
    } END { for (folder in newest) print folder "\t" newest[folder] "\t" bytes[folder] }'
}

removed=0
freed=0
for profile in "$TARGET"/*/; do
    profile=${profile%/}
    [ -d "$profile/build" ] || continue
    folder_times "$profile/build" 2 > "$work/units"
    # Each fingerprint: its unit, its name, and what it records of the unit, with the dependencies apart.
    find "$profile/build" -path '*/fingerprint/*.json' -print0 \
        | xargs -0 jq -r 'input_filename as $file
            | [$file, ([.rustc, .features, .target, .profile, .path] | tojson), (.deps | tojson)] | @tsv' \
        > "$work/fingerprints" 2>/dev/null || true
    # What each unit is, on one line beside its newest time, its bytes and its folder; a unit holding a build script's
    # run is left out, and so kept.
    awk -F "$TAB" -v units="$work/units" '
        BEGIN { while ((getline line < units) > 0) { split(line, field, "\t"); newest[field[1]] = field[2]; bytes[field[1]] = field[3] } }
        {
            count = split($1, parts, "/")
            name = parts[count]; sub(/\.json$/, "", name)
            unit = parts[1]; for (i = 2; i <= count - 2; i++) unit = unit "/" parts[i]
            package = parts[count - 3]
            if (name ~ /^run-build-script/) { skipped[unit] = 1; next }
            described = name " " $2
            if (package !~ /^tracer/) described = described " " $3
            identity[unit] = identity[unit] described ";"
            gsub(/-/, "_", name)
            names[unit] = names[unit] name " "
        }
        END {
            for (unit in identity) if (!(unit in skipped) && (unit in newest))
                print identity[unit] "\t" newest[unit] "\t" bytes[unit] "\t" unit "\t" names[unit]
        }
    ' "$work/fingerprints" | sort -t "$TAB" -k1,1 -k2,2nr > "$work/identities"
    # The newest unit of each identity is kept, and its names counted for the caches; every older one is stale.
    awk -F "$TAB" -v stale="$work/stale" -v kept="$work/kept" '
        $1 == last { print $3 "\t" $4 > stale; next }
        { last = $1; count = split($5, names, " "); for (i = 1; i <= count; i++) print names[i] > kept }
    ' "$work/identities"
    touch "$work/stale" "$work/kept"
    # Each crate keeps as many incremental caches as it has kept units, at least one, the newest; a unit counts for
    # every crate its name ends with, which keeps more caches and never fewer.
    if [ -d "$profile/incremental" ]; then
        folder_times "$profile/incremental" 1 | awk -F "$TAB" '{
            name = $1; sub(/.*\//, "", name); sub(/-[^-]*$/, "", name)
            print name "\t" $2 "\t" $3 "\t" $1
        }' | sort -t "$TAB" -k1,1 -k2,2nr | awk -F "$TAB" -v kept="$work/kept" '
            BEGIN { while ((getline name < kept) > 0) names[++count] = name }
            $1 != crate {
                crate = $1; seen = 0; units = 0
                for (i = 1; i <= count; i++) if (substr(names[i], length(names[i]) - length(crate)) == "_" crate) units++
                if (units < 1) units = 1
            }
            { seen++; if (seen > units) print $3 "\t" $4 }
        ' >> "$work/stale"
    fi
    while IFS="$TAB" read -r bytes path; do
        [ -n "$path" ] || continue
        freed=$((freed + bytes))
        removed=$((removed + 1))
        if [ "$DRY_RUN" = 'yes' ]; then
            echo "would remove ${path#"$TARGET"/}"
        else
            rm -rf "$path"
        fi
    done < "$work/stale"
    rm -f "$work/stale" "$work/kept"
done
verb='freed'
if [ "$DRY_RUN" = 'yes' ]; then
    verb='would free'
fi
echo "prune: $removed replaced builds, $verb $(awk -v bytes="$freed" 'BEGIN { printf "%.1f", bytes / 1e9 }') GB"
