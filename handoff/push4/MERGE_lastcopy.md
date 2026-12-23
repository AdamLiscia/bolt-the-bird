# Merging lane lastcopy

On hold together with lastpower until lastknown is in.

- Contains lastpower 80e313a8 (merged without conflicts).
- `copies_exile_at_end`, `token_copy_of` and `move_to` in game.rs: keep the `w4c_lastcopy_...` lines of this lane
  when another lane changes them too.
- Mirror March needs no change. Its effect, `Effect::CoinFlipCopiesExileAtEnd`, flips with plain random numbers in
  game.rs, but only in a game where nothing sees coin flips. With Krark's Thumb or a card that watches flips in the
  game, `w3cg_older` (game/w3c_g.rs) runs it as `FlipTask::Copies` instead. The review said otherwise; that was wrong.
