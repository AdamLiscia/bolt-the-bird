# Merge notes, lane consult

1. **A merged test was changed:** `demonic_consultation_exiles_six_then_digs_to_the_named_card` in
   engine/bolt-cards/tests/pg_d2.rs, in a commit of its own. It answered with the real library card's id, which is
   the leak being fixed. It now picks the offered object named Sol Ring; every assertion is as it was.
2. **toplib:** its Predict has the same fix with its own stand-ins (`w4c_toplib_stand_ins`). No shared code and no
   conflict in meaning; keep both. Both add fields to `Game`.
3. **`cast_mana_cost` and Adventure halves:** nothing here, **bugs58** cccd7972 covers it for every caller
   (`w4b36_cost`), Vial Smasher and Talion included.
4. **toplib with bugs58:** both rewrite the bodies of `grpd_spell_mv` (gr_pd.rs) and `w3cg_spell_mv` (w3c_g.rs).
   Take bugs58's. toplib's `w4c_toplib_spell_mv` can then be `self.w4b58_spell_mv(c)`.
