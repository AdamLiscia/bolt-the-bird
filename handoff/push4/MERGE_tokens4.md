# Merge notes, lane tokens4 (on core-w4-tokens3 b147800f, with dmgtrig 5dee27b7 and c2 964b8e98)

1. **bugs66** (e5b22660) is needed too: the Dragon Spirit (Vrondiss, Rage of Ancients) is sacrificed through
   `W3cBEffect::Must` with `W3cBAct::SacrificeSource`. Here that doesn't check that the source is still the same
   object, so one that was blinked in response would be sacrificed. bugs66 corrects it in game/w3c_b.rs. The token
   itself can't come back; a permanent that became a copy of it can.
