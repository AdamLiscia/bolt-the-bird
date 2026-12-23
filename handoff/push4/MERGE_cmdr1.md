# Merge notes, lane cmdr1

1. **Commodore Guff and bugs79** (2ac60360e58de2eb0c732607e1aad22979770eb7; merging it here conflicts in card.rs, effect.rs,
   game.rs and bolt-cards): after both are in, `W4cCmdr1Effect::LoyaltyCounter` (game/w4c_cmdr1.rs) must put its counter with
   `bugs79_put_loyalty(p, w, 1)`. Until then Lae'zel doesn't add one (it should be two counters), and an opponent's
   Vorinclex that makes it 0 still counts as "a counter was put on it".
2. **Known limit, Galea, Kindler of Hope**: only a card's front face is offered from the top of the library. Halvar, God of
   Battle // Sword of the Realms can't be cast as Sword of the Realms there, although CR 712.8c allows it. The same gap keeps
   the blitz Henzie "Toolbox" Torre gives from a creature that's a back face.
3. **Blitz** is one path now, printed or given: `w4cmdr1_blitz`, `w4cmdr1_blitz_died`. A lane that changes "Blitz: haste, ..."
   in game.rs should keep that call. `Modifier::dies` isn't used for it any more.
4. Not this lane's, seen on the way: the tokens of Jaxis, the Troublemaker's own ability still get their "draw a card" through
   `Modifier::dies`, so whoever made the token draws, not its last controller (CR 603.3a).
