# Merge notes, lane staysblocked (on core-w4-bugs-blocked 3f63843d)

Two calls on `Combat` for whatever removes `x` from combat, before its `blocks` entries go:
`w4bugs_removed(x)` (what `x` blocked stays blocked, CR 509.1h) and `w4sb_not_attacked(x)` (what attacks `x`, a
planeswalker or battle, attacks nothing, CR 506.4c).

`Combat::not_attacked` holds the attacks that are over, as pairs (attacker, planeswalker or battle), not the
planeswalker: what attacks it later in the same combat does attack it. New code that says what an attacker attacks
calls `Combat::w4sb_attacks_anew(a)` first and then adds to `at_planeswalker`; `put_onto_battlefield_attacking` does it.

1. **control** (254e18dc; also in ones2, ones3, ones4), `w4c_control_out_of_combat`: add
   `c.w4bugs_removed(x); c.w4sb_not_attacked(x);` just before `c.blocks.retain(..)`, the same two as in
   `lppd_give_control`. Git shows no conflict here. Without the first one a creature that a stolen blocker blocked is
   unblocked again; without the second a stolen planeswalker or battle still takes the damage of what attacked it.
   Only that function covers the effects that set `controller` themselves (Treachery, Shield Broker, control that ends).
2. **count4** (Observed Stasis), `w4c_count4_leaves_combat`: the placeholder object goes, and the `src` argument with it.
   Make `w4sb_not_fighting` (game/w4c_staysblocked.rs) `pub(super)`; the whole body is then, on the `Combat`,
   `c.w4sb_not_fighting(id); c.w4sb_not_attacked(id);`. Don't drop the entries whose attacker is `id`
   (`b.1 == id`): what blocked it is still a blocking creature (CR 509.1g), and `combat_damage` asks that the attacker
   is still in `attackers`.
3. **last2** (Inkfathom Witch), `last2_unblocked`: nothing to change, it asks `is_blocked`.
4. **type, last2** (Minimus Containment, In Too Deep and others that change types): `w4sb_leave_combat` asks
   `types_of`. In the loop of `state_based_actions` it goes after `w4ty_tick`, which works those types out.
