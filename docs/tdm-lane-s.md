# Lane S (2026-11-30): enter under the right controller, simultaneous entry, block/reset cap

Branch `tarkir-s2`, from `origin/tarkir-next6` (0658dcf).

## 1. Enter under the right controller (CR 110.2a)

**The bug.** `move_to` keeps whatever `controller` an object has when it goes to the battlefield,
and a card in a graveyard, exile, a hand or a library has its owner as controller. About 40
callers did `move_to(c, Zone::Battlefield)` and set `controller = p` afterwards. So a card put
"onto the battlefield under your control" entered under its owner first, and everything that
fires inside `move_to` saw the wrong player:
- the owner's "whenever a creature enters under your control" triggers;
- the card's own enters trigger, which was controlled by the owner;
- the batches (`entered_together`, token batches).

**The fix.** `Game::move_to_under(id, p)` sets `Game::enter_under`, and `move_to` takes it at the
top (so a nested move, like an Animate Dead creature being sacrificed, never sees it). On a move to
the battlefield it sets `controller = p` just after reading `last_controller`, before the zone
lists change and before `zone_triggers`. Nothing earlier in `move_to` reads the controller when the
destination is the battlefield: Gisa and Valgavoth only look at graveyard moves, and
`recount_ability_loss` doesn't look at controllers.

**Sites converted to `move_to_under`.** This covers the move-then-set sites and the set-then-move
ones. Setting the controller first already worked, but it was easy to get wrong.

- game/d3.rs:
  - Exhume (`exhume` end, owner);
  - Living Death (owner);
  - Bloodline Bidding `reanimate_all_of_type` (p);
  - Semester's End `semesters_end_returns` (owner).
- game/zones.rs:
  - `put_aura_attached`;
  - Olivia `return_attacking_until_no_legendary_vampire`;
  - Glimpse of Tomorrow;
  - Gisa `return_exiled_with_decayed`;
  - `put_onto_battlefield_attacking`;
  - Essence Flux `blink_counter_if_subtype` (owner).
- game.rs:
  - the Animate Dead family (`reanimate_with_aura`);
  - `manifest`;
  - the copy-spell token on resolve;
  - a permanent spell resolving (`r.item.controller`);
  - the discard-a-land-or-graveyard permanent;
  - `SearchTo::BattlefieldTappedUnder(q)`;
  - put-among (`ExiledWithPutAmong`-style pick, "under your control as it enters");
  - `ExiledWithToBattlefieldFinality`;
  - the reanimate-total pick;
  - the exile-return Yes;
  - the Kodama pick and the permanent-from-hand-with-MV pick;
  - Throne of the Dead Three `reveal_creature_onto`;
  - the single-target reanimation (`Effect` before `ExileUntilSourceLeaves`);
  - the blink to `item.controller`;
  - `ReturnSelfAsEnchantment` (owner);
  - the unearth-style return to `item.controller`;
  - From the Catacombs (corpse counter);
  - the flying-counter return (owner);
  - **`ReanimateAll` (Rise of the Dark Realms)**;
  - the return-to-owner slot;
  - the tapped reanimation;
  - the blink to owner;
  - the return with subtype/keywords/counters (owner);
  - undying/persist (owner);
  - **`ReturnAllCreatureCardsAs`**;
  - the return with an extra subtype;
  - the haste + exile-at-end reanimation;
  - **the end-step `delayed_returns`** (owner, revival);
  - **Liliana's emblem `delayed_returns_yours`**;
  - Golden Argosy `delayed_returns_tapped` (owner).

The sites whose new controller is the owner were already correct, since an object off the
battlefield is controlled by its owner. They were converted anyway, so every "under X's control"
return reads the same way.

**Kept as plain control changes.** Every other `controller =` assignment changes control of a
permanent that is already on the battlefield, and none of them is an entry:
- `GainControl*`;
- `control_while`;
- Expropriate;
- `CreaturesToOwners`;
- `OwnersRegainLandsYouControl`;
- the Threaten family;
- `AttackingPlayerDrawsAndTakesSource`;
- the upkeep "gain control of lands".

I found no site that moves a card onto the battlefield and then hands control to someone else as
a separate event.

**Not done (pre-existing, noted).** The blink sites (Essence Flux, the blink effects) do
`move_to(Exile)` and then a battlefield move without checking that the card reached exile. A
commander redirected to the command zone would come back from there. I left them unchanged.

## 2. Simultaneous entry (CR 603.6a)

Added `entered_together` to:
- Exhume;
- Living Death;
- Bloodline Bidding.

It was already called by `ReanimateAll` and `ReturnAllCreatureCardsAs`.

**Rules note: Living Death and Twilight Diviner.** Living Death exiles the creature cards, then
puts *the exiled cards* onto the battlefield. They enter from exile, not from a graveyard, so
Twilight Diviner's "if they entered or were cast from a graveyard" isn't met and it doesn't
trigger. The brief's test ("Living Death returning the Diviner and two others gives one trigger
offering both") would assert a rules error, so it was rewritten:
- `living_death_returns_from_exile_so_twilight_diviner_doesnt_trigger`: all three enter, no trigger.
- `bloodline_bidding_returning_twilight_diviner_with_two_others_gives_one_trigger_for_both`: the
  same check through a real graveyard-to-battlefield mass return, with the Diviner moved last. It
  fails without the new `entered_together` call.

Exhume returns one card per player, so its Diviner can never batch another creature its controller
controls. The call there is for correctness only.

**Other all-at-once returns checked.**
- The land-only loops are irrelevant, since the Diviner counts creatures.
- The end-step delayed returns are separate delayed triggers, not one event.
- Library and exile mass puts don't come from a graveyard.
- The sequential pick decisions (`ReturnDifferentNames`, `PickOntoBattlefield`) move each pick as
  it's chosen. Strictly, the picks enter together. A Diviner picked after the others would miss
  them, and fixing that means collecting the picks and moving them at the end. That is left as a
  follow-up.

## 3. Block/reset loop cap

`MAX_BLOCK_RESETS` documents the rule. Past the cap:
- **No `ResetBlocks`**, except out of a dead end: illegal blocks that can't be completed. These
  rules never lead into one.
- **A `Block` is offered only if the blocks with it added can still be finished legally**
  (`Game::blocks_completable`). Every attacker short of blockers (menace and "N or more", CR
  702.111b; a lured "must be blocked if able" attacker) must be able to get them from the
  defender's free creatures. Each free creature blocks once, and the check is a bipartite matching
  by augmenting paths. Silent Arbiter caps the total at one.
- The `is_legal` fast path applies the same check.

Every legal declaration can still be built one block at a time, since each prefix of a legal set
is completable. The double block stays, and the dead-end set can't be declared again.
`lure_unmet` was factored out of `blocks_are_legal`.

Tests (bolt-core/tests/combat.rs):
- `past_the_reset_cap_a_menace_attacker_with_one_possible_blocker_offers_only_finishing`. Brute
  (menace) and Bird attack; Bear and Spider (reach) block. With the Spider on the Bird, only
  FinishBlocks is offered. With the Bear on the Brute, only Spider-on-Brute is offered:
  Spider-on-Bird is illegal and there's no reset.
- `past_the_reset_cap_a_menace_attacker_with_two_possible_blockers_can_still_be_double_blocked`.
- `a_pilot_that_always_resets_out_of_a_menace_dead_end_still_finishes`: the farm's loop.

## Tests

The new bolt-cards binary `tests/lane_s.rs`:
- Rise of the Dark Realms and Animate Dead on an opponent's Elvish Visionary, with a Dazzling Angel
  on each side. Your Angel triggers and theirs doesn't. The Visionary's draw is yours. Both tests
  fail on the old ordering; this was checked.
- The two Diviner tests above.
