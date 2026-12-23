//! Cards push 4, lane PC8. Scripts in src/scripts/w4_pc8.rs. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn every_lane_w4_pc8_card_is_supported() {
    for &name in bolt_cards::scripts::W4_PC8_SCRIPTED {
        supported(name);
    }
    // Supported without a script (keywords only).
    for name in [
        "Serra Angel",
        "Thornweald Archer",
        "Winged Coatl",
        "Skyhunter Skirmisher",
    ] {
        supported(name);
    }
    // Parked: what each card needs from bolt-core (claims released). First round:
    //
    // Crosis, the Purger: [needs:choice] "choose a color, then that player reveals their hand and discards all cards of that color": choose a colour on resolution (core-w4-mass has ChooseColor), then the player a combat damage trigger is about discards every card of it
    // Grappling Hook: [needs:other] "you may have target creature block it this turn if able" on "Whenever equipped creature attacks": the trigger doesn't carry the attacker (`extra` is None), and the block-this-attacker requirement lasts one combat, not the turn
    // Intet, the Dreamer: [needs:zone-cast] "exile the top card of your library face down ... You may play that card without paying its mana cost for as long as Intet remains on the battlefield": lane E's ExileTop does the rest, but its W3cEUntil has no "while the source remains on the battlefield" (the player who exiled it keeps it even if Intet is stolen)
    // Kheru Mind-Eater: [needs:zone-cast] "that player exiles a card from their hand face down": the damaged player picks a card of their own hand, exiled face down with the source; lane E's ExiledWith way covers playing it
    // Mairsil, the Pretender: [needs:zone-cast] "exile an artifact or creature card from your hand or graveyard and put a cage counter on it", then "has all activated abilities of all cards you own in exile with cage counters", each once a turn
    // Orator of Ojutai: [needs:cost] "you may reveal a Dragon card from your hand" as an optional cost of a creature spell, remembered for "if you revealed a Dragon card or controlled a Dragon as you cast this spell"
    // Spellbound Dragon: [needs:count] "+X/+0 until end of turn, where X is the discarded card's mana value": a count reading the card discarded earlier in the same resolution
    // Taj-Nar Swordsmith: [needs:cost] "you may pay {X}. If you do, search your library for an Equipment card with mana value X or less": core-w4-actcost's MayPayX, plus a search for a subtype with mana value at most X
    // Basandra, Battle Seraph: [needs:other] "Players can't cast spells during combat" (only the opponents' version exists) and "Target creature attacks this turn if able" (a MustAttack for a target slot: core-w4-restrict)
    // Bathe in Light: [needs:other] radiance: "Target creature and each other creature that shares a color with it gain protection from the chosen color until end of turn"
    // Cleansing Beam: [needs:other] radiance: "2 damage to target creature and each other creature that shares a color with it" (a "shares a color with the slot" test for core-w4-mass)
    // Death by Dragons: [needs:other] "Each player other than target player creates": a Who for everyone but the target (the token, t.red_dragon_5, exists)
    // Djinn of Infinite Deceits: [needs:cost] "You can't activate this ability during combat": an activation limit to outside combat (the exchange exists)
    // Dragon Whelp: [needs:count] "If this ability has been activated four or more times this turn, sacrifice this creature at the beginning of the next end step": activations (not resolutions) of one ability counted, and that delayed sacrifice of the source
    // Dungeon Geists: [needs:other] "That creature doesn't untap during its controller's untap step for as long as you control this creature": lane C has the hold only for a creature the source copied; it's needed for a target slot
    // Grave Sifter: [needs:choice] "each player chooses a creature type and returns any number of cards of that type from their graveyard to their hand"
    // Leafdrake Roost: [needs:token=2/2 green and blue Drake creature with flying] the granted "{G}{U}, {T}" ability itself exists (granted_to_attached)
    // Leonin Bladetrap: [needs:other] "2 damage to each attacking creature without flying": core-w4-mass has NonFlier but no "attacking" test
    // Malfegor: [needs:count] "Each opponent sacrifices a creature of their choice for each card discarded this way": each opponent sacrifices N, N the cards this resolution discarded
    // Mana-Charged Dragon: [needs:other] join forces: "each player starting with you may pay any amount of mana", then +X/+0 for the total paid
    // Oros, the Avenger: [needs:other] "3 damage to each nonwhite creature": core-w4-mass has it (NoneOf Color(0), Damage)
    // Razorjaw Oni: [needs:other] "Black creatures can't block": core-w4-restrict's CantBlock(Anyone, ..) needs a colour in W4cRestrictWhich
    // Rubinia Soulsinger: [needs:choice] "You may choose not to untap" during the untap step, and control "for as long as you control Rubinia Soulsinger and Rubinia Soulsinger remains tapped"
    // Surveyor's Scope: [needs:count] search for up to X basics, "X is the number of players who control at least two more lands than you"
    // Tornado Elemental: [needs:other] "You may have this creature assign its combat damage as though it weren't blocked" for the card itself (core-w4-dmgmod has it only for an Aura's creature); "6 damage to each creature with flying" also needs lane A or core-w4-mass
    // Voice of All: [needs:other] "This creature has protection from the chosen color": exists only for the creature an Aura enchants
    // Wren's Run Packmaster: [needs:keyword-trigger] champion an Elf ("sacrifice it unless you exile another Elf you control", back when it leaves)
    // Charging Cinderhorn: [needs:branch] "if no creatures attacked this turn" at each player's end step, then damage equal to its fury counters to that player
    // Curse of Vengeance: [needs:keyword-trigger] triggers "Whenever enchanted player casts a spell" and "When enchanted player loses the game", then X life and X cards for its spite counters
    // Gamekeeper: [needs:other] "reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and put all other cards revealed this way into your graveyard": core-w4-p4's Look has it (Until, Battlefield, rest Graveyard); the base puts the rest on the bottom
    // Grab the Reins: [needs:count] "Sacrifice a creature. Grab the Reins deals damage equal to that creature's power to any target": a sacrifice on resolution (not a cost) whose power the next effect reads
    // Grave Upheaval: [needs:other] "Put target creature card from a graveyard onto the battlefield under your control. It gains haste": reanimation with haste that doesn't end (every haste variant also sacrifices, exiles or returns the creature, or ends at end of turn)
    // Gwafa Hazid, Profiteer: [needs:counters] "Creatures with bribery counters on them can't attack or block": a named counter on another permanent and a restriction for exactly that kind
    // Oath of Druids: [needs:choice] "that player chooses target player who controls more creatures than they do and is their opponent": a target chosen by the active player, compared with their creature count; then an optional reveal until a creature card with the rest into the graveyard
    // Order // Chaos: [needs:other] Chaos: "Creatures can't block this turn", also for creatures that enter later (Order alone is scriptable)
    // Prismatic Geoscope: [needs:count] "Add X mana in any combination of colors, where X is the number of basic land types among lands you control": a domain count for a mana ability
    // Thopter Foundry: [needs:cost][needs:token=1/1 blue Thopter artifact creature with flying] "Sacrifice a nontoken artifact" as a cost: core-w4-actcost's W4cActcostWhat has no "nontoken"
    // Trial // Error: [needs:other] Trial: "Return all creatures blocking or blocked by target creature to their owner's hand"
    // Cobra Trap: [needs:cost] "If a noncreature permanent under your control was destroyed this turn by a spell or ability an opponent controlled, you may pay {G} rather than pay this spell's mana cost": that event remembered, as an alternative cost's condition
    // Mirror Match: [needs:copy] a token copy of each attacker "that's blocking that creature", exiled at end of combat, and "Cast this spell only during the declare blockers step"
    // Thought Reflection: [needs:other] "If you would draw a card, draw two cards instead" without the "except the first" of Teferi's Ageless Insight (core-w3-n has it only at max speed)
    // Urza's Rage: [needs:other] "If this spell was kicked, instead it deals 10 damage ... and the damage can't be prevented": unpreventable damage of one source (core-w4-dmgmod makes all damage unpreventable for the turn)
    // Celestial Crusader: [needs:other] "Other white creatures get +1/+1": a scope for every player's other creatures of a colour (only your own exist)
    // Crown of Doom: [needs:other] "Target player other than this artifact's owner gains control of it": a player filter that leaves out the source's owner
    // Dulcet Sirens: [needs:other] "Target creature attacks target opponent this turn if able": an attack requirement for a slot aimed at a player in another slot
    // Fathom Seer: [needs:cost] "Morph—Return two Islands you control to their owner's hand": a morph cost that isn't mana
    // Infinite Reflection: [needs:copy] "each other nontoken creature you control becomes a copy of that creature" and "Nontoken creatures you control enter as a copy of enchanted creature"
    // Requiem Angel: [needs:keyword-trigger] "Whenever another non-Spirit creature you control dies": a type filter on that trigger, and it misses creatures that die at the same time as the source (known engine trap)
    // Xathrid Demon: [needs:count][needs:branch] "sacrifice a creature other than this creature, then each opponent loses life equal to the sacrificed creature's power. If you can't sacrifice a creature, tap this creature and you lose 7 life"
    // Augury Adept: [needs:count] "reveal the top card of your library and put that card into your hand. You gain life equal to its mana value" (core-w4-addcost has the version where opponents lose the life)
    // Brooding Saurian: [needs:other] "each player gains control of all nontoken permanents they own"
    // Curse of Chaos: [needs:keyword-trigger] "Whenever a player attacks enchanted player with one or more creatures, that attacking player may discard a card": the choice and the draw belong to the attacking player, whom the trigger doesn't name
    // Curse of Shallow Graves: [needs:keyword-trigger] "that attacking player may create a tapped 2/2 black Zombie creature token": the choice and the token belong to the attacking player, whom the trigger doesn't name
    //
    // Scripted in lane reduce: Sentry Bot, Strong Back, Ephara's Dispersal, Price of Fame, Savage Stomp.
    //
    // Second round, on the merged engine lanes. The word after the tag is the engine piece it belongs to:
    //
    // Lightkeeper of Emeria: [needs:count] count2: "gain 2 life for each time it was kicked": a count of the source's kicks for an enters trigger (lane A's X is the trigger's own, 0 there; the permanent's `x` holds the kicks)
    // Sulfurous Blast: [needs:branch] cond: "If you cast this spell during your main phase": true only for a cast spell. Condition::YourMainPhase also holds for a copy, which wasn't cast and deals 2
    // Ruthless Radrat: [needs:cost] castcost: "Squad—Exile four cards from your graveyard": squad takes only mana
    // Sticky Fingers: [needs:other] grant: "Enchanted creature has ... \"Whenever this creature deals combat damage to a player, create a Treasure token.\"": a triggered ability granted by an Aura, controlled by the creature's controller
    // Strong, the Brutish Thespian: [needs:counters] counters2: "You gain life rather than lose life from radiation"
    // Survivor's Med Kit: [needs:choice] modes: "Choose one that hasn't been chosen" on an activated ability, remembered for the permanent (only triggered abilities have it)
    // Synth Eradicator: [needs:zone-cast] zonecast2: "exile the top card of your library. You may get {E}{E}. If you don't, you may play that card this turn": permission for just the card this resolution exiled, given after a choice (PlayExiledWithSource would also free the earlier ones)
    // The Master, Transcendent: [needs:other] zonecast2: "target creature card in a graveyard that was milled this turn" as a target in any graveyard, returned as "a green Mutant with base power and toughness 3/3" that loses its other colors and creature types
    // The Motherlode, Excavator: [needs:other] restrict2: "creatures that player controls without flying can't block this turn", with "you may pay {E}{E}{E}{E}. When you do, destroy target nonbasic land defending player controls" as a reflexive trigger
    // The Prydwen, Steel Flagship: [needs:token=2/2 white Human Knight creature with "This token gets +2/+2 as long as an artifact entered the battlefield under your control this turn."] tokens: the condition exists (StaticCondition::W3cFArtifactEntered)
    // Three Dog, Galaxy News DJ: [needs:copy][needs:cost] copy2: "pay {2} and sacrifice an Aura attached to Three Dog", then "for each other attacking creature you control, create a token that's a copy of that Aura attached to that creature"
    // Thrill-Kill Disciple: [needs:cost] castcost: "Squad—{1}, Discard a card": squad takes only mana (the Junk token exists)
    // Vault 112: Sadistic Simulation: [needs:zone-cast] zonecast2: "exile that many cards from the top. You may play one of those cards without paying its mana cost": exile as many as the {E} paid, then play one, a land too, as this resolves (CastNow only casts)
    // Vault 11: Voter's Dilemma: [needs:choice] group: "Each player secretly votes for up to one creature, then those votes are revealed", then destroy each creature with the most votes
    // Veronica, Dissident Scribe: [needs:keyword-trigger] acttrig: "Whenever you discard one or more nonland cards for the first time each turn"
    // Winding Constrictor: [needs:counters] counters2: "that many plus one of each of those kinds of counters" on artifacts too, and for the counters you get yourself
    // Aerial Extortionist: [needs:zone-cast] zonecast2: "For as long as that card remains exiled, its owner may cast it" (lane E's permission is always the controller's), and "Whenever another player casts a spell from anywhere other than their hand"
    // Ashcloud Phoenix: [needs:other] facedown: "return it to the battlefield face down under your control", from the graveyard
    // Branch of Vitu-Ghazi: [needs:other] mana: "add two mana of any one color. Until end of turn, you don't lose this mana as steps and phases end", and disguise on a land
    // Case of the Shifting Visage: [needs:branch] cond: "To solve — There are fifteen or more cards in your graveyard": a condition counting your graveyard (the surveil and the copy, lane C's YouCast + CopySpell, exist)
    // Copy Catchers: [needs:keyword-trigger] acttrig: "Whenever you surveil" (YouScryOrSurveil also fires on scry)
    // Dimir Spybug: [needs:keyword-trigger] acttrig: "Whenever you surveil" (YouScryOrSurveil also fires on scry)
    // Disinformation Campaign: [needs:keyword-trigger] acttrig: "Whenever you surveil" (YouScryOrSurveil also fires on scry)
    // Discovery // Dispersal: [needs:choice] group: Dispersal: "Each opponent returns a nonland permanent they control with the greatest mana value among permanents they control to its owner's hand, then discards a card" (Discovery is ready)
    // Foreboding Steamboat: [needs:choice] group: "each player chooses two nontoken, non-Vehicle creatures they control. Exile them until this Vehicle leaves the battlefield", then "put a card exiled with it into its owner's graveyard"
    // Innocuous Researcher: [needs:count] count2: parley: "each player reveals the top card of their library. For each nonland card revealed this way, you investigate. Then each player draws a card" as a trigger; and "you can't cast spells until your next turn"
    // Storm Fleet Negotiator: [needs:count] count2: the same parley trigger, making Map tokens (the token exists)
    // Printlifter Ooze: [needs:token=0/0 green Ooze creature with trample] tokens; and facedown: "Whenever this creature or another creature you control is turned face up"
    // Serene Sleuth: [needs:count] count2: "investigate for each goaded creature you control. Then each creature you control is no longer goaded": a count of goaded creatures, and an effect that ends goad
    // Sophia, Dogged Detective: [needs:cost] actcost2: "{1}, Sacrifice an artifact token" (any token, or any artifact, exists)
    // Tesak, Judith's Hellhound: [needs:other] scope: "Other Dogs you control have unleash" and "Creatures you control with counters on them have haste" for counters of any kind
    // Tezzeret, Betrayer of Flesh: [needs:cost] reduce: "The first activated ability of an artifact you activate each turn costs {2} less to activate"
    // Ugin's Mastery: [needs:keyword-trigger] casttrig: "Whenever you cast a colorless creature spell" (YouCastColorless takes any spell; W3cCast has no colorless); then atktrig: "Whenever you attack with creatures with total power 6 or greater, you may turn a face-down creature you control face up"
    // Unexplained Absence: [needs:other] facedown: "For each permanent exiled this way, its controller cloaks the top card of their library"
    // Breeches, Brazen Plunderer: [needs:zone-cast] zonecast2: "Whenever one or more Pirates you control deal damage to your opponents, exile the top card of each of those opponents' libraries": one trigger that knows every opponent damaged (lane E's ExileTop can give the permission)
    // Crossway Troublemakers: [needs:other] scope: "Attacking Vampires you control have deathtouch and lifelink": a static scope for attacking creatures of a subtype (the dies trigger is ready: lane C's Dies with a subtype)
    // Deeproot Historian: [needs:zone-cast] zonecast2: "Merfolk and Druid cards in your graveyard have retrace": W3cEWay's discard takes any card, retrace needs a land card
    // Don Andres, the Renegade: [needs:other] scope: "Each creature you control but don't own gets +2/+2, has menace and deathtouch, and is a Pirate", and "Whenever you cast a noncreature spell you don't own"
    // Enterprising Scallywag: [needs:branch] cond: "if you descended this turn" (a permanent card was put into your graveyard from anywhere this turn)
    // From the Rubble: [needs:counters] counters2: "return target creature card of the chosen type from your graveyard to the battlefield with a finality counter on it": reanimation of a target slot with a finality counter
    // Ghost of Ramirez DePietro: [needs:other] restrict2: "can't be blocked by creatures with toughness 3 or greater"; and a target "card in a graveyard that was discarded or put there from a library this turn"
    // Kari Zev, Skyship Raider: [needs:other] atktrig: "Ragavan enters tapped and attacking. Exile that token at end of combat": a new token (not a copy) whose attacked player you choose, exiled at end of combat (the token exists)
    // King Narfi's Betrayal: [needs:zone-cast] zonecast2: "you may exile a creature or planeswalker card from each graveyard", exiled with this Saga, one choice per player's graveyard (lane E's PlayExiledWithSource covers chapters II and III)
    // March of the Canonized: [needs:token=4/3 white and black Vampire Demon creature with flying] tokens; and cond: "if your devotion to white and black is seven or greater" as a trigger's condition (the 1/1 lifelink Vampire exists)
    // Mavren Fein, Dusk Apostle: [needs:keyword-trigger] atktrig: "Whenever one or more nontoken Vampires you control attack" (YouAttackWithSubtype counts tokens)
    // Merfolk Cave-Diver: [needs:keyword-trigger] acttrig: "Whenever a creature you control explores"
    // Nicanzil, Current Conductor: [needs:keyword-trigger] acttrig: "Whenever a creature you control explores a land card" and "... a nonland card"
    // Topography Tracker: [needs:other] acttrig: "If a creature you control would explore, instead it explores, then it explores again" (the Map token exists)
    // Promise of Aclazotz // Foul Rebirth: [needs:cost] actcost2: "you may sacrifice a non-Demon creature. If you do, populate": a sacrifice on resolution with a subtype left out; and the second half
    // Shifting Ceratops: [needs:choice] modes: "gains your choice of reach, trample, or haste until end of turn": a keyword chosen as the ability resolves (modes are chosen on activation)
    // Singer of Swift Rivers: [needs:other] scope: "You may cast Merfolk spells as though they had flash" (flash_subtype_and_artifacts adds artifacts; the shield counter, lane K's ShieldCounterOnSlot, exists)
    // Skeleton Crew: [needs:token=2/2 black Skeleton Pirate creature] tokens; dietrig: "Whenever one or more creature cards leave your graveyard" once per event; scope: "each other creature you control that's a Skeleton or Pirate"
    // Timothar, Baron of Bats: [needs:keyword-trigger][needs:token=1/1 black Bat creature with flying] dietrig: "you may pay {1} and exile it. If you do, create" a token that "gains \"When this token deals combat damage to a player, sacrifice it and return the exiled card to the battlefield tapped.\""
}

/// Passes until a trigger of turn `turn`'s upkeep asks something.
fn upkeep_question(g: &mut Game, turn: u32) {
    advance(g, |g| {
        assert!(g.turn <= turn, "no question in turn {turn}");
        g.turn == turn
            && g.step == Step::Upkeep
            && matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
}

#[test]
fn hada_spy_patrol_levels_up() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hada Spy Patrol");
    let look = |g: &Game| {
        let k = g.keywords(h);
        (
            (g.power(h), g.toughness(h)),
            k.has(Keywords::UNBLOCKABLE),
            k.has(Keywords::SHROUD),
        )
    };
    assert_eq!(look(&g), ((1, 1), false, false));
    for want in [
        ((2, 2), true, false),
        ((2, 2), true, false),
        ((3, 3), true, true),
        ((3, 3), true, true),
    ] {
        act(&mut g, Action::Activate(h, 0));
        settle(&mut g);
        assert_eq!(look(&g), want);
    }
    assert!(g.legal_actions().contains(&Action::Activate(h, 0)));
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "only as a sorcery"
    );
}

#[test]
fn hunting_triad_makes_elves_or_reinforces() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Hunting Triad");
    cast_with(&mut g, t, first);
    let elves = tokens(&g, 0, "Elf Warrior");
    assert_eq!(elves.len(), 3);
    for e in elves {
        assert_eq!((g.power(e), g.toughness(e)), (1, 1));
        assert_eq!(g.def_of(e).colors, [false, false, false, false, true]);
        assert!(g.has_subtype(e, "Elf") && g.has_subtype(e, "Warrior"));
    }
    // Reinforce 3, at instant speed, on any creature.
    let t = hand(&mut g, 0, "Hunting Triad");
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(!g.legal_actions().contains(&Action::Cast(t)), "a sorcery");
    act(&mut g, Action::Activate(t, 0));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&mine) && offered.contains(&theirs),
        "{offered:?}"
    );
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!(g.obj(t).zone, Zone::Graveyard, "discarded as the cost");
    assert_eq!((g.power(mine), g.toughness(mine)), (5, 5));
    assert_eq!(g.obj(mine).counters, 3);
    assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 2));
}

#[test]
fn act_of_authority_goes_to_the_controller_of_what_it_exiles() {
    let mut g = multi(4);
    let one = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 2, "Grizzly Bears");
    // Seat 3 owns this one, but seat 2 controls it.
    let two = put(&mut g, 3, "Sol Ring");
    g.objects[two.0 as usize].controller = 2;
    let a = hand(&mut g, 0, "Act of Authority");
    act(&mut g, Action::Cast(a));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&bears), "not a creature");
            Action::Target(Target::Object(one))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(one).zone, Zone::Exile);
    assert_eq!(g.obj(a).controller, 0, "entering doesn't give it away");
    // Seat 0's next upkeep: exile what seat 2 controls, so seat 2 gets the enchantment.
    upkeep_question(&mut g, 7);
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(Target::Object(two))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(two).zone, Zone::Exile);
    assert_eq!((g.obj(a).zone, g.obj(a).controller), (Zone::Battlefield, 2));
    // Seat 2's upkeep: it's their trigger now. Declined, nothing is exiled and nobody gains it.
    upkeep_question(&mut g, 9);
    assert_eq!(g.active, 2);
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let l = g.legal_actions();
            let want = Action::Target(Target::Object(mine));
            if l.contains(&want) {
                want
            } else {
                l[0]
            }
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!((g.obj(a).zone, g.obj(a).controller), (Zone::Battlefield, 2));
}

// ----- Round two, on the merged engine lanes -----

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// `who` attack, each the player beside it; triggers are answered by `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat with no blocks, answered by `f`, to the second main phase.
fn unblocked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lib_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Passes until seat `p` has priority with nothing on the stack.
fn priority_of(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::Priority(p) && g.items.is_empty());
}

#[test]
fn licia_costs_less_for_life_gained_and_pays_life_for_counters() {
    let mut g = game_with(2, 1);
    let l = hand(&mut g, 0, "Licia, Sanguine Tribune");
    let cast = Action::Cast(l);
    assert!(!g.legal_actions().contains(&cast), "eight mana, five lands");
    g.life_gained_this_turn[0] = 2;
    assert!(!g.legal_actions().contains(&cast), "six mana");
    g.life_gained_this_turn[0] = 3;
    cast_with(&mut g, l, first);
    assert_eq!(zone(&g, l), Zone::Battlefield);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!((g.obj(l).counters, pt(&g, l)), (3, (7, 7)));
    assert_eq!(life(&g), vec![35, 40]);
    assert!(
        !g.legal_actions().contains(&Action::Activate(l, 0)),
        "once a turn"
    );
    advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Activate(l, 0)),
        "only on your turn"
    );
}

#[test]
fn bloodspore_thrinax_gives_later_creatures_its_counters() {
    let mut g = game2();
    let fodder = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
    let t = hand(&mut g, 0, "Bloodspore Thrinax");
    act(&mut g, Action::Cast(t));
    run(&mut g, |g| {
        let l = g.legal_actions();
        fodder
            .iter()
            .map(|&b| Action::Pick(b))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    });
    assert!(fodder.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
    assert_eq!(
        (g.obj(t).counters, pt(&g, t)),
        (2, (4, 4)),
        "devour 1, not its own bonus"
    );
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!((g.obj(b).counters, pt(&g, b)), (2, (4, 4)));
}

#[test]
fn phantom_nantuko_loses_a_counter_instead_of_taking_damage() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Phantom Nantuko");
    cast_with(&mut g, p, first);
    assert_eq!(pt(&g, p), (2, 2));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(p)]));
    assert_eq!(
        (zone(&g, p), pt(&g, p), g.obj(p).damage),
        (Zone::Battlefield, (1, 1), 0)
    );
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert!(g.obj(p).tapped);
    assert_eq!(pt(&g, p), (2, 2));
}

#[test]
fn akroan_horse_goes_to_an_opponent_whose_opponents_get_soldiers() {
    let mut g = multi(4);
    let h = hand(&mut g, 0, "Akroan Horse");
    let mut asked = false;
    act(&mut g, Action::Cast(h));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::ChoosePlayer(2)) {
            asked = true;
            assert!(!l.contains(&Action::ChoosePlayer(0)), "an opponent");
            Action::ChoosePlayer(2)
        } else {
            l[0]
        }
    });
    assert!(asked);
    assert_eq!(g.obj(h).controller, 2);
    turn_of(&mut g, 5, 2);
    for (p, n) in [(0, 1), (1, 1), (2, 0), (3, 1)] {
        let s = tokens(&g, p, "Soldier");
        assert_eq!(s.len(), n, "seat {p}");
        for x in s {
            assert_eq!(pt(&g, x), (1, 1));
            assert_eq!(g.def_of(x).colors, [true, false, false, false, false]);
        }
    }
}

#[test]
fn arbor_colossus_becomes_monstrous_once_and_destroys_a_flier() {
    let mut g = game_with(2, 10);
    let c = put(&mut g, 0, "Arbor Colossus");
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Serra Angel");
    let ground = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(g), vec![theirs]);
        }
        first(g)
    });
    assert_eq!((g.obj(c).counters, pt(&g, c)), (3, (9, 9)));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    let second = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 3, "already monstrous");
    for x in [mine, ground, second] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
}

#[test]
fn crater_hellion_burns_the_others_and_has_echo() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Crater Hellion");
    cast_with(&mut g, c, first);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!((g.obj(big).damage, g.obj(c).damage), (4, 0));
    assert_eq!(life(&g), vec![40, 40]);
    upkeep_question(&mut g, 5);
    let mut unpaid = g.clone();
    run(&mut unpaid, no_or_first);
    assert_eq!(zone(&unpaid, c), Zone::Graveyard);
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
#[ignore = "needs core-w4-bugs11"]
fn crater_hellion_asks_for_echo_once_at_four_seats() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Crater Hellion");
    cast_with(&mut g, c, first);
    upkeep_question(&mut g, 7);
    let mut unpaid = g.clone();
    run(&mut unpaid, no_or_first);
    assert_eq!(zone(&unpaid, c), Zone::Graveyard);
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    // Seat 0's next turn: not asked again.
    let mut guard = 0;
    while !(g.turn == 11 && g.step == Step::Main1) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        assert!(
            !matches!(g.decision, Some(Decision::PayUpkeep { .. })),
            "turn {}",
            g.turn
        );
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn fell_shepherd_returns_this_turns_dead_after_hitting_seat_two() {
    let mut g = multi(4);
    let shepherd = put(&mut g, 0, "Fell Shepherd");
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let old = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let sac = Action::ActivateWith(shepherd, 0, fodder);
    assert!(
        !g.legal_actions()
            .contains(&Action::ActivateWith(shepherd, 0, shepherd)),
        "another"
    );
    act(&mut g, sac);
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(
        (zone(&g, fodder), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    attack(&mut g, &[(shepherd, 2)], first);
    let mut declined = g.clone();
    unblocked(&mut declined, no_or_first);
    assert_eq!(zone(&declined, fodder), Zone::Graveyard);
    unblocked(&mut g, yes_or_first);
    assert_eq!(life(&g), vec![40, 40, 32, 40]);
    assert_eq!(zone(&g, fodder), Zone::Hand);
    assert_eq!(
        (zone(&g, old), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn cruel_ultimatum_hits_seat_two_and_must_return_a_creature() {
    let mut g = multi(4);
    let bears = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears")];
    let other = put(&mut g, 1, "Grizzly Bears");
    for _ in 0..4 {
        hand(&mut g, 2, "Plains");
    }
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Cruel Ultimatum");
    let (mine, theirs) = (hand_len(&g, 0), hand_len(&g, 2));
    act(&mut g, Action::Cast(c));
    let mut picked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
            return Action::Target(Target::Player(2));
        }
        if l.contains(&Action::Pick(maw)) {
            picked = true;
            assert!(!l.contains(&Action::No), "not optional");
            assert!(l.contains(&Action::Pick(angel)) && !l.contains(&Action::Pick(bolt)));
            return Action::Pick(maw);
        }
        l[0]
    });
    assert!(picked);
    let dead = bears.iter().filter(|&&b| zone(&g, b) == Zone::Graveyard).count();
    assert_eq!((dead, zone(&g, other)), (1, Zone::Battlefield));
    assert_eq!(hand_len(&g, 2), theirs - 3);
    assert_eq!(life(&g), vec![45, 40, 35, 40]);
    assert_eq!((zone(&g, maw), zone(&g, angel)), (Zone::Hand, Zone::Graveyard));
    assert_eq!(hand_len(&g, 0), mine - 1 + 1 + 3);
}

#[test]
fn sierra_counts_hits_on_seat_two_and_pumps_for_a_food() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Sierra, Nuka's Biggest Fan");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, &[(s, 2), (b, 2)], first);
    unblocked(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
    assert_eq!(g.obj(s).quest, 1, "one trigger for both");
    let food = tokens(&g, 0, "Food");
    assert_eq!(food.len(), 1);
    g.objects[s.0 as usize].quest = 3;
    act(&mut g, Action::Activate(food[0], 0));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&theirs), "a creature you control");
        }
        pick(vec![Target::Object(b)])(g)
    });
    assert_eq!((pt(&g, b), pt(&g, s)), ((5, 5), (3, 4)));
    assert_eq!(life(&g)[0], 43, "the Food's own ability");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, b), (2, 2));
}

#[test]
fn vault_87_steals_mutates_and_draws() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mutant = put(&mut g, 1, "Ruthless Radrat");
    let v = hand(&mut g, 0, "Vault 87: Forced Evolution");
    act(&mut g, Action::Cast(v));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&mutant), "non-Mutant");
        }
        pick(vec![Target::Object(bears)])(g)
    });
    assert_eq!(g.obj(bears).controller, 0);
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(g.has_subtype(bears, "Mutant") && g.has_subtype(bears, "Bear"));
    let l = lib_len(&g, 0);
    turn_of(&mut g, 7, 0);
    assert_eq!(
        lib_len(&g, 0),
        l - 1 - 3,
        "the turn's draw, then three for the 3/3 Mutant"
    );
    assert_eq!(zone(&g, v), Zone::Graveyard);
    assert_eq!(g.obj(bears).controller, 1, "only while you control the Saga");
    assert!(g.has_subtype(bears, "Mutant"), "for good");
}

#[test]
fn disorder_in_the_court_exiles_x_and_investigates_x_times() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let spared = put(&mut g, 1, "Serra Angel");
    let d = hand(&mut g, 0, "Disorder in the Court");
    act(&mut g, Action::CastX(d, 2));
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Exile, Zone::Exile));
    assert_eq!(zone(&g, spared), Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
    advance(&mut g, |g| {
        g.step == Step::End && zone(g, theirs) == Zone::Battlefield && g.items.is_empty()
    });
    for (x, p) in [(mine, 0), (theirs, 1)] {
        assert_eq!(
            (zone(&g, x), g.obj(x).controller, g.obj(x).tapped),
            (Zone::Battlefield, p, true)
        );
    }
    assert!(!g.obj(spared).tapped);
}

#[test]
fn master_of_death_surveils_and_comes_back_for_a_life() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Master of Death");
    let second = top(&mut g, 0, "Grizzly Bears");
    let t = top(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Cast(m));
    let mut seen = 0;
    run(&mut g, |g| match &g.decision {
        Some(Decision::Surveil { cards }) => {
            seen += 1;
            if cards.contains(&t) {
                Action::Yes
            } else {
                Action::No
            }
        }
        _ => first(g),
    });
    assert_eq!(seen, 2);
    assert_eq!((zone(&g, t), zone(&g, second)), (Zone::Graveyard, Zone::Library));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(m)]));
    assert_eq!(zone(&g, m), Zone::Graveyard);
    upkeep_question(&mut g, 5);
    let mut declined = g.clone();
    run(&mut declined, no_or_first);
    assert_eq!((zone(&declined, m), life(&declined)[0]), (Zone::Graveyard, 40));
    run(&mut g, yes_or_first);
    assert_eq!((zone(&g, m), life(&g)[0]), (Zone::Hand, 39));
}

#[test]
fn notion_rain_orders_what_it_keeps_then_draws_and_hurts() {
    let mut g = game2();
    let n = hand(&mut g, 0, "Notion Rain");
    let deep = top(&mut g, 0, "Colossal Dreadmaw");
    let second = top(&mut g, 0, "Grizzly Bears");
    let t = top(&mut g, 0, "Serra Angel");
    let mut one = g.clone();
    act(&mut g, Action::Cast(n));
    let mut ordered = false;
    run(&mut g, |g| match g.decision {
        Some(Decision::Surveil { .. }) => Action::No,
        Some(Decision::ScryOrder { .. }) => {
            ordered = true;
            first(g)
        }
        _ => first(g),
    });
    assert!(ordered, "two kept: in any order");
    assert_eq!(
        (zone(&g, t), zone(&g, second), zone(&g, deep)),
        (Zone::Hand, Zone::Hand, Zone::Library)
    );
    assert_eq!(life(&g), vec![38, 40]);
    // Both into the graveyard: the draws are the cards below them.
    act(&mut one, Action::Cast(n));
    run(&mut one, |g| match g.decision {
        Some(Decision::Surveil { .. }) => Action::Yes,
        _ => first(g),
    });
    assert_eq!(
        (zone(&one, t), zone(&one, second), zone(&one, deep)),
        (Zone::Graveyard, Zone::Graveyard, Zone::Hand)
    );
}

#[test]
fn carmen_sees_every_players_sacrifices_and_her_own() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Carmen, Cruel Skymarcher");
    let seer = put(&mut g, 2, "Viscera Seer");
    let b = put(&mut g, 2, "Grizzly Bears");
    let two = graveyard(&mut g, 0, "Sol Ring");
    let three = graveyard(&mut g, 0, "Serra Angel");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    priority_of(&mut g, 2);
    act(&mut g, Action::ActivateWith(seer, 0, b));
    settle(&mut g);
    assert_eq!((g.obj(c).counters, pt(&g, c)), (1, (3, 3)));
    assert_eq!(life(&g), vec![41, 40, 40, 40]);
    // Attacking seat 2: up to one permanent card with mana value at most her power, 3.
    attack(&mut g, &[(c, 2)], |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let t = object_targets(g);
            assert!(
                t.contains(&two) && !t.contains(&three) && !t.contains(&bolt),
                "{t:?}"
            );
        }
        pick(vec![Target::Object(two)])(g)
    });
    assert_eq!((zone(&g, two), g.obj(two).controller), (Zone::Battlefield, 0));
    let mine = put(&mut g, 0, "Viscera Seer");
    priority_of(&mut g, 0);
    act(&mut g, Action::ActivateWith(mine, 0, c));
    settle(&mut g);
    assert_eq!(
        (zone(&g, c), life(&g)[0]),
        (Zone::Graveyard, 42),
        "her own sacrifice too"
    );
}

#[test]
fn fathom_fleet_captain_needs_another_nontoken_pirate() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fathom Fleet Captain");
    let mut alone = g.clone();
    attack(&mut alone, &[(c, 1)], |g| {
        panic!("no other Pirate, but asked {:?}", g.decision)
    });
    let k = put(&mut g, 0, "Kari Zev, Skyship Raider");
    let mut declined = g.clone();
    attack(&mut declined, &[(c, 1)], no_or_first);
    assert_eq!(tokens(&declined, 0, "Pirate").len(), 0);
    attack(&mut g, &[(c, 1)], yes_or_first);
    let p = tokens(&g, 0, "Pirate");
    assert_eq!(p.len(), 1);
    assert_eq!(pt(&g, p[0]), (2, 2));
    assert!(g.keywords(p[0]).has(Keywords::MENACE));
    assert_eq!(g.def_of(p[0]).colors, [false, false, true, false, false]);
    // Only a token Pirate beside it now.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(k)]));
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[(c, 1)], |g| {
        panic!("only a token, but asked {:?}", g.decision)
    });
    assert_eq!(tokens(&g, 0, "Pirate").len(), 1);
}

#[test]
fn grim_captains_locker_gives_creature_cards_escape() {
    let mut g = game2();
    let l = put(&mut g, 0, "The Grim Captain's Locker");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let bolts: Vec<ObjId> = (0..5).map(|_| graveyard(&mut g, 0, "Lightning Bolt")).collect();
    let way = |g: &Game, c: ObjId| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
    };
    // The other ability.
    let mut look = g.clone();
    let t = top(&mut look, 0, "Serra Angel");
    act(&mut look, Action::Activate(l, 0));
    run(&mut look, |g| {
        assert!(matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards == &[t]));
        Action::Yes
    });
    assert_eq!(zone(&look, t), Zone::Graveyard);
    assert!(way(&g, b).is_none());
    act(&mut g, Action::Activate(l, 1));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert!(way(&g, bolts[0]).is_none(), "creature cards only");
    let mut later = g.clone();
    turn_of(&mut later, 5, 0);
    assert!(way(&later, b).is_none(), "until end of turn");
    let cast = way(&g, b).expect("escape");
    act(&mut g, cast);
    // Which four to exile is asked.
    run(&mut g, |g| {
        let l = g.legal_actions();
        bolts[1..]
            .iter()
            .map(|&x| Action::Pick(x))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(zone(&g, bolts[0]), Zone::Graveyard, "the player's choice");
    assert!(bolts[1..].iter().all(|&x| zone(&g, x) == Zone::Exile));
}

#[test]
fn warkite_marauder_shrinks_a_creature_of_seat_two() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Warkite Marauder");
    let angel = put(&mut g, 2, "Serra Angel");
    put(&mut g, 1, "Serra Angel");
    put(&mut g, 3, "Serra Angel");
    attack(&mut g, &[(w, 2)], |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(g), vec![angel], "defending player's");
        }
        first(g)
    });
    assert_eq!(pt(&g, angel), (0, 1));
    assert!(!g.keywords(angel).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, angel), (4, 4));
    assert!(g.keywords(angel).has(Keywords::FLYING));
}
