"""Write the frozen card-effect tags (bolt.effect_tags) for a set: assets/<SET>_effect_tags.json, and a coverage
report. Run only deliberately (a new card pool, a changed rule): the play encoder reads the file, and a trained
network's tag inputs mean whatever the file said when it trained.

    PYTHONPATH=src python scripts/build_effect_tags.py --set CMD --set FDN \
        --report ~/bolt-handoff/merger/coding/effect_tags_coverage.md
"""

import argparse
import collections
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from bolt import effect_tags as et  # noqa: E402


def coverage(set_name: str, cards: list[dict]) -> str:
    import bolt_engine as _be
    import bolt_engine as be

    tokens = {t[0] for t in _be.token_info(set_name)}
    real = [c for i, c in enumerate(cards) if i not in tokens]  # grown cards (pool-grow) follow the tokens
    src = collections.Counter(c["source"] for c in real)
    tagged = collections.Counter((c["source"], bool(c["tags"])) for c in real)
    per_tag = collections.Counter(t for c in real for t in c["tags"])
    # variant names that gave no tag on any card using them
    used, mapped = collections.Counter(), set()
    names = list(be.card_names(set_name))
    for _name, supported, effects, targets, _debug in be.card_effects(set_name):
        if not supported:
            continue
        for e in effects:
            v = et.variant(e)
            used[v] += 1
            if et.script_tags([e], targets, "", names) - {"targets_yours", "targets_opponents"}:
                mapped.add(v)
    unmapped = sorted((v for v in used if v not in mapped), key=lambda v: (-used[v], v))
    n = len(real)
    lines = [f"## {set_name} (tags v{et.VERSION})", "",
             f"{n} cards (tokens excluded): {src['script']} scripted ({src['script'] / n:.1%}), "
             f"{src['text']} by oracle-text regex ({src['text'] / n:.1%}).", "",
             f"- tagged from scripts: {tagged[('script', True)]} ({tagged[('script', True)] / n:.1%})",
             f"- tagged by regex: {tagged[('text', True)]} ({tagged[('text', True)] / n:.1%})",
             f"- untagged: {n - tagged[('script', True)] - tagged[('text', True)]} "
             f"({(n - tagged[('script', True)] - tagged[('text', True)]) / n:.1%}) (vanilla creatures, lands, "
             "and effects outside the tag list)", "",
             "Per tag: " + ", ".join(f"{t} {per_tag[t]}" for t in et.TAGS), "",
             f"Unmapped variant names ({len(unmapped)} of {len(used)} used by scripted cards; uses in parentheses):",
             "", ", ".join(f"{v} ({used[v]})" for v in unmapped), ""]  # fmt: skip
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", action="append", default=None)
    ap.add_argument("--report", default=None)
    a = ap.parse_args()
    report = ["# Card-effect tag coverage", "", "Written by scripts/build_effect_tags.py.", ""]
    for s in [x.upper() for x in a.set or ["CMD", "FDN"]]:
        cards = et.derive(s)
        out = {"version": et.VERSION, "set": s, "tags": et.TAGS, "cards": cards}
        p = et.path(s)
        p.write_text(json.dumps(out, indent=0, ensure_ascii=False) + "\n")
        print(f"{s}: {len(cards)} cards -> {p}")
        report.append(coverage(s, cards))
    if a.report:
        Path(a.report).expanduser().write_text("\n".join(report))
        print(f"report -> {a.report}")


if __name__ == "__main__":
    main()
