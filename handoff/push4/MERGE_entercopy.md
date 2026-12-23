# Merge notes, lane entercopy

1. **Contains core-w4-monarch daa4befb** (and with it core-w4-delay): it uses `entering_triggers_again` and stands before
   the two calls of `w4c_monarch_entered_as_copy`. The order matters: own triggers first, then monarch's look again.
2. **copy3** (Aboleth Spawn, `w4copy3_entered`; review of copy3, fault 1). Both lanes change the same two places: the
   `Decision::EnterAsCopy` branch in game.rs and `w3cc_entered` in game/w3c_c.rs. Here both loops that push the copy's own
   triggers are gone; `w4c_entercopy_own_triggers` (game/w4c_entercopy.rs) does it for both. When they meet:
   - Take this lane's side in both places, and drop copy3's calls there and any `before` it added for them.
   - Put one call at the end of `w4c_entercopy_own_triggers`, after `entering_triggers_again`:

         if self.w4copy3.on {
             self.w4copy3_entered(before, card); // Aboleth Spawn (game/w4c_copy3.rs)
         }

     After the doubling, as in `zone_triggers`: a trigger that Panharmonicon adds counts too, one that Torpor Orb
     stopped doesn't.
   - In `zone_triggers`, copy3's own call stands after the doubling loop. That loop is now `entering_triggers_again`: the
     call goes after that one's call in `zone_triggers`, not into the function, or it would run twice for copies.
   - Aboleth Spawn's own tests with a clone should then be run with a Panharmonicon as well.
