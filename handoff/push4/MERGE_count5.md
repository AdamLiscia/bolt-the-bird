# Merge notes, lanes count2, count4 and count5 (this branch contains all three)

1. **entercopy, copy3**: in game.rs' `Decision::EnterAsCopy` branch keep, beside their side, the calls of
   `w4c_count5_enters_with` (Gyrus; before the triggers) and `w4c_count4_entered_as` (Hobgoblin Bandit Lord; just before
   the copy's own triggers), and the latter in `w3cc_entered` (game/w3c_c.rs) too.
2. **staysblocked** and lane bugs: `combat_damage` has their two lines (`is_blocking(b)`, `attackers.contains(&a)`)
   word for word. For Observed Stasis see point 2 of MERGE_staysblocked.md.
