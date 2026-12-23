# Merge notes, lane want5 (on a3fa55aa)

1. **Storied** is built once, in game/w4c_want5.rs: `CardDef::mana_ext.w4c_want5.storied`, `Game::has_enduring_story(p)`
   and `StaticCondition::W4cWant5Story`. Other storied cards can use these.
2. **Hone counters** are an Equipment's `kind_counters` when its card sets `mana_ext.w4c_want5.hone`.
3. **Lanes that change `declare_attacker`, `attack_tax`, `zone_triggers` or `lose_life`**: keep this lane's one
   added block in each; they don't depend on their neighbours, except that `w4cw5_token_created` stays before
   Jinnie Fay's hold and `w4cw5_entered` stays before `suppress_zone_triggers`.
4. No live card changes.
