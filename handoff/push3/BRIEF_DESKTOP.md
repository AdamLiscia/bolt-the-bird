# Cards push 3: desktop lane brief (lanes D1-D16)

Bolt the Bird is an MTG rules engine in Rust (engine/) with Python bindings. Adam asked on 12-23 for card coding as
fast as possible on both machines. f3 (on the Mac) is the only merger. You code cards and push your lane branch;
f3 merges, gates and deploys. Mac lanes L1-L16 hold the top 1,100 cards. You hold ranks 1101-2723, so nothing
overlaps.

## Setup (one clean worktree per lane, N = 1..16)

    cd ~/bolt-the-bird && git fetch origin cards-w3
    git worktree add -b lane-w3-dN ~/bolt-w3-dN origin/cards-w3

- `git worktree add` doesn't touch ~/bolt-the-bird's own working tree or its uncommitted files. Don't commit, check
  out or stash anything in ~/bolt-the-bird, d1-d4 or bolt-d4-next.
- Base commit: the cards-w3 head that f3 sends with this brief.
- No checkpoints or data symlinks are needed: the Rust card tests don't read them.

Your files (already wired; edit only these two):
- `engine/bolt-cards/src/scripts/w3_dN.rs`: a stub today. `script` returns None and `W3_DN_SCRIPTED` is empty.
  - Rename `_name` to `name`, then add `let s = |lines, build| Some(Script { lines, build });` and a
    `match name { ... _ => None }` body. Copy the shape of src/scripts/w2_l8.rs.
  - Keep `W3_DN_SCRIPTED` one name per line, with every match arm in it.
- `engine/bolt-cards/tests/w3_dN.rs` (new):
  - Copy the helpers at the top of tests/w2_l8.rs.
  - Add one behaviour test per card.
  - Add `every_lane_w3_dN_card_is_supported`, which asserts every name in the list is supported. Put the park lines
    in a comment in it.

Don't edit scripts.rs, lib.rs, assets/, or anything outside those two files.

Your card list is `handoff/push3/w3_dN.json` in the worktree. It holds precon cards in order of how many NL precons
want each one; work roughly in that order.
- Every card is in the CMD pool and is neither scripted nor parked.
- Skip a card fast if it clearly needs core, and come back to the easy ones.
- Give each card a one-line verdict; don't re-triage at length.

## Build and check (each lane its own target dir)

    export CARGO_TARGET_DIR=$HOME/bolt-target-w3-dN CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    cd ~/bolt-w3-dN/engine
    cargo fmt --all && cargo fmt --all --check \
      && cargo clippy -p bolt-cards --all-targets -j 2 -- -D warnings \
      && cargo test -p bolt-cards -j 2 --test w3_dN \
      && cargo test -p bolt-cards -j 2 --lib

- Batch 3-6 cards per check cycle, and fix every failure in one pass.
- Use `nice -n 19` on the cargo commands. Adam's other project shares this machine, so watch `free -g` and pause if
  less than 4 GB is free.
- **Never:** `cargo test --workspace`, pytest, gates, release builds, or the farm or systemd units. Never touch the
  desktop's Bolt training or services.

## Rules
- **Card-only, strictly.** A card is card-only if it can be scripted from Effects, Whens, statics, keywords, tokens and
  Lp*Effect variants that already exist in bolt-core.
  - Grep src/scripts/ for the oracle phrase to see how similar cards are done.
  - If a card needs anything new in bolt-core, PARK it with one line saying what's missing.
  - No edits under engine/bolt-core, engine/bolt-py, src/, scripts/ or the play encoding.
- **No approximations, and never let the engine choose for the player.** Every choice the rules give a player must
  already be a Decision. A cost that taps "the first N untapped creatures" is the engine choosing: park the card.
  Caps that copy an existing recipe are OK, but list them.
- **Tokens** must be the printed colour, types, P/T and abilities.
  - Don't reuse a shared token that differs. t.goblin, t.beast_3, t.cat and the other base shared tokens are
    colourless.
  - Grown tokens already in scripts::GROWN_TOKENS are fine: use `t.grown("key")`.
  - Don't grow tokens or touch assets. Park the card and name the token exactly (name, colour, types, P/T,
    abilities). f3 grows it at merge.
- **Two-target spells:** nothing enforces "another target", so two slots can pick the same object. Park any card whose
  two target slots can overlap (for example creature + creature, as in Bite or Fight) unless the card allows that.
- No Alchemy (A-) cards. No EDHREC lists.
- No `#[ignore]` tests, and nothing that reads files outside the repo.
- **Parks** are one comment line per card in `every_lane_w3_dN_card_is_supported`, as `// Card Name: what's missing`,
  naming any token exactly. Parks tell f3 what to build in core later and keep the next push from re-triaging.

## Commit and push
- Commit after every few cards. The message starts "Cards push 3, desktop lane DN: <cards>" and ends with:

      Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
      Claude-Session: https://claude.ai/code/session_01Bo7t9wekNdemtVhJj3U1GN

- Push only a commit whose full check cycle passed: `git push origin lane-w3-dN`. Push after every ~10 cards, so
  f3 can merge in batches.
- Never push any other branch. Never force-push. Never print keys. Never touch .env or ~/.config.

## Report (to ae, who relays to f3)
- **Progress line every ~10 cards:** the lane, the cards, the pushed hash.
- **Final report when you stop:**
  - the cards you scripted, with their test names;
  - the caps;
  - the parks;
  - the check results.

## Standard lanes S1-S8 (added 12-23)
- Same setup and rules as the D-lanes, with branch `lane-w3-sN`, worktree `~/bolt-w3-sN`, files
  `src/scripts/w3_sN.rs` + `tests/w3_sN.rs`, target dir `$HOME/bolt-target-w3-sN`, test `--test w3_sN`, and the
  test `every_lane_w3_sN_card_is_supported`.
- **List:** `handoff/push3/std_sN.json`, entries `{"set", "name"}`. It's newest set first (trk, fra, hob, msh, sos,
  tmt, ecl, tla, spm, eoe, fin, dft, fdn), and mythic/rare before uncommon/common within a set. Rarity is the only
  "most played" signal used; no EDHREC.
- **Pool:** every listed card is already in the CMD pool (assets/CMD_oracle_ext.json), and tests use the CMD helpers
  exactly as the D-lanes do. Scripts are by card name, so a scripted card works in any future Standard set. A
  separate Standard pool and set are NOT part of this push: that comes with a Standard bot, if Adam approves one.
- **Standard specifics:**
  - Script the full printed card, as everywhere. Many of these cards are newer than anything scripted so far, so
    expect more parks for new mechanics. Name the mechanic in the park line, so one core piece can unlock a batch.
  - Universes Beyond cards (Marvel, TMNT, Spider-Man, Avatar, Final Fantasy, Hobbit, Star Trek) are ordinary cards
    here. Use their oracle text from the pool.

## Park tags (from 12-23, Adam's go) and the 4-player test rule
**Park tags.** Every new park line starts with one or more tags, then free text:
`// Card Name: [needs:count][needs:token=1/1 W Soldier] what's missing`
Tags (fixed list): `count` (equal to / for each / per), `branch` (if/else, unless, if you do), `random` (coin, dice, random,
clash), `copy`, `zone-cast` (cast/play from graveyard or exile, free casts), `keyword-trigger` (valiant, backup, squad,
encore, exploit, celebration, revolt, power-up ...), `cost` (reductions, alt costs, convoke, odd payments), `counters`
(any kind, remove/move, named kinds), `choice` (the engine would choose for the player: amass Army, surveil order,
delve/escape exile, replacement order ...), `token=<exact token>`, `madness`, `multiplayer` (wrong or untested at 3+
seats), `other`. Old parks need no re-tagging.

**4-player test rule (Adam).** A card whose text depends on the players needs a 4-seat test: "each opponent", "each
player", "defending player", "target player/opponent", "player of your choice", "any number of opponents", "for each
opponent", voting, a combat-damage-to-a-player trigger, or "until your next turn". The test runs at 4 seats, points the
choice at a NON-adjacent opponent, and checks the right player (or every player) is affected. If it fails, park the
card with `[needs:multiplayer]`.

League-slot cards (do first) are listed in `handoff/push3/league_slot_cards.txt`, most-wanted first.

## 4-player sweep lanes X1-X4 (test-only, from 12-23)
`handoff/push3/sweep_4p.json` lists 107 finished push-3 cards whose text depends on players but whose tests are 2-seat only,
by lane. Groups: **X1** = d1-d8, **X2** = d9-d16, **X3** = s4-s14, **X4** = l2-l16 (Mac lanes, branches `cards-w3-lN` on origin).
- Setup: `git worktree add -b sweep-w3-xN ~/bolt-w3-xN origin/cards-w3`, then `git merge --no-edit` every lane branch of your
  group (all final, lane-files-only, so no conflicts): `origin/lane-w3-dN` / `origin/lane-w3-sN` / `origin/cards-w3-lN`.
- Write ONE new file `engine/bolt-cards/tests/w3_sweep_xN.rs` (copy the helpers at the top of a lane test file; use
  `game_n(4)`). Per card: one test at 4 seats, aimed at a NON-adjacent opponent (seat 2), checking the right player (or every
  player) is affected. Edit nothing else: no script changes, even if a test fails.
- A card whose 4-seat test fails: keep the test out (or delete it), and report `// Card: [needs:multiplayer] what went wrong`.
  f3 parks it at merge. A card whose existing tests already cover 4 seats: report it as "already covered".
- Check: `cargo fmt --all --check && cargo clippy -p bolt-cards --all-targets -- -D warnings && cargo test -p bolt-cards --test w3_sweep_xN`.
  Push `sweep-w3-xN` after a green check. Report: tests added, failures with tags, already covered.

## Token sweep lanes Y1-Y4 (card-only, from 12-23)
Lane T grew 54 printed tokens (branch `origin/core-w3-t`, `scripts::GROWN_TOKENS`, used as `t.grown("key")`).
`handoff/push3/sweep_tokens.json` lists 347 desktop park lines that mention a token, by lane (already-scripted T cards removed).
Many need a core piece as well, or mention "token" for another reason: triage fast, one line each.
- Groups: **Y1** = d1-d8, **Y2** = d9-d16, **Y3** = s1-s6, **Y4** = s7-s14.
- Setup: `git worktree add -b sweep-w3-yN ~/bolt-w3-yN origin/core-w3-t`, then `git merge --no-edit` the lane branches of your
  group (origin/lane-w3-dN / sN at their final hashes).
- Edit ONLY a new pair `engine/bolt-cards/src/scripts/w3_yN.rs` + `tests/w3_yN.rs`? No: those aren't wired. Instead script the
  un-parked card **in its own lane's file** (`w3_dN.rs` / `w3_sN.rs` and its tests file), moving its park line out. Lanes are final,
  so you own those files now. Use the grown token exactly; if the printed token isn't among the grown keys, leave it parked.
- 4-player rule and park tags apply. Check: fmt, clippy, `--test w3_<lane>` for every lane file you touched, `--lib`.
  Push `sweep-w3-yN` after green. Report: cards scripted per lane with tests, still-parked with tags.
