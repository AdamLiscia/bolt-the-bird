# Merge notes, lane become

1. **staysblocked** (da0ec7bf): `w4sb_leave_combat` covers what `W4cBecomeEffect::SourceIsntACreature` does to combat.
   After the merge its whole `if let Some(c) = self.combat.as_mut()` block can go, with `Combat::w4c_become_left`, its
   uses in game.rs and `w4c_become_left_combat`. Both also work together.
2. **becomes2**: both lanes add a filter to `Combat::blockers_of`, a check at the start of `deals_damage_now` and a
   field to `Combat`. Keep both (or neither, with staysblocked).
3. New question `Decision::LaneW4cBecome` (`Yes`: Weeping Angel's effect, `No`: the other one). The screen needs a
   text for it, naming `angel` and `creature`.
