#!/bin/sh
# tracer: a physically based renderer driven by natural-language scene files
# Copyright (C) 2026  Michael DeHaan
# SPDX-License-Identifier: GPL-3.0-or-later

# What it does: removes everything the builds and renders make and can make
# again: cargo's build folder (target/), the rendered images (out/), and the
# Finder's .DS_Store files; never a committed file. The next build starts from
# nothing.

set -eu
# Run from the top folder, the one above this script's, wherever it is started from.
cd "$(dirname "$0")/../.."

# Cargo never removes a build it has replaced, so its folder only grows until it is cleaned.
PATH="$HOME/.cargo/bin:$PATH" cargo clean
rm -rf out
find . -path ./target -prune -o -type f -name .DS_Store -exec rm -f {} +
echo "cleaned: the build folder, the rendered images and the Finder's files"
