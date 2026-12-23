# Merge notes, lane becomes2

1. **staysblocked** (da0ec7bf): its `w4sb_leave_combat` covers Swift Reconfiguration in general, but
   `w4c_becomes2_tick` runs before it. After the merge delete the tick's whole combat part (from `let hosts`), the
   field `Combat::w4c_becomes2_left` with its uses in game.rs, and `w4c_becomes2_left_combat`. If the tick's part
   stays, it must call `c.w4bugs_removed(x)` for each host before it changes `c.blocks`.
   Test: `swift_reconfiguration_on_a_blocker_keeps_the_attacker_blocked`.
2. **become**: both lanes add a filter to `Combat::blockers_of`, a check at the start of `deals_damage_now` and a
   field to `Combat`. Keep both (or neither, with staysblocked).
3. **toplib**: both add a "printed `*`" flag in bolt-cards/src/lib.rs before `let mut claimed`, each with its own
   `let star`. Keep both flags; one `let star` is enough.
