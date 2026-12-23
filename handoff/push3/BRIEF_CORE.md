# Push 3 core lanes: fenced bolt-core themes that unlock parked cards (12-23)

Adam's go (12-23, via ae): "start that engine work." f3 is the only merger. Every core lane's branch gets the FULL
desktop gate before anything deploys. Base: origin/cards-w3 (the commit f3 sends with this brief).

## Your lane
- **Branch** `core-w3-<X>` (X is your lane letter, below).
  - Mac lanes use worktree `~/bolt-core-w3-<x>`.
  - Desktop lanes use `git worktree add -b core-w3-<x> ~/bolt-core-w3-<x> origin/cards-w3`.
- **Engine code (fenced, add-only).** Copy how a lane module is wired, for example `LpPbEffect` and `game/lp_pb.rs`:
  - a new module `engine/bolt-core/src/game/w3c_<x>.rs`;
  - your own enum `W3c<X>Effect` (and `When`, `Condition` or static fields only if needed) in that module or in effect.rs;
  - ONE new variant `Effect::LaneW3c<X>(W3c<X>Effect)`, plus ONE dispatch arm in game.rs.
  - Don't rewrite or reorder existing code paths. Any existing match you must extend gets your arm appended at the end.
  - A conflict with another core lane at an enum tail is expected; f3 resolves those at merge.
- **Byte-identical rule.** Existing cards and games must not change. The 1v1 golden and mp_gate must stay
  byte-identical, so don't change any default, RNG draw order, decision order or encoding. If a piece can't be built
  without changing existing behaviour, stop and report.
  - Exceptions: lane K (bugs) and lane P (player choices) change behaviour on purpose. Say exactly which cards change.
- **Cards file.** It's already wired: `engine/bolt-cards/src/scripts/w3_c_<x>.rs` (`W3_C_<X>_SCRIPTED`), with tests in
  `engine/bolt-cards/tests/w3_c_<x>.rs`. Script the parked cards your piece unlocks, card-only on top of it, with one
  behaviour test per card. The rules are the card-lane rules: no approximations, the engine never chooses for the
  player, printed tokens only, no Alchemy.
- **Finding cards.** `handoff/push3/parks_all.txt` holds every park line from every lane (Mac, desktop and earlier
  pushes). Grep it for your mechanic. Card text is in assets/CMD_oracle_ext.json. Card-lane branches haven't merged
  yet, so a card in parks_all is not scripted anywhere. Check `no_card_is_scripted_by_two_lanes` anyway.
- **Tests.** Write unit tests for your piece in bolt-core, plus card tests that use it at 2 AND 4 seats where seats
  matter.

## Checks per cycle (your own target dir; never a shared one)
    export CARGO_TARGET_DIR=$HOME/bolt-target-core-w3-<x> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    cd ~/bolt-core-w3-<x>/engine && cargo fmt --all --check \
      && cargo clippy --workspace --all-targets -j 3 -- -D warnings \
      && cargo test -p bolt-core -j 3 \
      && cargo test -p bolt-cards -j 3 --lib --test w3_c_<x>

- Mac lanes run that through `~/bolt-handoff/merger/tools/w3_build.sh c-<x> zsh -c '...'`, which gives `c-` lanes a
  private target dir.
- Before the final report, also run `cargo test -p bolt-cards -j 3` (every bolt-cards test) once.
- Never run pytest or gates. Never touch services, training or ports.

## Commits, push, report
- Commit messages start "Push 3 core, lane <X>: ..." and end with the trailer from brief_week_common.md / BRIEF_DESKTOP.md.
- Desktop lanes push `core-w3-<x>` after each green cycle. Mac lanes commit locally only.
- **Report to f3:**
  - what the piece does and its API (the variants);
  - the cards it unlocks, with test names;
  - for lanes K and P, every live card whose behaviour changes;
  - anything you couldn't do byte-identically.

## Lanes (ranked by park-line mentions across all lanes; league-deck slots were dealt first)
| Lane | Theme | Where |
|---|---|---|
| K | **Bugs found by the lanes.** Madness casts charge 2 life: the alt-cost exclusion list near game.rs:19943 is missing mana_ext.madness, so audit every alt cost against it. "Defending player controls more lands" checks ANY opponent at 3+ seats (Aerial Surveyor). Burning Sun's Avatar offers only opponents' planeswalkers. Vindictive Lich's modal trigger offers modes that need more distinct players than exist. Heavenly Blademaster can't name its own source to attach. | Mac |
| P | **The engine chooses for the player** (these fix live cards): an amass Army choice (Effect::Amass picks the first Army; 8 live uses); escape and delve exile choice (exile_for_delve picks); "sacrifice N <subtype>" choice (sacrifice_subtype_count picks; Kellogg); replicate and storm copies "may choose new targets" (Super Combo, Spreading Insurrection). | desktop |
| B | **Branches on resolution:** if/else, "unless", "otherwise", and a negated Condition (209 mentions). | Mac |
| A | **Counts and scales:** "equal to", "for each", "per", "by the number of" (509 mentions). Add count sources, for example lands, creatures with power ≤ N, graveyard cards by type, opponents, counter kinds, devotion and life gained this turn. | desktop |
| C | **Copy effects:** become a copy (until your next turn), a copy with a rider ("except it's a ..."), and a copy per target (91). | desktop |
| G | **Coin flips, dice (d4, d6, d20) and random picks; clash** (93). | desktop |
| E | **Cast or play from graveyard or exile:** granted escape, flashback, unearth and scavenge; exile-then-play with mana of any type (59). | desktop |
| F | **Keyword triggers:** valiant, backup, squad, encore, exploit, celebration, battalion, revolt, demonstrate, connive, offering, training (58). | desktop |
| D | **Cost reductions and discounts:** affinity variants, the "costs N less if ..." family, pay-life alternative costs (56). | desktop |
| H | **Counter operations:** remove a counter of any kind as a cost, move counters, named counter kinds (quest, time, rad, oil, experience ...) (44). | desktop |
| - | Convoke payment choice: now in lane P (Adam 12-23: "Convoke needs to work"). **Later:** mutate (14), voting (18), Rooms and time travel (27), and distinct targets ("another target", 5). | - |

Lane T (Mac, card-only) grows every missing token and scripts the token-only parks.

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
