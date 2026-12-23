# Merge notes, lane want5 (on a3fa55aa)

1. **Storied** is built once, in game/w4c_want5.rs: `CardDef::mana_ext.w4c_want5.storied`, `Game::has_enduring_story(p)`
   and `StaticCondition::W4cWant5Story`. Other storied cards can use these.
2. **Hone counters** are an Equipment's `kind_counters` when its card sets `mana_ext.w4c_want5.hone`.
3. **Lanes that change `declare_attacker`, `attack_tax`, `zone_triggers` or `lose_life`**: keep this lane's one
   added block in each; they don't depend on their neighbours, except that `w4cw5_token_created` stays before
   Jinnie Fay's hold and `w4cw5_entered` stays before `suppress_zone_triggers`.
4. No live card changes through this lane's own code. Lane bugs67 (56bd2f87) is merged in, for Sting's hone counters
   (CR 122.2); what it changes is in handoff/push3/core_changed_bugs67.txt.
5. **assets/CMD_oracle_ext.json**: the rows of Fíli and Kíli, Joyous; Thorin, King of Durin's Folk; Bilbo, Fellow
   Conspirator and Ori, Plate Stacker are also in core-w4-tokens and core-w4-tokens3, with the same content. Keep ONE row
   of each; "keep both" would put the card in the pool twice.
6. **`create_token`** has three added blocks (`w4cw5.event`): at its start, before the "those tokens plus" cards, at its
   end. In `zone_triggers`, `w4cw5_note_once(before)` stays right after `suppress_zone_triggers`.
7. After bugs76 (f8f14032), Dáin's Axe (`AttachCreatedTo`) should use its `lpf_attach_if_able`.
8. **Known limits, for f3**: the player isn't asked for the order of token replacements (CR 616.1). The engine takes
   Peregrin Took, Bilbo, Xorn, Academy Manufactor, doublers, Chatterfang. A Clue or Treasure with Academy Manufactor and no
   Peregrin Took goes Manufactor, Bilbo, Xorn. A Food that `create_token` doesn't make (a copy of a Food) gets its Treasure,
   but Xorn, Academy Manufactor and Chatterfang don't see that Treasure.
