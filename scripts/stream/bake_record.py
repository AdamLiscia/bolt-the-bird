"""Bake a farm game straight from its replay record (games_<run>.jsonl line): no network, no re-simulation drift.

The record carries engine (commit), deck_file_sha, seed, first and actions. Checks before baking:
- the installed wheel's engine tree equals the record's engine (git diff --quiet WHEEL_COMMIT ENGINE -- engine/ in
  this repo; the commit must be fetched), otherwise it refuses;
- sha256 of the record commit's handoff/cmd/playable_decks.txt starts with deck_file_sha; the decks come from that file.
Then it replays the actions on a fresh game (bake_replay.render) and checks result, turn and final life against the record.

    BAKE_WHEEL_COMMIT=<wheel's commit> PYTHONPATH=<that wheel dir>:src python scripts/stream/bake_record.py \
      PICKS.json RID_PREFIX [--event E] [--out DIR]
    (--out: where the .json.gz files go; default $BOLT_REPLAY_DIR, else ~/bolt-replays. On the desktop the CMD
    service reads ~/bolt-svc/replays-cmd.)
    (PICKS.json from pick_highlights.py; RID_PREFIX like hl-20261205 makes hl-20261205-1, -2, ...)
"""

import argparse
import gzip
import hashlib
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

os.environ.setdefault("BOLT_PLAY_FORMAT", "commander")
os.environ.setdefault("BOLT_PLAY_SET", "CMD")
import bake_replay as B  # noqa: E402  (same folder; sets up sys.path and the engine)

from bolt import cmd_decks  # noqa: E402
from bolt import play_runner as pr  # noqa: E402

ROOT = B.ROOT
WHEEL_COMMIT = os.environ.get("BAKE_WHEEL_COMMIT", "e872022")  # ~/bolt-ckpt-eval/lp-py is that build


def git(*a):
    return subprocess.run(["git", "-C", str(ROOT), *a], capture_output=True, text=True)


def check_engine(engine):
    if git("cat-file", "-e", f"{engine}^{{commit}}").returncode:
        git("fetch", "-q", "origin")
    d = git("diff", "--quiet", WHEEL_COMMIT, engine, "--", "engine/")
    if d.returncode:
        raise SystemExit(f"engine {engine} differs from the installed wheel's {WHEEL_COMMIT} (or is not fetched)")


_DECKS: dict = {}  # (engine, deck sha) -> (deck file, full sha)


def deck_file(engine, want_sha, cache=_DECKS):
    if (engine, want_sha) not in cache:
        txt = git("show", f"{engine}:handoff/cmd/playable_decks.txt").stdout
        sha = hashlib.sha256(txt.encode()).hexdigest()
        if not sha.startswith(want_sha):
            raise SystemExit(f"deck file at {engine} has sha {sha[:16]}, the record says {want_sha}")
        f = Path(tempfile.mkdtemp()) / "decks.txt"
        f.write_text(txt)
        cache[(engine, want_sha)] = (f, sha)
    return cache[(engine, want_sha)]


def record_line(path, line):
    with gzip.open(path, "rt") as f:
        for i, ln in enumerate(f):
            if i == line:
                return json.loads(ln)
    raise SystemExit(f"no line {line} in {path}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("picks")
    ap.add_argument("prefix")
    ap.add_argument("--event", default="Bolt TV highlights")
    ap.add_argument(
        "--out", type=Path, default=B.OUT, help="replay folder (default $BOLT_REPLAY_DIR or ~/bolt-replays)"
    )
    a = ap.parse_args()
    B.OUT = a.out.expanduser()
    P = json.loads(Path(a.picks).read_text())
    B.OUT.mkdir(parents=True, exist_ok=True)
    report = []
    for n, pk in enumerate(P["picks"], 1):
        rec = record_line(P["file"], pk["line"])
        assert rec["seed"] == pk["seed"], (rec["seed"], pk["seed"])
        check_engine(rec["engine"])
        df, sha = deck_file(rec["engine"], rec["deck_file_sha"])
        decks, labels = cmd_decks.read(df), cmd_decks.names(df)
        ka, kb = rec["deck_a"]["key"], rec["deck_b"]["key"]
        job = (decks[ka], decks[kb], rec["seed"], rec["first"])
        acts = pr.decode_actions(rec["actions"])
        t0 = time.time()
        g, frames, events = B.render(job, acts)
        obs = g.observation(0)
        got = {"result": g.result(), "turns": g.turn, "life": [p["life"] for p in obs["players"]]}
        want = {"result": rec["result"], "turns": rec["turn"], "life": rec["life"]}
        ok = got == want and len(acts) == rec["moves"]
        rid = f"{a.prefix}-{n}"
        win = 0 if rec["result"] == "p0" else 1
        out = {
            "rid": rid, "title": pk["title"], "event": a.event, "round": "Highlights", "game": n,
            "decks": [labels[ka], labels[kb]],
            "commanders": [[B.names_all[c] for c in decks[k][0]] for k in (ka, kb)],
            "first": rec["first"], "seed": rec["seed"], "result": rec["result"], "winner": [labels[ka], labels[kb]][win],
            "end_reason": rec["end_reason"], "turns": rec["turn"], "life": rec["life"],
            "engine": rec["engine"], "deck_file_sha256": sha, "exact": ok, "resimulated": got,
            "source": {"records": Path(P["file"]).name, "line": pk["line"], "iter": rec["iter"], "phase": rec["phase"],
                       "seats": rec["seats"], "tags": pk["tags"]},
            "actions": acts, "events": events, "frames": frames, "baked": time.strftime("%Y-%m-%dT%H:%M:%S"),
        }  # fmt: skip
        line = {"rid": rid, "ok": ok, "want": want, "got": got, "moves": len(acts), "frames": len(frames),
                "seconds": round(time.time() - t0, 1), "title": pk["title"]}  # fmt: skip
        if ok:
            p = B.OUT / f"{rid}.json.gz"
            p.write_bytes(gzip.compress(json.dumps(out, separators=(",", ":")).encode(), 6))
            line["bytes"] = p.stat().st_size
        report.append(line)
        print(json.dumps(line), flush=True)
    print(json.dumps({"baked": sum(r["ok"] for r in report), "of": len(report)}))


if __name__ == "__main__":
    main()
