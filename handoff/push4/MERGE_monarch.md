# Merge notes, lane monarch

1. **attack2** (Xantcha, Blazing Archon) adds to the same places in `multi_attack_actions`, `w3cf_encore_attacks` and the
   `Action::Attack` check: keep both. Its arm of that check comes before this lane's, and only ever says no.
2. **game.rs**: the doubling of entering triggers at the end of `zone_triggers` is now `entering_triggers_again`, so
   that a permanent that enters as a copy can use it. A lane that changed the doublers changes them there.
3. Known limits: see the header of `game/w4c_monarch.rs`. The monarchy passes at once in combat, without a trigger on the
   stack (CR 726.2), as before this lane.
4. Older than this lane, not changed: the own "when this enters" triggers of a permanent that enters as a copy aren't
   doubled (Panharmonicon) or stopped (Torpor Orb) when it is asked about after it entered: `w3cc_entered` when it wasn't
   cast, and the `Decision::EnterAsCopy` branch in game.rs (Phantasmal Image, Naga Fleshcrafter and the like) always.
