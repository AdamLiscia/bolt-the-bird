# Merge notes, lane attack2

1. **lastknown** (`w4c_lastknown.rs`, unfinished on 2026-12-23): it remembers the last controller of a source of damage
   that has left. Once it's in, `w4c_attack2_source_controller` (game/w4c_attack2.rs) becomes this, and the lane's own
   lookup goes (`left_under` stays, for Xantcha):

       match self.resolving.as_ref().map(|r| &r.item) {
           Some(i) if i.source == source && i.kind == StackKind::SpellCopy => i.controller,
           _ => self.w4lk_controller(source),
       }

   `left_under` then needs only the lane's own cards again: in `w4c_attack2_moved`, `if ours`.
   Targeting stays as it is: it asks `item.controller` (CR 702.16k), not the source.
2. **lp_pb.rs**: `LpPbState::censor_top` is now (searching player, whose library, its top four), and
   `lppb_mindcensor` and `lppb_search_asked` take the library's player too. `lppb_censor_search` still means "their own
   library": Opposition Agent reads it.
3. **monarch** (Queen Mother Ramonda) adds to the same places in `multi_attack_actions`, `w3cf_encore_attacks` and the
   `Action::Attack` check: keep both. Its arm of that check comes after this lane's, which only ever says no.
4. **bolt-py, for f3** (nothing changed there by this lane; both are public):
   - `D::SplitPiles`: only the first of `rest` is shown. Add `e.set_item("cards", objs(rest))`, so that the player who
     separates sees every card still to go.
   - `D::ChooseOpponent`: while Jace's controller chooses who separates, `g.w4c_attack2_revealed()` has the three
     cards. If it isn't empty: `e.set_item("cards", objs(&cards))`.
   The service passes `cards` on already.
