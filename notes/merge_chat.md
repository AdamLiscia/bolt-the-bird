# Merge notes for the chat session's lanes
Updated 2026-12-23, 18:57. Only notes that still hold. **Most of these come from reading code and from trial merges of two branches; combined results were never compiled unless it says so.** Branch names are without the `core-w4-` prefix. Hashes were read from GitHub at the time above.

## 1. Wrong results that are easy to miss
**a) castx, castx2 with bugs3 and bugs16b:** see section 4. Its step 5 shows no conflict in git.

**b) bugs34 (bb5c7092) with dmgtrig2 or trig3: DON'T keep both sides.** Conflicts at three places (`move_to` in game.rs twice, lp_x.rs once). Take only the line with `w4c_bugs34::w4c_bugs34_unlisted(n)` and delete `w4c_dmgtrig2::unlisted`. With both lines, the stricter `retain` still throws away the waiting triggers that bugs34 protects. No conflict with copy2, copy5 and attack2 (trial merges done). Afterwards the tests for lost triggers that stand in comments in copy5 and attack2 can go live.

**c) Trigger numbers.** Overlapping numbers give no conflict. Always test a closed range or `==`, never only `n >= BASE`.
| Numbers | Used by |
|---|---|
| 1<<20 up to 1<<24 | mutate |
| 1<<24, 1<<25 | live (lp_p.rs, w3c_f.rs) |
| 1<<26 | p1 |
| 1<<27, 1<<28 | trig3 |
| 1<<29 | dmgdies |
| 1<<30 up to 1<<31 | copy2 to copy5 |
| 1<<31 (one number) | dmgtrig2 |
| (1<<31)+1 (one number) | attack2 |
| 3<<30 up to 1<<32 | bugs34 |

**d) attack2 with blockedby:** delete attack2's extra `is_legal` arm for `Action::Attack`. No conflict shown; harmless if it stays.

**e) modified:** merge bugs2 with it or before it. Otherwise counters of a lane's own kind aren't cleared when a permanent leaves.

**f) dmgtrig2 with restrict and atktrig:** `w4c_dmgtrig2_has_skulk` must also ask `w4rs_has_skulk` (restrict) and `w4c_atktrig.skulk`.

**g) becomes2 with counters3 (e3b4f842):** `is_decayed` keeps both parts. `ControlNoCreatureWithDecayed` takes counters3's version, and becomes2's extra arm for it in game.rs goes. Keep both blocks at the keywords and at the state-based tick, each with its own closing braces.

**h) turnorder with the bug lanes:** Wave of Vitriol: keep `w4cb10_sacrifice_all` together with `self.apnap()`. Winds of Abandon: the bug lane's version with `.apnap_opponents(item.controller)`. Danse Macabre: the bug lane's version, counting `0..self.n_players() as u8`. bugs5's `w4b5_apnap_opponents` is the same helper.

**i) drain with turnorder and extort:** take drain's side in DrainX, DrainDevotion and ExtortDrain, and use `apnap_opponents(p)` inside `drain_opponents`. Once extort is in too, add Crypt Ghast to `DRAINS` and to core_changed_drain. cmdr2's Ob Nixilis of the Black Oath should then be only `DrainEachOpponent(1)`.

**j) untilnext with bugs11 (53d71c03) and bugs21:** take untilnext's version at game.rs 25565, 25770, 29446, 34002 and about 36085 (echo), and lp_d.rs 275. Take bugs21's at game.rs 37566, where the types clash. Keep bugs11's guard in `next_turn_of`. A new "can't attack" or "can't block until your next turn" also needs an entry in `w4cuntilnext2.cant_attack` or `.cant_block`.

**k) count2 once castx is in:** count2 has its own small version of X in enters abilities, marked `[enters-x]` (`grep -rn enters-x`). It can be removed then: Zoanthrope uses `Condition::XAtLeast(5)`. parked2's `ravenous` helper uses it too, so change that at the same time. Rerun the Zoanthrope, Bloodhusk Ritualist, Exocrine and Sporocyst tests.

**l) scope with lane type:** type takes its amounts from scope's `LEFT_OUT` and adds `w4ty_base` to `set` in `w4c_scope_base_pt`, with a test of Kudo and Persistent Marshstalker together. Test Sludge Monster and becomes2 with type as well (order of effects).

**m) cycle with c2:** nothing to do. c2 964b8e98 already uses `W3cDAbilityCost::is_cycling`.

**n) defender and tokens3:** defender replaces tokens3's small record of the player who was hit. defender conflicts with atktrig and group only in bolt-cards/src/scripts.rs; afterwards group's Neyam Shai Murad switches to `StackItem::about`.

**o) A new "can't gain life" rule** in `gain_life` must also go into `w4c_count3_can_gain` (count3).

**p) Effect entries in the wrong enum, on many branches.** When both sides add a line at the end of an enum, git often puts one of them at the end of `W3cKEffect` instead of `Effect` in effect.rs. Nothing conflicts there, but it can't compile. Fixed since: mana 3530073e, p3 92e102b7, delay2 11c148d4, dmgchange 5e42d082, eachpick 900d3acd, grants3 7dc58cdc, p2b 0a346cf7, ready4 693ea9eb. The same happened to whole blocks of `When` and `StaticCondition` entries: asl 155070b7 has them in `W4cAslWhen` and `W4cAslStatic`; fixed in asl 5d87d728 and ready2 0ef9036d. **After every merge that touches effect.rs, run one of the two scripts beside this file:**
- `python3 -I enumfix.py engine/bolt-core/src/effect.rs` lists misplaced `Lane...Effect` entries. With `--write` it moves them to the end of `Effect`.
- `python3 -I enumcheck.py <lane or commit> ...` (HEAD for your own), run inside a clone after you have committed the merge. It goes through every merge since a3fa55aa and checks that what either side had is still there: each enum entry and struct field in the same enum or struct, and each w3 or w4 name in the same function and `match`, in every bolt-core/src file that both sides had changed. A name missing from a function is only marked "look", as it can be deliberate; exit code 1 means an entry or field is misplaced or lost. It doesn't see a line at the wrong place within the right `match`, nor bolt-cards. It changes nothing.

**q) untilnext must not go in without untilnext2 (449dedba) or bugs11's guard.** On its own, `next_turn_of` can loop forever for a player who has left. The comment near line 373 of w4_c_bugs11.rs ("known gap") is out of date once untilnext is in: the stored turn number is put right as each turn begins, so an extra turn or a player leaving later also moves the end of the effect.

**s) modified with counters2, without last4:** `modified` doesn't know counters2's named counters (feather, contested, bribery, cell), so a creature with only one of those wouldn't count as modified. last4 (dc6bc71a) has the one line in lp_h.rs that fixes it. last4's cell counter has number 99; counters3 uses 93 and 94.

**r) last1 with prevent2:** both add a step in `deal_damage` just before damage is doubled. Keep both.

**t) control (also in ones2, ones3, ones4) with bugs-blocked 3f63843d:** in `w4c_control_out_of_combat` (w4c_control.rs, about line 360), add `c.w4bugs_removed(x);` just before `c.blocks.retain(...)`. Without it, an attacker whose blocker is taken out of combat there counts as unblocked again (CR 509.1h). git shows no conflict.

**u) count4 with bugs-blocked 3f63843d:** count4 has a placeholder for Observed Stasis. In `w4c_count4_leaves_combat` (w4c_count4.rs), remove `blocking`, `nobody` and the loop that swaps the blocker. Call `c.w4bugs_removed(id);`, then `c.blocks.retain(|b| b.0 != id && b.1 != id);`. The parameter `src` is then unused: remove it, also where the function is called.

**v) lastpower with bugs27 and bugs46:** both sides change the `let fizzled = ...` line in game.rs. It needs every branch's condition: keep `&& !self.w4c_lastpower_resolves(&item)`. lastpower merges cleanly with bugs39 (trial merge). Eshki's own power once she has left needs bugs39 or bugs13.

**w) dblcount with bugs16 (also in bugs39):** one conflict in game.rs, `DoubleCounters`. Either side works. dblcount's `DoubleCountersSelf` fix is only there.

**x) copy2 before 422088cb used p1's trigger numbers** (1<<26). Take 422088cb or later, or copy3 and up, which had it right already.

**y) bugs53 (77a23586) with dmgtrig2:** both add variants in w4c_dmgtrig.rs. Keep both.

**z) lastknown (e04c34cc) with lastpower:** no conflict (trial merge). lastknown says what a damage source was like as it left; lastpower lets abilities about "that creature" resolve after it has left. Both are needed.

**aa) Lane type with p2: the order in `def_of` (game.rs) matters.** Ask lane type first (`w4ty_def`), then p2 (`w4cp2_def`). type's changed definition is built on top of p2's; with p2 first, a permanent that has an ability from p2 loses type's change. From reading the code. rest2 (b90b2242) has the right order.

**ab) Lists missing from the card-text test in bolt-cards/src/lib.rs.** After each merge run `python3 -I listcheck.py HEAD` (next to this file; reads git only, commit first). It names every list still missing. Add each on its own line, `scripts::NAME,`. In our lanes these are missing: W4_C_DMGMOD, W4_C_P5, W4_C_C2, W4_C_COPY5, W4_C_COPY6, W4_C_RESTRICT, W4_C_RESTRICT2, W4_C_COND, W4_C_PC13B, W4_C_TARGETS, W4_C_PHASES, W4_C_BATCH, W4_C_ATKTRIG, W4_C_ADDCOST and W3_TOK5 (each with `_SCRIPTED`). The texts of their cards were compared separately: no mistakes. We're not adding them lane by lane; once at the merge is enough.

**ac) oldbugs (978bdda5) with bugs35:** both limit how often a spell can be kicked, in `max_kicks` (`w4ob_kick_limit` and `w4b35_kick_limit`). They do the same thing: keep one. For Comet Storm, keep bugs35's 31 slots AND oldbugs' line `d.lp_pb.distinct_player_targets = true`. After the merge, Meteor Blast and Firestorm need that line too; check that Firestorm's X (paid by discarding) goes through bugs35's limit.

**ad) castx with c2 (copy lanes):** castx replaces `w3cc_keep_choices` with `castx_copy_enters` in game.rs. Keep castx's version, before count4's hook. rest1 (91f95cb4) has it joined that way.

**ae) freecast with the lane that adds foretell:** `W3cECards::W4cForetell` (w3c_e.rs) isn't covered in `match what` at w4c_freecast.rs:298, so the two together don't compile. Seen in the Star Trek trial (steps 1 to 5); the exact lines follow.

**af) p2b 0a346cf7 lacks a constant:** `PLAYER_OR_PLANESWALKER` in bolt-cards/src/scripts/w4_c_p2b.rs. rest2 6b2035f2 and last3 6c315de7 define it.

**ag) cmdhand (02210178) with ready3:** ready3's test `sanctum_of_eternity_returns_a_commander_you_own` expects the old behavior. Set `g.commander_choice = true` after `multi(4)`; after `Target(mine)`, pass until `Decide(0)`; then check that Yes gives `Zone::Command` and No gives `Zone::Hand`. Then uncomment `sanctum_of_eternity_as_printed` in tests/w4_c_cmdhand.rs.

**ah) cmdhand with any lane whose effect moves cards into a library and then looks at the top itself:** that effect should call `cmdhand_then`, so the commander question is asked in between. Draws are covered already.

**ai) staysblocked (da0ec7bf, on bugs-blocked 3f63843d) with control, count4 and type:** whatever removes `x` from combat needs TWO calls before its `blocks` entries go: `w4bugs_removed(x)` and `w4sb_not_attacked(x)`. In control's `w4c_control_out_of_combat`, add both just before `c.blocks.retain(..)`; git shows no conflict there. In `state_based_actions`, `w4sb_leave_combat` comes after `w4ty_tick`. For count4, see handoff/push4/MERGE_staysblocked.md on that branch.

**aj) lastpower (2f430dd5) with bugs39:** one conflict, in `move_to` (game.rs). Take bugs39's side and keep lastpower's three lines (`if self.w4c_lastpower.on ...`). They go BEFORE the point where the leaving card's own static abilities are dropped, otherwise the last power is too low.

**ak) dmgmod with bugs3: damage triggers fire twice.** git shows no conflict and it compiles. bugs3 adds the calls to `grpd_creature_dealt_damage` (She-Hulk) and `lppa_dealt_damage` (Wrathful Red Dragon) in `lpr_wither_damage` (lp_r.rs). dmgmod does the same two calls there through a helper while Everlasting Torment is out. Delete dmgmod's three lines at the end of that function, `if self.w4c_dmgmod.on { self.w4c_dmgmod_withered(id, amount); }`, and the function `w4c_dmgmod_withered` in w4c_dmgmod.rs. No test covers it.

**al) bugs16b with count4, table and search: lands put onto the battlefield tapped.** No conflict in git. bugs16b does this through `w4bugs16_put_tapped`, so that Spelunking applies. Four places still set `tapped` themselves right after a `move_to`; each becomes `self.w4bugs16_put_tapped(c);` (in search: `(first)`):
- count4: game.rs, `Decision::ExiledToBattlefield`, the line marked "Rampant Frogantua"; and w4c_count4.rs, `W4cCount4Effect::ReturnTapped`
- table: w4c_table.rs, `w4c_table_onto_battlefield_tapped`
- search: w4c_search.rs, `w4csearch_place`, `OneThenHand`

**am) bugs21 with copy3 (also in copy4 to copy6): an emblem's trigger has the wrong source.** No conflict in git. bugs21 makes the emblem itself the source (CR 113.7). In `w4copy3_emblems` (w4c_copy3.rs), change `Some((card, trigger))` to `Some((self.w4c_bugs21_emblem(owner, kind, card), trigger))`.

**an) defender2 with castx, bugs3 or bugs16b: DON'T take defender2's side.** Two conflicts in game.rs (`condition_failed` in `resolve`, and `put_triggers_on_stack`). Its `trigger_condition_holds` asks the plain `condition_holds` and undoes the other fixes. Keep the lines from section 4 at both places, delete `trigger_condition_holds` from seats.rs, and put its one special case first in `w4bugs3_condition_holds` (w4c_bugs3.rs):
```
if let (Some(Condition::W3cKDefendingPlayerControlsMoreLands), Some(q)) = (&ability.condition, item.about) {
    return self.w3ck_player_more_lands(item.controller, q);
}
```

**ao) bugs21 with bugs34, `Effect::Emblem`: both sides are needed, but NOT one block after the other** (the player would get two emblems). In game.rs:
```
Effect::Emblem(kind) => {
    let kind = self.w4cb34_emblem(kind, src);
    self.w4c_bugs21_get_emblem(item.controller, kind, src);
}
```
In d4.rs (`subsystem_effect`) the same two lines, with `item.source` for `src` and `q` for `item.controller`.

**ap) A script for what git can't see:** `python3 -I trialcheck.py REPO [MERGE]` (next to this file; about 10 seconds, reads only, default HEAD). It compares a merge with both parents and lists functions both sides changed, helpers reached twice, helpers replaced on one side only, lost lines and brackets, trigger numbers and token rows. BAD: wrong, or a line replaced on purpose. LOOK: read it. `--lost` checks lost lines and brackets only and copes with several merge bases. `trialcheck.py REPO WORK OURS THEIRS` checks before you commit. "BAD 0" doesn't prove a merge is right.

ak to ao come from reading the merged code in a trial merge. The merge up to ak's lanes compiled; the fixes themselves weren't compiled yet, and no tests were run.

**aq) lastcopy (d29586ea) with copy6 and with bugs39:** one conflict each, both in `move_to` (game.rs). Trial merges, read only, never compiled.
- With copy6 (or c2, copy2 to copy5): the two sides are independent, keep all of them, each `if` with its own closing bracket: `if self.w4c_lastpower.on ...`, `if self.w4c_lastcopy.on && from == Zone::Battlefield { self.w4c_lastcopy_leaves(id); }` and `if self.w4c2.on && from == Zone::Battlefield { self.w4c2_leaving(id); }`. Any order.
- With bugs39: as in aj. Take bugs39's side (the `static_sources` and `recount_ability_loss` lines are gone here, they stand further down now) and keep both blocks, `if self.w4c_lastpower.on ...` and `if self.w4c_lastcopy.on ...`, where the conflict is: directly before `let p = self.power(id)`, so before the leaving card's own static abilities are dropped. Don't keep the old `static_sources` lines as well, or it is done twice.
- In `resolve`, no conflict with these two, but bugs27 and bugs46 change the next line (see v): `self.w4c_lastcopy_resolves(&mut item, &mut legal);` must stay directly BEFORE `let fizzled = ...`.
Tests that show a wrong merge: miirym_copies_a_creature_that_was_a_dragon_by_maskwood_nexus; a_creature_that_left_and_came_back_is_copied_as_each_object_was.

**ak) bugs59 (evolve) with rest2:** rest2's evolve test is marked `#[ignore]` until bugs59 is in. Take the mark off at that merge.

**ar) monarch with bugs3, `deal_damage` in game.rs: put monarch's lines INSIDE bugs3's `else`.** With monarch's block before the `if infect { .. }`, it compiles, but a hit with infect leaves a flag set, and that player's next real life loss is skipped (Archon of Coronation). Right:
```
} else {
    if self.w4c_monarch.on {
        self.w4c_monarch_damage_to(p); // Archon of Coronation (game/w4c_monarch.rs)
    }
    self.lose_life(p, loss);
}
```

**as) dmgtrig2 with bugs3: Archaic's Agony copied.** No conflict in git. In `w4c_dmgtrig2_deal` (w4c_dmgtrig2.rs), change `self.lppa_converge(src)` to `self.w4bugs3_converge(item)`: no mana was spent on a copy (CR 707.10). Both points come from reading, not compiled.

**al) turnorder (3652283d) with bugs50:** both change the loop at the end of `brew_chosen` (Deadly Brew). Keep turnorder's function and add bugs50's two lines (`by` and `sacrificed`) to its loop, after the `Zone::Left` check.

**am) oldbugs2 (0d2868d9) with attack2, blockedby and restrict2:** in `is_legal` (game.rs) each has its own arm for `Action::Attack`. Keep all of them, attack2's Blazing Archon arm first. Keep blockedby2's `printed_must_attack`. Only attack2 shows a conflict.

**at) dmgtrig2 and trig3 with lastknown (e04c34cc), and trig3 with dietrig:** from reading and trial merges, not compiled. Longer in each lane's handoff/push4/MERGE_dmgtrig2.md and MERGE_trig3.md.
- lastknown: nothing to rewrite, both lanes stay correct with and without it. In `move_to` keep the `w4c_dmgtrig_leaving`, `w4c_dmgtrig2_leaving` and `w4c_trig3_leaving` blocks and drop the `w4c_dmgmod_leaving` one: lastknown removed that function. In `deal_damage` (lastknown: `deal_damage_now`) both sides, in this order:
```
if let Some((q, _)) = milled {
    return self.w4c_trig3_mill_instead(source, q, amount);
}
if amount > 0 && self.w4lk_there(source) {
```
- dietrig, dietrig2 and every lane that contains them: Mathas's bounty counter is dietrig's (kind 16, `w4cdr_counters`). In `counter_kinds_on` take ONE block, `if self.w4dr.on || self.w4c_trig3.on {`; with both blocks proliferate adds two. In `has_counter`: `|| ((self.w4dr.on || self.w4c_trig3.on) && o.w4cdr_counters != [0; 2])`.
Tests that show a wrong merge: a_creature_that_left_deals_its_last_power_for_its_last_controller; the_red_terror_asks_who_controlled_a_source_that_left; a_bounty_counter_is_a_counter; szadeks_damage_is_prevented_before_it_mills.

**au) asl with every lane merged after it: new `When` entries land in the wrong enum.** asl's `W4cAslWhen` stands right behind `When` in effect.rs. When both sides are kept, entries that belong at the end of `When` go to the end of `W4cAslWhen`. No conflict marker shows it, and `enumfix.py` doesn't cover it. Seen with toplib, counters, become and becomes2 (11 entries). `W4cAslWhen` has two entries of its own; everything behind `AttachedDealsCombatDamageToPlayer,` goes back to the end of `When`. trialcheck.py reports it as "BAD lost: enum When ...".

**av) sunburst with bugs3, `pay_mana_for_inner` in game.rs.** One conflict; both parts are needed, `w4c_sunburst_paid` first (bugs3's call takes `painless`). Then one more change: bugs3 passes `&with_life` to `w4bugs3_direct_spent`, but with sunburst the bill has the chosen colors as pips. Before `let mut fixed = *cost;` add `let billed = cost;`, and pass `billed` instead of `&with_life`. Otherwise a Devotee's changed color goes unnoticed and converge can be counted wrong. Without sunburst the two are the same.

**aw) attack2 with ruxa (also in skipslots): Siege Behemoth.** No conflict. In `unblocked_damage_candidates` ruxa's `if self.w4c_ruxa.on { return .. }` ends up before attack2's block, so with a Ruxa in the game Siege Behemoth does nothing. Put attack2's block first; it covers every attacker of that player.

**ax) Reconstruct History is scripted twice, in p11 and in skipslots.** p11's comes first and wins. skipslots' is the better one: the same card may be chosen for two of the words (CR 115.3), and its tests need it. Remove the script, the list entry and the two tests `reconstruct_history_...` from p11. The card-text list in bolt-cards/src/lib.rs lacks `W4_C_TARGETS_SCRIPTED` (from lane targets, inside skipslots).

**ay) skipslots with bugs26, Grip of Chaos (lp_pc.rs, `lppc_grip_reselect`).** Take skipslots' side with `slot`, and add `self.w4cb26_retargeted_topmost(i, slot);`, not `(i, 0)`. In `new_target_options` keep bugs26's filter and add only the `w4ct_new_target_ok` line.

**az) blockedby with becomes2: decayed.** `is_decayed`: becomes2's `if` first, then blockedby's expression. For `Condition::ControlNoCreatureWithDecayed`, blockedby's version alone is enough, because `is_decayed` already asks becomes2.

**ba) turnorder with bugs3 and bugs21.** `next_turn_pt`: bugs21's side (it stores the player, not a turn number). Mob Verdict: turnorder's side twice; `w4bugs3_next_voter` then has no user and goes. Truth or Consequences and `w3ca_players`: the bug lane's side. With untilnext in as well, `w4c_bugs11_your_next_turn` and `w4c_bugs11_echo_due` have no user left.

All points from au) to ba) come from reading a trial merge; that merge is not compiled yet.

**attack2 (398c2ce4) with core-w4-svc 601753a5:** svc gives `Effect::Piles`, `Decision::SplitPiles` and `Decision::ChoosePile` a field `face_down`. attack2 was built without it, so every place where it builds or matches one of the three needs the field: `face_down: false` for Jace, whose cards are revealed. In bolt-py lib.rs there is a conflict: take svc's side for the two pile questions, keep attack2's `cards` for `ChooseOpponent`, and check that `rest` is still shown to whoever splits.

**bb) bugs67 (56bd2f87) with changeling (138e4edc), and search and table with either: changelings in searches.** bugs67 and changeling rewrite the same two lines in `library_matches` (game.rs), `SearchFor::Subtype` and `SearchFor::AnySubtype`. Take changeling's (`is(c, sub)`). Without one of the two, Goblin Recruiter and Dwarven Recruiter (search) and The Five Doctors (table) don't find changelings; with one, they do and nothing else is needed. Worth a test once they're together: Goblin Recruiter offers a changeling card. From reading, not compiled.
**bc) search with table, `determinize` in game.rs:** both add the same block after `pinned.extend(&self.free_casts);`, starting with `if self.pending == Pending::Decide(viewer)`, which pins `self.lppd.held`. Keep it once; twice is harmless.
**bd) landtypes (edde26bc) with bugs16b, bugs60 and rest2, `move_to` in game.rs:** `def` comes from `self.landtypes_entering_def(id)`, the lines below it from the other lane. See handoff/push3/merge_landtypes.txt.

**be) ruxa (4d2ad3f4) or skipslots with any lane that adds cards: one test goes red at the merge, not before.** `every_card_that_gives_creatures_abilities_is_known` (tests/w4_c_ruxa.rs) reads every scripted card's text and names the cards that Ruxa's lists don't know. "has / have": add the name to `GRANTS` (game/w4c_ruxa.rs). "gains": a line in `w4c_ruxa_gained` and the name in `CREATURES_GAIN`, or the name in `OTHERS_GAIN` if it gives a creature nothing. handoff/push3/merge_ruxa.txt lists the known ones (rest3, last7). Merge ruxa late, so the lists are filled only once.

**bf) costs2 with any lane that changes `spell_cost`:** keep costs2's side. All increases go into `spell_cost_increases`, all reductions come after it; `w3cd_change_cost`, `mark` and `take_from_later` are gone. want10 (`w4c_want10_tax`) and want11 (`w4cw11_opponent_tax`): move their one line there.

**bg) Ignored tests:** the final run includes them. dmgmod's and extort's are in handoff/push4/later_tests_<lane>.rs with a line saying when to put them back.

## 2. Order
- **tokenstack goes first**, then the token lanes. tokpieces adds four keys at the end of `GROWN_TOKENS`, in this order: goblin_1_1_red_attack_each_combat, elemental_0_1_red_returns_rekindling_phoenix, pilot_1_1_colorless_crews, smoke_blessing. Token rows must always stay in the same order as `GROWN_TOKENS`.
- dmgmod, then prevent, then prevent2
- dmgmod, dmgtrig, dmgtrig2, trig3 (trig3 contains tokens3, dmgtrig2 contains tokens)
- c2, copy2, copy3, copy4, copy5, copy6 (each contains the one before)
- castx, then castx2
- p5, then scope, then scope2. p5, then p5b
- p11, then p11b
- everyone alone, then count2, then count4
- defender, then defender2
- the bug lanes, then turnorder alone, then turnorder2
- bugs21, then untilnext, then untilnext2
- blockedby, then blockedby2
- delay (with its fixed import of `W3cIf`), then monarch, which doesn't compile without it
- tokens, then fenric, then names. Or only names, which contains both
- toplib needs looks2 (12691894). counters contains tok5-w3
- **Lanes made of waiting cards go last,** because they contain many others:
  - ready1: dietrig, count2, p4, actcost, phases, p5
  - ready2: dmgchange, restrict2, asl, p5 and what those contain
  - ready3: scope, p11, casttrig, count2, small, type
  - parked: p4, restrict, mass, cond. parked2: parked, count2, actcost2, casttrig, p910
  - pc13b: cond, restrict, p4, targets
  - last4: becomes2, restrict2, modified, counters2, actcost2. last3: p2b, become. costs3: costs2, actcost2, addcost
  - last1: attack2, restrict2 (contains tokens3). last5: eachpick, phases
  - singles2: tokens3, singles, types2, p3, convoke, tok5-w3, doublers, type
- sunburst adds a new question kind (`LaneW4cSunburst`) and needs Adam's OK for it.

## 3. Files outside the engine
- **bolt-py, for flip:** in bolt-py/src/lib.rs, after `transformed`, add `e.set_item("flipped", o.w4c_flipped)?;`. A refresh with fetch_oracle.py would drop the new "flip" halves (Nezumi Graverobber, Budoka Gardener), because of its `flat` step.
- **bolt-py, for copy4 and copy5:** the app needs `Game::w4copy4_sees_top(p)` (Vesuvan Drifter) and `Game::w4copy5_revealed_top(p)` (Melek) to show the top card.
- **grist:** please check whether the Python side keeps its own list of allowed commanders.
- **Pool rows** at the end of CMD_oracle_ext.json, and mostly also CMD_card_info_ext.json and CMD_card_images.json: gyback, counters, toplib, attack2, types2, copy5. They conflict with every other lane that appends rows: keep all rows, existing ones first, none twice.
- **The script-text check list in bolt-cards/src/lib.rs:** check that every lane's `..._SCRIPTED` list is in it. Known to be missing when last looked at: W3_TOK5_SCRIPTED. To be checked: W4_C_DMGMOD_SCRIPTED, W4_C_P5_SCRIPTED, W4_C_C2_SCRIPTED.
- **Labels for service_view.py** come with each lane's hash: gypick, table, toplib, prevent2, copy4, copy5, names, scope2, counters, sunburst.
- **copy3 contains bugs21** (34b466e1) from 93e001a5 on, and so do copy4, copy5 and copy6 once their new hashes come. It also changes `w4c_bugs21_get_emblem`. Notes for entercopy and bugs34: `handoff/push4/MERGE_copy3.md` in copy3.

## 4. castx, castx2, bugs3 and bugs16b
Read against castx a5e55c21, castx2 576fadfa, bugs3 33bd7a1f, bugs16b 3f9d85a2. By reading and pairwise trial merges; the combined result was never compiled.
bugs16b covers every castx2 case except a kicked creature that is gone BEFORE its enters ability goes on the stack (Elesh Norn). That needs castx2.

1. game.rs, `mod` lines: keep all (w4c_castx, w4c_bugs3, w4c_bugs16).
2. game.rs, `condition_failed` in `resolve`: bugs16b's line, `self.w4bugs16_condition_still_holds(self.ability_of(&item), &item)`.
3. game.rs, `Effect::StopUnlessCondition`: bugs3's line, `self.w4bugs3_condition_holds(self.ability_of(item), item)`.
4. game.rs, putting triggers on the stack (after `self.triggered.remove(0)`): bugs3's line, `self.w4bugs3_condition_holds(&ability, &item)`; keep the `mppa_condition_ok` part.
5. w3c_b.rs, `W3cBCond::Holds`: change `castx_condition_holds` to `w4bugs3_condition_holds`. GIT SHOWS NO CONFLICT HERE.
6. w4c_bugs16.rs: both functions end in `self.condition_holds(.., item.controller, item.source)`. In `w4bugs16_condition_still_holds` make it `self.w4bugs3_condition_holds(ability, item)`; in `w4bugs16_held_as_it_left` make it `self.w4bugs3_condition_holds(&ability, item)`.
7. w4c_bugs3.rs, `w4bugs3_condition_holds`: replace the XAtLeast line with
   `Some(Condition::XAtLeast(n)) => item.x >= n || self.w4bugs3_source_x(item) >= n,`
   WITH castx2 also add
   `Some(Condition::Kicked) => item.kicked || (self.still_same_source(item) && self.obj(item.source).kicked),`
   and keep castx2's three `kicked` additions (two in game.rs, one in w3c_c.rs).
8. w4c_castx.rs: delete `castx_condition_holds`. Keep everything else.

Don't use bugs16b's function in steps 3, 4 or 5: once the source has left it answers yes to "was it kicked".
Before bugs3 is in: steps 1 and 2; in step 6 call `castx_condition_holds`; leave its other calls.
Before bugs16b is in: steps 1, 3, 4, 5, 7, 8; in step 2 use `self.w4bugs3_condition_holds(self.ability_of(&item), &item)`.
Tests that show a wrong merge: a_kicked_gatekeeper_dead_before_its_trigger_is_on_the_stack; the_trigger_keeps_x_once_the_permanent_has_left; ravenous_draws_after_the_creature_has_died.

## 5. Hashes and compile state
Not compiled means: pushed, waiting for its compile check. The full hash comes with each "check" message.

| Lane | Hash | State |
|---|---|---|
| dmgmod | 135c0930 | not compiled; reviewed; one test waits for bugs3 in handoff/push4/later_tests_dmgmod.rs |
| prevent | 5f36d564 | not compiled; reviewed and fixed; contains dmgmod |
| castx | 131f14cb | not compiled |
| cycle | 81042a14 | not compiled |
| defender | 26ba8eee | not compiled |
| p5 | 85a61d52 | not compiled; reviewed; its list is now in the text check |
| p11 | 5fb28350 | see its check message |
| c2 | 136c78e6 | not compiled |
| dmgtrig | 9fbf3666 | not compiled; reviewed |
| asl | 7f2b246e | not compiled; reviewed and fixed; ready2 needs it |
| search | ebcf2936 | not compiled |
| gyreturn | 2e533921 | not compiled; new question W4cGyreturnAttacks needs a screen text |
| p11b | 204f8533 | see its check message |
| prevent2 | d212b394 | not compiled; reviewed and fixed; contains prevent; conflicts with costs2 in six files (additions) |
| castx2 | 271f19b2 | not compiled; reviewed |
| defender2 | f7cbc311 | not compiled; contains defender |
| p5b | 687cc7b4 | not compiled; reviewed; merge p5 as well |
| dmgtrig2 | 3675fcee | not compiled; contains dmgtrig; one more fix coming |
| trig3 | 28b6df59 | not compiled; contains dmgtrig2; one more fix coming |
| copy2 | 868ec13a | not compiled |
| copy3 | 049d8756 | not compiled; contains copy2 868ec13a and bugs21 |
| copy4 | ec8748e1 | not compiled; contains copy3 |
| copy5 | a5a8959d | not compiled; reviewed; contains copy4 |
| count2 | b8138e13 | HOLD for the next train (a pinned card stays known after a shuffle); not compiled |
| count3 | b0691030 | not compiled |
| count4 | 6e7f2a6e | HOLD for the next train (a pinned card stays known after a shuffle); not compiled; contains count2 b8138e13 |
| scope | 63ba822b | not compiled; contains p5 feb7d7f8 |
| scope2 | 5af03b60 | not compiled; contains p5 and scope |
| seetypes | 622b43a2 | not compiled |
| everyone | f469b1e3 | not compiled |
| monarch | daa4befb | not compiled |
| tokpieces | a44958a3 | not compiled; reviewed and fixed |
| counters | c6f7e35e | not compiled; reviewed and fixed; contains scope |
| become | 5f383ea4 | not compiled |
| becomes2 | b990a9f2 | not compiled |
| singles | df4e7052 | not compiled; reviewed, no faults |
| singles2 | 8f969d0b | not compiled |
| types2 | 9a862cfd | not compiled |
| gypick | e4c49103 | not compiled; reviewed |
| gyback | 01b73bfc | not compiled |
| table | d26b3f6a | not compiled; reviewed |
| toplib | cb89a692 | not compiled; contains looks2 ca91c716 |
| turnorder | 3652283d | not compiled; contains bugs11c 53d71c03 |
| turnorder2 | ab4a2745 | not compiled; contains bugs11c 53d71c03 |
| attack2 | 398c2ce4 | not compiled; adds approved lines in bolt-py lib.rs |
| extort | 6c7c4d28 | not compiled; one test waits for bugs11b in handoff/push4/later_tests_extort.rs |
| drain | 8a789197 | not compiled |
| modified | d44d97f6 | not compiled; reviewed and fixed; has sunburst's gained_decayed word for word |
| blockedby | 3c76df0b | not compiled |
| blockedby2 | ef40b530 | not compiled |
| flip | 4a4dd995 | not compiled |
| untilnext | 4dbea706 | not compiled |
| untilnext2 | 334dcddb | not compiled |
| parked | 1d57bbff | not compiled |
| parked2 | 968e047a | not compiled |
| pc13b | a1a4ca8b | not compiled |
| fenric | 9f510300 | not compiled |
| names | 0f1dede9 | not compiled |
| grist | d6ede949 | not compiled |
| ready1 | 78391413 | not compiled |
| ready2 | 0ef9036d | not compiled |
| ready3 | 7d83b0f8 | not compiled |
| costs2 | fa86e684 | not compiled; reviewed and fixed; spell_cost adds every increase first (spell_cost_increases): keep its side, move another lane's own tax there (want10, want11) |
| sunburst | e11f1467 | not compiled; reviewed and fixed; Object::gained_decayed, same as modified |
| picks | 79177e33 | not compiled |
| last1 | 3af979fb | not compiled |
| last5 | 7d5308c0 | not compiled |
| last3 | e243cf80 | not compiled; reviewed and fixed; a lane that sets sacrifice_at_end needs self.w4c_last3_doom(id) |
| last4 | dc6bc71a | not compiled |
| costs3 | f9ea3d29 | not compiled; reviewed, but its actcost2 and addcost are not yet; merge costs2 too |
| last2 | 71070dba | not compiled |
| last6 | d5324dd7 | not compiled; reviewed, no faults; needs the new trig3 |
| copy6 | 214b1a72 | not compiled; reviewed; contains copy5 and facedown (that one not reviewed) |
| count5 | 68dce35a | HOLD for the next train (a pinned card stays known after a shuffle); not compiled; contains count4 6e7f2a6e |
| ruxa | 4d2ad3f4 | not compiled; reviewed; merge late, see be) |
| dblcount | da195c3f | not compiled; reviewed, no faults |
| lastpower | 6d3c9185 | HOLD: one more fix; only with lastknown |
| last7 | 9ed0a202 | not compiled |
| rest2 | f9f20207 | HOLD for the next train (a pinned card stays known after a shuffle); not compiled; contains scope2 7b3c8eec and count2 b8138e13 |
| oldbugs | 8df73777 | not compiled |
| rest1 | 08a8a528 | not compiled |
| cmdhand | 9e0ecfbb | COMPILES, clippy and fmt clean; replaces 8b1aba65 (leak); mutate: same question |
| staysblocked | a79c5d31 | not compiled; see its merge note for control |
| rest3 | 53bf9afb | not compiled; reviewed and fixed |
| skipslots | 6400f736 | not compiled; contains ruxa 4d2ad3f4; merge late, see be) |
| lastcopy | 6745e014 | HOLD: waits for lastpower; only with lastknown |
| landtypes | 012c824a | HOLD for the next train (lands entering under Blood Moon); tonight only landtypes1 |
| umbra | f6dcbae5 | compiles; reviewed, one small known limit |
| oldbugs2 | e774e931 | not compiled; reviewed; with landtypes, in untapped_sources_uncached: keep both, its block after n is worked out and before Nyxbloom Ancient |
| entercopy | a91efd57 | HOLD for the next train: RED on the Mac, three tests (w4c_delay x2, w4_c_monarch) |
| changeling | 35fa5285 | the version before it compiled; since then only formatting and clippy; contains seetypes and bugs9 |
| consult | f5ef48e8 | compiles; reviewed, no faults; changes one answer in a merged test (pg_d2.rs) |
| ready4 | aa8d1e15 | not compiled; reviewed, no faults |
| mdfcback | 32015054 | not compiled; reviewed; changes one check in pg_grow_r3_pd.rs |
| untaplands | f2816f4b | HOLD for the next train (a pinned card stays known after a shuffle); not compiled; reviewed; contains count4; changes answers in pg_d1.rs and pg_c.rs |
| entercopy2 | e38bcc14 | HOLD: contains entercopy, which is red; not compiled; reviewed; contains entercopy |
| landtypes1 | 6dc737fe | COMPILES, clippy and fmt clean; the small version for tonight, with the speed fix |
