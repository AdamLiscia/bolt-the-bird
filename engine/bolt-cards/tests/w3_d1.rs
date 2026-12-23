//! Cards push 3, desktop lane D1. Scripts in src/scripts/w3_d1.rs. Helpers copied from
//! tests/w2_l8.rs and tests/w2_l6.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// The active player attacks with `attackers`; stops once they're declared.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Passes to the second main phase with no blocks, answering anything asked with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Attacks with `attackers`, unblocked, through combat damage, saying yes to any "may".
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    to_main2(g, yes_or_first);
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn every_lane_w3_d1_card_is_supported() {
    // Already supported at 941c7868: Skyhunter Skirmisher (keywords only).
    supported("Skyhunter Skirmisher");
    // Parked, what each one needs:
    // Lossarnach Captain: a "Human Soldier" token, white, 1/1 (t.human_soldier is colourless).
    // Midnight Angel Armor: a "Soldier" token, white, 1/1 (t.soldier is colourless).
    // Ulasht, the Hate Seed: a "Saproling" token, green, 1/1 (t.saproling is colourless).
    // Pillar of Origins: chosen-type mana that pays only creature spells of that type (the engine's also
    // pays that type's abilities, and generic costs of other creature spells).
    // Malevolent Whispers: needs madness fix (a madness cast also costs 2 life)
    // Reality Scramble: reveal from the library until a card shares a card type with the permanent put on the bottom.
    // Tiller Engine: "a land you control enters tapped" with a modal choice (PermanentYouControlEntersTapped would ask for a mode for nonland permanents too).
    // Ulamog's Nullifier: process two cards your opponents own from exile, chosen by you, then "if you do".
    // Fraying Sanity: X = cards put into a player's graveyard from anywhere this turn.
    // Aradesh, the Founder: enlist.
    // The Red Terror: a "whenever a red source you control deals damage" trigger.
    // Keskit, the Flesh Sculptor: a cost sacrificing three other artifacts and/or creatures chosen by the player.
    // Vraska the Unseen: an "Assassin" token, black, 1/1, "Whenever this token deals combat damage to a player, that player loses the game."; and a "deals combat damage to Vraska" trigger until your next turn.
    // Abaddon the Despoiler: cascade granted to spells from hand with mana value at most the life your opponents lost this turn.
    // Saheeli, the Gifted: affinity for artifacts granted to the next spell you cast this turn.
    // Shanid, Sleepers' Scourge: a static scope of other legendary creatures you control, and a "play a legendary land" trigger.
    // Exterminatus: opponents' nonland permanents lose indestructible until end of turn.
    // One, Borg Evolved: ward {2} granted to artifact creatures you control.
    // Experimental Lab // Staff Room: manifest dread that then puts counters on that creature.
    // Armix, Filigree Thrasher: -X/-X by artifacts you control plus artifact cards in your graveyard.
    // The Moment: phase out for as long as the source stays on the battlefield.
    // Widespread Panic: a trigger on a spell or ability causing its controller to shuffle.
    // Delete: X damage to each nonartifact creature and each player.
    // Kinetic Ooze: "if X is 10 or more, double the +1/+1 counters on any number of other target creatures".
    // Licia, Sanguine Tribune: a cost reduction per life you gained this turn.
    // Tahngarth, First Mate: an opponent gaining control of it for that attack, attacking a player you choose.
    // Mutational Advantage: prevent damage this turn to permanents you control with counters.
    // Ian the Reckless: an "if it's modified" condition on an attack trigger.
    // Chishiro, the Shattered Blade: a "Spirit" token, red, 2/2, menace.
    // Chaos Mutation: each chosen creature's controller reveals until a creature card and puts it onto the battlefield.
    // Empyrial Storm: copies per time you cast your commander from the command zone.
    // Genesis Storm: copies per time you cast your commander from the command zone.
    // Iraxxa, Empress of Mars: an "Alien Warrior" token, red, 2/2.
    // Mortarion, Daemon Primarch: an "Astartes Warrior" token, black, 2/2, menace.
    // Thought Reflection: a draw doubler that replaces every draw (the engine's leaves out the first draw of the draw step).
    // Lattice Library: a trigger on casting your first spell with {X} in its cost each turn, and study counters.
    // Cairn Wanderer: keywords from creature cards in all graveyards.
    // Midnight Crusader Shuttle: villainous choice.
    // Jeleva, Nephalia's Scourge: each player exiles X cards (X the mana spent), linked, then one of them cast free on attack.
    // Mob Rule: gain control of all creatures by power until end of turn, untapped and with haste.
    // Hindervines: prevent combat damage only by creatures without +1/+1 counters.
    // Kros, Defense Contractor: a trigger when you put counters on creatures of your opponents, with goad and trample.
    // Thrill-Kill Disciple: squad, and a "Junk" token (colourless artifact, "{T}, Sacrifice this token: Exile the top card of your library. You may play that card this turn. Activate only as a sorcery.").
    // Agility Bobblehead: "can't be blocked this turn except by creatures with haste", and up to X targets by Bobbleheads.
    // Blood Curdle: a menace counter on a creature you choose without targeting.
    // Ulamog's Dreadsire: ward that sacrifices a permanent with mana value 1 or greater.
    // Vihaan, Goldwaker: a static scope of other outlaws, and Treasures becoming 3/3 Construct Assassins.
    // Collective Override: draw a card for each attacking creature, and "both" only if you control a commander.
    // Ashling, the Limitless: evoke {4} granted to Elemental permanent spells cast from hand.
    // Bellowing Mauler: each player loses 4 life unless they sacrifice a nontoken creature of their choice.
    // Wake the Dead: castable only during combat on an opponent's turn.
    // Frontline Heroism: a "Soldier" token, red, 1/1, haste; and a copy of the spell that targets that token.
    // Song of Freyalise: mana abilities granted to your creatures until your next turn.
    // Boneyard Mycodrax: scavenge, and power by the other creature cards in your graveyard.
    // Dread Tiller: a trigger when a creature with a -1/-1 counter dies, putting a land from your hand or graveyard onto the battlefield tapped.
    // Donal, Herald of Wings: a nonlegendary creature spell with flying copied as a 1/1 Spirit token, once each turn.
    // Start the TARDIS: jump-start.
    // C.A.M.P.: fortify, and a "Junk" token (as Thrill-Kill Disciple's).
    // Puppet Master, String Puller: a trigger on goaded creatures dealing combat damage to your opponents.
    // Panoptic Projektor: the next face-down creature spell discount, and turned-face-up triggers doubled.
    // Cream of the Crop: look at the top X cards, X the entering creature's power, and order the rest.
    // Gonti, Canny Acquisitor: a discount on spells you cast but don't own, and a face-down exile you may play from.
    // Gnarling Targ: a pump on "Klingons and Warriors" that counts a Klingon Warrior once (PumpSubtypeGrant takes one subtype).
    // Kytheon, Hero of Akros: an end of combat trigger if it and two others attacked, returning it transformed.
    // Triumph of Saint Katherine: a shuffled face-down pile put back on top of the library, and miracle.
    // Infesting Radroach: rad counters equal to the damage dealt, and an "opponent mills a nonland card" trigger from the graveyard.
    // The Falcon, Airship Restored: "you may sacrifice it. When you do" (the reflexive trigger would happen even if it had already left).
    // Full Flowering: populate X times.
    // Hashaton, Scarab's Fist: a tapped 4/4 black Zombie token copy of the discarded creature card.
    // Moritte of the Frost: enters as a copy of any permanent you control, legendary and snow, with counters and changeling if a creature.
    // T-45 Power Armor: "equipped creature doesn't untap" and your choice of a menace, trample or lifelink counter for {E}.
    // Aggressive Biomancy: X token copies with an enters-and-fights trigger.
    // Crimson Caravaneer: a "Junk" token (as Thrill-Kill Disciple's).
    // Rampant Frogantua: +10/+10 per player who has lost the game.
    // Sam Kirk, Xenoanthropologist: an "opponent casts a creature spell" trigger.
    // Valiant Endeavor: roll two d6 and choose one result for each use.
    // Strax, Sontaran Nurse: a player chosen at random, then a fight with a creature of theirs.
    for name in bolt_cards::scripts::W3_D1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn monk_idealist_returns_only_your_enchantment_card() {
    let mut g = game2();
    let e = graveyard(&mut g, 0, "Glorious Anthem");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Glorious Anthem");
    let m = hand(&mut g, 0, "Monk Idealist");
    cast_with(&mut g, m, |g| {
        assert_eq!(object_targets(g), vec![e]);
        Action::Target(obj(e))
    });
    assert_eq!(g.obj(e).zone, Zone::Hand);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn ray_fillet_evolves_and_draws_for_creatures_with_counters() {
    let mut g = game2();
    let ray = put(&mut g, 0, "Ray Fillet, Wave Warrior");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let small = hand(&mut g, 0, "Llanowar Elves"); // 1/1: greater power than 0
    cast_with(&mut g, small, first);
    assert_eq!(g.obj(ray).counters, 1);
    let ape = hand(&mut g, 0, "Llanowar Elves"); // 1/1 beside 1/3: neither is greater
    cast_with(&mut g, ape, first);
    assert_eq!(g.obj(ray).counters, 1);
    let before = hand_len(&g, 0);
    attack_with(&mut g, &[ray, plain]);
    assert_eq!(life(&g)[1], 37);
    assert_eq!(hand_len(&g, 0), before + 1, "only Ray has a counter");
}

#[test]
fn niblis_of_frost_freezes_on_instants_and_sorceries_only() {
    let mut g = game2();
    let n = put(&mut g, 0, "Niblis of Frost");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(g.power(n), 4, "prowess");
    assert!(!g.obj(bear).tapped, "an artifact is no instant or sorcery");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&mine), "an opponent's creature");
        Action::Target(obj(bear))
    });
    assert_eq!(g.power(n), 5);
    assert!(g.obj(bear).tapped);
    turn_of(&mut g, 4, 1);
    assert!(
        g.obj(bear).tapped,
        "it doesn't untap in its controller's next untap step"
    );
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(bear).tapped);
}

#[test]
fn traumatic_visions_counters_or_landcycles() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Traumatic Visions");
    act(&mut g, Action::Cast(bear));
    cast_with(&mut g, v, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let w = hand(&mut g, 0, "Traumatic Visions");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(g.obj(w).zone, Zone::Graveyard, "discarded");
    assert_eq!(hand_len(&g, 0), before, "a basic land replaced it");
    assert!(g.players[0].hand.iter().any(|&c| g.def_of(c).name == "Plains"));
}

#[test]
fn aethersnipe_bounces_and_evoke_sacrifices_it() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Aethersnipe");
    act(&mut g, Action::CastAlternative(a));
    run(&mut g, |g| {
        let l = object_targets(g);
        if l.is_empty() {
            return first(g);
        }
        assert!(l.iter().all(|&x| !g.types_of(x).land), "nonland only");
        Action::Target(obj(bear))
    });
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "evoked");
    let b = hand(&mut g, 0, "Aethersnipe");
    let ring = put(&mut g, 1, "Sol Ring");
    cast_with(&mut g, b, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "cast for its mana cost");
}

#[test]
fn dragonlord_ojutai_is_hexproof_untapped_and_looks_at_three() {
    let mut g = game2();
    let o = put(&mut g, 0, "Dragonlord Ojutai");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    assert!(!object_targets(&g).contains(&o), "untapped: hexproof");
    act(&mut g, Action::Target(Target::Player(0)));
    settle(&mut g);
    let want = on_top(&mut g, 0, "Grizzly Bears");
    let (cards, held) = (lib(&g, 0), hand_len(&g, 0));
    declare(&mut g, &[o]);
    assert!(g.obj(o).tapped);
    let zap = hand(&mut g, 1, "Lightning Bolt");
    while g.pending != Pending::Priority(1) {
        step(&mut g);
    }
    act(&mut g, Action::Cast(zap));
    assert!(object_targets(&g).contains(&o), "tapped: no hexproof");
    act(&mut g, Action::Target(Target::Player(0)));
    settle(&mut g);
    to_main2(&mut g, |g| {
        if can(g, Action::Pick(want)) {
            Action::Pick(want)
        } else {
            first(g)
        }
    });
    assert_eq!(life(&g)[1], 35);
    assert_eq!(g.obj(want).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), held + 1);
    assert_eq!(lib(&g, 0), cards - 1, "the other two stay in the library");
}

#[test]
fn ravenous_baloth_eats_beasts_only() {
    let mut g = game2();
    let b = put(&mut g, 0, "Ravenous Baloth");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(b, 0, bear)));
    act(&mut g, Action::ActivateWith(b, 0, b));
    settle(&mut g);
    assert_eq!(life(&g)[0], 44);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "a Bear isn't a Beast");
}

#[test]
fn glademuse_draws_for_whoever_casts_off_turn() {
    let mut g = game2();
    put(&mut g, 0, "Glademuse");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    let theirs = hand(&mut g, 1, "Lightning Bolt");
    let h = [hand_len(&g, 0), hand_len(&g, 1)];
    cast_with(&mut g, mine, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), h[0] - 1, "their own turn: no card");
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, theirs, pick(vec![Target::Player(0)]));
    assert_eq!(
        hand_len(&g, 1),
        h[1],
        "the opponent cast it on your turn and drew"
    );
    turn_of(&mut g, 4, 1);
    let again = hand(&mut g, 0, "Lightning Bolt");
    let before = hand_len(&g, 0);
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, again, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), before, "you, on their turn");
}

#[test]
fn deepfathom_skulker_draws_and_makes_a_creature_unblockable() {
    let mut g = game2();
    let s = put(&mut g, 0, "Deepfathom Skulker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.colors_of(s), [false; 5], "devoid");
    assert!(!can(&g, Action::Activate(s, 0)), "no source of {{C}}");
    put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(s).has(Keywords::UNBLOCKABLE));
    let before = hand_len(&g, 0);
    attack_with(&mut g, &[s, bear]);
    assert_eq!(hand_len(&g, 0), before + 2, "one for each creature");
}

#[test]
fn righteous_confluence_mixes_and_repeats_modes() {
    // Modes in order of the sets: 000 001 002 011 012 022 111 112 122 222.
    let mut g = game_with(2, 10);
    let a = put(&mut g, 1, "Glorious Anthem");
    let b = put(&mut g, 1, "Glorious Anthem");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Righteous Confluence");
    act(&mut g, Action::CastModal(c, 4)); // a Knight, an exile, 5 life
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&bear), "enchantments only");
        Action::Target(obj(a))
    });
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 1);
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE) && g.power(k[0]) == 2 && g.colors_of(k[0])[0]);
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], 45);
    let d = hand(&mut g, 0, "Righteous Confluence");
    act(&mut g, Action::CastModal(d, 9));
    settle(&mut g);
    assert_eq!(life(&g)[0], 60, "5 life three times");
}

/// Timin enters under seat 0 in an `n`-seat game with a Rhoda in every library; the trigger targets
/// seat `q`, who takes the card or not. Returns the game and each seat's Rhoda.
fn timin_targets(n: usize, q: usize, take: bool) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let rhodas: Vec<ObjId> = (0..n)
        .map(|p| on_top(&mut g, p, "Rhoda, Geist Avenger"))
        .collect();
    let t = hand(&mut g, 0, "Timin, Youthful Geist");
    let size = lib(&g, q);
    act(&mut g, Action::Cast(t));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(0),
        "its controller chooses the player"
    );
    for p in 0..n {
        assert!(
            can(&g, Action::Target(Target::Player(p))),
            "target player: any seat"
        );
    }
    act(&mut g, Action::Target(Target::Player(q)));
    while matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(q), "the target player decides");
    let mut offered = g.legal_actions();
    offered.retain(|a| matches!(a, Action::Pick(_)));
    assert_eq!(
        offered,
        vec![Action::Pick(rhodas[q])],
        "only Rhoda, from their own library"
    );
    assert!(can(&g, Action::No));
    act(&mut g, if take { Action::Pick(rhodas[q]) } else { Action::No });
    settle(&mut g);
    for (p, &r) in rhodas.iter().enumerate() {
        let want = if take && p == q { Zone::Hand } else { Zone::Library };
        assert_eq!((g.obj(r).zone, g.obj(r).owner), (want, p));
        assert_eq!(g.players[p].hand.contains(&r), want == Zone::Hand);
    }
    assert_eq!(lib(&g, q), size - take as usize);
    (g, rhodas)
}

#[test]
fn timin_partner_with_searches_the_target_players_library() {
    timin_targets(2, 1, true); // an opponent; your own copy stays put
    timin_targets(2, 0, true); // yourself
}

#[test]
fn timin_partner_with_may_be_declined() {
    timin_targets(2, 1, false);
    timin_targets(2, 0, false);
}

#[test]
fn timin_partner_with_at_four_seats() {
    for q in 0..4 {
        timin_targets(4, q, true);
    }
    timin_targets(4, 2, false);
}

#[test]
fn timin_taps_up_to_one_creature_each_combat() {
    let mut g = game2();
    put(&mut g, 0, "Timin, Youthful Geist");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_main2(&mut g, pick(vec![obj(bear)]));
    assert!(g.obj(bear).tapped, "on your turn");
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(bear).tapped);
    to_main2(&mut g, pick(vec![obj(bear)]));
    assert!(g.obj(bear).tapped, "each combat, theirs too");
    turn_of(&mut g, 6, 1);
    let mut asked = false;
    to_main2(&mut g, |g| {
        asked |= can(g, Action::Target(obj(bear))) && can(g, Action::No);
        no_or_first(g)
    });
    assert!(asked && !g.obj(bear).tapped, "up to one: none");
}

#[test]
fn restless_prairie_animates_and_pumps_the_others() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Restless Prairie");
    act(&mut g, Action::PlayLand(h));
    assert!(g.obj(h).tapped, "enters tapped");
    let p = put(&mut g, 0, "Restless Prairie");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert!(g.types_of(p).creature && g.types_of(p).land && g.has_subtype(p, "Llama"));
    assert_eq!((g.power(p), g.toughness(p)), (3, 3));
    assert_eq!(g.colors_of(p), [true, false, false, false, true]);
    declare(&mut g, &[p]);
    settle(&mut g);
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    assert_eq!(g.power(p), 3, "other creatures");
    assert_eq!(g.power(theirs), 2);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(!g.types_of(p).creature);
    assert_eq!(g.power(bear), 2);
}

#[test]
fn storvald_resizes_one_or_both_and_wards_the_rest() {
    let mut g = game_with(2, 10);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Storvald, Frost Giant Jarl");
    act(&mut g, Action::Cast(s));
    let mut slot = 0;
    run(&mut g, |g| {
        if can(g, Action::Mode(2)) {
            return Action::Mode(2);
        }
        if g.pending == Pending::ChooseTarget(0) {
            slot += 1;
            return Action::Target(obj(if slot == 1 { mine } else { theirs }));
        }
        first(g)
    });
    assert_eq!((g.power(mine), g.toughness(mine)), (7, 7));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (1, 1));
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(mine), 2, "until end of turn");
    declare(&mut g, &[s]);
    run(&mut g, |g| {
        if can(g, Action::Mode(1)) {
            Action::Mode(1)
        } else {
            Action::Target(obj(mine))
        }
    });
    assert_eq!((g.power(mine), g.power(theirs)), (1, 4), "one mode as it attacks");
    turn_of(&mut g, 6, 1);
    for target in [mine, s] {
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(obj(target)));
        run(&mut g, no_or_first);
        assert_eq!(g.obj(target).damage, 0, "ward 3 unpaid");
        assert_eq!(g.obj(target).zone, Zone::Battlefield);
        assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    }
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(mine)));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "ward 3 paid");
}

#[test]
fn storvald_can_give_one_creature_both_modes() {
    let mut g = game_with(2, 10);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Storvald, Frost Giant Jarl");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        if can(g, Action::Mode(2)) {
            Action::Mode(2)
        } else {
            assert!(object_targets(g).contains(&mine) && object_targets(g).contains(&s));
            Action::Target(obj(mine))
        }
    });
    assert_eq!((g.power(mine), g.toughness(mine)), (1, 1), "7/7, then 1/1");
}

#[test]
fn daring_discovery_stops_blockers_and_discovers_four() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = put(&mut g, 1, "Grizzly Bears");
    let hit = on_top(&mut g, 0, "Sol Ring");
    let big = on_top(&mut g, 0, "Serra Angel"); // mana value 5: passed over
    let d = hand(&mut g, 0, "Daring Discovery");
    act(&mut g, Action::Cast(d));
    let mut n = 0;
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            n += 1;
            return match n {
                1 => Action::Target(obj(a)),
                2 => Action::Target(obj(b)),
                _ => Action::No,
            };
        }
        yes_or_first(g)
    });
    assert!(g.keywords(a).has(Keywords::CANT_BLOCK) && g.keywords(b).has(Keywords::CANT_BLOCK));
    assert!(!g.keywords(c).has(Keywords::CANT_BLOCK), "up to three: two here");
    assert_eq!(g.pending, Pending::FreeCast(0), "cast it free");
    act(&mut g, Action::Cast(hit));
    settle(&mut g);
    assert_eq!(g.obj(big).zone, Zone::Library, "on the bottom");
    assert_eq!(g.obj(hit).zone, Zone::Battlefield);
}

#[test]
fn guardian_of_faith_phases_out_any_number_of_others() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Serra Angel");
    let c = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Guardian of Faith");
    act(&mut g, Action::Cast(f));
    let mut n = 0;
    run(&mut g, |g| {
        let l = object_targets(g);
        assert!(!l.contains(&f) && !l.contains(&theirs));
        n += 1;
        match n {
            1 => Action::Target(obj(a)),
            2 => Action::Target(obj(b)),
            _ => Action::No,
        }
    });
    let here = |g: &Game| g.creatures(0).collect::<Vec<_>>();
    assert!(!here(&g).contains(&a) && !here(&g).contains(&b));
    assert!(here(&g).contains(&c) && here(&g).contains(&f));
    turn_of(&mut g, 5, 0);
    assert!(
        here(&g).contains(&a) && here(&g).contains(&b),
        "back as you untap"
    );
}

#[test]
fn ghostblade_eidolon_is_a_creature_or_an_aura() {
    let mut g = game_with(2, 10);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Ghostblade Eidolon");
    cast_with(&mut g, a, first);
    assert!(g.types_of(a).creature && g.keywords(a).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.power(bear), 2);
    let b = hand(&mut g, 0, "Ghostblade Eidolon");
    act(&mut g, Action::CastAlternative(b));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(!g.types_of(b).creature && g.has_subtype(b, "Aura"));
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    g.move_card(bear, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    assert!(g.obj(b).zone == Zone::Battlefield && g.types_of(b).creature);
}

#[test]
fn steam_augury_you_split_and_an_opponent_chooses() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Steam Augury");
    let before = hand_len(&g, 0);
    let grave = g.players[0].graveyard.len();
    act(&mut g, Action::Cast(s));
    while g.pending != Pending::Decide(0) {
        act(&mut g, Action::PassPriority);
    }
    for a in [Action::Yes, Action::Yes, Action::No, Action::No, Action::No] {
        assert_eq!(g.pending, Pending::Decide(0), "you separate them");
        act(&mut g, a);
    }
    assert_eq!(g.pending, Pending::Decide(1), "an opponent chooses");
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
    assert_eq!(g.players[0].graveyard.len(), grave + 3 + 1);
}

fn runebinder_action(g: &Game, h: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == h))
}

#[test]
fn havengul_runebinder_makes_a_zombie_and_grows_them_all() {
    let mut g = game2();
    let h = put(&mut g, 0, "Havengul Runebinder");
    let old = put(&mut g, 0, "Gravecrawler");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert_eq!(runebinder_action(&g, h), None, "no creature card to exile");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let kept = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(h, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.obj(kept).zone, Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!((g.power(z[0]), g.colors_of(z[0])[2]), (3, true));
    assert_eq!(g.obj(old).counters, 1);
    assert_eq!(g.obj(h).counters, 0, "not a Zombie");
}

#[test]
fn chronomancer_eats_another_artifact_and_unearths() {
    let mut g = game2();
    let c = put(&mut g, 0, "Chronomancer");
    let food = put(&mut g, 0, "Ornithopter");
    assert!(!can(&g, Action::ActivateWith(c, 0, c)), "another artifact");
    let before = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(c, 0, food));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.obj(food).zone, Zone::Graveyard);
    let d = graveyard(&mut g, 0, "Chronomancer");
    act(&mut g, Action::Activate(d, 1));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert!(g.keywords(d).has(Keywords::HASTE));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(d).zone, Zone::Exile);
}

#[test]
fn rms_titanic_crews_and_sinks_into_treasures() {
    let mut g = game2();
    let t = put(&mut g, 0, "RMS Titanic");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let offered = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == t))
    };
    assert!(!offered(&g), "crew 3 needs power 3");
    let angel = put(&mut g, 0, "Serra Angel");
    assert!(!g.types_of(t).creature);
    assert!(offered(&g));
    act(&mut g, Action::ActivateWith(t, 0, angel));
    settle(&mut g);
    assert!(g.types_of(t).creature && g.obj(angel).tapped && !g.obj(bear).tapped);
    let hit = g.power(t);
    attack_with(&mut g, &[t]);
    assert_eq!(life(&g)[1], 40 - hit);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), hit as usize);
}

#[test]
fn the_flux_burns_exiles_and_adds_six_red() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Serra Angel");
    let f = hand(&mut g, 0, "The Flux");
    cast_with(&mut g, f, |g| {
        assert!(!object_targets(g).contains(&mine), "an opponent's creature");
        Action::Target(obj(angel))
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    for lore in 1..=4 {
        g.objects[f.0 as usize].lore = lore;
        let next = on_top(&mut g, 0, "Plains"); // exiled by the chapter
        on_top(&mut g, 0, "Lightning Bolt"); // drawn
        turn_of(&mut g, 3 + 2 * lore as u32, 0);
        assert_eq!(g.obj(f).lore, lore + 1);
        assert_eq!(g.obj(next).zone, Zone::Exile);
        assert!(can(&g, Action::PlayLand(next)), "playable this turn");
    }
    g.start_turn(13, 0);
    let mut red = 0;
    let mut guard = 0;
    while g.obj(f).zone == Zone::Battlefield {
        guard += 1;
        assert!(guard < 50);
        step(&mut g);
        red = red.max(g.players[0].pool.len());
    }
    assert_eq!(red, 6);
}

#[test]
fn dr_madison_li_spends_energy() {
    let mut g = game2();
    let li = put(&mut g, 0, "Dr. Madison Li");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let grave = graveyard(&mut g, 0, "Ornithopter");
    let creature = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(li, 0)), "no energy");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(g.players[0].energy, 1);
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    assert_eq!(g.players[0].energy, 1, "not an artifact spell");
    assert!(!can(&g, Action::Activate(li, 1)));
    act(&mut g, Action::Activate(li, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear), g.players[0].energy), (3, 2, 0));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE) && g.keywords(bear).has(Keywords::HASTE));
    g.objects[li.0 as usize].tapped = false;
    g.players[0].energy = 8;
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(li, 1));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.players[0].energy), (before + 1, 5));
    g.objects[li.0 as usize].tapped = false;
    act(&mut g, Action::Activate(li, 2));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&creature), "artifact cards");
        Action::Target(obj(grave))
    });
    assert!(g.obj(grave).zone == Zone::Battlefield && g.obj(grave).tapped);
    assert_eq!(g.players[0].energy, 0);
}

#[test]
fn rakeclaw_gargantuan_quickens_only_power_five() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rakeclaw Gargantuan");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(r, 0));
    assert_eq!(object_targets(&g), vec![r], "Serra Angel has power 4");
    act(&mut g, Action::Target(obj(r)));
    settle(&mut g);
    assert!(g.keywords(r).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(angel).has(Keywords::FIRST_STRIKE));
}

#[test]
fn bilbo_at_111_life_brings_the_whole_party() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bilbo, Birthday Celebrant");
    let x = on_top(&mut g, 0, "Serra Angel");
    let y = on_top(&mut g, 0, "Grizzly Bears");
    let z = on_top(&mut g, 0, "Llanowar Elves");
    let mender = hand(&mut g, 0, "Circuit Mender");
    cast_with(&mut g, mender, first);
    assert_eq!(life(&g)[0], 43, "2 life plus 1");
    g.players[0].life = 110;
    assert!(!can(&g, Action::Activate(b, 0)));
    g.players[0].life = 111;
    act(&mut g, Action::Activate(b, 0));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    run(&mut g, |g| {
        for c in [x, y] {
            if can(g, Action::Pick(c)) {
                return Action::Pick(c);
            }
        }
        no_or_first(g)
    });
    assert_eq!(g.obj(x).zone, Zone::Battlefield);
    assert_eq!(g.obj(y).zone, Zone::Battlefield);
    assert_eq!(g.obj(z).zone, Zone::Library, "any number: this one was left");
}
