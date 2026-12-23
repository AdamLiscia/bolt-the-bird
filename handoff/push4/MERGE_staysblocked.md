# Merge notes, lane staysblocked (on core-w4-bugs-blocked 3f63843d)

Two calls on `Combat` for whatever removes `x` from combat, before its `blocks` entries go:
`w4bugs_removed(x)` (what `x` blocked stays blocked, CR 509.1h) and `w4sb_not_attacked(x)` (what attacks `x`, a
planeswalker or battle, attacks nothing, CR 506.4c).

1. **control** (254e18dc; also in ones2, ones3, ones4), `w4c_control_out_of_combat`: add both calls just before
   `c.blocks.retain(..)`. Git shows no conflict here, and without the first one the old mistake is back.
2. **count4** (Observed Stasis), `w4c_count4_leaves_combat`: the placeholder object goes. Remove `blocking`, `nobody`
   and the loop that swaps the blocker; call both, then `c.blocks.retain(|b| b.0 != id && b.1 != id)`. The `src`
   argument is then unused.
3. **last2** (Inkfathom Witch), `last2_unblocked`: nothing to change, it asks `is_blocked`.
4. **type, last2** (Minimus Containment, In Too Deep and others that change types): `w4sb_leave_combat` asks
   `types_of`. In the loop of `state_based_actions` it goes after `w4ty_tick`, which works those types out.
