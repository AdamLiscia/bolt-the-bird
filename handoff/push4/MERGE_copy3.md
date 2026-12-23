# Merge notes, lane copy3

1. **Contains core-w4-copy2 and core-w4-bugs21 (34b466e1).** The only conflict with bugs21 was in game/seats.rs: both
   lines stay. The source of an emblem's trigger in `w4copy3_emblems` is `w4c_bugs21_emblem`.
2. **entercopy** (8d7dab20): both lanes change `Decision::EnterAsCopy` in game.rs and `w3cc_entered` in game/w3c_c.rs.
   Take entercopy's side in both and drop copy3's `let before` and `w4copy3_entered` there. Put one call at the end of
   `w4c_entercopy_own_triggers`, after `entering_triggers_again`:

       if self.w4copy3.on {
           self.w4copy3_entered(before, card); // Aboleth Spawn (game/w4c_copy3.rs)
       }

   In `zone_triggers`, copy3's older call goes after the call of `entering_triggers_again`, not into that function.
3. **bugs34**: `w4c_bugs21_get_emblem` is changed here (emblems from copied planeswalkers). At its two callers keep
   `let kind = self.w4cb34_emblem(kind, src);` before it, as in TRIAL_MERGE item 11.
