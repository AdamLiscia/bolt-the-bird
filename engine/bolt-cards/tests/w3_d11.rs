//! Cards push 3, desktop lane D11. Scripts in src/scripts/w3_d11.rs. Helpers copied from
//! tests/w2_l8.rs.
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::Discard(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::Discard(_) => f(g),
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

/// Targets each of `want` once, then stops (else the first legal action).
fn each_once(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        let at = left
            .iter()
            .position(|&x| l.contains(&Action::Target(Target::Object(x))));
        match at {
            Some(i) => Action::Target(Target::Object(left.remove(i))),
            None => no_or_first(g),
        }
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// Parked: what's missing in the engine, or the ungrown token.
// Fiery Temper: needs madness fix (a madness cast also costs 2 life)
// Conclave Mentor: life equal to its power as it died, without drawing too
// Cruel Ultimatum: a mandatory untargeted return (ReturnPickFromGraveyardToHand lets you decline)
// Plague Boiler: "if you do" on the source's sacrifice; add-or-remove counter chosen on resolution
// Vile Redeemer: tokens per nontoken creature that died under your control this turn
// Splinter, the Mentor: [needs:other] creatures leaving at the same time (Day of Judgment): if Splinter leaves first, the others aren't seen (CR 603.10a). The rest works: Rat King, Pale Piper's recipe plus When::LeavesBattlefield for Splinter itself, with the mutagen token
// K-9, Mark I: conditional ward {1} for other legendary creatures
// Time Beetle: time travel; skulk
// The Wedding of River Song: time travel; suspend from hand
// Hofri Ghostforge: exile and copy as a Spirit, with a linked return
// Temur Charm: "creatures with power 3 or less can't block this turn"
// Memnarch, the Warden: draw per artifact you control (DrawLosePerYourArtifact also loses life)
// Securitron Squadron: squad
// Impulsivity: encore; free cast from any graveyard
// Hugh, First of Many: granted replicate
// Arterial Alchemy: Blood tokens as Equipment
// Brood Sliver: any player's Sliver connecting, its controller choosing
// Reverse the Polarity: counter all other spells; switch power and toughness
// Lulu, Stern Guardian: stun counter on a target without tapping it
// Dogmeat, Ever Loyal: [needs:other] enchanted-or-equipped attack trigger
// Tato Farmer: land card milled this turn, from any graveyard
// Tallyman of Nurgle: seven or more creatures died this turn
// Everybody Lives!: players' hexproof, life and win/loss locks
// Heaven Sent: chapter III's conditional exile and recast
// Auton Soldier: copy exception (nonlegendary, artifact, myriad)
// Shang-Chi and the Ten Rings: "tenth +1/+1 counter" trigger
// Dead Before Sunrise: outlaw pump with a granted ability
// Harold and Bob, First Numens: return as an Aura granting mana
// Lictor: token 3/3 green Tyranid Warrior with trample; creature-entered-under-opponent condition
// Maester Seymour: counters equal to the source's power on another target; Monstrosity by counters
// Cayth, Famed Mechanist: granted fabricate
// Arbor Colossus: Monstrosity with a fixed N
// B'Elanna Torres, Scrapper: needs surveil order choice; also optional reveal, draw if artifact, else counters
// Paradise Plume: any player casts a spell of the chosen color
// Ob Nixilis of the Black Oath: [needs:other] emblem with an activated ability
// Whispersteel Dagger: cast from the damaged player's graveyard
// The Ur-Sphinx: cast a milled card per player free
// Sunset Revelry: [needs:branch] three separate opponent-has-more conditions (life, creatures, cards in hand)
// Rush of Knowledge: greatest mana value among your permanents
// Zegana, Utopian Speaker: "another creature with a +1/+1 counter" (ours counts any counter, itself too)
// Carnifex Demon: -1/-1 counter on each other creature; cost removing a -1/-1 counter
// Jolted Awake: optional pay-energy reanimation
// Vrondiss, Rage of Ancients: token 5/4 red and green Dragon Spirit with its sacrifice trigger; dice trigger
// Redress Fate: return all artifacts and enchantments from your graveyard only
// Custodi Squire: this council vote
// River Song: draw from the bottom; opponent scry/surveil/search trigger
// Rienne, Angel of Rebirth: other-multicolored scope and death trigger
// Boneyard Lurker: mutate
// Hidden Hideout: target filter for a counter of any kind
// Amped Raptor: exile until nonland, cast by paying energy
// Inkfathom Witch: unblocked creatures' base power and toughness
// Ingenious Prodigy: skulk; optional counter removal to draw
// Gimbal, Gremlin Prodigy: token 0/0 red Gremlin artifact creature, X counters by differently named artifact tokens
// Regenerations Restored: time-counters-removed trigger; extra turn
// Murasa Rootgrazer: basic land from hand untapped; basic land return
// Thoughtbound Phantasm: surveil-only trigger; conditional defender override
// The Cyber-Controller: mill X, creatures face down as Cybermen
// Smuggler's Buggy: free hideaway cast with "if you do, return this"
// Kami of Celebration: modified-creature attack trigger
// Gerrard, Weatherlight Hero: return artifact and creature cards that died this turn, untapped
// Tanuki Transplanter: equipped creature's power as {G}, kept through steps
// Termagant Swarm: token 1/1 green Tyranid
// Lovestruck Beast // Heart's Desire: [needs:other] "can't attack unless you control a 1/1 creature"
// Vitu-Ghazi Guildmage: token 3/3 green Centaur
// Bag of Tricks: d8, creature of exactly that mana value
// Kang Dynasty: per-creature watched damage trigger; +1/+1 per card in hand
// Fugitive of the Judoon: tokens 1/1 white Human with ward {2} and 4/4 white Alien Rhino; exile-two-then-search
// Cactus Preserve: power and toughness by commander mana value
// Wand of the Worldsoul: next spell has convoke
// Angelic Sell-Sword: token 1/1 red Mercenary with its tap ability; power-6 attack condition
// The Chain Veil: extra loyalty activations; end-step check
// West Coast Expansion: free Hero spell if X is 5 or more
// Ceaseless Conflict: [needs:count] a token per nontoken creature you controlled that was destroyed this way
// Void Attendant: processor cost
// Joyful Stormsculptor: [needs:other] cast-a-convoke-spell trigger
// Lost to Legend: put target fourth from the top
// Jyoti, Moag Ancient: count of commander casts; +X/+X on land creatures

#[test]
fn every_lane_w3_d11_card_is_supported() {
    for name in bolt_cards::scripts::W3_D11_SCRIPTED {
        supported(name);
    }
}

#[test]
fn spawning_bed_taps_for_colorless_and_hatches_three_scions() {
    let mut g = game2();
    let b = put(&mut g, 0, "Spawning Bed");
    assert!(g.def_of(b).mana.as_ref().expect("mana").colorless);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let scions = tokens(&g, 0, "Eldrazi Scion");
    assert_eq!(scions.len(), 3);
    for s in scions {
        assert_eq!((g.power(s), g.toughness(s)), (1, 1));
        assert_eq!(g.colors_of(s), [false; 5]);
        assert!(g.def_of(s).sac_for_mana);
    }
}

#[test]
fn ageless_entity_grows_by_the_life_you_gain_only() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ageless Entity");
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![Target::Object(theirs)]));
    assert_eq!(life(&g), vec![40, 44]);
    assert_eq!(g.obj(e).counters, 0, "an opponent gained it");
    let s = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![Target::Object(mine)]));
    assert_eq!(life(&g), vec![44, 44]);
    assert_eq!(g.obj(e).counters, 4);
}

#[test]
fn meeting_of_minds_convokes_and_draws_two() {
    let mut g = game_with(2, 0);
    let mut bodies: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let m = hand(&mut g, 0, "Meeting of Minds");
    assert!(
        !g.legal_actions().contains(&Action::Cast(m)),
        "no blue creature for the {{U}}"
    );
    bodies.push(put(&mut g, 0, "Spectral Sailor"));
    let h = hand_len(&g, 0);
    cast_with(&mut g, m, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(bodies.iter().filter(|&&b| g.obj(b).tapped).count(), 4);
}

#[test]
fn memorial_to_war_enters_tapped_and_destroys_a_land() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Memorial to War");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let mut g = game2();
    let m = put(&mut g, 0, "Memorial to War");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let victim = named(&g, 1, "Island")[0];
    act(&mut g, Action::Activate(m, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&victim) && !offered.contains(&bears));
    run(&mut g, pick(vec![Target::Object(victim)]));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn master_thief_keeps_the_artifact_while_you_control_it() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Master Thief");
    let mut offered = vec![];
    cast_with(&mut g, t, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert_eq!(offered, vec![ring]);
    assert_eq!(g.obj(ring).controller, 0);
    assert_eq!(g.obj(bears).controller, 1);
    let s = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![Target::Object(t)]));
    assert_eq!(g.obj(ring).controller, 1, "the Thief is gone");
}

#[test]
fn polygoyf_counts_card_types_and_has_myriad() {
    let mut g = multi(3);
    let p = put(&mut g, 0, "Polygoyf");
    assert_eq!((g.power(p), g.toughness(p)), (0, 1));
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Serra Angel");
    graveyard(&mut g, 2, "Lightning Bolt");
    assert_eq!((g.power(p), g.toughness(p)), (2, 3), "creature and instant");
    assert!(g.keywords(p).has(Keywords::TRAMPLE));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(p, 1));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, yes_or_first);
    let copies = tokens(&g, 0, "Polygoyf");
    assert_eq!(copies.len(), 1, "one other opponent");
    assert!(g.obj(copies[0]).tapped);
    assert_eq!(g.defending_player(copies[0]), 2);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 38, 38]);
    assert!(tokens(&g, 0, "Polygoyf").is_empty(), "exiled at end of combat");
}

#[test]
fn michelangelo_raids_for_a_counter_and_a_food() {
    for raid in [false, true] {
        let mut g = game2();
        let m = put(&mut g, 0, "Michelangelo, the Heart");
        let bears = put(&mut g, 1, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        if raid {
            act(&mut g, Action::Attack(m));
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::ChooseTarget(_)) || g.step == Step::End
        });
        if raid {
            assert_eq!(g.step, Step::Main2);
            assert!(object_targets(&g).contains(&m) && object_targets(&g).contains(&bears));
            run(&mut g, pick(vec![Target::Object(bears)]));
        }
        assert_eq!(g.obj(bears).counters, i32::from(raid));
        assert_eq!(tokens(&g, 0, "Food").len(), usize::from(raid));
    }
}

#[test]
fn invigorating_hot_spring_moves_counters_and_hastens_the_modified() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Invigorating Hot Spring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].counters = 1;
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(s).counters, 4);
    assert!(!g.keywords(bears).has(Keywords::HASTE));
    act(&mut g, Action::Activate(s, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && !offered.contains(&theirs) && !offered.contains(&s));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.obj(s).counters, g.obj(bears).counters), (3, 1));
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(!g.keywords(other).has(Keywords::HASTE), "not modified");
    assert!(!g.keywords(theirs).has(Keywords::HASTE), "not yours");
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "once each turn"
    );
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Upkeep && g.pending == Pending::Priority(0)
    });
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "only as a sorcery"
    );
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(g.legal_actions().contains(&Action::Activate(s, 0)));
}

#[test]
fn fields_of_strife_enters_tapped_and_surveils() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Fields of Strife");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    for bin in [true, false] {
        let mut g = game2();
        let f = put(&mut g, 0, "Fields of Strife");
        let colors = g.def_of(f).mana.as_ref().expect("mana").colors;
        assert_eq!(colors, [true, false, false, true, false]);
        let top = *g.players[0].library.last().unwrap();
        act(&mut g, Action::Activate(f, 0));
        run(&mut g, if bin { yes_or_first } else { no_or_first });
        assert!(g.obj(f).tapped);
        let want = if bin { Zone::Graveyard } else { Zone::Library };
        assert_eq!(g.obj(top).zone, want);
    }
}

#[test]
fn memory_worm_triggers_on_spells_cast_from_outside_the_hand() {
    let mut g = game2();
    let w = put(&mut g, 0, "Memory Worm");
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    let h = hand_len(&g, 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
    assert_eq!(g.obj(w).counters, 0, "cast from hand");
    let gaze = graveyard(&mut g, 0, "Otherworldly Gaze");
    let top = *g.players[1].library.last().unwrap();
    act(&mut g, Action::CastFlashback(gaze));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [
            Action::Target(Target::Player(1)),
            Action::Discard(theirs),
            Action::Pick(theirs),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    assert_eq!(life(&g)[1], 35);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "their choice");
    assert_eq!(g.players[1].graveyard.len(), 1, "one card");
    assert_eq!(g.obj(top).zone, Zone::Hand, "then drew");
    assert_eq!(hand_len(&g, 1), h);
    assert_eq!(g.obj(w).counters, 1);
}

#[test]
fn open_into_wonder_makes_x_creatures_unblockable_card_drawers() {
    let mut g = game2();
    let xs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let o = hand(&mut g, 0, "Open into Wonder");
    act(&mut g, Action::CastX(o, 2));
    run(&mut g, each_once(vec![xs[0], xs[1]]));
    for (i, &x) in xs.iter().enumerate() {
        assert_eq!(g.keywords(x).has(Keywords::UNBLOCKABLE), i < 2, "{i}");
    }
    let h = hand_len(&g, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &x in &xs {
        act(&mut g, Action::Attack(x));
    }
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 34, "all three connected");
    assert_eq!(hand_len(&g, 0), h + 2, "a card for each of the two");
}

#[test]
fn anafenza_bolsters_for_nontoken_creatures_only() {
    let mut g = game2();
    let a = put(&mut g, 0, "Anafenza, Kin-Tree Spirit");
    let e = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, e, first);
    assert_eq!(g.obj(e).counters, 1, "the least toughness");
    assert_eq!(g.obj(a).counters, 0);
    let r = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, r, first);
    let total: i32 = g.creatures(0).map(|c| g.obj(c).counters).sum();
    assert_eq!(total, 1, "tokens don't count");
}

#[test]
fn supreme_phantom_leads_your_other_spirits() {
    let mut g = game2();
    let p = put(&mut g, 0, "Supreme Phantom");
    let mine = put(&mut g, 0, "Spectral Sailor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Spectral Sailor");
    let pt = |x| (g.power(x), g.toughness(x));
    assert_eq!(pt(mine), (2, 2));
    assert_eq!(pt(p), (1, 3));
    assert_eq!(pt(bears), (2, 2));
    assert_eq!(pt(theirs), (1, 1));
    assert!(g.keywords(p).has(Keywords::FLYING));
}

#[test]
fn moira_returns_a_creature_that_died_this_turn() {
    let mut g = game2();
    let m = put(&mut g, 0, "Moira, Urborg Haunt");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let old = graveyard(&mut g, 0, "Serra Angel");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(m));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || g.step == Step::Main2
    });
    assert_eq!(
        object_targets(&g),
        vec![bears],
        "not the Angel, never on the battlefield"
    );
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(old).zone, Zone::Graveyard);
}

#[test]
fn celestial_colonnade_becomes_a_flier_until_end_of_turn() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Celestial Colonnade");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let c = put(&mut g, 0, "Celestial Colonnade");
    assert!(!g.types_of(c).creature);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(g.types_of(c).creature && g.types_of(c).land);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    assert!(g.keywords(c).has(Keywords::FLYING.with(Keywords::VIGILANCE)));
    assert_eq!(g.colors_of(c), [true, true, false, false, false]);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(!g.types_of(c).creature);
}

#[test]
fn mawloc_fights_exiles_and_draws_at_five() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mawloc");
    let h = hand_len(&g, 0);
    let mut offered = vec![];
    act(&mut g, Action::CastX(m, 5));
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert!(offered.contains(&angel) && !offered.contains(&mine));
    assert_eq!(g.obj(m).counters, 5);
    assert_eq!(g.obj(m).damage, 4);
    assert_eq!(g.obj(angel).zone, Zone::Exile, "exiled instead of dying");
    assert_eq!(hand_len(&g, 0), h - 1 + 1);

    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let m = hand(&mut g, 0, "Mawloc");
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastX(m, 4));
    run(&mut g, no_or_first);
    assert_eq!(hand_len(&g, 0), h - 1, "X is 4: no card");
    assert_eq!(g.obj(angel).zone, Zone::Battlefield, "up to one: none");
    assert_eq!((g.obj(m).counters, g.obj(m).damage), (4, 0));
}

#[test]
fn hideous_taskmaster_borrows_a_creature_from_each_opponent() {
    let mut g = multi(3);
    let a = put(&mut g, 1, "Grizzly Bears");
    let a2 = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    g.objects[a.0 as usize].tapped = true;
    let t = hand(&mut g, 0, "Hideous Taskmaster");
    cast_with(&mut g, t, each_once(vec![a, b]));
    assert_eq!(g.colors_of(t), [false; 5], "devoid");
    assert!(g.keywords(t).has(Keywords::TRAMPLE.with(Keywords::HASTE)));
    for x in [a, b] {
        assert_eq!(g.obj(x).controller, 0);
        assert!(!g.obj(x).tapped);
        assert!(g.keywords(x).has(Keywords::TRAMPLE.with(Keywords::HASTE)));
    }
    assert_eq!(g.obj(a2).controller, 1, "one per opponent");
    let before = [g.permanents(1).count(), g.permanents(2).count()];
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(t, 1));
    act(&mut g, Action::AttackPlayer(a, 1));
    act(&mut g, Action::AttackPlayer(b, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    let after = [g.permanents(1).count(), g.permanents(2).count()];
    assert_eq!(
        [before[0] - after[0], before[1] - after[1]],
        [2, 1],
        "annihilator 1 for each attacker, its defending player's"
    );
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!((g.obj(a).controller, g.obj(b).controller), (1, 2));
    assert!(!g.keywords(a).has(Keywords::HASTE));
}

#[test]
fn crystalline_sliver_shrouds_every_sliver() {
    let mut g = game2();
    let c = put(&mut g, 0, "Crystalline Sliver");
    let theirs = put(&mut g, 1, "Gemhide Sliver");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(c).has(Keywords::SHROUD) && g.keywords(theirs).has(Keywords::SHROUD));
    assert!(!g.keywords(bears).has(Keywords::SHROUD));
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears));
    assert!(!offered.contains(&c) && !offered.contains(&theirs));
}

#[test]
fn riverwise_augur_draws_three_and_puts_two_back() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Riverwise Augur");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let (h, l) = (hand_len(&g, 0), g.players[0].library.len());
    cast_with(&mut g, a, |g| {
        let legal = g.legal_actions();
        *legal
            .iter()
            .find(|x| **x == Action::Pick(bolt) || **x == Action::Discard(bolt))
            .unwrap_or(&legal[0])
    });
    assert_eq!(hand_len(&g, 0), h - 1 + 3 - 2);
    assert_eq!(g.players[0].library.len(), l - 1);
    assert_eq!(g.obj(bolt).zone, Zone::Library);
    assert!(g.players[0].library.iter().rev().take(2).any(|&c| c == bolt));
}

#[test]
fn hunted_troll_gives_faeries_and_regenerates() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Hunted Troll");
    let mut offered = vec![];
    cast_with(&mut g, t, |g| {
        offered.extend(g.legal_actions());
        first(g)
    });
    assert!(
        !offered.contains(&Action::Target(Target::Player(0))),
        "an opponent"
    );
    assert!(tokens(&g, 0, "Faerie").is_empty());
    let faeries = tokens(&g, 1, "Faerie");
    assert_eq!(faeries.len(), 4);
    for f in faeries {
        assert_eq!((g.power(f), g.toughness(f)), (1, 1));
        assert!(g.keywords(f).has(Keywords::FLYING));
        assert_eq!(g.colors_of(f), [false, true, false, false, false]);
    }
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(t)]));
    assert_eq!(g.obj(t).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(t).tapped);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(t)]));
    assert_eq!(g.obj(t).zone, Zone::Graveyard, "the shield is used up");
}

#[test]
fn nissa_draws_each_landfall_and_reveals_on_the_first() {
    let mut g = game2();
    put(&mut g, 0, "Nissa, Leyline Tamer");
    let deep = g.add_card(0, cid("Serra Angel"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let plains = g.add_card(0, cid("Plains"), Zone::Library);
    let drawn = g.add_card(0, cid("Plains"), Zone::Library);
    let land = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.obj(drawn).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(plains).zone, Zone::Library);
    assert_eq!(g.players[0].library[0], plains, "on the bottom");
    assert_eq!(g.obj(deep).zone, Zone::Library, "only one creature");
    let creatures = g.creatures(0).count();
    let growth = hand(&mut g, 0, "Rampant Growth");
    let h = hand_len(&g, 0);
    cast_with(&mut g, growth, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 1, "drew again");
    assert_eq!(g.creatures(0).count(), creatures, "the second time: no reveal");
}

#[test]
fn endless_obedience_takes_a_creature_from_any_graveyard() {
    let mut g = game_with(2, 0);
    let mut bodies: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let angel = graveyard(&mut g, 1, "Serra Angel");
    let ring = graveyard(&mut g, 1, "Sol Ring");
    let own = graveyard(&mut g, 0, "Llanowar Elves");
    let e = hand(&mut g, 0, "Endless Obedience");
    bodies.push(put(&mut g, 0, "Zulaport Cutthroat"));
    assert!(!g.legal_actions().contains(&Action::Cast(e)), "five creatures");
    bodies.push(put(&mut g, 0, "Zulaport Cutthroat"));
    act(&mut g, Action::Cast(e));
    let offered = object_targets(&g);
    assert!(offered.contains(&angel) && offered.contains(&own) && !offered.contains(&ring));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(
        (g.obj(angel).zone, g.obj(angel).controller),
        (Zone::Battlefield, 0)
    );
    assert!(bodies.iter().all(|&b| g.obj(b).tapped), "convoked");
}

#[test]
fn back_in_town_returns_x_outlaws() {
    let mut g = game2();
    let rogue = graveyard(&mut g, 0, "Zulaport Cutthroat");
    let pirate = graveyard(&mut g, 0, "Spectral Sailor");
    let third = graveyard(&mut g, 0, "Infestation Sage");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Zulaport Cutthroat");
    let b = hand(&mut g, 0, "Back in Town");
    act(&mut g, Action::CastX(b, 2));
    let offered = object_targets(&g);
    assert!([rogue, pirate, third].iter().all(|x| offered.contains(x)));
    assert!(!offered.contains(&bears) && !offered.contains(&theirs));
    run(&mut g, each_once(vec![rogue, pirate]));
    assert_eq!(g.obj(rogue).zone, Zone::Battlefield);
    assert_eq!(g.obj(pirate).zone, Zone::Battlefield);
    assert_eq!(g.obj(third).zone, Zone::Graveyard, "X is 2");
}

#[test]
fn strength_bobblehead_counts_your_bobbleheads() {
    let mut g = game2();
    let s = put(&mut g, 0, "Strength Bobblehead");
    put(&mut g, 0, "Strength Bobblehead");
    put(&mut g, 1, "Strength Bobblehead");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.def_of(s).mana.as_ref().expect("mana").colors, [true; 5]);
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 2);
    assert!(g.obj(s).tapped);
    g.objects[s.0 as usize].tapped = false;
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "only as a sorcery"
    );
}
