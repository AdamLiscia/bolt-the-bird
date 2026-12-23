# Star Trek decks: merge order for f3 (lane trek, 12-23 17:24)
Read from the pushed branches with git only. Nothing here was compiled by me except lane trek, unless a line says so.
Base: live a3fa55aa = a3fa55aa606b460fc1d5dfadba0cf0f0e6e9c89b. Tips move: check with `git ls-remote` before you take one.
The order is my proposal: cheap steps first, then the one that brings most cards. Steps without a named prerequisite can change places.
"Inside" = the branch already contains it, so it needs no merge of its own; it does say what must be right first.

Not live now: Federation Fleet 14, Klingon Fury 24, Landing Party 18, We Are the Borg 23 (different cards).

## Before everything
- tokenstack `1fab2db2e31e24d922d560e6e653022fa9cff5ae` (COMPILES, light 16:25)
- bugs20 `3f80856775e95db6533a503bd193ac6433496b7f` before later2

## Order
### 1. lane-w4-u16
`d2b4264ed4311de1ebb7e0d7bcd97f5f73841323`
- Needs first: nothing
- Script files only; merges into trek4 without a text conflict.
- Co-Option Adjutant (We Are the Borg)
- Not live after this step: Federation Fleet 14, Klingon Fury 24, Landing Party 18, We Are the Borg 22

### 2. lane-w4-pc9
`46eda18165158eab2e7d1fcae6bc00e9e0ae98d3`
- Needs first: nothing
- Script files only (13 new cards). Conflicts only in the lists: CMD_oracle_ext.json, lib.rs, scripts.rs.
- Tuvok, Chief Tactical Officer (Federation Fleet)
- Gnarling Targ (Klingon Fury)
- Grilka, Widowed Warrior (Klingon Fury)
- Own the Day (Klingon Fury)
- Sins of the Father (Klingon Fury)
- Join the Collective (We Are the Borg)
- Collective Override (We Are the Borg)
- Not live after this step: Federation Fleet 13, Klingon Fury 20, Landing Party 18, We Are the Borg 20

### 3. core-w3-v
`d47fa6c0a0e8c6569e400ebd5391da94942b2aa7`
- Needs first: nothing; merge-base with a3fa55aa is core-w3-a fbd9349d, which is live
- Push 3 lane, 17 cards, older base: also conflicts in game/s13.rs.
- Chief Montgomery Scott (Landing Party)
- Lt. Arex, Ever-Adapting (Landing Party)
- Not live after this step: Federation Fleet 13, Klingon Fury 20, Landing Party 16, We Are the Borg 20

### 4. core-w4-addcost
`6a2b22705c82495e0234f6f1b037e6686db1aef6`
- Needs first: nothing
- FULL OK 16:37 (7834 tests) according to MERGE_PAIRS. W4_C_ADDCOST_SCRIPTED is missing from the support list test in bolt-cards/src/lib.rs.
- Rite of Oblivion (Klingon Fury)
- Not live after this step: Federation Fleet 13, Klingon Fury 19, Landing Party 16, We Are the Borg 20

### 5. core-w4-trek4
`62f3005d38ce019ce34a301fe981855bb2c22339`
- Needs first: tokenstack first (MERGE_PAIRS says it is the first of all). Inside already: restrict, tokens, mass, batch, oneoff2, bugs11, eachpick (old hash 1590f377, repaired by gaps1), gaps1, replace, freecast WITH freecast2, trek, trek2, trek3
- The biggest step for the four decks. bugs12 <-> replace meet in six places (MERGE_PAIRS). mass before bugs2 before bugs18. The first compile of trek ran today: it builds, one core test had a wrong setup (fixed in trek 32ef76f7, inside trek4). trek4 itself has not been compiled. freecast2 is inside at 30336e15, with the Hedonist's Trove timing fix. NEVER take freecast c7ea86f6 without it.
- Ambassador K'Ehleyr (Federation Fleet, Klingon Fury) [from trek]
- Guinan, Ancient Advisor (Federation Fleet) [from trek]
- Spot, Felis catus (Federation Fleet) [from trek]
- Kes, Evolving Telepath (Federation Fleet) [from trek]
- Seven of Nine, Tertiary Adjunct (Federation Fleet, We Are the Borg) [from trek]
- B'Elanna Torres, Scrapper (Federation Fleet) [from trek]
- Unification (Federation Fleet) [from trek]
- U.S.S. Stargazer, Here and There (Federation Fleet) [from trek3]
- Worf, Defiant Commander (Klingon Fury) [from gaps1]
- Kor, Cause of Vengeance (Klingon Fury) [from trek]
- Martok, Hero of the Empire (Klingon Fury) [from trek]
- The Beacon of Kahless (Klingon Fury) [from trek]
- Galvanizing Tenor (Klingon Fury) [from trek2]
- Kang, Suspicious Captain (Klingon Fury) [from trek]
- Koloth, Tribble Hunter (Klingon Fury) [from trek]
- The Sword of Kahless (Klingon Fury) [from trek]
- Concerted Effort (Klingon Fury) [from trek]
- Pest Control (Klingon Fury) [from mass]
- Commander Spock (Landing Party) [from gaps1]
- Captain Kirk, Boldly Going (Landing Party) [from trek]
- Colossal Clone Master (Landing Party) [from trek]
- Lieutenant Nyota Uhura (Landing Party)
- Pavel Chekov, First Posting (Landing Party)
- T'Pring, Never Parted (Landing Party) [from trek]
- Command Chair (Landing Party) [from trek]
- The Guardian of Forever (Landing Party) [from trek]
- Starfleet Communicator (Landing Party) [from trek]
- U.S.S. Defiant, Mirror Migrant (Landing Party) [from trek]
- U.S.S. Farragut, Bold Explorer (Landing Party) [from trek]
- The Borg Queen (We Are the Borg) [from gaps1]
- Borg Incursion (We Are the Borg) [from trek]
- Supplementation Node (We Are the Borg) [from trek]
- Ambulatory Reactor (We Are the Borg)
- Gift of Perfection (We Are the Borg) [from trek3]
- Transwarp Hub (We Are the Borg) [from trek]
- Deliver from Chaos (We Are the Borg) [from trek]
- Queen's Diamond (We Are the Borg) [from trek]
- Conquest Mission (We Are the Borg) [from trek]
- Thirst for Knowledge (We Are the Borg) [from trek]
- Not live after this step: Federation Fleet 5, Klingon Fury 8, Landing Party 5, We Are the Borg 9

### 6. core-w4-atktrig
`2c320c3433e46f404370e14cf40a72da64e6b390`
- Needs first: nothing
- Take this tip BEFORE later2 and last3: both contain the older 83abc8d2, so this one brings two more commits.
- Janice Rand, Essential Aide (Landing Party)
- Not live after this step: Federation Fleet 5, Klingon Fury 8, Landing Party 4, We Are the Borg 9

### 7. core-w4-delay
`7daad5dbe3e0daad211f4462562b4548120bb309`
- Needs first: nothing
- COMPILES (light 16:29).
- Right of Vengeance (Klingon Fury)
- Not live after this step: Federation Fleet 5, Klingon Fury 7, Landing Party 4, We Are the Borg 9

### 8. core-w4-later2
`26eb6d06f3585fcb1a9ccdb84b740b06ecd0af7d`
- Needs first: delay, targets, bugs10 + bugs10-next (all inside), atktrig (older hash inside), bugs20 3f808567 before it (it contains the older dfc3cbd4)
- Conflicts with trek4 also in lp_pb.rs.
- Rite of Ascension (Klingon Fury)
- Not live after this step: Federation Fleet 5, Klingon Fury 6, Landing Party 4, We Are the Borg 9

### 9. core-w4-last3
`6137d5dfc714c6c461ef7405f0cca8eeed34109a`
- Needs first: p1, p2, become (inside); p2b and atktrig (older hashes inside); type before p2 (MERGE_PAIRS)
- Also conflicts in game/restricted_mana.rs with trek4.
- Glory to the Empire! (Klingon Fury)
- Not live after this step: Federation Fleet 5, Klingon Fury 5, Landing Party 4, We Are the Borg 9

### 10. core-w4-ones4
`808ada7edafc5501381cd34ba84fda5029e57a9c`
- Needs first: tokenstack, control, ones2, ones3, gaps1, restrict2, p11, tokens3, type2 (all inside), facedown (older hash inside); bugs before control (MERGE_PAIRS)
- Take ones4, not ones2 or ones3: The Best of Both Worlds is only in ones4 (new at 17:03, WIP), Assimilate the Wounded is in ones3 and ones4, Curzon Dax already in ones2. If ones4 is not ready, ones3 91da0503870fcbdf835e91d0aab36dd35316df62 gives the other two.
- Curzon Dax, Bound by Blood (Klingon Fury)
- Assimilate the Wounded (We Are the Borg)
- The Best of Both Worlds (We Are the Borg)
- Not live after this step: Federation Fleet 5, Klingon Fury 4, Landing Party 4, We Are the Borg 7

### 11. core-w4-actcost2
`4a75d8c022985f07e16422cb45ca2ddd64c6c370`
- Needs first: actcost (inside)
- Contained in ready4: if ready4 is taken, this step is free.
- Ensign Harry Kim, Operations (Federation Fleet)
- Reclamation Specialist (We Are the Borg)
- Not live after this step: Federation Fleet 4, Klingon Fury 4, Landing Party 4, We Are the Borg 6

### 12. core-w4-scope
`ce517340016fa559e897e0fec3a2eb6072c8ea33`
- Needs first: p5 (inside)
- type/type2 (inside ones4) <-> scope: keep both functions, one list (scope LEFT_OUT), see MERGE_PAIRS.
- On the Shoulders of Giants (Federation Fleet)
- One, Borg Evolved (We Are the Borg)
- Not live after this step: Federation Fleet 3, Klingon Fury 4, Landing Party 4, We Are the Borg 5

### 13. core-w4-ready4
`693ea9ebea29d985066d22d818f4f5fefa6077d5`
- Needs first: actcost2, addcost, p2, p5, p11, p11b, c2, tokens3, dmgmod, dmgtrig, prevent, hidden, fromexile, batch, restrict, bugs, bugs-final (all inside); restrict2 (part inside)
- Brings by far the most other lanes for ONE card. Conflicts with trek4 in ten files.
- Locutus of Borg (We Are the Borg)
- Not live after this step: Federation Fleet 3, Klingon Fury 4, Landing Party 4, We Are the Borg 4

### 14. core-w4-counters2
`fdddbb376b16d82ddd870853d57725604f647c1f`
- Needs first: nothing (H is live)
- counters3 (contains this lane) failed clippy in light at 17:09 in w4c_counters2.rs (manual Range::contains, line 449); the same line is in this tip (447), so expect the same fault here. bugs27 with counters3: keep the Optimization Annex lines.
- Optimization Annex (We Are the Borg)
- Not live after this step: Federation Fleet 3, Klingon Fury 4, Landing Party 4, We Are the Borg 3

### 15. core-w4-becomes2
`142a3d9123af9ae3beeb3e37be0c2947cd0809c2`
- Needs first: nothing
- One commit. With counters3: is_decayed keeps both parts.
- Assimilation Assessor (We Are the Borg)
- Not live after this step: Federation Fleet 3, Klingon Fury 4, Landing Party 4, We Are the Borg 2

### 16. core-w4-copy2
`f25d9fca8499daa164609807d1c9f945bea21375`
- Needs first: c2 (older hash 4aec5f1f inside, tip 964b8e98 is one commit on)
- copy3 contains copy2 and moves its trigger numbers to 1<<30, away from p1. copy2 alone starts at 1<<26, the same as p1, and last3 (step 9) brings p1: so take copy3 1675feac707d9626f24648ae47704caf168c3d40 here instead.
- Hugh, First of Many (We Are the Borg)
- Not live after this step: Federation Fleet 3, Klingon Fury 4, Landing Party 4, We Are the Borg 1

### 17. core-w4-enters2
`8ae8542ca763ca6fb070ba68bd5b1aa66fc15cb8`
- Needs first: enters (inside)
- Tip is a WIP commit.
- Jean-Luc Picard, Luminary (Federation Fleet)
- Not live after this step: Federation Fleet 2, Klingon Fury 4, Landing Party 4, We Are the Borg 1

### 18. core-w4-zonecast2
`f9e972434473ebb06b609c6c671b8ae7432190f4`
- Needs first: freecast + freecast2 (come with trek4)
- Needs a new line: w4zc2_open (game/w4c_zonecast2.rs, at `cast_free = true`) must call w4fc_allow for the card, or a free cast offers only the front face. Nobody has written it as far as I see (permit has the same place without it). MERGE_PAIRS also names casting as a prerequisite; the branch has no use of it that I found.
- Cmdr. Troi, Outgoing Empath (Federation Fleet)
- Not live after this step: Federation Fleet 1, Klingon Fury 4, Landing Party 4, We Are the Borg 1

### 19. core-w4-gypick
`785ad3a94e2540abe8904e7d8ac245f336c6735d`
- Needs first: nothing
- One commit.
- The Promise of Kahless (Klingon Fury)
- Not live after this step: Federation Fleet 1, Klingon Fury 3, Landing Party 4, We Are the Borg 1

### 20. core-w4-mana
`3530073e68fe90dbdd1970b35178a25706ed7a67`
- Needs first: nothing
- The tip moved at 17:01; MERGE_PAIRS still names 2ccb7474.
- Qo'noS Quartermaster (Klingon Fury)
- Not live after this step: Federation Fleet 1, Klingon Fury 2, Landing Party 4, We Are the Borg 1

### 21. core-w4-group
`a7733135851495fd566e6e803ded40d79b5a47a0`
- Needs first: ctype by MERGE_PAIRS, but it is NOT inside and nothing in the branch shows the need
- With dmgchange also seats.rs.
- S.S. Botany Bay (Landing Party)
- Not live after this step: Federation Fleet 1, Klingon Fury 2, Landing Party 3, We Are the Borg 1

### 22. core-w4-set2
`36b065cb3d731dce3f9a170223e208bccc19486f`
- Needs first: p4, p910 (inside)
- Sam Kirk, Xenoanthropologist (Landing Party)
- McCoy, Not a Bricklayer (Landing Party)
- Not live after this step: Federation Fleet 1, Klingon Fury 2, Landing Party 1, We Are the Borg 1

### 23. core-w4-dmgchange
`5e42d08232db7f29f9691989d7e2b47c0fd807db`
- Needs first: tokens, targets, ctype, dmgmod, bugs16 (inside); p3, prevent, prevent2, facedown (older hashes inside)
- 5e42d082 replaces ed757e2d. With bugs3 keep w4dc_more_votes.
- Merciful Mandate (Klingon Fury, Landing Party)
- Not live after this step: Federation Fleet 1, Klingon Fury 1, Landing Party 0, We Are the Borg 1

### 24. core-w4-fill5
`fe8ceb400a01a0e57c5e497c23551e2108850d12`
- Needs first: p11, restrict, suspend (inside); casting (older hash inside)
- Both open cards are written here. fill5b ec29f80e is a newer branch with the same two cards and more bug lanes (bugs6, bugs12, bugs17b).
- Chronomantic Escape (Federation Fleet)
- Valorous Stance (Klingon Fury)
- Not live after this step: Federation Fleet 0, Klingon Fury 0, Landing Party 0, We Are the Borg 1

## Still open: no script in any pushed w3/w4 branch
- Extraction Integrant (We Are the Borg): claimed by scope 14:54. Parked note: a trigger once for each creature blocking this creature, granted to your artifact creatures (p2 grants plus a hook as blockers are declared). ready4 and last3 have the grants.

## Hashes of what is inside trek4
- restrict `48816ce9cdd535422784316549d02fea35ba64b0`
- tokens `141fd4979921e9e3af230ee20245995ab2ad516f` (the branch is 3 commit(s) further: `b4e7f9a5b9e476772c7d036125f96f64bfe584fe`)
- mass `91601e64fc13029b37d4d32e16fb84f42fe30e60`
- batch `9e4392ea292c874f10324feee626591e1545f488`
- oneoff2 `ccb2f051875280b43655e9bb8edb7ca8a6e272f5`
- bugs11 `870e04576ffcce26355b71e5313a6fb909846ae4`
- gaps1 `2f8e45ffec1b33f9768aa3a9aa751d99577a01e6`
- replace `bc660d8304c504b81775f7392edbba1529c276b7`
- freecast `c7ea86f64eaa3066eebe3c34160bfdb6c93c9299`
- freecast2 `30336e150e4493477a914ff38c619e5ae0646f9f`
- trek `32ef76f78f262966451f6e7ae7bf84bbd77ef485`
- trek2 `82ec65fa74a42a65d51c8259820a049e43938dcf`
- trek3 `370aa595b4103b19185eb0c4c9aa8f4b60a21677`

## Conflicts to expect (git merge-tree, two branches at a time, tips above)
- Nearly every pair of core lanes conflicts in game.rs, effect.rs, card.rs, lib.rs and scripts.rs: both sides add lines. I tested pairs, not the whole chain.
- The token list (GROWN_TOKENS) and the token rows in CMD_oracle_ext.json must keep the same order. trek4, ones4, ready4 and dmgchange all carry the tokens lane.
- No card is scripted in two different files among these branches (checked by script).
- After every merge of effect.rs: enumcheck. No LaneW4c effect stands in the wrong enum in these tips now.
