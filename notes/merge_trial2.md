# trial2: local trial merge from a3fa55aa (never pushed)

Tree: ~/bolt-core-w4-trial2, code excerpts from commit 192484d19c153ec240f6e9545c7f1b9116b79efd. Read any resolved file with
`git -C ~/bolt-core-w4-trial2 show HASH:engine/bolt-core/src/...` ("trial2 merge: LANE HASH" in the log).
Old notes on earlier lanes: ~/bolt-core-w4-trialbugs-scratch/NOTES.md.
Compiled so far: only state b2c48ba2 (tokens3 ... restrict2) is known to compile. Everything after it is
resolved by reading and NOT compiled yet, unless the table at the end says so. No test was run on any state.

# A. Silent faults: git reports no conflict here (or only next to it), and the game is wrong

## A1. bugs50 + bugs10 (bugs10 is in later2): a finished Saga is sacrificed twice
Both announce it: bugs50 has a list `sagas`, bugs10 a list `finished`. Keep only `finished`; no `sagas` anywhere.

`engine/bolt-core/src/game.rs`, line 45227 at the time of writing:
```rust
            let mut finished: Vec<(ObjId, PlayerId)> = Vec::new(); // game/w4c_bugs10.rs
            for &id in &self.battlefield {
                let fin = self.final_chapter(id);
                if self.is_saga(id) && fin > 0 && self.obj(id).lore >= fin && !self.unsacrificeable(id) {
                    let pending_chapter = self
                        .items
                        .iter()
                        .chain(self.triggered.iter())
                        .any(|i| i.source == id && matches!(i.kind, StackKind::Trigger(_)));
                    let resolving = self.resolving.as_ref().is_some_and(|r| r.item.source == id);
                    if !pending_chapter && !resolving {
                        finished.push((id, self.obj(id).controller));
                        dies.push(id);
```

and after the deaths, once:
`engine/bolt-core/src/game.rs`, line 45416 at the time of writing:
```rust
            self.w4bugs2_die_together(dies);
            // The finished Sagas that left were sacrificed (CR 714.4).
            finished.retain(|e| self.obj(e.0).zone != Zone::Battlefield);
            if !finished.is_empty() {
                self.w4cb10_announce(finished);
```


## A2. bugs50 + bugs10: Wave of Vitriol announces each sacrifice twice
`w4cb10_sacrifice_all` announces already. Remove bugs50's `self.sacrificed(x, q)` from the loop, which now only counts lands.

`engine/bolt-core/src/game.rs`, line 38947 at the time of writing:
```rust
            Effect::WaveOfVitriol => {
                let mut lands = [0u8; MAX_SEATS];
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        let t = self.types_of(x);
                        (t.artifact || t.enchantment || (t.land && !t.basic)) && !self.cant_be_sacrificed(x)
                    })
                    .collect();
                for &x in &doomed {
                    let (q, land) = (self.obj(x).controller, self.types_of(x).land);
                    if land {
                        lands[q] = lands[q].saturating_add(1);
                    }
                }
                self.w4cb10_sacrifice_all(&doomed);
```

Check: `git grep -n "self.sacrificed(" engine/bolt-core/src/game.rs` must show no call next to a `w4cb10_sacrifice*`.

## A3. bugs2 (in bugs-g) + bugs16 (in dmgchange): Leafkin Avenger deals its damage to a player twice
`Effect::DamageEqualSourcePower`: bugs2's own block for a player as target goes, bugs16's stays. The whole arm:

`engine/bolt-core/src/game.rs`, line 35451:
```rust
            Effect::DamageEqualSourcePower(n) => {
                let power = self.w4bugs16_power_of(src, item.source_zcc);
                if let Some(target) = Game::w4bugs16_target(item, legal, n) {
                    if power > 0 {
                        self.deal_damage(src, target, power);
                    }
                }
            }
```


## A4. bugs18 + batch, facedown, p1c: hooks skipped for "destroy two target creatures"
`w4bugs18_one_instruction` ends with `continue`. Hooks at the start of each effect have to stand before it, and
bugs17's `w4b17_event(true)` first of all, with `w4b17_event(false)` before the `continue`. In `continue_resolving`:

`engine/bolt-core/src/game.rs`, line 23619:
```rust
            self.w4b17_event(true); // the tokens it creates are created at once (game/w4c_bugs17.rs)
            if self.w4cbatch.on {
                self.w4cbatch_next_effect(); // game/w4c_batch.rs
            }
            self.w4cfd_new_event(); // game/w4c_facedown.rs
            if self.w4p1.on {
                self.w4cp1_effect_begins(&item, e); // game/w4c_p1.rs
            }
            if self.w4bugs18_one_instruction(&item, &legal, e) {
                self.w4b17_event(false);
                continue; // "destroy two target creatures" (game/w4c_bugs18.rs)
            }
            self.run_effect(&item, &legal, e);
            self.w4b17_event(false);
```


## A5. bugs47 + bugs11c, dmgchange + bugs11c, alms + bugs11c: a player leaves instead of answering, and the others go on twice
All handle a chooser who left. Rule: votes only through dmgchange's `w4dc_voter_left`, everything else only through
bugs11c's `w4c_bugs11b_passed_over`, which asks bugs47's `w4c_bugs47_others_draw` itself. In `after_concede` there is then
no separate `w4c_bugs47_others_draw` and no `BraidsOpponent` block. The `_` arm:

`engine/bolt-core/src/game/seats.rs`, line 270 at the time of writing:
```rust
                if self.w4cl.on && self.w4c_control_untap_asked_left() {
                    return; // Rubinia Soulsinger (game/w4c_control.rs)
                }
                let asked = self.decision.take();
                if self.w4calms_asked_left() {
                    return; // the draw step went on (game/w4c_alms.rs)
                }
                if let Some(d) = asked {
                    if Game::w4dc_is_vote(&d) {
                        self.w4dc_voter_left(q, d); // the next player votes (game/w4c_dmgchange.rs)
                    } else {
                        // The players after them still choose (game/w4c_bugs11b.rs).
                        self.w4c_bugs11b_passed_over(q, d);
                    }
                    if self.pending.player() != Some(q) {
                        return; // someone else is asked now, or the game is over
                    }
                }
                if self.resolving.is_some() {
                    self.continue_resolving();
                    if self.pending.player().is_some_and(|x| self.has_left(x)) {
                        self.give_priority(q);
```

`w4dc_is_vote` is new (w4c_dmgchange.rs): `w4dc_asks_a_vote(d)` or `LpPbAsk { why: GrPdVoteAgain, .. }`.
The start of bugs11c's function gets:

`engine/bolt-core/src/game/w4c_bugs11b.rs`, line 30 at the time of writing:
```rust
        if self.resolving.is_some() && self.w4c_bugs47_others_draw(Some(&d)) {
            return; // the next of those who draw is asked (game/w4c_bugs47.rs)
        }
```

Its arm for draw questions (`more`, `draw_step`) then acts only with `self.resolving.is_none()`, and its Braids arm is
`self.braids_after(controller, q, types)` (alms's function; bugs11c's `braids_next(controller, next, types)` doesn't fit its signature).
mp_pb.rs: `if let Some(voter) = self.w4dc_voting_again().or(next)`, and `mppb_next_voter` goes (uncalled).
bugs80 later adds to the same arm: keep `self.decision.take()`, never `self.decision = None`.

## A6. replace + rooms: `w4r_token_made` stands twice in the arrival code
Once only, after bugs12's `w4b12_copy_made`:

`engine/bolt-core/src/game.rs`, line 9903 at the time of writing:
```rust
            self.w4b12_copy_made(id); // a token copy: Chatterfang (game/w4c_bugs12.rs)
        }
        if self.w4r.on && to == Zone::Battlefield && self.w4r_token_made(id, from, last_controller) {
            return; // Divine Visitation, Esix (game/w4c_replace.rs)
```


## A7. bugs35 + bugs45 (from trialbugs, still to come here): casualty offered twice
`w4bugs_extra_ways`: keep only bugs35's line `w4b35_casualty_ways`.

## A8. p1c (any lane): `LaneW4cP1(...)` lands in `enum W3cKEffect` instead of `enum Effect` (effect.rs)
Git reports nothing; it doesn't compile. `python3 -I ~/bolt-w3-tools/fixenum.py engine/bolt-core/src/effect.rs` after every merge.
State fbc49487 is void for this reason.

## A9. Names standing twice in `ALL`-like lists or enums after a union (effect.rs)
Seen: LaneW4cMass, LaneW4cRestrict, LaneW4cTargets. Compile errors, not wrong play.

# B. Lane by lane (order of the merge)
"unions" = both sides' lines kept.

- tokens3 9ab1b73a: clean.
- restrict 48816ce9: unions.
- bugs-g 26d5f6a1: unions (struct Game, empty).
- bugs8 80afe3e2: clean.
- bugs4 6c3d2991: unions (card.rs, declare_attacker).
- bugs5 891d80b6: unions.
- bugs66 e6794aa1: clean.
- restrict2 d0aab740: unions; `w4c_bugs4.shields = true` and `counter_put_on` both stay.
- legend e5c75596: Effect::Reanimate: bugs8's `w4c_bugs8_returns` first, bugs2's condition kept. Draw-counting: `w4bugs2_draw_counting`; restrict2's `counter_put_on(src)` moved into `w4bugs2_finish_draws`. Cleanup: `w4legend_cleanup_checks`, with `|| self.w4c_bugs8_waiting()`. `legend_rule_losers` gone; restrict's `w4rs_no_legend_rule` (and looks2's `w4c2_no_legend_rule`) go into `w4legend_applies` (w4c_legend.rs), or the exemption is lost.
- control 8f887d93: unions; `w4bugs_leave_combat` and `w4sb_leave_combat` both run.
- gaps1 9f241a5b (not e6f4c457): unions; duplicates see A9.
- bugs50 8b5d492b: Braids: sacrifice announced + `w4c_bugs11_after`.
- castcost 4cf27c71: in `apply` the w4ac arm stands BEFORE the discard_cards_cost arm.
- eachpick 971884da: duplicates (A9). batch 22edc342: unions.
- later2 03d353a3: A1, A2. bugs10's `w4cb10_sacrifice*`/`w4cb10_announce` everywhere. End of combat and end step: `w4cb10_still_theirs` first, then bugs50's clearing loops; `w4cb10_by_its_controller` also sets `sacrifice_at_end_by = None`. `w4legend_cleanup_checks(sacrificed: bool)` gets `w4cb10_cleanup()`'s result. Scripts use `sacrifice_this_if_you_do`; `sacrifice_this_then` goes.
- tokens 4d4153b7: "controller as it left": bugs-g's `w4bugs_controller_of` stays.
- dmgchange 1702e54a: A3. `w4bugs_not_targeting` and `w4bugs16_untargeted` are the same: only the first stays. DoubleCounters: bugs16's `if c > 0`. deal_damage: unpreventable first, then bugs4's shield counter. Villainous choice: APNAP order and Valeyard's repeats.
- reveal 9d5ba990: LookRest arm. looks2 ca91c716: `w4c2_cost_sacrificed` in `sacrificed`; legend rule as above.
- targets2 80c0ac2e: bugs12's four draw helpers and fields go, bugs2's draw doubling stays. ReturnToHandAtMost: its notes, then `w4bugs18_return_all`. Several `pub use game::w4c_*` lines in lib.rs joined.
- alms feb440a1: Braids: alms's `braids_next/after/pays` (seats.rs) win over bugs11's next seat. Its tests/w4_c_bugs47.rs doesn't compile alone: take bugs47b with it.
- cond2 8339ec79: `next_turn_pt`: bugs21's per-player form wins over bugs11's turn number.
- replace 5d83fea4: contained in alms. rooms 9d9ac7dd: A6; pg_b.rs card: rooms' side.
- trek ce23cc01: lists. bugs47b 64f8e23a: clean after alms.
- freecast2 fe8b9f9d: bugs11's `your_next_turn` plus `w4fc_allow`. The CastOneFree code lives in w4c_bugs2.rs now: there `w4fc_any(c, FreeLimit::ANY)` and `w4fc_allow(&drawn, FreeLimit::ANY)`. In `free_cast_actions` `v.append(&mut others);` stands before `w4rs_drop_banned`.
- bugsjoin 71d6aca1: `sacrificed`: bugs6's `w4cb6_fire` lines and `was.land` (from `w4bugs_left_as`). `w4bugs_pay_sacrifices()` takes no p. `lpgu_pay_cost(id, n, victim)`. End steps: no `cant_be_sacrificed` filter, but the `_by` filter. `restricted_mana`: `is_creature_spell`. bugs12: only `w4b12_batch`. Order: A4.
- bugs11c 5cf927fc: A5. gr_pd.rs, pd_vote.rs, w3c_g.rs: dmgchange's side (`grpd_next_vote` becomes `pub(super)`).
- p1c 15765201: A4, A8. zone_triggers_once: `let mut def`, gr_pc11's Mech lines and then `w4cp1_entering`.
- bugs54 d9b82cb4: `candidates`: bugs40's chain, then targets' `w4ct_exiled` and `w4c_p11_exiled`. `new_target_options`: bugs26/bugs40's filters plus `w4ct_new_target_ok`. `resolve`: `w4cb40_resolving(&mut item, &legal)`, then `fizzled = self.w4bugs_stopped(&item, &legal)`. `players_for`: `w4cb29_ability_controller`, else `w4bugs_controller_of(id, z)`. Copies: `w4r2_copied`, then `ward_check`, then `push_item`. w3c_c.rs: bugs5's characteristics with bugs29's `w4cb29_targets(item)` and `only_target`.
- bugs60 63a97f09: everywhere the other lane's way to do it, with bugs60's test `w4bugs28_source_there(item)`:
  - ExertSelfUntapOthers: `let there = self.w4bugs28_source_there(item);`, no exerting, loop `if c != src || !there`. lp_pc.rs: `if self.w4bugs28_source_there(item) { self.w4b5_exert(src, p); }`.
  - Silent: the test also has to go into code that moved to other files, or bugs60's fix is lost: w4c_bugs2.rs `w4bugs2_finish_draws` (SourceOnTop, CountDrawn: `if self.w4bugs28_source_there(item)`) and w4c_bugs47.rs CounterIfNotDrawn (`&& !self.w4bugs39_is_new_source(src)`).
  - OnlyOnceEachTurn: `if !self.w4bugs60_first_time(item, n) && !self.w4bugs2_acts_again(item, n)`.
  - Exile self and opponents' permanents: `let this = self.w4bugs28_source_there(item).then_some(src);`, `this.into_iter().chain(theirs)`.
  - Entering: `w4bugs39_last.linked/resolved`, `w4bugs60_entered(id)`, then p1c's `let mut def` lines.
