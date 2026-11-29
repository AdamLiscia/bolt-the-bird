# Oracle-pattern scripter: proposal (Wave A)

Status: **proposal only** (lane T, 2026-11-29). Nothing here is built. The source plan
(`docs/bolt-coverage-plan.md`) isn't in tarkir-t; this works from the coverage analysis in
`~/bolt-handoff/coverage/` (`val.json`, `families.py`, `families.json`).

## The problem in numbers

`val.json` validates 973 Nerd Leagues decks against the CMD pool: **38,502 missing deck slots, 11,039 distinct
cards**. `families.py` puts 1,295 of those cards (7,247 slots, 19% of all missing slots) into 23
regex families. Today's per-card scripts can't keep up: ~600 hand-written `"Name" => s(&[lines], |d, _| ...)`
entries across 11 lane modules, each a few minutes of an agent's work plus review.

Most family cards differ only in parameters (colors, the land types checked, the life gained, the card a karoo
returns). A scripter turns a family's oracle pattern into one parameterised builder, so a family is one review,
not one per card.

| Family (Wave A) | Cards | Missing slots | In the CMD pool today |
|---|---:|---:|---:|
| Check/slow/fast lands | 39 | 537 | 8 |
| Cycling / triome lands | 35 | 397 | 5 |
| Signets, Spheres, Lockets, Cluestones, Monuments | 42 | 338 | 3 |
| Mana dorks (short text) | 95 | 304 | 8 |
| Bounce lands (karoo) | 7 | 203 | 4 |
| Snarl lands | 12 | 201 | 2 |
| Talismans | 3 | 143 | 2 |
| Scry lands (temples) | 4 | 120 | 1 |
| Gain lands | 21 | 77 | 0 |
| Simple removal (destroy/exile target X) | 49 | 166 | 4 |
| Simple counters (counter target X) | 21 | 70 | 0 |
| Simple burn (N damage to target) | 10 | 20 | 0 |
| Keyword-only creatures | 37 | 47 | 1 |
| **Wave A total** | **375** | **2,623** | **38** |

Left for later waves: other mana rocks (136 cards, 611 slots: their text varies too much), charms and modal
spells (183 / 716, which need per-mode templates), tutors, ramp sorceries, reanimation, manlands, and the 471
"other utility lands", which aren't a family.

**Wave A's choice rule:** a family is in Wave A when its whole text, after reminder text is removed, matches one
pattern with only these parameters: colors, numbers, a type or subtype word, a target filter from the engine's
existing `Filter`s, and the existing land-entry rules (`enters_tapped`, `enters_tapped_unless`,
`enters_tapped_unless_basics`, `enters_tapped_unless_at_most_lands`). Every effect it needs already exists in
`bolt_core::Effect`: `Scry`, `GainLife`, `Destroy`, `Exile`, `Counter`, `Damage`, `Draw`, plus mana sources.

## Design

### 1. Recognisers, in Python (`scripts/scripter/`)

There's one recogniser per family. It's a function `match(oracle_row) -> Params | None` that runs over the
whole oracle row: name, type line, mana cost and oracle text with reminder text stripped. It is strict:

- **Every ability line is consumed.** A line nothing in the template accounts for means no match, so a card
  with one extra clause is never half-implemented.
- **Parameters are typed and checked** against the engine's vocabulary: color letters, basic land types, the
  `Filter` names. Anything unknown means no match.
- **Output** is `(family, params, the oracle lines it covered)`. Those lines are the same strings a hand-written
  `Script` lists in `lines`, so the engine's existing coverage check (`definition()` comparing script lines with
  oracle lines) still decides "supported".

For example, a check land ("This land enters tapped unless you control a Plains or an Island. {T}: Add {W} or
{U}.") gives `{"family": "check_land", "colors": "WU", "unless": ["Plains", "Island"]}`.

### 2. Builders, in Rust (`engine/bolt-cards/src/scripts/gen.rs`)

There's one builder per family: `fn check_land(d: &mut CardDef, colors: &str, unless: [&str; 2])`. These are
written by hand once per family, reviewed once, and composed from the same helpers today's scripts use (`spell`,
mana sources, the land-entry fields).

The generator emits a data table, not code. `gen_table.rs` is generated, checked in and never hand-edited:

```rust
pub const GENERATED: &[(&str, Gen)] = &[
    ("Glacial Fortress", Gen::CheckLand { colors: "WU", unless: ["Plains", "Island"] }),
    ...
];
```

`scripts::script(name)` gets one more fallback at the end, after every lane module:
`gen::script(name)`. A hand-written script always wins, so a generated card can be overridden without touching
the generator.

**Why a table plus builders, not generated Rust code:**
- Review effort is per family (the builder), and the table is mechanical.
- Diffs stay readable.
- A builder fix applies to every card in its family.
- No Python runs at engine build time: the table is a checked-in file, and `make scripter` regenerates it.

### 3. Pool growth

Wave A's 375 cards are mostly not in the CMD pool yet (38 are). The generator appends their oracle rows to
`assets/CMD_oracle.json`, in order and never inserted mid-file, so every existing card id stays put.

Tokens move up, and that's already handled:
- `load_checkpoint` remaps checkpoints by stored names (9c4d4d5).
- The deck file is regenerated by `make_cmd_decks.py`.

One pool push per wave, not per card, keeps the token shifts rare.

### 4. Verification, per family

Before a family's table rows are accepted:

1. **Golden cards:** 2 or 3 cards per family get a hand-written test of the usual kind (`engine/bolt-cards/tests/`):
   a check land enters tapped without a matching land and untapped with one; a karoo returns a land; a signet
   filters. These pin down the builder.
2. **A property test over the whole table:** every generated card builds, `definition()` marks it supported,
   and its `CardDef` fields match its params. For example, a check land's `enters_tapped_unless` equals its
   `unless`, and its mana source makes exactly its colors.
3. **A recogniser audit:** the generator prints each family's near misses, cards matching all but one line.
   They're never generated, and the audit is the to-do list for hand scripts or a wider template.
4. **A soak:** `scripts/debug/soak_cmd.py` plays the decks that newly become playable, bots on both seats, with
   panics and `no_legal_actions` reported as today. The `games_<run>.jsonl` `end_reason`s show whether the new
   cards cause loops or move caps.

### 5. What lanes do with it

- **Lanes stop scripting Wave A cards by hand.**
- **The merger runs `make scripter`**, reviews the table diff (one line per card) and any new builder, and runs
  the tests.
- **A card that won't fit a family** stays a hand script, as today.

## Wave A plan and cost

1. Recognisers and builders for the 13 families: about one day of a lane. The land families share most of
   their code: tapped/untapped entry, mana, scry or life on entry.
2. Golden and property tests per family.
3. One CMD pool push with every matched card that's missing from the pool.
4. Regenerate `playable_decks.txt`, and soak the new decks.

**Expected gain:** up to 2,623 missing slots filled, about 7% of all missing slots. That's concentrated in mana
bases, which block whole decks: a deck is unplayable if even one of its lands is unsupported. The real number
of decks unblocked comes from re-running `val.py` against the regenerated pool, so I'm not quoting one.

## Open questions

1. **The source plan:** where is `docs/bolt-coverage-plan.md`? If it defines Wave A differently, this table
   should follow it.
2. **Who owns `gen.rs`'s builders:** a core-adjacent lane (S?) or the merger? They're engine code, but
   family-generic.
3. **Pool pushes:** should Wave A's new oracle rows go in a CMD pool push of their own, separate from lane
   pushes, to keep the token-id shift a single event?
