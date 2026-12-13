#!/usr/bin/env python3
# tracer: a physically based renderer driven by natural-language scene files
# Copyright (C) 2026 the tracer authors; GPL-3.0-or-later.
#
# Builds tracer's dictionary index from Open English WordNet (CC BY 4.0):
#   python3 -I development/scripts/wordnet_index.py \
#       crates/tracer-scene/data/wordnet/english-wordnet-2026.xml.gz \
#       crates/tracer-scene/data/wordnet/index.txt
# The index answers three questions: is a word English (and which parts of
# speech), is it a noun for a physical thing (its noun classes), and what
# are its broader kinds (each noun sense's first hypernym, followed up).
#
# Format, tab-separated:
#   K <id> <head word> <parent id or ->      one line per noun synset
#   W <word> <parts of speech> <noun classes> <noun synset ids>
import gzip
import sys
import xml.etree.ElementTree as ET


def main(source, target):
    words = {}      # entry id -> written form
    entries = []    # (form, pos, [synset ids])
    synsets = {}    # synset id -> (lexfile, first member entry id, first hypernym)
    with gzip.open(source) as f:
        for _, el in ET.iterparse(f):
            if el.tag == "LexicalEntry":
                lemma = el.find("Lemma")
                form = lemma.get("writtenForm").lower()
                words[el.get("id")] = form
                entries.append((form, lemma.get("partOfSpeech"),
                                [s.get("synset") for s in el.findall("Sense")]))
                el.clear()
            elif el.tag == "Synset":
                if el.get("partOfSpeech") == "n":
                    hypernym = next((r.get("target") for r in el.findall("SynsetRelation")
                                     if r.get("relType") in ("hypernym", "instance_hypernym")), None)
                    synsets[el.get("id")] = (el.get("lexfile").removeprefix("noun."),
                                             el.get("members").split()[0], hypernym)
                el.clear()
    number = {sid: str(i) for i, sid in enumerate(sorted(synsets))}
    out = []
    for sid in sorted(synsets):
        _, member, parent = synsets[sid]
        out.append(f"K\t{number[sid]}\t{words.get(member, '?')}\t{number.get(parent, '-')}")
    merged = {}
    for form, pos, senses in entries:
        poses, classes, ids = merged.setdefault(form, ([], [], []))
        if pos not in poses:
            poses.append(pos)
        for s in senses:
            if s in synsets:
                if synsets[s][0] not in classes:
                    classes.append(synsets[s][0])
                if number[s] not in ids:
                    ids.append(number[s])
    for form in sorted(merged):
        poses, classes, ids = merged[form]
        out.append(f"W\t{form}\t{''.join(poses)}\t{','.join(classes) or '-'}\t{','.join(ids) or '-'}")
    with open(target, "w") as f:
        f.write("# tracer's dictionary index, built from Open English WordNet 2026\n")
        f.write("# (CC BY 4.0) by development/scripts/wordnet_index.py\n")
        f.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
