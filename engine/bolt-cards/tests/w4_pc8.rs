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
    // Ready once merged: the missing piece is on another branch (claims kept).
    //
    // Licia, Sanguine Tribune: [needs:cost] ready once merged: lane D ("costs {1} less to cast for each 1 life you gained this turn": W3cDCount::LifeYouGainedThisTurn)
    // Bloodspore Thrinax: [needs:counters] ready once merged: lane A ("Each other creature you control enters with an additional X +1/+1 counters": others_enter_counters)
    // Lightkeeper of Emeria: [needs:count] ready once merged: lane A ("gain 2 life for each time it was kicked": Times(2, X))
    // Phantom Nantuko: [needs:counters] ready once merged: lane H ("prevent that damage. Remove a +1/+1 counter": W3cHExt::phantom)
    // Sulfurous Blast: [needs:branch] ready once merged: lane B ("If you cast this spell during your main phase, ... 3 damage ... instead")
    // Akroan Horse: [needs:token=soldier_1_1_white] ready once merged (each opponent creates a 1/1 white Soldier)
    // Arbor Colossus: [needs:counters] ready once merged: lane G or H ("Monstrosity 3" with a fixed number: SetX, or With { Fixed(3), .. }, before MonstrosityX)
    // Crater Hellion: [needs:other] ready once merged: lane A ("4 damage to each other creature")
    // Fell Shepherd: [needs:other] ready once merged: lane G ("return to your hand all creature cards that were put into your graveyard from the battlefield this turn")
    //
    // Parked: what each card needs from bolt-core (claims released).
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
    // Cruel Ultimatum: [needs:choice] "You return a creature card from your graveyard to your hand": untargeted and mandatory, but Effect::ReturnPickFromGraveyardToHand always offers "No" (every other line is scriptable)
    // Curse of Chaos: [needs:keyword-trigger] "Whenever a player attacks enchanted player with one or more creatures, that attacking player may discard a card": the choice and the draw belong to the attacking player, whom the trigger doesn't name
    // Curse of Shallow Graves: [needs:keyword-trigger] "that attacking player may create a tapped 2/2 black Zombie creature token": the choice and the token belong to the attacking player, whom the trigger doesn't name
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
