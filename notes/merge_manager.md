# Merge notes of the desktop lead session (Session name for Claude Manager), 12-23 17:26

Newer notes are further down and win over older ones. Hashes are pushed core-w4 lanes.

# Merge order for lanes that touch the same code (confirmed by f3, 12-23 14:55)
First -> second: type -> p2; scales -> replace; restrict -> tokens (Gingerbrute); bugs -> control (stolen creatures leave combat); mass 91601e64 -> bugs2 (dying together).
1. The second lane MERGES (never rebases) the exact hash f3 took for the first lane, and reports that hash.
2. The second lane's core_changed list covers the cases where both meet, with a test for each. type+p2: refresh order; Harbinger of the Seas with given mana; "is a Treasure and loses all other abilities"; dies triggers after an ability loss.
3. If the first lane changes after its pair has started, the second merges it again before its full run.
Later, only after suspend is merged: live suspend and vanishing use two triggers on the stack (CR 702.62), moved onto lane suspend's code, with a core_changed list and an mp_gate attribution.
Follow-up pieces and the lane each extends (base = tonight's merged hash plus that lane; the lane itself must be final first):
restrict2 <- restrict; castcost <- addcost; actcost2 <- actcost; reveal <- p4; hold <- control; dietrig <- p1; borrow <- type + p2; counters2 <- H and reduce <- D (both in tonight's merge).
Chat session: scope <- p5; copy2 <- c2; prevent <- dmgmod; count2 <- A (tonight). nygaard: zonecast2 <- E and casting (cascade cards also p2); group <- ctype.
Free, only needs mass: Heaven // Earth (second precon round).
- acttrig <-> bugs14: acttrig's `explored` flag (w4c_acttrig.rs, lines 155, 231, 318, 326 at 115df077) goes when bugs14's explore fix is merged. If bugs14 goes into the train first, tell nygaard: acttrig removes it. acttrig merges bugs5 891d80b6 itself; both clearing lines in resolve() stay.
- small <-> bugs10: small (51adeff4) announces a finished Saga itself for Narci. bugs10 announces finished Sagas for everyone (w4cb10_announce), so small removes its call once bugs10 is merged, or Narci draws twice.
- ctype <-> bugs16: both add lines to the Truth or Consequences vote (w3c_g.rs). Keep both.
- castcost <-> copy3 (chat): two versions of 'Replicate, tap a creature type' (Exterminate! in castcost, replicate_tapping in copy3 for Psionic Ritual). Separate fields; keep both, tidy later.
- acttrig <-> bugs14, more: `Effect::Explore` conflicts: take bugs14's side, and in `w4c_bugs14_explore` call `w4cacttrig_explores(p)` when `w4cacttrig.on`, once p is known and before the top card moves (Merfolk Cave-Diver, Nicanzil). acttrig baef70c1 contains bugs5 891d80b6.
- bugs12 <-> replace: six places, keep both sides. Throne (lose_game_now, PayOrLoseGame, t9_ask_out_of_the_tombs): replace's lines first. Tokens (zone_triggers, continue_resolving, give_priority): bugs12's first.
- order: mass and bugs2 before bugs18. bugs10-next before bugs6-next. bugs12 before bugs17.
- bugs19 (enter together) is on bugs2 too: mass, bugs2, then bugs18/bugs19. enters' entered_together and bugs8's w4c_bugs8_returns meet it.
- bugs18 <-> small (nygaard, 06a9cd86, game/w4c_small.rs): w4cs_died (Sauron), w4cs_sacrificed (Narci, enchantment check too), w4cs_sacrifice_next (Doomsday Confluence, snapshot before its loop) switch to bugs18's snapshot. Tell nygaard the function's name once it exists; small switches itself.
- bugs10 <-> small: remove small's call in the state-based loop with `narci_sagas` and `last_controller`; its hook inside sacrificed() stays.
- c2 <-> cycle (chat): c2 switches to W3cDAbilityCost::is_cycling. p2: is_cycling leaves out Greater Tanuki by name; Rhet-Tomb Mystic giving it cycling won't count.
- order: f55aefec, bugs-blocked 3f63843d (GREEN on the Mac 15:58), bugs-c.
- bugs18 PUSHED (16:05, not compiled): w4bugs18_leave_together(set: Vec<ObjId>, how) -> Vec<ObjId>; how = Destroyed | To(Zone) | Shuffled{tokens_cease}. NO Sacrificed variant: sacrifices use To(Zone::Graveyard) and announce themselves afterwards. Object fields w4bugs18_last_types, w4bugs18_last_controller. small, dmgdies, bugs6 switch to it.
- bugs14 <-> small: Jenny's and Hakbal's own explore must use the creature's last controller. cond: Lost Monarch switches to When::W4cBugs14SecondMainYourTurn.
- doublers <-> small (nygaard, read ahead): whichever merges SECOND carries the read ahead + Doubling Season test; which chapter triggers is with f3 (CR 702.155a).
- bugs8 a91a805d <-> p11b: Rescue Skiff can use plain Effect::Reanimate; W4cP11Effect::ReturnFromYourGraveyard can go. An end-step return from another lane needs w4c_bugs8_at_end_step(c, owner, tapped) before it moves the card.
- finality counters on any permanent: chat's lane singles (5e51e007). acttrig's Shuri's Fabricator waits for it.
- bugs-c: a072acd9 repairs the compile from b99e964e on. Anyone who took eb1c4ced or 5ed686d2 needs it.
- replace2 (Twinning Staff, Fear of Sleep Paralysis) contains replace bc660d83 and bugs12; Loading Zone after doublers.
- small read ahead: w4cs_start_on_chapter(id, n) in w4c_small.rs sets the chosen number; the doubling (doublers' function) goes on n there, not at the entry (nygaard, 16:05).
- hidden b3dd78b0 QUICK OK here 16:05 (after bugs-c). bugs-c 895524f8 compiles.
- rooms (Ghostly Dancers, Entity Tracker) merges after replace2; bugs-c makes Ghostly Dancers' return mandatory, both together = must do one of the two if possible.
- sliver_army token: p2b's stays, tokens drops its own. Careful Cultivation's Monk: tokens' human_monk_1_1_green_mana; grants3 uses it.
- bugs19 changes w4cmass_enter's tail (mass's lines): w4cmass_see_each_other(cards).
- singles: acttrig's Mirko gives finality counters too; if Mirko is live first, list it in core_changed_singles.txt.
- bugs16 d818e7b2 GREEN on the Mac 16:06 (base for e337ba0f). read ahead: small's w4cs_start_on_chapter calls w4c_doublers_effect_puts(p,id,n), only the exact chapter triggers, the whole entering turn (also in w4c_doublers_put_lore); second merger tests both.
- small + doublers, exact lines (16:08): in w4cs_start_on_chapter: let p = controller; n = w4c_doublers_effect_puts(p, id, n as i32).clamp(0,255) as u8. In zone_triggers_once keep small's condition AND doublers' body. put_lore for a read ahead Saga that entered this turn triggers only the exact chapter.
- bugs18 03140944 <-> bugs4: ManaExt in card.rs, both add a line after w3c_d, keep both; scripts marked by both keep both marks.
- bugs16 <-> bugs-c (shroud and tap costs, the same two lines, w4bugs_not_targeting): keep either. bugs16 <-> bugs2: stun counters + Zimone (bugs2 item 2), Leafkin Avenger (bugs2 item 3); DamageEqualSourcePower and DamageEqualSlotPower: keep bugs16's. Conflicts in game.rs and Zimone's script.
- looks2 changes w4c_c2.rs (YouCastManaValueAtLeast; three functions visible): tell chat's C2 owner.
- mana 2ccb7474 (nygaard): James, Wandering Dad; Spectral Searchlight; An Unexpected Party. Parked notes in w3_s8.rs, w3_d10.rs are outdated.
- tokens3 <-> tokpieces (chat): both add at the end of GROWN_TOKENS and the oracle rows; the second to merge puts its rows after the other's.
- mass and batch are based on 5da708a6: merging drops two closing braces: effect.rs before W4cMassEffect, game.rs at the attackers-declared hook (eachpick, 16:10).
- bugs11b <-> bugs16: both change the vote order when a player leaves (Truth or Consequences); keep the secret votes from bugs16.
- TOKEN TABLE STACK: scripts::token_defs() needs ~1.88 MB of stack in debug (2 MB test threads); every token or CardDef field adds to it. Fix on core-w4-tokenstack (waiting for f3), goes FIRST in the train. New CardDef pieces: hold by reference/Box.
- tokenstack: f3 YES, first merge of tomorrow's train. bugs9 A-E 68bc6d28 GREEN on the Mac (16:12).
- demon_x_black_flying: eachpick's; pay2 (Tivash) uses it. Phyrexian Minion X/X: pay2 adds it.
- copies of permanent spells keeping X / multikick / kicked: chat's castx (not bugs-d). Lane A's Everyone (turn order, left players): chat.
- small e6ff4a62 <-> doublers, supersedes the 16:08 lines: w4cs_start_on_chapter(id,n) now ADDS n. Double n once, where the player chooses the chapter, not inside that function. Later that turn: w4cs_put_lore(id,n) (called from w3ch_put); w4c_doublers_put_lore calls it first with the already doubled n.
- small <-> doublers at the merge: small's hook in w3ch_put (w3c_h.rs:442) goes; w4c_doublers_put_lore calls w4cs_put_lore first, after its n <= 0 check, with the doubled n. Entry: double where the player chooses the chapter (w4c_small.rs:386 in e6ff4a62). small adds a `by` parameter (new hash to come).
- targets 0b2f1363 FULL OK (233 programs, 7819 tests). bugs11c 36ae8521 (Rakdos first). bugs16 wins TruthOrConsequences; bugs11b keeps ChooseNonlandOfEachOpponent.
- delay 5429a980 does not compile (W3cIf import); wait for the new tip. later2 and chat's monarch build on it.
- skulk: chat's w4c_dmgtrig2_has_skulk must ask both w4rs_has_skulk (restrict) and w4c_atktrig.skulk after the merge.
- infect commander damage: bugs-d. Foretell and plot as special actions: core-w4-foretell.
- delay new tip 7daad5db (import fixed; light check queued). Replaces 5429a980.
- foretell <-> nygaard's suspend (Impending Flux, f45337cf): keep the helper foretell(d, cost); whoever merges second runs tests/w4_c_suspend.rs.
- chat's seetypes 7aa11c5e: creature_types_known_to keeps name and signature; looks2 unchanged.
- f3 YES: foretell special action (merge BEFORE core-w4-svc; tell f3 if the log event changes); 800.4g last commit of bugs11c; yes/no counters under Vorinclex in counters3.
- tokpieces d70886ca (chat): merges after tokenstack; keys goblin_1_1_red_attack_each_combat, elemental_0_1_red_returns_rekindling_phoenix, pilot_1_1_colorless_crews, smoke_blessing; tokens' limit 512 must win. W4cRally::All also covers Avatar of Slaughter (restrict) and Warmonger Hellkite (pc5).
- tokens b4e7f9a5 (local) trial merges, git only: tokenstack 1fab2db2 no conflict; tokpieces c2e84f67 (new tip) conflicts in scripts.rs (key list end, token arms) + CMD_oracle_ext.json; p2b 0152e9fe conflicts there + lib.rs. Limit 512 wins in all.
- FOR f3: token rows in CMD_oracle_ext.json must be in the same order as the keys in GROWN_TOKENS (older token tests rely on it).
- plot as special action (CR 116.2k): f3 YES, own commit after foretell on core-w4-foretell.
- small new tip c952d1e6 (w4cs_put_lore(by,id,n)); second hook in proliferate_one (game.rs). Open: does w4c_doublers_put_lore cover proliferate? Asked doublers' author 16:17.
- doublers covers proliferate: at the merge BOTH small hooks go (proliferate_one game.rs:7181-7184, w3ch_put w3c_h.rs:442-444); in w4c_doublers_put_lore after n<=0: `if self.w4cs.on && self.w4cs_put_lore(by, x, n) { return; }`; chapter choice (w4c_small.rs:387) uses w4c_doublers_effect_puts(by, saga, n). Extra merge test: proliferate a read ahead Saga with one counter + own Vorinclex in its entering turn -> only chapter III.
- foretell 8bd33248 / plot c5d9271a: log now only Moved (no Resolved). suspend conflict in activate(): keep both blocks. bugs11c 53d71c03 (stop at 873f0c6d to leave out 800.4g; Rakdos alone d3a50154).
- bugs6b c5d924ed on bugs6-next; small merge with control in unsacrificeable. later2 93af4c72. fight2 e622d3c9 (Teyo, wall_0_4_white_defender_flying).
- rooms 970c7bc9 after replace2; conflict with bugs-c in pg_b.rs Ghostly Dancers: take rooms' side.
- trial-train NOTES: ~/bolt-core-w4-trial-scratch/NOTES.md; trialbugs NOTES: ~/bolt-core-w4-trialbugs-scratch/NOTES.md (HEAD 21dfc68e).
- chat: everyone cdd3c440 (w3c_a.rs), new lane turnorder (~25 places).
- bugs-d 6c5cfd05 on bugs-c 895524f8 (8 faults, tests+fix each). trial-train a7294d90: Abundance tests 7a3c497c, Collective Effort 775a6332, lists a7294d90.
- cond2 a1584f49 waits: Zimone (token Primo, tokens3), Warring Triad (actcost), Jason Bright + Intermediate Chirography (dietrig2/p1), Odric (skulk: restrict + atktrig), Yavimaya Bloomsage (Channel: new Action kind, not built).
- bugs20 dfc3cbd4 (melee) before later2 26eb6d06. bugs23 (paying life when life can't change; Moraug; Warden), bugs24 (seats 0/1 only; Displace), hidden2 (Stalking Leonin): being written.
- control 034ce5e4 contains tokenstack 1fab2db2. ones1 66033266 contains tokens 141fd497.
- light check statistics: new rule from 16:24, tokenstack done 16:25 as number 7; report at 17:25.
- legend (legend rule asks the player) on bugs18 03140944: being written; costrep's The Master, Multiplied needs its exception hook. scales bff6acb4 CYCLE OK, older base.
- hidden2 09e0ac69 on hidden b3dd78b0 (Stalking Leonin). Six open votes still known to later voters' search: asked f3 16:28.
- pay2 f73cdf7f after eachpick (contains tokens, mass, batch, oneoff2, bugs11); key phyrexian_minion_x_black. trialbugs second round 1eccf5dd; NOTES sections 23-28; two-lane tests 93c49d77 (w4_c_merged_bugs.rs).
- bugs20 3f808567 before later2; bugs22 40de6724 (no text conflict with control); hidden3 = hidden2 + bugs16 (six votes), being written; boar_2_2_green key from targets2 (local 166c1dcd).
- bugs16b 3f9d85a2: with bugs3 keep w4bugs16_condition_still_holds and let it call w4bugs3_condition_holds; bugs5 ReturnSelfTapped keep both; bugs2: SourceKindCountersAtLeast uses w4bugs2_kind_counters; every LpPbWhy arm in lp_pb.rs. bugs28 = shared same-object check, being written; TransformSelf stays with actcost2.
- delay 7daad5db COMPILES (16:29). bugs19 9148cb32 + bugs24 722fc443: run w4_c_bugs19 again after both are merged (Displace). grants3 b5e07af4: key wraith_3_3_black_menace. cmdr4 1d96ebfb. hidden2 d7e204ce (reveal event comes at activation).
- bugs-e 99dc6626 on bugs-d. With bugs9: keep w4bugs_static_subtype in all four places, and in its last line replace has_base_subtype with w4c_bugs9_static. leaves2: same visibility changes in w3c_f.rs. Order: f55aefec, bugs-blocked, bugs-c, bugs-d, bugs-e, hidden.
- chat's untilnext: everything "until your next turn" except PumpUntilYourNextTurn (bugs21) + LeavesBattlefield owner/controller. Decayed as counter: counters3 e3b4f842 (gained_decayed).
- chat: table 5dbf3553, gypick 785ad3a9, gyback 01b73bfc (Auramancer row at the end of three asset files), becomes2 142a3d91. nygaard: entryhold (tomorrow's head). Nezumi Graverobber: free, needs flip cards.
- chat castx a5e55c21 (copies keep X/kicks/evoked/prowl/offspring): with bugs3 a196dc68 take bugs3's condition_holds lines. bugs21 34b466e1. cmdr2 6b800cde contains tokens 141fd497. chat scope ce517340 fixes Boneclub Berserker, Rat Colony, Persistent Marshstalker, Minn's Illusion; lane type's COUNT_THEMSELVES overlaps.
- counters3 31401f01 with doublers: counters3's w4c_doublers_cost_puts(by,x,n) wins; scales meets it in enter_plus_counters.
- DOUBLE TOKENS, one copy goes at the merge: marit_lage (counters3's goes, tokens' stays); wall_0_4_white_defender_flying (fight2's goes, tokens' stays); treefolk_x_green (eachpick + counters3, renamed from treefolk_x_x_green: one goes); wraith_3_3_black_menace is in a3fa55aa. assassin_1_1_black_lose: crashes at 4 seats in tokens 141fd497; Vraska (delay2) needs it, so the repaired one from tokens3 wins, NOT the removal in b4e7f9a5.
- counters3 + chat becomes2: is_decayed keeps both parts, ControlNoCreatureWithDecayed = counters3's. chat counters 1b97d431: rows for Haruspex, Broodlord at the end of three asset files.
- bugs2b (being written, from 4c6be501): a clone can't copy a card returning with it in the same spell. trialbugs 4ec81221 has it. scales2: Grave Endeavor and Terrasymbiosis needed hand fixes after a clean git merge with a3fa55aa. gaps3 bc79a289 contains exilecast dbedab7a, foretell f0b26f09, castcost 0e00778c.
- Rod of Absorption: free, waits for exilecast, zonecast2, casttrig.
- type f5f2742b/type2 8db8e04d + chat scope ce517340: keep both functions, one list (scope's LEFT_OUT, COUNT_THEMSELVES goes); in w4c_scope_base_pt's `set` add || (self.w4ty.on && self.w4ty_base(id).is_some()) + test Kudo + Marshstalker.
- gaps4 f8298a8c after eachpick 1590f377 and bugs9. delay2 acc58857 contains tokenstack 1fab2db2, tokens 141fd497, p11b 204f8533, p1 72ebb7f5.
- "modified" (lph_is_modified, lppd_modified): chat session has it as its own lane; has_counter stays. chat costs2 7da73c32 (Korozda, Taigam wait for actcost2; Fireball for addcost strive), prevent2 f0d3b7b2.
- bugs26 6aa693e3 (abilities as targets, on lane P's record); bugs29 = ward etc., being written on it. ox_2_4_white from tok5-w3, demon_x_black_flying from eachpick: no copies.
- REPLACES the castx/bugs3 note above: castx2 5846eac6. Aim: one chain w4bugs16_condition_still_holds -> w4bugs3_condition_holds + chat's copied-spell cases. If chat keeps its own: keep castx_condition_holds at the three places in game.rs, drop its XAtLeast line, its last line calls w4bugs3_condition_holds(ability, item). Gatekeeper and Bushwhacker tests must pass.
- chat: scope2 b2428f7f (contains ce517340), trig3 488f3e1f, extort = chat's lane.
- TRIGGER NUMBERS clash silently: see TRIGGER_BASES.md.
- chat turnorder 7cb347b4 vs trialbugs 4ec81221: Wave of Vitriol keeps w4cb10_sacrifice_all AND self.apnap(); Winds of Abandon keeps ours with .apnap_opponents(item.controller); Danse Macabre ours, but counts 0..self.n_players() as u8; w4b5_apnap_opponents = apnap_opponents, one goes. toplib 14df861f contains looks2 12691894 (row Technomancer). attack2 104a3ac2.
- legend 932cea43 on bugs18: costrep moves !w4c_costrep_no_legend_rule(id) into w4legend_applies; legend_rule_losers is gone; same hook place in seats.rs as gaps2 77f44bfd (keep both). gaps2 after bugs18 + castcost. hidden3 52e912b4 = hidden2 045299c0 + bugs16. bugs28 01ebbeb8 on bugs16b: its check stays first in run_effect. bugs2b 54cd3883: w4bugs2_effect_next AFTER bugs8's w4c_bugs8_ask_due block. ones2 0d260177 after control (contains tokenstack). cmdr1 ffe8338b contains tokens, facedown 954ebd20. cmdr3 d4f439de contains doublers, p1, batch. grants3 + bugs19: run ~/bolt-core-w4-grants3-scratch/needs_bugs19.py. w4_c_bugs.rs has lier_gives_a_modal_spell_a_flashback_with_modes twice after merging bugs-lier with bugs-c: one goes.
- castx/castx2 576fadfa + bugs3 + bugs16b: exact steps in ~/bolt-w3-tools-d5d8/MERGE_castx.md (replaces the notes above; W3cBCond::Holds in w3c_b.rs needs a rename git doesn't show; bugs16b's function only in resolve).
- bugs27 f92ada0e on scales2 e0030eaf: with bugs16b DoubleCounters either side; with counters3 keep Optimization Annex lines, player from self.counter_putter(fallback). dmgchange ed757e2d contains bugs16, facedown: with bugs3 keep w4dc_more_votes after a Truth or Consequences vote.
- eachpick 1590f377 CAN'T COMPILE: LaneW4cMass, LaneW4cBatch belong at the end of enum Effect, not W3cKEffect; gaps1 has the fix. gaps7 20254f5b: Archelos asks EntersUntapped itself; bugs16b has the same question (W4Bugs16EntersUntapped): one function at the merge. fromexile 7846646f only (older ones don't compile). p1c 34a830aa after p1.
- finish_cast reads triggers[n] directly: a guard n < triggers.len() comes in bugs34; mutate aa771324 has its own guard from 1<<20: keep one. dmgdies efb5c883. ones2 e2eb8e52 (daybound/nightbound flags). cmdr2 9497f0c1 contains tokens, reduce 362a2b5a. gaps1 2f8e45ff replaces eachpick.
- bugs6b ff50814a contains bugs18, bugs2, mass; on conflict with trialbugs take bugs6b's gone_subs version. gaps3 5b567a74 contains hidden2.
- chat modified 1bd3268f: with or after bugs2. mutate game.rs:20801 keeps its open n >= test on purpose. Blocks: branches core-w4-set1, set2 (nygaard), set3 (mine), ready4 (mine); ready1, ready2, ready3 = chat's pc cards. cmdr4 b35a4ab6 contains castcost, c2 964b8e98.
- bugs29 b1c39fc8 on bugs26: its two lines stay first in ward_check (leaves2's Mariner hook after them). ADDCOST 6a2b2270 FULL OK 16:37 (7834 tests).
- tokens3 b147800f = tokens b4e7f9a5 + 13 tokens + "hit player" fix; defender (f795c227) has the wider fix: after merging it tokens3's lines can go. pay2 d5741e5c after eachpick/gaps1, actcost2, mana, facedown. nygaard's third block: ready5.
- cmdr1 a2ab23a3/c67dd033 with castx2: game.rs one conflict after self.lpjn.not_created = false: keep w4cmdr1_copy_entered AND castx_copy_entered.
- SAME KEY, DIFFERENT DEFINITION: elemental_green_white_your_creatures, sculpture_per_sculpture: tokens3's version wins (cmdr1, cmdr2, delay2 have the old ones); marit_lage: tokens3's. No other double tokens on pushed branches at 16:41 (only treefolk_x_x_green, being renamed).
- bugs27 5251600e with counters3/doublers: d3.rs semesters_end_returns = bugs27's whole; loyalty block keeps extra in (l - fewer + more + extra).
- freecast c7ea86f6: zonecast2, exilecast, hidden, permit keep the front-only fault until each calls w4fc_allow where it sets cast_free. cmdr2 a2f7686d contains bugs8 d808c58f.
- bugs27 541fb33f with counters3/doublers (REPLACES older bugs27 notes): (1) game.rs EnterAsCopy, NO git conflict: delete doublers' block `if self.defs[def].loyalty.is_some() {... counters_placed(by, l); }` after spark_double_exceptions; (2) above it take self.w4c_enter_loyalty(card, l); (3) zones.rs spark_double_exceptions and (4) d3.rs semesters_end_returns = bugs27's; (5) delete w4c_doublers_one_more; (6) counters_placed: keep Optimization Annex lines, player from self.counter_putter(fallback).
- gaps7 ec8e257f contains bugs16b 3f9d85a2 and moves its ask after shock lands/Vesuva: gaps7's version wins. chat: defender fbfdcac9 (compiles), flip f285ceb5, blockedby 48e62e2b, turnorder2 00ff87d6.
- bugs-f eee91054 on bugs-e (a bugs-e test of its own fails on 99dc6626 alone, fixed in 484009429); bugs35 after bugs-f. bugs33 b5e7cef1 after bugs18, legend.
- cmdr3 (local 9487dbef): in spell_cost the block `if let Some(m) = self.w4cmdr3_miracle_cost(c, mode)` must come BEFORE addcost's `cost = self.w4ac_cost(...)`. Molecule Man (ones1): add its grant to w4cmdr3_miracle_modes.
- cmdr1 with permit/zonecast2: both add W3cEWay::free; add `|| w.free` to the last condition in w4cmdr1_ways_with_blitz.
- cond2 with bugs21: DamageOpponentsUpkeepEmblem must call w4c_bugs21_get_emblem. bugs9 with bugs21: "Planet" twice in NONCREATURE_SUBTYPES: remove one. bugs19 with bugs2b/bugs8: see NOTES.md of trialbugs, sections 30-38.
- ones3 3f5b02f4 after control, ones2, facedown, gaps1 (brings eachpick, bugs11, batch, mass, tokens, oneoff2, restrict).
- reduce2 efded636 = reduce 362a2b5a + addcost 6a2b2270. addcost: W4_C_ADDCOST_SCRIPTED is missing from the support list test in bolt-cards/src/lib.rs (~1382).
- fight2 with tokens3: wall_0_4_white_defender_flying in both, same definition: keep ONE list entry, match arm and JSON row (git may keep both silently). bugs28 dab1c12b with gaps7: take gaps7's version. p1: no modal dies trigger on p1's `When` until bugs34 guards the ChooseMode read.
- chat untilnext 9565591d on bugs21.
- ones1 252becae contains bugs23 2492ef1c and tokens 141fd497; bugs-d also changes cast_modes_base/finish_cast (bugs23's are one-word replacements); bugs17b changes the endure code Warden uses.
- counters3 with scales: add When::W4cCounters3(YouPutPlusOnOtherColorless) (Omarthis) to scales' one_or_more list. cmdr2 with chat's drain 8a789197: Ob Nixilis of the Black Oath uses only DrainEachOpponent(1). bugs-g a403b2d1 after bugs-f, before hidden.
- chat: grist d6ede949, ready1 8494fb2d, parked ebda0066, pc13b 2cf24bcc, trig3 36a52b07 and dmgtrig2 a3366e10 (both contain tokens3), fenric bb27774c, prevent2 86a58f03, toplib 70ababfd.
- small with bugs41 c1dc4caa, same line in zone_triggers_once: `self.w4bugs41_works(id)` FIRST, then small's `!(... w4cs_reads_ahead(id))`; in small's w4cs_put_lore, `covered` also needs `!self.lost_abilities(id)`. doublers, then bugs41.
- bugs34 bb5c7092 (on bugs26): needs p1c, not p1; mutate conflicts in finish_cast, see handoff/push3/merge_bugs34.txt. Shared: w4c_bugs34::w4c_bugs34_unlisted(n); trigger numbers 3<<30 .. 1<<32 taken.
- tokens4 2a5215fc = tokens3 b147800f + two core_changed lines.
- freecast c7ea86f6 and permit 5fc0c1b4 ONLY TOGETHER WITH freecast2 f5d2249d (c7ea86f6 changes by accident what the search may imagine above the cap; 68cb3f9f restores it). hidden: no w4fc_allow needed, keep both sides in determinize.
- bugs35 0b3009c9 contains bugs-f; with cmdr4 five places in game.rs: state field/default and `sacrificed` keep both; discard arm: cmdr4's w4ac_takes first, then bugs-f's discard_cards_cost(p,c); finish_cast: keep w4ac_pay, drop cmdr4's later face_down lines.
- entryhold with gaps7: w4g7_effect_done runs after the hold's hook; its shock_pending test goes.
- bugs42 27082652 with ones1: bugs42 wins (`let drew_from_empty = std::mem::take(..)`), drop ones1's `if self.ones1_no_life_loss()` in that loop. With cmdr3: keep both miracle hooks. With bugs-e: keep both branches in spell_cost and both conditions in cast_modes.
- bugs34 wins over w4c_dmgtrig2::unlisted (drop it); then copy5's and attack2's commented tests go live. Order bugs21, untilnext 5117e765, untilnext2.
- targets2 166c1dcd: boar_2_2_green last in GROWN_TOKENS; contains looks2 cd60b753.
- bugs44 02b90386 (on p1c) with bugs34: see handoff/push3/merge_bugs44.txt; keep bugs34's retain between bugs44's two parts; 1<<26 and 1<<29 stay OUT of w4c_bugs34_unlisted. bugs40 7d947e63 on bugs29 (contains bugs26).
- eachpick 900d3acd and dmgchange 5e42d082 replace 1590f377 / ed757e2d (effects back in enum Effect). AFTER EVERY MERGE of effect.rs: enumcheck.py; git likes to put LaneW4c... entries into W3cKEffect.
- bugs46 1ee91c18 on bugs35 e7ea8801: w4b35_affordable takes the permission's number as a third argument. bugs36 on freecast; untilnext changes creature_walker_spell_locked (small conflict); new "can't cast" rules go into W4b36Bans. bugs45 03f4a85d contains freecast2 and bugs35.
- tokens4 981ba0ae contains dmgtrig 5dee27b7 and c2 964b8e98. fill5 fe8ceb40 contains p11, suspend, restrict.
- bugs47 b9244f06 on bugs2b 54cd3883: `w3cf_conniving` now returns a bool (true = wait), callers must follow. bugs12 and bugs2 both fix Alhammarret's Archive with declined dredge (game.rs, t9.rs): keep only bugs2's.
- counters3 240aca74 with counters2 fdddbb37: w4c_counters2.rs:449 (w4c_counters2_put_again) counters3's `(FINALITY..W4C_COUNTERS2_NAMED).contains(&k)` wins; counters2 still has the old line, which clippy refuses.
- COUNTER KINDS: fill9 8e1d24c4 took 100 (a defense counter that isn't on a battle) and 200 and up (given out during a game). Other lanes keep off both.
- freecast2 30336e15 (with a timing fix) replaces f5d2249d. bugs34 a08eb371, bugs19 c509f441, bugs-delve ec1f161d, bugs39 825d4e3c (contains bugs16, 16b, 28, 30), bugs43 6c263658 on bugs34 (note for bugs40 in handoff/push3/merge_bugs43.txt).
- castx a5e55c21 fixes X = 0 for "enters" abilities whose permanent has left. castx's merge steps were read against bugs3 33bd7a1f; bugs3 will change (6 tests failed).
- TRAP, git shows no conflict: control (also in ones2, ones3, ones4) with bugs-blocked 3f63843d: `w4c_control_out_of_combat` (w4c_control.rs, about line 360) needs `c.w4bugs_removed(x);` BEFORE `c.blocks.retain(...)`. (chat, 17:25)
- asl 155070b7 can't compile (its merge moved 19 `When` and 2 `StaticCondition` entries into asl's own enums); take 5d87d728 or newer. Repaired in ready2 0ef9036d, last6 cbd0edf7.
- MERGE CHECKER over all merges of a lane: `python3 -I ~/bolt-w3-tools-d5d8/enumcheck.py LANE|HEAD` inside a worktree (enums, structs, match arms).
- cmdr3 5954a674: in `spell_cost` the `w4cmdr3_miracle_cost` block must come BEFORE addcost's `w4ac_cost`. ones1's Molecule Man must be added to `w4cmdr3_miracle_modes`.
- type3 contains counters2 and cycle. fill6 d6fb7acb is on ready4 94470d27 with mana; it contains ready4's enum repair itself.
- bugs40 daec6bb4: when merged with bugs43, keep `self.w4cb40.placed = Some(i);` directly before Grip of Chaos's `ward_check(&changed)`.
- Star Trek decks: merge order in precon/trek_merge.md (on the desktop).

# Numbers for kept or own triggers (StackKind::Trigger(n), n is usize), one block [base, end) per lane
Take the next free block HERE before you use one. ALWAYS test the closed range (`(BASE..END).contains(&n)`) or `==`, NEVER only `n >= BASE`: that also catches every higher block.
| base | end (not included) | lane | owner |
|---|---|---|---|
| 1<<20 | 1<<24 | mutate (closed range from aa771324) | nygaard |
| 1<<24 | 1<<25 | LIVE lp_p.rs | |
| 1<<25 | 1<<26 | LIVE w3c_f.rs | |
| 1<<26 | 1<<27 | p1 (closed range from core-w4-p1c 34a830aa) | desktop 1 |
| 1<<27 | 1<<28 | trig3 BOUNTY | chat |
| 1<<28 | 1<<29 | trig3 DOOM | chat |
| 1<<29 | 1<<30 | dmgdies (test the range) | nygaard |
| 1<<30 | 1<<31 | copy2 to copy5 | chat |
| 1<<31 | (1<<31)+1 | dmgtrig2 REBUKE: exactly one number, tested with == | chat |
| (1<<31)+1 | (1<<31)+2 | attack2 JACE: exactly one number, tested with == | chat |
| (1<<31)+2 | 3<<30 | FREE for single numbers | |
| 3<<30 | 1<<32 | bugs34 (emblems made by copies, closed range) | desktop 1 |
| 1<<32 | | FREE for blocks; first check that nothing casts the number to u32 | |

## Never into a u8 (nygaard's check, 12-23 17:00)
A lane's own trigger numbers must NEVER be passed to a field or effect that holds a trigger number as a u8: it would be cut off without a warning. These exist: `ParagonMark.trigger: u8` (game/gr_pd.rs), FaramirChoose, ZenosChoose, AfterlifeYourCreaturesEot, ExtraTurnThenLose, PumpPerDiscardDrawOnHit, MayDiscardReflexive, and Valgavoth's life-loss field. Today they only get the number of a trigger on the same card. mutate's Serra Paragon case is a listed limit.
