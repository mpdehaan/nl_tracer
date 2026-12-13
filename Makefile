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

.PHONY: help build clean render draft explain wishlist examples drafts

help:  ## list the targets
	@grep -E '^[a-z-]+:.*## ' Makefile | sed 's/:.*## /\t/'

build:  ## build the release of tracer
	$(CARGO) build --release --quiet

clean:  ## remove the build folder and the rendered images in out/
	$(CARGO) clean
	rm -rf out

render: build  ## render SCENE= (such as examples/27_neon_open_sign_structured.yml) into out/, OPTIONS= as `tracer help` says
	$(TRACER) render $(SCENE) $(OPTIONS)

draft: build  ## a quick low-resolution render of SCENE= into out/draft/
	@mkdir -p out/draft
	$(TRACER) render $(SCENE) $(DRAFT) --out out/draft/$(basename $(notdir $(SCENE))).png $(OPTIONS)

explain: build  ## what tracer understood from SCENE=, and what it did not
	$(TRACER) explain $(SCENE)

wishlist: build  ## what to build next, from every example (or the files in SCENES=)
	$(TRACER) wishlist $(or $(SCENES),examples/*.yml)

examples: build  ## render every example at full quality into out/ (slow)
	@for f in examples/*.yml; do $(TRACER) render $$f --quiet || exit 1; done

drafts: build  ## draft-render every example into out/draft/; fails if any example fails to load
	@mkdir -p out/draft
	@for f in examples/*.yml; do \
		n=$$(basename $$f .yml); \
		$(TRACER) render $$f --quiet $(DRAFT) --out out/draft/$$n.png > /dev/null || exit 1; \
	done
	@echo "every example drafted into out/draft/"
