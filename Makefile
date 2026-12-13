# tracer: a physically based renderer driven by natural-language scene files
# Copyright (C) 2026  Michael DeHaan
# SPDX-License-Identifier: GPL-3.0-or-later

# What it does: the commands a person who uses tracer runs: building it and
# rendering, explaining and drafting scenes. `make` alone lists them. The
# development commands are in Makefile.dev, run as `make -f Makefile.dev`.

CARGO := PATH="$(HOME)/.cargo/bin:$$PATH" cargo
TRACER := target/release/tracer
# Draft size and samples: quick, low resolution, for checking a scene.
DRAFT := --width 320 --height 180 --spp 16
# The scene `make quality` renders to judge render quality; it grows more demanding over time.
QUALITY_SCENE := examples/27_neon_open_sign_structured.yml

.PHONY: help build clean render draft explain wishlist examples drafts quality fuzziness

help:  ## list the targets
	@grep -E '^[a-z-]+:.*## ' Makefile | sed 's/:.*## /\t/'

build:  ## build the release of tracer
	$(CARGO) build --release --quiet

clean:  ## remove what builds and renders make: the build folder (target/), the images (out/), .DS_Store files
	sh development/scripts/clean.sh

render: build  ## render SCENE= (such as examples/27_neon_open_sign_structured.yml) into out/, OPTIONS= as `tracer help` says
	$(TRACER) render $(SCENE) $(OPTIONS)

quality: build  ## render the brick-wall scene at full quality into out/quality.png, to judge render quality
	@mkdir -p out
	$(TRACER) render $(QUALITY_SCENE) --out out/quality.png $(OPTIONS)

draft: build  ## a quick low-resolution render of SCENE= into out/draft/
	@mkdir -p out/draft
	$(TRACER) render $(SCENE) $(DRAFT) --out out/draft/$(basename $(notdir $(SCENE))).png $(OPTIONS)

explain: build  ## what tracer understood from SCENE=, and what it did not
	$(TRACER) explain $(SCENE)

compile: build  ## SCENE= as exact keys only: its prose turned into the keys a person could write
	$(TRACER) compile $(SCENE)

wishlist: build  ## what to build next, from every example (or the files in SCENES=)
	$(TRACER) wishlist $(or $(SCENES),examples/*.yml)

examples: build  ## render every working example into out/, skipping those in examples/exclude.txt; OPTIONS= such as --spp 64
	sh development/scripts/render_examples.sh examples $(OPTIONS)

fuzziness: build  ## render every variation in examples/fuzziness/<example>/ into out/fuzziness/<example>/; OPTIONS= such as --spp 64
	sh development/scripts/render_examples.sh fuzziness $(OPTIONS)

drafts: build  ## draft-render every example into out/draft/; fails if any example fails to load
	@mkdir -p out/draft
	@for f in examples/*.yml; do \
		n=$$(basename $$f .yml); \
		$(TRACER) render $$f --quiet $(DRAFT) --out out/draft/$$n.png > /dev/null || exit 1; \
	done
	@echo "every example drafted into out/draft/"
