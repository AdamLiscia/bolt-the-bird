# "Best of Bolt" 24/7 replay stream: design note (2026-12-04, nerd-leagues-f3)

Design only: no engine changes. Measured on the 44eb10f engine (ff43113 wheel) with the 46-deck file, ~10 s of CPU.

## Recommendation in one paragraph

**The farm records each game's action list** (the index of the legal action chosen at every step) with its engine commit,
deck-file hash, seed and first player. It's a Python change in the game runner, costing ~0.3-1 KB per game and no
measurable CPU. **A baker on the desktop** picks the best finished games, re-simulates each one *once* on the wheel of the
commit that played it, and writes the per-step view frames to a self-contained `.json.gz` (~30-60 KB per game). Once baked,
a replay never touches an engine again, so it survives every later engine and checkpoint change. **Playback** is a small
`/v1/replay/...` endpoint pair that serves those frames in exactly the `/v1/game` view shape, on a clock. The NL watch
page renders them unchanged; only its stream gains a "replay channel" source. Estimate: **~1.5-2 days of lane work**
(about 4 lane-sized pieces) and no engine change.

## 1. A replayable record

Measured:

| What | Size per game | Cost |
|---|---|---|
| Action list (gzip) | **~140 B** for a ~200-move game (~0.3 KB at 400 moves, more as plain JSON in the jsonl) | a list append per move |
| One seat's view frame (`service_view.state`) | **8 KB** raw | **0.3 ms** per frame |
| A whole game's frames for one seat, deduplicated | 1.5 MB raw, **~29 KB gzipped** (199 moves, turn 22) | ~0.1 s per game |

**Determinism checked.** I replayed 12 games (59-568 moves) from seed plus action list on the same build: **12 of 12
were identical** frame for frame, final view included. So the action list is a complete record, but only for the exact
engine build and deck file that played it. Action indices mean nothing on another build. That's why the record must
carry `engine` (git hash) and `decks` (deck-file sha), and why the durable artifact is the baked frames, not the actions.

Record fields to add to each `games_<run>.jsonl` line (Python only, in `play_runner`; it already keeps the last 30
moves in a deque for panic records):
- `actions`: every chosen index, both seats, in order (or a compact base-36 string);
- `engine`: the commit; `deck_file_sha`: the deck file's hash;
- `life_by_turn`: `[[p0, p1], ...]`, one entry per turn, for the comeback signal (~60 ints).

Deck order is already fixed by the seed, and the seed, first player, deck keys and labels are already in the record.

**Baked replay file** (`replays/<run>_<iter>_<seed>.json.gz`): header (decks, labels, commanders, result,
end_reason, turns, engine, picker scores), then the frames. Each frame is `state(game, seat, version, id)` for the
**winner's seat**, or both seats (~2x size) if the stream should be able to switch. It also carries the event log since
the last frame, from `events()`, for the log panel. Frames that don't change anything visible are dropped, as
`snapshot()` already does. The baker checks that its re-simulated result, turn and life match the record before
writing, so a game is never shown with the wrong outcome.

Known caveat: frames are rendered by the Python view code at bake time. The copy-label bug (events read `o.def` at read
time) is baked into anything rendered before the next engine round, so baking can wait until that lands. Rebaking is
cheap anyway, as long as the action list and that commit's wheel are kept (merger/wheels/build-<hash> already keeps them).

## 2. Playback

**Recommended: on the service side.** Add `GET /v1/replay/{rid}` (the current frame, in the exact `/v1/game/{gid}`
JSON) and `GET /v1/replay/{rid}/wait?version=` (a long-poll, like `/game/{gid}/wait`), backed by a playback clock:
- ~0.8-1.2 s per frame;
- longer holds on turn changes, the stack resolving, and the final board;
- skipping runs of pass-priority frames.

The NL watch page already renders `/v1/game` views and long-polls `wait`, so it needs no rendering change. NL's
`_stream_game()` gains a mode where a stream token is bound to a **replay playlist** instead of the streamer's live game,
plus a title card between games (decks, "comeback from 7 life", and so on).

Why not an NL-side player: it would duplicate the clock, version and long-poll logic the watch page already speaks to,
and need its own storage. The service already serves views and is on the desktop and Mac anyway.

## 3. The "best games" picker

Already in every record:
- result, `turn`, `moves`, `end_reason`, and the excluded outcomes `timeout`, `error`, `loop_capped`, `board_too_large`;
- life at the end, `commander_damage_taken`, `max_permanents`;
- `cards_played` with turns, `commander_cast_turn` / `commander_casts`;
- the deck labels and keys.

In the pilot log (10,512 games), only 29 hit an excluded outcome. End reasons: life 8,746, commander damage 1,174,
other 521, decked 42. Turns: 10th percentile 12, median 17, 90th percentile 24.

| Signal | Source | Cost |
|---|---|---|
| Exclude caps, timeouts, errors and draws | flags plus `result` in p0/p1 | free |
| Watchable length | `turn` 10-26, `moves` within a band | free |
| Commander-damage kill | `end_reason == "commander_damage"` (11%) | free |
| Close finish | the winner's end life ≤ 10, or a win in the turn after the winner was at ≤ 5 | free (end), better with `life_by_turn` |
| Comeback | the winner's worst life deficit ≥ 20 (or below 10 life while behind by ≥ 15) | **`life_by_turn` needed** (cheap) |
| Upset | deck Elo gap (e8's Bradley-Terry per-deck Elo from the training page) ≥ 100, underdog wins | an offline join, free |
| Combo win | win the turn a known 2-card combo from NL's combo data is completed in `cards_played`, or a single-turn life swing ≥ 40 | offline join, plus `life_by_turn` |
| Big board / alt win | `max_permanents`, `end_reason == "other"` | free |
| Variety | no commander repeated within the last N stream games, and each colour pair shows up | in the playlist |

Score = a weighted sum, with a few hand-picked "hall of fame" games pinned. Run it once per farm upload over new records.

## 4. Where it runs

- **Farm:** writes `actions`, `engine`, `deck_file_sha` and `life_by_turn` for **every** game. That's near-zero CPU, and
  ~+20-40% jsonl size, a few MB per day. Recording every game is better than only flagged games, because a game's flags
  are only known at the end. Speculatively buffering frames instead would cost ~0.1 s per game, for no gain.
- **Baker:** runs on the desktop at `nice 19`, only for picked games: tens per day, ~1 s each (re-simulation without the
  network, plus 0.3 ms per frame). It keeps one wheel per engine commit used, in a venv or an unzipped dir as here.
- **Desktop:** also runs the replay service (the existing service process with replay routes, or a tiny static one),
  plus Chrome on the watch page and OBS. Training keeps all the cores it uses now.

## Effort (lane-sized pieces)

1. Record fields in `play_runner` plus tests (a recorded game replays to the same result): ~2 h. The farm takes it at the next switch (Python only, Mac gate).
2. Baker (`scripts/bake_replay.py`: pinned wheel, verify against the record, frames.gz) plus tests: ~3 h.
3. Service `/v1/replay` routes and clock, plus tests and docs/api.md: ~3 h.
4. NL stream replay-channel mode, title cards and picker/playlist: ~4-5 h, verified in the watch page and OBS.

Total ~1.5-2 days of lane time. Pieces 1 and 3 can go in parallel. The first watchable replay is possible right after
piece 2: bake one of tonight's games, before any NL work.
