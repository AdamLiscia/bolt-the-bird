# trig3: merge notes

From reading and trial merges; nothing here was compiled.

**With dmgtrig2 (newer than a3366e10):** no conflict.

**With lastknown (e04c34cc):** nothing to rewrite. Conflicts in `bolt-cards/src/lib.rs` and `game.rs`.
- `move_to`: keep the `w4c_dmgtrig_leaving`, `w4c_dmgtrig2_leaving` and `w4c_trig3_leaving` blocks; drop the `w4c_dmgmod_leaving` block (lastknown removed that function).
- `deal_damage` (there `deal_damage_now`): Szadek's lines first, then lastknown's `if`:
```
if let Some((q, _)) = milled {
    return self.w4c_trig3_mill_instead(source, q, amount);
}
if amount > 0 && self.w4lk_there(source) {
```
- Everywhere else keep both sides, each `if` with its own closing brace.
- Awaken the Sky Tyrant reads its source through `w4c_dmgtrig_source` (w4c_dmgmod.rs), which then reads lastknown's memory by itself.

**With dietrig, dietrig2 and lanes that contain them: one kind of bounty counter.** Mathas uses dietrig's number (16) and its field `Object::w4cdr_counters`, with the same lines, so git joins most of it. Two conflicts in game.rs need one line each, with both gates:
- `counter_kinds_on`: `if self.w4dr.on || self.w4c_trig3.on {`
- `has_counter`: `|| ((self.w4dr.on || self.w4c_trig3.on) && o.w4cdr_counters != [0; 2])`

Don't keep both blocks in `counter_kinds_on`: with both, the kind is listed twice and proliferate adds two.

**With other lanes that change prevention in `deal_damage` (prevent):** Szadek's `milled` is read after the last prevention. A new prevention must stand before `if let Some((q, _)) = milled`, a new raise before `let amount = milled.map_or(..)`.

Tests that show a wrong merge: `a_bounty_counter_is_a_counter` (unit test in w4c_trig3.rs), `szadeks_damage_is_prevented_before_it_mills`, `awaken_the_sky_tyrant_asks_who_last_controlled_a_source`.
