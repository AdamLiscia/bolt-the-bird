# Cards push 4: card lanes U1-U10 (12-23, Adam: "more cards, non-stop")

Bolt the Bird is an MTG rules engine in Rust (engine/) with Python bindings. f3 (on the Mac) is the only merger: you
code cards and push your lane branch, and f3 merges, gates and deploys.

**The list:** cards used in Nerd Leagues decks that Bolt doesn't support yet. Deck counts come from deck-builder decks and
the anonymous Deck Audit / Combo Finder lists (names and counts only). Everything supported at the batch-2 merge and
everything already parked anywhere is taken out. The top 1,200 are dealt round-robin into 10 lanes, so every lane
starts on its most-wanted cards. Work in list order.

## Setup (one clean worktree per lane, N = 1..10)

    cd ~/bolt-the-bird && git fetch origin cards-w4      # Mac lanes: the worktree f3 gives you
    git worktree add -b lane-w4-uN ~/bolt-w4-uN origin/cards-w4

- Don't commit, check out or stash anything in ~/bolt-the-bird or any other worktree.
- Your list: `handoff/push4/w4_uN.json` (120 names, most-wanted first). Every card is in the CMD pool.
- **Known overlap:** cards-w4 is based on the live batch 1. Card-lane work merged in batch 2 isn't in it, but those
  names are already off your list. If `no_card_is_scripted_by_two_lanes` trips at f3's merge, f3 resolves it.

Your files (already wired; edit only these two):
- `engine/bolt-cards/src/scripts/w4_uN.rs`: a stub today. Rename `_name` to `name`, add
  `let s = |lines, build| Some(Script { lines, build });` and a `match name { ... _ => None }` body (copy the shape
  of src/scripts/w2_l8.rs). Keep `W4_UN_SCRIPTED` one name per line, with every match arm in it.
- `engine/bolt-cards/tests/w4_uN.rs` (new): copy the helpers in `handoff/push4/test_helpers.rs` (S18's). **Use its `turn_of`,
  which plays turns through cleanup; never call `start_turn` mid-test.** Add one behaviour test per card and
  `every_lane_w4_uN_card_is_supported`, with the park lines in a comment in it.

Don't edit scripts.rs, lib.rs, assets/, or anything outside those two files. Skip a card fast if it clearly needs
core, and give each card a one-line verdict.

## Build and check (each lane its own target dir)

    export CARGO_TARGET_DIR=$HOME/bolt-target-w4-uN CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    cd ~/bolt-w4-uN/engine
    cargo fmt --all && cargo fmt --all --check \
      && cargo clippy -p bolt-cards --all-targets -j 2 -- -D warnings \
      && cargo test -p bolt-cards -j 2 --test w4_uN \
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
- **Parks** are one comment line per card in `every_lane_w4_uN_card_is_supported`, as `// Card Name: what's missing`,
  naming any token exactly. Parks tell f3 what to build in core later and keep the next push from re-triaging.

## Commit and push
- Commit after every few cards. The message starts "Cards push 4, lane UN: <cards>" and ends with:

      Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
      Claude-Session: https://claude.ai/code/session_01Bo7t9wekNdemtVhJj3U1GN

- Push only a commit whose full check cycle passed: `git push origin lane-w4-uN`. Push after every ~10 cards, so
  f3 can merge in batches.
- Never push any other branch. Never force-push. Never print keys. Never touch .env or ~/.config.

## Report (to ae, who relays to f3)
- **Progress line every ~10 cards:** the lane, the cards, the pushed hash.
- **Final report when you stop:**
  - the cards you scripted, with their test names;
  - the caps;
  - the parks;
  - the check results.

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


## Mac lanes (U1, U2)
Every cargo command goes through `~/bolt-handoff/merger/tools/w3_build.sh w4-uN zsh -c '...'` from your worktree's
engine dir (it takes a shared build slot and sets CARGO_TARGET_DIR). Don't set CARGO_TARGET_DIR or use `nice`/`free`
from the desktop notes. Exit 3 (W3_DISK) or 4 (W3_STOP): commit what passed and report. Mac lanes commit locally only;
f3 merges from the worktree.

## Report
- A progress line every ~10 cards: the lane, the cards, the pushed hash (Mac: the commit).
- A final report when you stop: the cards scripted with test names, the caps, the parks, and the check results.

## Added 12-23 ~11:40 (all U lanes)
- **Claim before you script.** The desktop registry (~/bolt-w3-tools/claim.py, mirrored read-only on origin
  `claims-w4`) owns every card. Claim each card before writing it; if it is TAKEN, skip it with no park line. Mac
  lanes claim through f3.
- **Targeting limits.** "target player" slots are not de-duplicated in general (two can take the same player), and
  slots with *different* filters ("target creature you control" + "another target creature") can still overlap:
  both need lp_pd_pair or a park. Identical-filter slots do pick different objects.
- **Script lines** leave out keyword-only lines ("Flying", "Trample, haste"); lib.rs drops them before comparing.
