# Merging lane last3

Contains become 5f383ea4, p2b fe2afc53 and atktrig ae4d6c4e.

- `Object::sacrifice_at_end` ("sacrifice it at the beginning of the next end step"): code that sets it calls
  `self.w4c_last3_doom(id)` right after, once the permanent is on the battlefield under the control of the
  player whose effect it is. Without that call it works as "at the beginning of the end step, sacrifice this
  token": by its controller, at any end step. A lane that adds another place that sets it adds the call.
- The end step's own loop is now `w4c_last3_end_step()` (game/w4c_last3.rs). Keep that call, not the old loop.
- `Effect::CopyToken { haste_and_sacrifice: true, .. }` means the next end step. A card whose token has the
  ability itself adds `W4cLast3Effect::CreatedSacrificeThemselves` after it (Electroduplicate, Chandra).
- Not changed: `sacrifice_end_combat` (decayed, "sacrifice it at end of combat", game.rs) has the same fault:
  it doesn't call `sacrificed` and doesn't ask whose effect it is.
- `GROWN_TOKENS` and the `token` rows of CMD_oracle_ext.json: `sliver_army`, then `contract`, in both.
