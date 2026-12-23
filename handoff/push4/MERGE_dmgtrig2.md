# dmgtrig2: merge notes

From reading and trial merges; nothing here was compiled.

**With lastknown (e04c34cc):** nothing to rewrite. Conflicts in `bolt-cards/src/lib.rs` and `game.rs`.
- `move_to` in game.rs: keep `w4c_dmgtrig_leaving` and `w4c_dmgtrig2_leaving`; drop the `w4c_dmgmod_leaving` block (lastknown removed that function, `w4lk_leaving` does its work).
- Everywhere else keep both sides, each `if` with its own closing brace.
- `w4c_dmgtrig_deal_as` (w4c_dmgtrig.rs) gains lifelink's life only if `deal_damage` hasn't, so it isn't paid twice.
- The Red Terror reads its source through `w4c_dmgtrig_source` (w4c_dmgmod.rs), which then reads lastknown's memory by itself.

Tests that show a wrong merge: `a_creature_that_left_deals_its_last_power_for_its_last_controller` (unit test in w4c_dmgtrig.rs), `the_red_terror_asks_who_controlled_a_source_that_left`.
