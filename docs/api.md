# Bolt service API (v1)

The contract between the Bolt service (this repo) and Nerd Leagues. This file is the source of truth;
change it here first. Status: **built and tested** (`src/bolt/service.py`, `tests/test_service.py`), run locally only (2026-11-22).

Scope: Foundations (FDN) only. Draft against Bolt, get a bot-drafted deck, and play a game against
Bolt. Admin-only on the Nerd Leagues side (NL owns sign-in, gating, the UI and card images). Bolt never
touches the NL database; NL never imports Bolt code. Star Trek (1v1 Commander) comes later as a new
`set` value.

## Service

- FastAPI, one process, `127.0.0.1:8766` (models load once; torch is ~300 MB of RAM).
- Every request carries `X-Bolt-Key: <secret>` (from the env var `BOLT_KEY`). Missing or wrong → 401.
- All paths are under `/v1`; each is also served without the prefix (e.g. `/draft/picks`), for clients
  already written that way. Bodies and responses are JSON.
- Requests that touch the models are served one at a time (a lock), so callers should expect queuing,
  not parallelism.

### Errors

| Status | When | Body |
|---|---|---|
| 401 | missing or wrong `X-Bolt-Key` | `{"error": "unauthorized"}` |
| 404 | unknown or expired `game_id` | `{"error": "no such game"}` |
| 409 | `version` mismatch (stale or repeated action), or not that seat's turn | `{"error": "...", "state": <current state>}`: the state is nested under `"state"` |
| 422 | unknown card names, bad deck, invalid action index, unsupported set | `{"error": "...", "unknown_names": [...]}` (names when relevant) |
| 429 | too many live games | `{"error": "too many games", "limit": N}` |

### `GET /v1/health`

```json
{"ok": true, "api": "v1", "sets": ["FDN"],
 "models": {"drafter": "bot_ppo.pt", "human_drafter": "human_model.pt", "player": "play_v2_ppo3_i850.pt"},
 "features": ["frames", "tokens", "card_id", "human_seats", "wait", "concede", "decision_details"],
 "engine": "bolt-engine 0.1.0", "games_live": 3, "games_active": 1, "games_limit": 20}
```

`games_live` counts every game in memory (finished ones too, until deleted or idle); `games_active` counts
those not over and used in the last 30 minutes. The guard (scripts/guard.sh) recycles the service after
12 hours only once `games_active` is 0 (at the latest after 24 hours), and stopping the service archives
every game it holds (`why` "shutdown").

`features` lists what this build supports; `decision_details` (pending.choice and the readable
decision labels) appears only once the engine build that reports decisions is installed.

## Card identity

Exact English card names as Scryfall spells them (front face for double-faced cards), e.g.
`"Savannah Lions"`, `"Llanowar Elves"`. The FDN vocabulary is the 286 cards in
`GET /v1/cards?set=FDN` (returns `{"cards": [{"card_id", "name", "rarity", "colors", "types", "image",
"token"}]}`; `image` is Scryfall's "normal" image URL for hotlinking, or `null` if a card has none),
which includes the basic lands. The list also has the engine's 23 tokens (`"token": true`, `"rarity":
"token"`, plus `power` and `toughness`), with images from Scryfall's FDN token printings (set tfdn). Two
token names repeat with different stats (Cat 1/1 and 2/2, Dragon 4/4 and 5/5), so match game objects on
**`card_id`**, which every card in this list and every object in a game view carries; names alone are
ambiguous for those. Tokens can't be drafted or put in decks. Any name outside the 286 → 422 with
`unknown_names`; nothing is dropped
silently. Inside a game, objects carry both an object `id` and the card `name` (see below).

## Drafting

FDN drafts are 3 packs × 14 picks (42). `pack_number` is 1–3 and `pick_number` is 1–14.

### `POST /v1/draft/pick` (stateless)

```json
{"set": "FDN", "pack": ["Savannah Lions", "..."], "pool": ["..."], "pack_number": 1, "pick_number": 3,
 "bot": "bolt"}
```

- `bot`: `"bolt"` (the trained drafter, `bot_ppo.pt`) or `"human"` (the imitation model, drafts like a
  17lands player; use it for the other bot seats).
- `pack` must be non-empty; duplicates are fine (they're separate copies).

Response: every pack card, best first. `score` is the model's probability of that pick (sums to 1 over
the pack; duplicates share one card's probability, listed once with `count`).

```json
{"ranked": [{"name": "Savannah Lions", "score": 0.41, "count": 1}, {"name": "...", "score": 0.12, "count": 2}]}
```

### `POST /v1/draft/picks` (stateless, batched; what Nerd Leagues' bot loop calls)

One request per draft step, for every bot seat at once (they share one forward pass, so 7 seats take
about as long as one: well under NL's 2 s timeout).

```json
{"set": "FDN", "bot": "bolt",
 "seats": [{"seat": 2, "pack": ["..."], "pool": ["..."], "pack_number": 1, "pick_number": 1}]}
```

- `pack_number` 1–3 and `pick_number` 1–14 (within the pack), both 1-based; all seats are normally on the
  same pick, but each seat's numbers are used as given.
- `bot` applies to every seat: `"bolt"` or `"human"`.

Response: one entry per seat, in request order. `name` is byte-identical to a name in that seat's
`pack` (the request's own string is returned). `ranked` is the same list `/draft/pick` returns.

```json
{"picks": [{"seat": 2, "name": "Savannah Lions", "ranked": [{"name": "Savannah Lions", "score": 0.41, "count": 1}]}],
 "model": "bot_ppo.pt"}
```

Any unknown name in any seat → 422 for the whole batch, listing every offending name (NL then uses its
own fallback for that step).

### `POST /v1/deck/build`

```json
{"set": "FDN", "pool": ["...42 names..."]}
```

Builds a 40-card deck with Bolt's deck builder (tries all ten color pairs, adds spells by judged
win rate, 16 or 17 lands). Response:

```json
{"main": [{"name": "Savannah Lions", "qty": 2}], "lands": {"W": 8, "R": 9},
 "colors": "WR", "cards": 40, "judged_win_rate": 0.58}
```

`main` holds the 23–24 spells and any nonbasic lands; `lands` the basics by color. `judged_win_rate` is
the judge's estimate (a model, not played games); NL may hide it.

### `POST /v1/deck/random`

```json
{"set": "FDN", "seed": 1234, "drafter": "human", "drafters": "human", "seat": 0, "colors": ["B"]}
```

Runs a full 8-seat draft with real FDN packs and returns one seat's 42 picks and built deck, for "skip
the draft" mode. Same request and seed → same result.

- `drafter` (seat 0): `"bolt"` (default; the strongest drafter, but it leans green-white: 34 of 40 deals) or
  `"human"` (the imitation model, sampling its picks the way people vary: all 10 color pairs, none more
  than 7 of 40).
- `drafters` (the other 7 seats): `"human"` (default) or `"bolt"`.
- `seat`: which seat's deck to return, 0–7 or `"random"` (default 0, the `drafter`'s).
- `colors`: an optional soft preference, one color or a pair: the returned deck is whichever of the 8
  (or the chosen seat's, if it matches) shares the most of those colors. With `["B"]`, 20 of 20 deals
  were black.

Response: `{"seed", "seat", "drafter" (who drafted that seat), "picks": [{"pack_number", "pick_number",
"name"}] (42), "deck": <as /deck/build>, "colors_matched": true | false | null}`.

### Drafting against 7 bots

`POST /v1/draft {"set": "FDN", "seed"?, "human_seat": 0, "bots": "mix"}` → `{"draft_id", "seed", "state"}`.
`bots`: `"human"` (7 human-style seats), `"bolt"` (7 Bolts) or `"mix"` (default: seat 1 Bolt, seats 2–7
human-style, like Bolt's own test tables). The person is always seat 0. Kept in memory for 6 hours idle,
at most 50 drafts (the oldest is dropped).

State (`GET /v1/draft/{id}`, and every pick's response), the person's seat only:

```json
{"draft_id": "d_…", "version": 3, "done": false, "picks_left": 39, "pack_number": 1, "pick_number": 4,
 "pack": [{"id": 0, "name": "Savannah Lions", "card_id": 210}],
 "pool": [{"name": "…", "card_id": 17}]}
```

`pack[].id` is the card's position in the pack. When `done`, `pack` is empty and `pool` holds the 42 picks
(in pick order): pass their names to `/v1/deck/build` for the Auto-build button, then to `/v1/game`.

`POST /v1/draft/{id}/pick {"card_id": 210, "version": 3}` (or `"id"`: the position): the bots pick at the
same time, packs pass, and the next state comes back. A stale or repeated `version` → 409 with the
current state; a card not in your pack → 422.

`GET /v1/draft/{id}/table`, once the draft is done (409 before): `{"seats": [{"seat": 1–7, "drafter",
"picks", "deck" (as /deck/build), "colors", "highlights"}]}`: what the bots took and their decks, to
choose an opponent.

### Choosing from a whole bot table

`POST /v1/draft/table {"set": "FDN", "seed"?, "drafters": "mix"}` → `{"seed", "seats": [{"seat": 0–7,
"drafter", "colors", "cards", "deck" (as /deck/build, with `judged_win_rate`), "picks", "highlights"}]}`.
`drafters`: `"mix"` (seat 0 Bolt, seats 1–7 human-style), `"human"` or `"bolt"`. `highlights` are the deck's
three standouts (rarest first, then the earliest picked). Same seed → same table.

`/v1/deck/build` takes any pool of FDN card names (any draft: NL's Battlefield drafts too), as long as
it holds enough playables for 40 cards (basics are added).

## Games

A game is one human seat against one bot seat, or two people with no bot (`human_seats: [0, 1]`, below); 20 life, 40-card decks (at least 40, FDN names only,
any number of copies, as in Limited). The engine plays every FDN card's rules; the
service keeps game state in memory.

### Things the game screen must know about how the engine works

- **Mana is paid automatically.** There are no mana-tapping decisions: a spell or ability shows up in
  `legal_actions` only when it can be paid for, and choosing it taps the lands. `pool` in the view is
  floating mana (rarely non-zero).
- **One decision at a time.** Attacks are declared one creature per action (`Attack`), then
  `FinishAttacks`. Blocks are one pair per action (`Block`: blocker → attacker), with `ResetBlocks`
  and `FinishBlocks`. Targets are chosen as a separate decision after casting (`pending.kind =
  "ChooseTarget"`), and so are yes/no choices (`"Decide"`), amounts (`"Divide"`), discards and
  mulligans.
- **Passing priority is an action** (`PassPriority`), offered at every priority point. The service plays
  any decision with exactly one legal move by itself (a forced pass, a forced "done blocking"); every real
  choice comes to you.
- **Object ids** are integers, unique within a game, and **stable across zone changes** (a creature that
  dies keeps its id in the graveyard). Tokens get new ids. Ids are meaningless across games.
- **Hidden information.** A seat's view shows its own hand, both battlefields, both graveyards, exile,
  the stack, and the opponent's hand *count*, life and library count. When a choice involves hidden
  cards (searching your library), those cards appear only in that seat's `legal_actions`.

### `POST /v1/game`

```json
{"set": "FDN", "deck_a": [{"name": "Savannah Lions", "qty": 2}], "deck_b": [{"name": "Plains", "qty": 8}],
 "human_seat": 0, "pilot": "network", "seed": 99, "first": 0}
```

- `deck_a` is seat 0's deck, `deck_b` seat 1's. `first`: 0 or 1, who plays first (default random from
  `seed`).
- `pilot` (the bot's player): `"network"` (the trained player, strongest per move, fast), `"smart"`
  (the engine's smart player, 1 × 2), `"smart_strong"` (4 × 6: slower; `network` beats it 55% head to head), or
  `"rules"` (rules-based, weakest).

Response: `{"game_id": "g_8f3a...", "state": <state for human_seat>}`. The bot has already acted up
to the human's first decision.

### `GET /v1/game/{game_id}?seat=N` → state

```json
{
  "game_id": "g_8f3a", "version": 17, "seat": 0,
  "turn": 3, "step": "Main1", "active": 0, "to_act": 0,
  "pending": {"kind": "Priority", "player": 0},
  "over": false, "result": null,
  "view": {
    "players": [
      {"seat": 0, "life": 20, "poison": 0, "corrupted": false, "hand_size": 5, "library": 30, "lands_played": 1, "pool": 0,
       "hand": [{"id": 12, "name": "Savannah Lions"}],
       "graveyard": [{"id": 7, "name": "Shock"}]},
      {"seat": 1, "life": 18, "poison": 0, "corrupted": false, "hand_size": 6, "library": 31, "lands_played": 0, "pool": 0,
       "hand": null, "graveyard": []}
    ],
    "battlefield": [
      {"id": 51, "name": "Llanowar Elves", "controller": 1, "owner": 1, "tapped": false,
       "creature": true, "land": false, "power": 1, "toughness": 1, "damage": 0, "counters": 0,
       "loyalty": 0, "attached_to": null, "entered_turn": 2, "entered_this_turn": false,
       "battle": false, "defense": 0, "protector": null}
    ],
    "stack": [{"id": 60, "name": "Shock", "controller": 1}],
    "exile": [],
    "combat": {"attackers": [51], "blocks": [[12, 51]]}
  },
  "legal_actions": [
    {"index": 0, "kind": "PassPriority", "label": "Pass", "objects": [], "cards": []},
    {"index": 1, "kind": "Cast", "label": "Cast Savannah Lions", "objects": [12], "cards": ["Savannah Lions"]},
    {"index": 2, "kind": "Target", "label": "Target Llanowar Elves", "objects": [51], "cards": ["Llanowar Elves"]},
    {"index": 3, "kind": "TargetPlayer", "label": "Target opponent", "objects": [], "cards": [], "player": 1},
    {"index": 4, "kind": "CastX", "label": "Cast Fireball with X = 3", "objects": [33], "cards": ["Fireball"], "number": 3}
  ]
}
```

- `version` increases with every action; send it back with `act`.
- A modal spell's `CastModal` moves (a plain "Choose one —" card) carry `mode_text`, that mode's rules text,
  and say it in the label: "Cast Merciless Eviction: Exile all creatures." Where the modes can't be read off
  the bullets (choose two or more, entwine, escalate, spree), the label stays "Cast X (mode N)".
- `poison` is the seat's poison counters (ten or more loses, CR 704.5c); `corrupted` is true while the
  other seat has three or more (the "Corrupted" ability word).
- A battle (`battle` true) shows its defense counters in `defense` and its `protector` (a seat). It's attacked
  with an `AttackPlaneswalker` move, labeled "Attack the battle ...".
- `to_act` is the seat that must decide; it is the human's seat unless `over`.
- When `pending.kind` is `Bottom` (London mulligan), `pending.left` is how many cards are still to go on the
  bottom.
- When `pending.kind` is `ChooseTarget` (or `Divide`), `pending.source` (`{"id", "name", "card_id"}`),
  `pending.source_text` and `pending.spell` say which spell or ability the targets are for (it isn't on
  the stack until its targets are chosen). Needs the engine build after 2026-11-23.
- When `pending.kind` is `Decide`, `pending.choice` says what it's about, and moves get real labels
  (needs the engine build after 2026-11-23; older builds omit these and label `Yes`/`No`/`Choose mode N`):

  | `choice` | Extra `pending` fields | Move labels |
  |---|---|---|
  | `May` | `source`, `source_text` | "Wary Thespian: yes" / "…: no" (show `source_text` as the prompt) |
  | `Surveil` | `source`, `cards` (decider only: the top card first; one decision per card) | "Put Forest into your graveyard" / "Keep Forest on top" |
  | `Tuck` | `card` (decider only) | "Put Forest on top of your library" / "Put Forest on the bottom" |
  | `MayPay` | `source`, `cost` | "Pay {2} (Card)" / "Don't pay" |
  | `PayWard`, `PayWardLife` | `card` (the targeted permanent), `cost` or `life` | "Pay ward {1} for X" / "Don't pay (X is countered)" |
  | `ChooseColor` | `card` | "Heraldic Banner: choose Red" (`number` 0–4 = White, Blue, Black, Red, Green) |
  | `ChooseCreatureType` | `card`, `options` | "Heraldic Banner: choose Elf" |
  | `SplitPiles`, `ChoosePile` | `card`, `pile_a`, `pile_b` | "Put X in pile A / B", "Choose pile A / B" |
  | `Search`, `LookPick` | `source`, `what` / `cards` (decider only) | "Take X" / "Find nothing", "Take nothing" |
  | `SacrificeCreatures`, `SacrificeAnother`, `KeepOfType`, `GenesisPick`, `PickDiscard` | `left`, `card`, `cards`, `x` | "Sacrifice X", "Keep X", "Put onto the battlefield: X", "Make them discard X"; `No`: "Don't sacrifice", "Done choosing" |
  | `Discard`, `LoseOrDiscard` | `left`, `optional`, `life` | "Discard X"; `No`: "Don't discard" / "Lose N life instead" |
  | `ChooseMode` | `source` | "Choose mode N" |

  `source`, `card` and each entry of `cards`, `pile_a`, `pile_b` are `{"id", "name", "card_id"}`. Yes/No moves
  about one card (surveil, tuck, ward) carry its id in `objects`. FDN has no scry; when Star Trek's scry
  arrives it will be one decision per card, like surveil.
- `pending.kind`: `Mulligan`, `Bottom`, `Priority`, `DeclareAttackers`, `DeclareBlockers`, `Discard`,
  `ChooseTarget`, `Decide`, `Divide`, `RemoveCounters`, `FreeCast`, `GameOver`.
- `step`: `PreGame`, `Untap`, `Upkeep`, `Draw`, `Main1`, `BeginCombat`, `DeclareAttackers`,
  `DeclareBlockers`, `FirstStrikeDamage`, `CombatDamage`, `EndCombat`, `Main2`, `End`, `Cleanup`.
- `legal_actions[].kind` is one of the engine's move kinds: `Keep`, `Mulligan`, `Bottom`,
  `PassPriority`, `PlayLand`, `Cast`, `CastKicked`, `CastWith`, `CastFlashback`, `CastModal`,
  `CastAlternative`, `CastX`, `CastFromGraveyard`, `CastFromGraveyardAs`, `Activate`, `ActivateWith`,
  `ActivateX`, `Loyalty`, `Attack`, `AttackPlaneswalker`, `FinishAttacks`, `Block`, `ResetBlocks`,
  `FinishBlocks`, `Target`, `TargetPlayer`, `Yes`, `No`, `Pick`, `Mode`, `Amount`, `Discard`.
  `objects` lists the object ids the move names, in order (e.g. `Block`: `[blocker, attacker]`);
  `cards` the matching names; `number` the amount, mode or X where there is one; `player` the
  targeted seat for `TargetPlayer`. `label` is a ready-to-show English string; NL may build its own.
- `result`, when `over`: `{"winner": 0 | 1 | null, "outcome": "win" | "draw" | "timeout"}` (the engine reports who won, not why; the log shows the last life change or draw).

### `POST /v1/game/{game_id}/act` → state

```json
{"seat": 0, "action_index": 1, "version": 17}
```

Applies the human's move, then lets the bot act (and auto-passes forced passes) until the human must
decide again or the game ends. Returns the new state. Wrong `version` or not that seat's turn → 409 with
the current state; an index outside `legal_actions` → 422.

### Frames: the board between your decisions (optional)

Add `"frames": true` to `POST /v1/game` or `POST /v1/game/{id}/act`, and the response gains
`"frames": [state, ...]`: the human seat's view after your own move (lands tapped, spell cast), then
after each move the bot or a forced move makes until your next decision, through steps and the next
turn's untap. Each frame has the same shape as a state, with `legal_actions` empty and an `event_n`:
the log index (`n`) of the next event at that moment, so a recap can be synced to the frames.
A new frame is taken whenever the view or the turn changes (combat damage, a land, a cast, an untap); a
step change with nothing visible changing doesn't make one, though each frame carries its `step`; at most 40 are
returned (the first 20 and the last 20 when there are more). The final state is the usual response
body, not a frame. Without `"frames"`, responses are unchanged.

### `GET /v1/game/{game_id}/log?since=0` → events

```json
{"events": [
  {"n": 0, "turn": 1, "kind": "Action", "seat": 0, "move": "Keep", "label": "Keep hand"},
  {"n": 1, "turn": 1, "kind": "TurnBegan", "player": 0},
  {"n": 2, "turn": 1, "kind": "Action", "seat": 0, "move": "PlayLand", "label": "Play Plains"},
  {"n": 3, "turn": 1, "kind": "Moved", "id": 12, "name": "Plains", "owner": 0, "from": "Hand", "to": "Battlefield"},
  {"n": 4, "turn": 2, "kind": "Drew", "player": 1},
  {"n": 5, "turn": 2, "kind": "Cast", "id": 51, "name": "Shock"},
  {"n": 6, "turn": 2, "kind": "Damage", "id": 51, "name": "Shock", "target_player": 0, "amount": 2},
  {"n": 7, "turn": 2, "kind": "LifeLost", "player": 0, "amount": 2}
], "next": 8}
```

Ordered and append-only from the human seat's point of view; `since` returns only newer events, and
`next` is the index to ask for next time. Each `Action` (one decision, either seat) is followed by the
engine events it caused:

| `kind` | Fields |
|---|---|
| `Action` | `seat`, `move` (a legal-action kind), `label`, `objects` and `cards` (the ids and names the move named: targets, attackers, blocker and attacker, the card cast), `player` for `TargetPlayer`. The other seat's hidden choices read "Puts a card on the bottom" / "Chooses a card" with empty `objects` |
| `TurnBegan` | `player` (whose turn) |
| `Drew` | `player`; `id`, `name` only when the human drew it |
| `Moved` | `owner`, `from`, `to` (zones: `Library`, `Hand`, `Battlefield`, `Graveyard`, `Stack`, `Exile`, `Gone` for tokens that left); `id`, `name` unless the move is hidden from the human (the bot's library and hand) |
| `Cast`, `Resolved`, `Triggered`, `Fizzled` | `id`, `name` (the spell or the source) |
| `Damage` | `id`, `name` (source), `amount`, and `target_player` or `target`/`target_name` |
| `LifeGained`, `LifeLost` | `player`, `amount` |
| `Lost` | `player` (lost the game) |
| `SecretChoiceRevealed` | a secret choice, revealed (below): `id`, `name` (the card asking), `player` (who chose), and what they chose: `choice` (a word: `"silence"`/`"snitch"`), `chosen_player` (a seat), `number`, or `target`/`target_name` (a creature) |

**Secret choices** (every table size; lane MD, 2026-12-08). Prisoner's Dilemma, Mob Verdict, Círdan the
Shipwright, Wheel of Misfortune, Malik, Grim Manipulator and Stalking Leonin have players choose secretly
(CR 701.38c): nobody sees a choice until the last one is made, then all are revealed together.

- While one is open, every seat's state has `view.vote`:
  `{"card": "Mob Verdict", "kind": "secret", "voted": [0, 1], "waiting": [2, 3]}`: who has chosen and who is
  still to, in asking order, never what. Show "waiting for votes" from it. The voter to act gets the
  usual `pending` and legal moves. `view.vote` is absent otherwise (and in every view without a secret choice
  open, so 1v1 responses are unchanged).
- In the log, another seat's secret move reads `"Votes secretly"` (Mob Verdict, Círdan) or
  `"Chooses secretly"` (the others), with `"move": "Secret"`, empty `objects`/`cards` and no `player`/`number`. Your own move keeps
  its label. These entries stay masked after the reveal: the choices are in the reveal entries.
- After the last choice the log has one `SecretChoiceRevealed` per voter, in voting order, before the card's
  results (its damage, draws, discards or sacrifices). Stalking Leonin's choice is revealed when its exile
  ability resolves (it may never be).

The opening hands aren't logged (only the mulligan decisions), and a runaway game's engine events stop
being recorded after 200,000.

### Two people at one game

`POST /v1/game` with `"human_seats": [0, 1]` (and no `pilot`) makes a game the engine never plays for;
forced single-move decisions still play themselves. The response adds `"human_seats": [0, 1]`. Then:

- `GET /v1/game/{id}?seat=N`: either seat's state, its own hidden information only. The seat that isn't
  deciding gets `legal_actions: []`.
- `POST /v1/game/{id}/act` is accepted only from the seat that must decide (`to_act`) with the current
  `version`; anything else is a 409 whose `state` is that seat's view. (In a game against the bot,
  acting as the bot's seat is a 409 too.)
- `GET /v1/game/{id}/frames?seat=N&since=V` → `{"frames": [...], "version"}`: that seat's boards after
  version `V` (the same frames as above, at most 40, deduplicated, from the last 300 kept per seat), so
  the waiting player can play back the other's turn.
- `GET /v1/game/{id}/log?seat=N&since=…`: the log as seat N may see it (the other's draws and hidden
  moves without names; their hidden choices masked). `seat` defaults to the first human seat.
- `GET /v1/game/{id}/version` → `{"version", "to_act", "over"}`, cheap.
- `GET /v1/game/{id}/wait?version=V&timeout=25` → the same plus `"changed"`: a long-poll that returns as soon
  as the version differs from `V` or the game ends, else after `timeout` seconds (at most 30).
- `POST /v1/game/{id}/concede {"seat": N}`: ends the game; `result` is
  `{"winner": 1 - N, "outcome": "concede", "conceded": N}`, and the log gets a `Conceded` entry. Works in
  bot games too.

### `DELETE /v1/game/{game_id}`

Ends and frees a game.

### Limits

- At most 20 live games (configurable); a game idle for 6 hours is dropped (404 afterwards).
- Games longer than 200 turns, or 20,000 decisions, end as `"timeout"`.
- Bot moves: `network`, `smart` and `rules` take milliseconds per decision; `smart_strong` takes longer (tens of milliseconds, more on big boards).


### Paying mana

Every service game uses the **smart auto-payer** for both seats: floating mana is spent first, colored
costs take the narrowest sources, and generic costs take the sources whose colors the rest of the hand
(and your permanents' activated abilities) need least, so an Island stays up for the blue card still in
hand. Research runs keep the engine's older payer, so stored results replay identically.

**Manual mana** (human seats): `POST /v1/game {..., "manual_mana_seats": [0]}` (default `[]`), or switch
any time with `POST /v1/game/{id}/mana {"seat": 0, "manual": true|false}` (returns the state; the version
bumps because the legal moves change; 409 for a seat that isn't human). While a manual seat has
priority, `legal_actions` also offer:

```json
{"index": 7, "kind": "TapForMana", "label": "Tap Forest for {G}", "objects": [41], "cards": ["Forest"], "color": "G"}
```

- One move per source and color it can make: a dual land offers two, Evolving Wilds none (not a mana
  ability). `color` is one of `W U B R G C`. Treasure reads "Sacrifice Treasure for {R}". Mana creatures
  are offered when they can tap. Sources whose mana is restricted (only for some spells) stay automatic.
- The mana floats in the pool until the step ends (CR 500.4). Casting or activating spends floating mana
  first and auto-pays the rest from untapped sources, so Manual never blocks a cast: cast moves are legal
  whenever pool plus untapped sources can pay.
- Tap moves alone aren't a decision: when a manual seat could only pass or tap, the pass is forced as
  before.
- `view.players[n].pool` is the total floating mana; `pool_colors` is
  `{"W", "U", "B", "R", "G", "C", "any"}` counts ("any": mana that can be several colors).
- Bots never get TapForMana, and auto seats never see it.

### Player counters (names reserved; added as the engine models them)

For stream overlays. A field appears only once the engine models it, so a missing field means "not in this
game"; show an icon only when present and active.

| Field | Where | Status |
|---|---|---|
| `commander_damage` | per player: a list of `{id, name, card_id, owner, damage}`, one per commander object (see *Commander games*) | Ships with Commander games (see *Commander games* below, Bloomburrow first); the engine already tracks it, Limited games omit it |
| `poison`, `energy`, `experience` | per player, integers | Not modeled (no Foundations or Tarkir card uses them) |
| `monarch` | game level (top of the state): the seat that is the monarch, or null | Modeled (lane C, 2026-11-27) |
| `initiative` | game level: the seat that has it, or null | Not in the view yet |
| `city_blessing` | game level: list of seats | Not modeled |
| `day_night` | game level: `"day"`, `"night"` or null | Not modeled |

### The Tarkir service (`set: "TDM"`, 127.0.0.1:8767)

Status (2026-11-25): **running, for admin-vs-admin Tarkir games.** A second process with the same key and
the same endpoints, on the tarkir engine; 8766 keeps serving FDN. `GET /v1/health` reports
`"sets": ["TDM"]`, so route by set.

- `GET /v1/cards?set=TDM`: the 286 cards plus 40 tokens, same fields. Card `image` is Scryfall's
  by-name image link (it redirects to the card image, so it hotlinks like FDN's); tokens have `image: null`.
- `POST /v1/deck/random {"set": "TDM", ...}`: drafted by the Tarkir drafter (trained on 17lands human
  picks; `"bolt"` and `"human"` are the same model for now) from real Tarkir opening packs. Decks are built
  by a simple rule (the two colors with the most playable cards, rares first, basics by pips); no judge,
  so `judged_win_rate` is `null`. `deck.lands` is keyed by colour (`{"B": 9, "G": 8}`), as for FDN.
- `POST /v1/game {"set": "TDM", "human_seats": [0, 1], ...}`: every game endpoint works as for FDN. A
  game with a bot seat is 422 `"TDM bot play isn't trained yet: use human_seats [0, 1]"`.
- New decisions, with readable labels: `ChooseCastX` and `ChooseDelve` (answered with `Amount` moves),
  `EnterAsCopy` (`Pick` a creature or `No`), `PayWardDiscard` (`Discard` a card or `No`, then it's
  countered).

### The Commander service (`set: "CMD"`, 127.0.0.1:8768)

Status (2026-11-25): **for admin-vs-admin Commander games with real decks.** The card pool is every
card the engine knows across sets (`GET /v1/cards?set=CMD`: FDN, TDM, BLC and the playgroup decks'
cards, 3,031 plus tokens); a card plays only once it's scripted. No drafting (422), no bot (422).

`POST /v1/deck/validate`:

```json
{"format": "commander", "commander": "Xenagos, God of Revels", "deck": [{"name": "Forest", "qty": 30}, ...]}
```

returns `{"ok": bool, "problems": [...], "missing": [...]}`. `problems` are the deck rules (one or two
commanders, 100 cards with them, singleton, color identity) and names not in the pool; `missing` are the cards
the engine doesn't play yet, names outside the pool included (those also appear in `problems`). `ok` means the deck can be played now. A listed commander is
counted once.

`POST /v1/game` with `"set": "CMD", "format": "commander"`, `commander_a`/`commander_b` (a name or a
list of two), `deck_a`/`deck_b`, `"human_seats": [0, 1]`, and optionally `starting_life` (default 40) and
`auto_command_zone` (`[bool, bool]`). It's refused with 422 and the seat if a deck has `missing` cards
(`{"error": "cards the engine doesn't play yet", "seat": 0, "missing": [...]}`) or `problems`
(`{"error": "invalid_deck", "seat": 0, "problems": [...]}`). Every game endpoint works as for FDN.

The view adds, per player, `command` (`[{"id", "name", "card_id", "tax", "commander", "owner"}]`) and
`commander_damage` (`[{"id", "name", "card_id", "owner", "damage"}]`), and `"commander": true` with
`"owner"` on commander objects in any zone. A commander going to a graveyard or exile asks its owner
`pending.kind = "CommanderToCommandZone"` (Yes moves it; No leaves it), unless that seat's
`auto_command_zone` is on.

#### Standard and Modern games (`"format": "standard"` or `"modern"`, additive, 2026-12-25)

`"modern"` is the same game with the same deck checks as `"standard"` below (everything said there holds for it);
only the caller's legality check differs.

The plain 1v1 game (`Game::new`: 20 life, no command zone, London mulligan) with Standard's deck rules, on any
service (the CMD pool is the useful one). Bo1: a sideboard is checked and archived but never played.

`POST /v1/deck/validate` with `{"format": "standard", "deck": [...], "sideboard": [...]}` (no `commander`)
returns the same `{"ok", "problems", "warnings", "missing"}`. `problems`: fewer than 60 main-deck cards
(`"59 cards in the main deck, at least 60"`), more than 15 in the sideboard (`"16 cards in the sideboard, at most
15"`), more than 4 copies of a card across main and sideboard (`"5 copies of Shock, at most 4"`; basic lands,
snow basics included, and cards that say "A deck can have any number of cards named ..." are exempt; Seven
Dwarves and Nazgûl get 7 and 9), and main-deck names not in the pool. `missing`: main-deck cards not scripted
yet (names outside the pool included). Sideboard cards outside the pool or not scripted are only `warnings`.
Standard legality (bans, rotation) is not checked here: the caller (Nerd Leagues) checks it.

`POST /v1/game` with `"format": "standard"`, `deck_a`/`deck_b`, optional `sideboard_a`/`sideboard_b`, and the
usual `pilot` (`smart`, `smart_strong` or `rules` on CMD: there is no CMD net). Refused with 422 like Commander
(`{"error": "cards the engine doesn't play yet", "seat": 0, "missing": [...]}` or
`{"error": "invalid_deck", "seat": 1, "problems": [...]}`). As `decks`, each seat may carry `sideboard`. The
archive line gets `"format": "standard"` and each deck a `sideboard`. No `commander_*`, `starting_life` or
`auto_command_zone` is read.

### Commander games (Bloomburrow Commander, `set: "BLC"`): planned contract

Status (2026-11-25): **the engine rules are built and tested on the `tarkir` branch; the service does not
serve this yet.** It reaches the live service together with Tarkir, after the trained players are padded
for the new cards. Everything below is additive: Limited games are unchanged and ignore it.

Request: `POST /v1/game` with `"format": "commander"` and a commander per seat. Decks are the other 99 cards.

```json
{"set": "BLC", "format": "commander",
 "commander_a": "Bello, Bard of the Brambles", "deck_a": [{"name": "Sol Ring", "qty": 1}, ...],
 "commander_b": "...", "deck_b": [...], "human_seat": 0, "pilot": "smart", "seed": 7,
 "starting_life": 40, "auto_command_zone": [false, true]}
```

- `commander_a` / `commander_b`: a name **or a list of names** (partners, for later sets; BLC has none).
  The deck is the other cards, so with two commanders it is 98.
- `starting_life`: optional, default 40 (Commander's rule). Duel-style 1v1 tables often use 20–30.
- `auto_command_zone`: optional, per seat, default `false` for a human seat. `true` answers the
  command-zone choice (below) with "move it" automatically, so it never prompts. Bot seats always move
  their commander unless a later version says otherwise.

- Validation runs before the game exists. Any problem returns 422 `{"error": "invalid_deck", "seat": 0,
  "problems": ["..."]}` listing every problem, not just the first. The checks: the commander is a
  legendary creature; the deck plus the commander is exactly 100 cards; it's singleton (basic lands, and
  cards that say any number may be in a deck, are exempt); every card is inside the commander's color
  identity (mana symbols in the cost and rules text, both halves of an Omen card).
- Both players start at **40 life**. Commanders start in the command zone.
- Casting a commander from the command zone is an ordinary `Cast` legal action; the cost includes
  **commander tax**, {2} more for each earlier cast from the command zone.
- When a commander would go to the graveyard or exile, it goes there; its owner is then asked a
  yes/no decision, `pending.kind = "CommanderToCommandZone"` (labels "Move to the command zone" /
  "Leave it"), answered with the usual `act`. Hand or library: it goes to the command zone
  automatically. "Dies" triggers see a commander die.
- 21 or more combat damage from one commander makes that player lose.

State additions (per player in `view.players[n]`):

| Field | Meaning |
|---|---|
| `command` | `[{"id", "name", "card_id", "tax"}]`: the cards in that player's command zone; `tax` is the generic mana the next cast adds |
| `commander_damage` | `[{"id", "name", "card_id", "owner", "damage"}]`: combat damage this player took from each commander, one entry per commander **object** (`id`), so a mirror match (both seats on Bello) stays two entries; `owner` is the seat that commander belongs to |
| `life` | starts at `starting_life` (40 by default) |

Every game object that is a commander also carries `"commander": true` and `"owner": <seat>`, in every
zone the view shows (battlefield, stack, graveyard, exile, command), so the page can badge it without
matching names.

**Double-faced cards** (2026-11-25; Ojer Kaslem, Vorinclex). A transforming card keeps its one
`card_id` and its full `"Front // Back"` name on both faces. Additive fields:

- `GET /v1/cards`: a double-faced card's entry also has `back_name` (the back face's name) and
  `back_image` (Scryfall's by-name image link with `face=back`).
- Every view object of a double-faced card, in every zone, has `face` (`"front"`, or `"back"` while
  a permanent is transformed) and `back` (`{"name", "image"}`). Off the battlefield it's always
  `"front"`; a transformed permanent that leaves turns front face up.

**Changing targets** (Deflecting Swat: "You may choose new targets for target spell or ability").
`pending.choice` `ChooseNewTarget`, asked once per target of that spell or ability that has another
legal target, with `card` the spell or ability's source. Answered with the usual moves: `Target` /
`TargetPlayer` labelled "Change the target of <X> to <Y>", or `No`, "Keep the targets". An ability on
the stack is targeted through its source: a `Target` move naming the source object means that
source's topmost ability on the stack. `PutPicksOntoBattlefield` (Ojer Kaslem's revealed cards, The
Grand Evolution's milled ones): `cards`, `left`; `Pick` moves "Put onto the battlefield: X", `No`
"Done choosing".

**Face-down permanents** (2026-11-25; manifest dread, Zimone). A face-down permanent is a 2/2
creature with no name. Battlefield objects carry `face_down` (true/false). The controller sees the
card behind it as usual; for the other seat its `name` is `"Face-down creature"` and `card_id` is
`null`, everywhere the view or a move names it (moves keep the object `id`). The event log doesn't
name a card while it's face down. Turning a manifested creature card face up for its mana cost is an
`Activate` move on it (ability 1; it doesn't use the stack). New decisions: `ManifestDread` (`Pick`
which of the top two to manifest) and `TurnFaceUp` (`Pick` a face-down permanent, or `No`).

`GET /v1/cards?set=BLC` lists the 300 non-basic cards of the four precons plus their tokens, with the
same fields as FDN. `GET /v1/precons?set=BLC` lists the four decks (name, commander, 99 cards) as the
handoff file has them, so Nerd Leagues can offer "play a precon" without building decks itself.

### Spectating a seat (stream mode)

`GET /v1/game/{id}?seat=N&spectate=1` returns seat N's view, the bot's seat included, read-only:
`legal_actions` is `[]` and `"spectate": true`. `view.players[N].hand` holds that seat's cards
(`id`, `name`, `card_id`); the other seat's hand stays hidden as usual. It needs `X-Bolt-Key` like every
call: the caller decides who may see it (Nerd Leagues shows Bolt's hand only when the streamer opts in).
Without `spectate`, a seat that isn't a human seat is still 422.

### Multiplayer Commander tables, 3-6 seats (additive, 2026-12-07)

Status: **built in the service, waiting on the engine.** The service side is tested against a stand-in
game; a real table needs the engine's multiplayer bindings (`Game.commander_seats`). Until the installed
engine has them, a 3+ seat request is 422 `"this engine has no multiplayer yet ..."`, and
`GET /v1/health` lists the feature `"seats"` only once it does. **Everything here is additive: a request
without `seats` (or with `seats: 2`) is a 1v1 and gets exactly the responses it got before**
(`tests/test_service_1v1_golden.py` checks every byte of three seeded 1v1 games).

Request: `POST /v1/game` with `"format": "commander"`, `seats` and `decks`, one per seat:

```json
{"set": "CMD", "format": "commander", "seats": 4, "human_seats": [0], "seed": 7,
 "decks": [{"commander": "Xenagos, God of Revels", "deck": [{"name": "Forest", "qty": 30}, ...], "name": "Adam's Gruul"},
           {"commander": ["Thrasios, Triton Hero", "Tymna the Weaver"], "deck": [...]},
           {"commander": "...", "deck": [...]}, {"commander": "...", "deck": [...]}],
 "pilots": [null, "rules", "rules", "rules"]}
```

| Field | Meaning |
|---|---|
| `seats` | 2-6 (default 2). 3 or more must be `format: "commander"`. Seat order is turn order |
| `decks` | one per seat: `deck` (the cards besides the commanders), `commander` (a name, or two for partners), `name` (optional, archive only). Validated per seat exactly as `deck_a`/`deck_b`, with the same 422 bodies naming the `seat`. With `seats: 2` it's the same as `deck_a`/`deck_b` + `commander_a`/`commander_b` |
| `human_seats` | any one or more different seats `0..seats-1` (default `[human_seat]`). For 3+ seats this replaces the 1v1 "[0], [1] or [0, 1]" rule; a 1v1 keeps that rule |
| `pilots` | optional, one per seat: `null` (or `"human"`) for a person, else who plays the seat. Default `"rules"` (the rules player) for every non-human seat. `"bolt"`: Bolt's 1v1 network played zero-shot, seeing all live opponents as one (lowest opponent life, total hand; the rules player picks which opponent to attack or target; `src/bolt/mp_zero_shot.py`). It needs a play network: the service's own, or the checkpoint at `BOLT_MP_NET`. Without one it is refused with 422 `{"error": "pilots: seat N: 'bolt' isn't available for 3+ seats yet", "available": ["rules"]}`. `pilot` is ignored for 3+ seats |
| `first` | the seat that starts, `0..seats-1`; otherwise `seed % seats` |
| `multi_combat` | optional, default `false`: per-attacker combat (each attacking creature picks the player it attacks with an `AttackPlayer` move; each defending player blocks in turn). `false` is combat-lite (`ChooseOpponent` below). Needs the engine's support: `GET /v1/health` `features` has `"multi_combat"`; otherwise 422 `"this engine has no multi_combat yet ..."`. With `seats: 2` it is 422 `"multi_combat is for 3 or more seats ..."`. The response echoes `"multi_combat": true` when set |
| `starting_life`, `auto_command_zone`, `manual_mana_seats`, `strict`, `frames` | as for 1v1; `auto_command_zone` has one boolean per seat (left out: all `false`) |

`deck_a`/`deck_b` are now optional in the body (they were required): a 1v1 without them and without
`decks` is 422 `"deck_a and deck_b are required (or decks, one per seat)"`. `seats` outside 2-6 is 422.

Response: as for 1v1, plus `"seats": N` and `"pilots"` (per seat, `"human"` for a person):
`{"game_id", "human_seats", "seats": 4, "pilots": ["human", "rules", "rules", "rules"], "state": {...}}`.

**Bots.** Every non-human seat plays whenever it's that seat's turn to act, in the same request that
made it their turn (as the 1v1 bot does), until a person must decide. A bot works out its move on a copy
of the game with the game's lock released, so `GET /v1/game/{id}`, `/version`, `/wait` and every other
table answer while it thinks.

**State additions (3+ seats only; a 1v1 view has none of them):**

| Field | Meaning |
|---|---|
| `seats` | the number of seats |
| `mp_note` | the table's preview note (today `"Multiplayer preview."`): show it on the table |
| `view.players` | N entries, by seat. Each seat sees only its own `hand`; the others are `null` with `hand_size` as usual. Spectating (`?seat=N&spectate=true`) takes any seat `0..N-1` |
| `view.players[n].left` | `true` once that player has left the game (lost, or conceded) |
| `view.players[n].placement` | `null` while still in; the place once out (with 4 seats the first out is 4th; the winner is 1st) |
| `view.players[n].corrupted` | true while **any** opponent has three or more poison counters |
| `active`, `to_act`, `pending.player` | seats, as in 1v1 (turn owner, priority holder / decider) |
| `result.placements` | once the game is over: the place per seat (`null` for anyone still in when the service ended it) |
| `result.winner` | the winning seat, or `null` (draw, concede, eliminated, timeout) |

`result.outcome` is `"win"` or `"draw"` (the engine ended it), or one the service sets:

- `"concede"`: `{"winner": null, "outcome": "concede", "conceded": N, "placements": [...]}`: the last person
  still in conceded. The bots don't play on; the conceder is placed last of those still in.
- `"eliminated"`: every person at the table is out; the bots don't play on.
- `"timeout"`: the game ran past its turn or move budget (below).

**Conceding** (`POST /v1/game/{id}/concede {"seat": N}`) with 3+ seats: that player leaves the game (their
cards leave with them), not "the other seat wins". If no other person is still in, the game ends as
`"concede"` above. If another person is, the engine removes the seat (`Game.concede`), the log gets the
usual `Conceded` entry, and play goes on (bots move until a person decides). An engine without
`Game.concede` answers that case with 409 and the current state.

**A new decision: `ChooseOpponent`** (`pending.kind`, and `pending.choice`). Asked only when there's more than
one answer, so a 1v1 never sees it. `pending.purpose` says what it's for: `"AttackTarget"` (once per
combat, the attacking player picks the ONE player to attack before declaring attackers; only that player
blocks) or the card's choice ("target opponent", "choose an opponent"), with `pending.source` the card
asking. The moves are `kind: "ChoosePlayer"` with `player` (the seat). Labels:

| Purpose | Label |
|---|---|
| `AttackTarget` | `"Attack player 3"` (seat + 1) |
| anything else, with a source | `"<card>: choose player 3"` (`"<card>: choose yourself"` for your own seat) |
| anything else | `"Choose player 3"` |

The page should show the player's name for `player` rather than the number. With 3+ seats, a
`TargetPlayer` move at another player is labelled `"Target player N"` (seat + 1) instead of
`"Target opponent"`, and "change the target" moves name the player the same way; `player` is the seat as
before.

**multi_combat** (`"multi_combat": true` tables):

- Declaring attackers, each move is `kind: "AttackPlayer"` with `objects: [creature]` and `player` (the seat it
  attacks), labelled `"Attack player 3 with <creature>"`; `FinishAttacks` ends the declaration. Planeswalkers
  and battles are attacked as in 1v1 (`AttackPlaneswalker`).
- `view.combat` gains `defender` (the seat now blocking: defending players block one at a time) and `attacked`:
  `[[attacker id, seat], ...]`, whom each attacker attacks: draw one arrow per creature. Both keys are only in
  3+ seat views; a 1v1 `combat` is unchanged.
- A new yes/no decision `MyriadCopy` (`pending.choice`): for each other opponent, whether myriad makes a token
  copy attacking them; `"<card>: myriad copy attacking player 3"` / `"<card>: no copy for player 3"`.
  `pending.target_player` is that opponent's seat.
- The `"bolt"` pilot decides which creatures attack with its network and, for each one, whom it attacks with the
  rules player's choice (the lowest-life opponent when the rules player wouldn't attack with it).
- Log `Action` entries carry `seat` (who acted) as for every table, and `player` for a move naming a player
  (`AttackPlayer`, `ChoosePlayer`, `TargetPlayer`).

**Budgets.** A table's idle archive time and its turn and move limits scale with the seats:
`max(1v1's, 1v1's × seats / 2)` (6 h idle, 200 turns, 20,000 moves for 1v1; 12 h, 400 and 40,000 for 4 seats).

**Archive** (`GET /v1/game/{id}/archive`, `/v1/archive`): a 3+ seat record adds `seats`, `pilots` and
`placements`; `decks`, `life` and `poison` have one entry per seat.

### Loop shortcuts (CR 732) and "activate N times" (lane LS, additive, 2026-12-09; off by default)

Only with `BOLT_LOOPS=1` on the service (`GET /v1/health` then lists `"loops"` in `features`); off, no game
JSON changes and the loop routes answer 404 `{"loops": "off"}`. The full shape, with examples, is
`~/bolt-handoff/merger/lane_ls/api_shape.md`; in short:

- `state.loops` (human seats): `offers` (loops repeatable from this exact position: `loop_id`, stable `key` /
  `key_text`, `cards`, per-iteration `delta` + `delta_text`, `unbounded`, `choices`), `activate_n` (legal-action
  indices "activate N times" takes), `recording`, `batch`, `proposal` (an opponent's view of a proposed
  shortcut, CR 732.2), `last_result`. `state.loops_found`: this game's loop-found events (latest 20;
  `?since_seq=K` on `GET /v1/game/{id}` for newer only).
- `POST /v1/game/{id}/loop/repeat` `{seat, version, loop_id, n: 1-1000 | "max_safe" | "until_dead"}`,
  `POST /v1/game/{id}/loop/record` `{seat, version, op: start | done | cancel}`,
  `POST /v1/game/{id}/loop/activate` `{seat, version, action_index, n: 1-1000 | "max_safe"}`: each returns the
  state plus `loop_result` (`done`, `status` done | stopped | waiting, `stopped.reason` / `text`, `delta`, `total`).
- Every iteration is played through the engine's normal moves and state-based actions; a step that can't be
  matched, or one that would lose you the game, is undone and the batch stops saying why. Opponents get one
  real priority window per batch (a pass accepts; anything else ends the batch); Bolt seats answer it with
  their pilot.
- `POST /v1/game` takes optional `deck_key_a` / `deck_key_b` (and `key` per seat in `decks`): NL's deck keys,
  used in loop keys and loop-found events.
- `GET /v1/loops?since=<seq>` → `{"events": [...], "next": seq}`: every loop-found event (human and Bolt seats),
  from the service's append-only `logs/loops_found.jsonl` (`BOLT_LOOPS_LOG`), `seq` increasing across restarts.

## Versioning

Breaking changes get `/v2`; additive fields can appear in v1 at any time, so ignore fields you don't
know.
