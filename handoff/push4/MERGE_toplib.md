# Merge notes, lane toplib

1. **becomes2**: both add a "printed `*`" flag in bolt-cards/src/lib.rs before `let mut claimed`, each with its own
   `let star`. Keep both flags; one `let star` is enough.
2. **cmdhand** (`determinize`): Predict's stand-ins are objects of zone `Gone` that a pending question offers. They
   must stay as they are; only cards in a library or hand need redealing. The names on offer are worked out from the
   current hand and library each time, so a redealt game asks a question that fits it.
