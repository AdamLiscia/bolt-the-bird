# Merging lane lastcopy

Goes in together with lastpower and lastknown; both are merged here, not compiled yet.

- Contains lastpower 6d3c9185 (merged without conflicts).
- Contains lastknown 579c7dea (merged without conflicts).
- Limit, for permanents that leave at the same time (lastknown's `w4bugs18_leave_together`): they still leave one by one
  for this lane. A creature that is a Dragon only by Maskwood Nexus, destroyed together with it after the Nexus went,
  isn't a Dragon for Miirym's waiting trigger.
- `copies_exile_at_end`, `token_copy_of` and `move_to` in game.rs: keep the `w4c_lastcopy_...` lines of this lane
  when another lane changes them too.
- Mirror March needs no change. Its effect, `Effect::CoinFlipCopiesExileAtEnd`, flips with plain random numbers in
  game.rs, but only in a game where nothing sees coin flips. With Krark's Thumb or a card that watches flips in the
  game, `w3cg_older` (game/w3c_g.rs) runs it as `FlipTask::Copies` instead. The review said otherwise; that was wrong.
