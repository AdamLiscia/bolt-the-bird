//! Cards push 3, Standard lane S7. Scripts in src/scripts/w3_s7.rs. Helpers copied from tests/w2_l8.rs.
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

#[test]
fn every_lane_w3_s7_card_is_supported() {
    // Parked, one line per card:
    // Scotty, Miracle Worker: [needs:cost] needs beam me up — casting from the graveyard by returning a creature is new
    // Q, Stacking the Deck: [needs:copy] needs granted copy ability — an exiled card that gains "exile a card from your hand: copy this card"
    // Starfleet Academy: [needs:cost] needs mana per creature type — an amount equal to the creature types among non-Borg creatures you control
    // Nyota Uhura, Communications: [needs:count] needs chosen number mana value — OpponentCastsChosenNumber also checks power and toughness
    // The Wrath of Khan: [needs:other] needs delayed gain control — "at the beginning of the next combat this turn, gain control of that creature"
    // Kira Nerys, Firebrand: [needs:other] needs enters attacking replacement — creatures you control enter tapped and attacking while you control an attacker
    // Replicator: [needs:copy] needs tapped token copy — a tapped token that's a copy of a target token you control
    // Collective Drone: [needs:count] needs artifact creature count — power equal to the number of artifact creatures you control
    // Organic Avulsion Unit: [needs:other] needs artifact creature grant — menace until end of turn to artifact creatures only (GrantYourArtifactsEot covers every artifact)
    // Ravenous Cosmozoan: [needs:cost] needs graveyard type reduction — {1} less for each noncreature, nonland card in your graveyard
    // Support Mission: [needs:counters] needs conditional counter amount — two +1/+1 counters instead of one at five quest counters
    // Daniels, Temporal Agent: [needs:cost] needs bottom from graveyard cost — "put this card from your graveyard on the bottom of your library" as a cost
    // Combadge: [needs:copy] needs copy this permanent spell — copying itself on cast, plus an attack trigger counting other Communicator-equipped creatures
    // Automated Warfare System: [needs:choice] needs sacrifice another artifact or creature — MaySacrificeArtifactOrCreature offers the source too
    // Dahar Master: [needs:choice] needs sacrifice another permanent — MaySacrificeNonland offers the source too
    // Final Frontier: [needs:cost] needs beam me up — casting from the graveyard by returning a creature is new
    // Seasoned Cryomancer: [needs:count] needs reflexive discard count — "when you discard one or more nonland cards this way, tap up to that many target creatures"
    // Aerid Konstrari: [needs:count] the {6} ability's +X/+0 until end of turn on itself, X the artifacts you control (the Heartwood token exists now)
    // Chandra, Chill of Compliance: [needs:branch] needs conditional surveil — "if you put a noncreature, nonland card into your graveyard this way, put it into your hand"
    // Loyal Tutor: [needs:other] needs planeswalker search — no SearchFor for a planeswalker card
    // Dark Matter Manipulator: [needs:count] needs graveyard count scale — +2/+0 for every seven cards in your graveyard
    // Face Yourself: [needs:copy] needs copy with granted ability — copies that sacrifice themselves if you don't control a planeswalker
    // Puppet Crafting: [needs:other] needs animating Aura — "Enchant artifact or non-Aura enchantment" that makes the permanent a 5/5 Construct creature
    // Solitary Cell: [needs:cost] needs discard legendary cost — "Discard a legendary card" as a cost
    // Liliana the Faultless: [needs:other] needs creature or planeswalker enters trigger — "another creature or planeswalker you control enters"
    // Precise Redaction: [needs:other] needs two-color filter — "white or black spell"
    // Violent Echoes: [needs:count] needs excess damage amount — empower Jace by the excess damage dealt
    // Desperate Futurescribe: [needs:branch] needs scried or surveilled this turn — a counter instead of +1/+1 if you've scried or surveilled
    // Teyo, Lightshield Expert: [needs:counters] needs loyalty counter on target — a loyalty counter on the target if it's a planeswalker
    // Fblthp, Impossibly Lost: [needs:other] needs opponents dealt combat damage trigger — once per combat damage during your turn, then win with an empty library
    // Yuriko, Hope from the Shadows: [needs:choice] needs surveil order choice
    // Tinybones, Pocket Nuisance: [needs:other] needs player discards trigger — "whenever a player discards one or more cards"
    // Koth, the Geomancer: [needs:other] needs entering land subtype check — "if that land is a Mountain, add {R}" within one trigger
    // Edgar, Moonlit Sovereign: [needs:branch] needs cast no spell this turn condition — "if you didn't cast a spell this turn"
    // Titanbones, Towering Heart: [needs:other] needs self discard trigger — "when you discard this card, you gain 3 life"
    // Inspired Tethermage: [needs:counters] needs loyalty counters trigger — "whenever you put one or more loyalty counters on a planeswalker"
    // Gollum, Riddle Master: [needs:choice] needs odd or even choice — the chosen quality of an opponent's spell's mana value
    // Settle the Wreckage: [needs:other] needs exile target player's attackers — all attackers one player controls, who may fetch that many basics
    // The Master of Lake-town: [needs:other] needs life loss mill trigger — "whenever a player loses life, that player mills that many cards"
    // Last Light of Durin's Day: [needs:choice] needs hand or library search — a Dragon card from hand and/or library onto the battlefield
    // Eagle of the Great Shelf: [needs:count] needs pump per other creature — +1/+1 for each other creature you control
    // Old Fat Spider Can't See Me: [needs:branch] needs saga duration — hexproof and damage prevention for as long as the Saga remains
    // Bolg of the North: [needs:count] needs excess damage amount — amass by the excess damage dealt to another target creature
    // Key to the Side-Door: [needs:cost] needs discard legendary cost — a legendary card with the same name as a legendary permanent you control
    // Ori, Keeper of Songs: [needs:keyword-trigger] needs storied — an enduring story for the rest of the game
    // Uneasy Partings: [needs:cost] needs target attacking reduction — {1} less if it targets an attacking nontoken creature
    // Stir Up Trouble: [needs:cost] needs sacrifice or pay cost — "sacrifice an artifact or creature or pay {4}" (only creature-or-pay exists)
    // Avengers Assemble!: [needs:other] needs attacked with subtype this turn — attacked with a Hero or a Hero entered this turn
    // Black Widow, Super Spy: [needs:zone-cast] needs exile until nonland choice — a counter, or cast the exiled card this turn with mana of any type
    // Thanos, the Mad Titan: [needs:cost] needs power-up — once only, cheaper by its mana cost the turn it entered
    // Leader, Super-Genius: [needs:other] needs connive replacement — draw a card first whenever your creature would connive
    // Doom Reigns Supreme: [needs:zone-cast] needs free casts from an opponent's library — exile their top five, cast up to two of those spells free
    // The Scarlet Witch: [needs:cost] needs source power reduction — instants and sorceries with mana value 4 or greater cost X less, X her power
    // Armor Wars: [needs:cost] needs turn-long artifact reduction — chapter II, with a "may draw for each artifact" in chapter I
    // The Ruinous Wrecking Crew: [needs:choice] needs choose up to X modes — up to X of four modes as it enters
    // Wolverine, Fierce Fighter: [needs:other] needs healing damage replacement — damage heals all other damage already dealt to him
    // Gathering Place: [needs:cost] needs conditional mana ability — {G} or {W} only if it entered this turn or you control a basic land
    // Luke Cage, Power Man: [needs:keyword-trigger] needs attacks alone trigger — "whenever Luke Cage attacks alone"
    // White Widow, Free Agent: [needs:other] needs artifact or enchantment card filter — "target artifact or enchantment card from your graveyard"
    // Too Evil to Stay Dead: [needs:cost] needs teamwork — tapping creatures with total power 4 or more as an optional cost
    // Jessica Jones, Private Eye: [needs:cost] needs stun counter cost — "Put a stun counter on Jessica Jones" as a cost
    // Doc Samson, Super Psychiatrist: [needs:choice] needs counters plus one of any kind — on every permanent you control, whatever the counter
    // Rick Jones, Destined Sidekick: [needs:other] needs mill then pick filter — a Hero or enchantment card from among the milled cards
    // Beast, Erudite Aerialist: [needs:counters] needs counters put this turn condition — flying as long as you've put +1/+1 counters on him this turn
    // Speedball, New Warrior: [needs:other] needs new targets for a spell — any player's spell that targets Speedball, all its targets re-chosen
    // Viv Vision, Teen Synthezoid: [needs:cost] needs power-up — once only, cheaper by its mana cost the turn it entered
    // Hero in Training: [needs:branch] needs another subtype check at resolution — "if you control another Hero" once the source may have left
    // Cruel Alliance: [needs:cost] needs teamwork — tapping creatures with total power 2 or more as an optional cost
    // Pet Avengers: [needs:cost] needs power-up — once only, cheaper by its mana cost the turn it entered
    // Wakandan Royal Guard: [needs:branch] needs another subtype check at resolution — two counters only if the target is another Hero (it can target itself)
    for name in bolt_cards::scripts::W3_S7_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Goes to player 0's combat and attacks with `who`.
fn attack(g: &mut Game, who: &[ObjId]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    for &w in who {
        act(g, Action::Attack(w));
    }
    act(g, Action::FinishAttacks);
}

/// Picks `want` whenever it's offered, else the first legal action.
fn picking(want: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(want)) {
            Action::Pick(want)
        } else {
            l[0]
        }
    }
}

/// Plays a Plains from hand and resolves what triggers.
fn play_land(g: &mut Game) {
    let l = hand(g, 0, "Plains");
    g.players[0].lands_played = 0;
    act(g, Action::PlayLand(l));
    settle(g);
}

#[test]
fn primary_unimatrix_adjunct_gives_artifact_creatures_double_strike() {
    let mut g = game2();
    let a = put(&mut g, 0, "Primary Unimatrix Adjunct");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(a).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(b).has(Keywords::DOUBLE_STRIKE), "not an artifact");
}

#[test]
fn general_chang_sacrifices_a_creature_to_grow_klingons() {
    let mut g = game2();
    let c = put(&mut g, 0, "General Chang, Cold Warrior");
    let d = put(&mut g, 0, "Dahar Master");
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(c, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!((g.power(c), g.power(d), g.power(other)), (2, 5, 1));
}

#[test]
fn d7_battle_cruiser_makes_a_klingon_at_three_and_flies_at_eight() {
    let mut g = game2();
    let c = put(&mut g, 0, "D-7 Battle Cruiser");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(c, 0, bears));
    settle(&mut g);
    assert!(g.obj(bears).tapped);
    assert_eq!(g.obj(c).kind_counters, 2);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 0, "two counters");
    g.objects[c.0 as usize].kind_counters = 3;
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| g.step == Step::Main2);
    let k = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(k.len(), 1);
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (2, 1));
    assert!(g.keywords(k[0]).has(Keywords::HASTE));
    assert!(!g.types_of(c).creature);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 0, "sacrificed");
    g.objects[c.0 as usize].kind_counters = 8;
    assert!(g.types_of(c).creature && g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn assembly_specialist_makes_a_borg() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Assembly Specialist");
    cast_with(&mut g, c, first);
    let b = tokens(&g, 0, "Borg");
    assert_eq!(b.len(), 1);
    assert!(g.types_of(b[0]).artifact && g.types_of(b[0]).creature);
}

#[test]
fn rutherford_digs_for_an_artifact_and_grows_a_creature_for_a_spacecraft() {
    let mut g = game2();
    let m = g.add_card(0, cid("Manalith"), Zone::Library);
    g.players[0].library.retain(|&x| x != m);
    g.players[0].library.push(m);
    let r = hand(&mut g, 0, "Rutherford, Upgraded Ensign");
    cast_with(&mut g, r, picking(m));
    assert_eq!(g.obj(m).zone, Zone::Hand);
    let b = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "D-7 Battle Cruiser");
    cast_with(&mut g, s, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3, "Manalith isn't a Spacecraft");
}

#[test]
fn data_grows_for_each_card_drawn() {
    let mut g = game2();
    let d = put(&mut g, 0, "Data, New Life");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(d), g.toughness(d)), (2, 3));
}

#[test]
fn rules_of_acquisition_takes_or_gives() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rules of Acquisition");
    let n = hand_len(&g, 1);
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).controller, 0);
    assert_eq!(hand_len(&g, 1), n + 3);
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rules of Acquisition");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Player(1), Target::Object(b)]));
    assert_eq!(g.obj(b).controller, 1);
    assert_eq!(hand_len(&g, 0), n - 1 + 3);
}

#[test]
fn captain_burnham_pings_and_grows_on_the_second_landfall_only() {
    let mut g = game2();
    let c = put(&mut g, 0, "Captain Michael Burnham");
    let l = life(&g)[1];
    play_land(&mut g);
    assert_eq!((life(&g)[1], g.power(c)), (l - 1, 3));
    play_land(&mut g);
    assert_eq!((life(&g)[1], g.power(c)), (l - 2, 4));
    play_land(&mut g);
    assert_eq!((life(&g)[1], g.power(c)), (l - 3, 4));
}

#[test]
fn culber_and_stamets_grow_a_creature_or_add_mana() {
    for mode in 0..2u8 {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Culber and Stamets, Star-Crossed");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(mode)) {
                Action::Mode(mode)
            } else {
                pick(vec![Target::Object(b)])(g)
            }
        });
        let pooled = !g.players[0].pool.is_empty();
        if mode == 0 {
            assert_eq!(g.power(b), 3);
            assert!(!pooled);
        } else {
            assert_eq!(g.power(b), 2);
            assert!(pooled, "mana in the pool");
        }
    }
}

#[test]
fn oberth_class_starship_fetches_a_plains_and_flies_at_six() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Oberth-Class Starship");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), n, "-1 cast, +1 Plains");
    let c = named(&g, 0, "Oberth-Class Starship")[0];
    assert!(!g.types_of(c).creature);
    let big = put(&mut g, 0, "Quilled Greatwurm");
    act(&mut g, Action::ActivateWith(c, 0, big));
    settle(&mut g);
    assert!(g.types_of(c).creature && g.keywords(c).has(Keywords::FLYING));
    assert_eq!(g.power(c), 2);
}

#[test]
fn cetacean_ops_grows_on_noncreature_spells_and_has_ward() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cetacean Ops");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(c), 3);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(g.power(c), 4);
    // Ward: with every land tapped the opponent can't pay {1}.
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let lands: Vec<ObjId> = g.permanents(1).filter(|&x| g.types_of(x).land).collect();
    for l in &lands {
        if g.def_of(*l).name != "Mountain" {
            g.objects[l.0 as usize].tapped = true;
        }
    }
    for l in named(&g, 1, "Mountain").into_iter().skip(1) {
        g.objects[l.0 as usize].tapped = true;
    }
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).damage, 0, "countered by ward");
}

#[test]
fn make_it_so_untaps_and_draws_or_makes_an_officer() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Make It So");
    let n = hand_len(&g, 1);
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(b), Target::Player(1)]));
    assert!(!g.obj(b).tapped);
    assert_eq!(hand_len(&g, 1), n + 2, "the target player");
    let c = hand(&mut g, 0, "Make It So");
    let n = hand_len(&g, 0);
    for l in g.permanents(0).collect::<Vec<_>>() {
        g.objects[l.0 as usize].tapped = false;
    }
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn relentless_drednok_draws_from_the_graveyard() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Relentless Drednok");
    let (n, l) = (hand_len(&g, 0), life(&g)[0]);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (n + 1, l - 1));
}

#[test]
fn silicate_surveyor_exiles_a_card_playable_through_your_next_turn() {
    let mut g = game2();
    let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.players[0].library.retain(|&x| x != top);
    g.players[0].library.push(top);
    let c = hand(&mut g, 0, "Silicate Surveyor");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Cast(top)), "your next turn");
    turn_of(&mut g, 7, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(top)), "too late");
}

#[test]
fn xindi_surveyors_grow_on_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Xindi Surveyors");
    play_land(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (4, 3));
}

#[test]
fn cardassia_prime_enters_tapped_and_gains_a_life() {
    let mut g = game2();
    let l = life(&g)[0];
    let c = hand(&mut g, 0, "Cardassia Prime");
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    assert_eq!(life(&g)[0], l + 1);
    g.objects[c.0 as usize].tapped = false;
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    assert!(l.contains(&Action::TapForMana(c, 0)) && l.contains(&Action::TapForMana(c, 2)));
    assert!(!l.contains(&Action::TapForMana(c, 1)));
}

fn untap_all(g: &mut Game, p: usize) {
    for l in g.permanents(p).collect::<Vec<_>>() {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn library_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.retain(|&x| x != c);
    g.players[p].library.push(c);
    c
}

fn jaces(g: &Game) -> Vec<ObjId> {
    g.permanents(0)
        .filter(|&x| g.is_token(x) && g.types_of(x).planeswalker)
        .collect()
}

#[test]
fn vraska_destroys_a_permanent_with_six_lands_only() {
    for lands in [3, 6] {
        let mut g = game_with(2, 0);
        for l in ["Swamp", "Swamp", "Forest", "Plains", "Plains", "Plains"]
            .iter()
            .take(lands)
        {
            put(&mut g, 0, l);
        }
        let theirs = put(&mut g, 1, "Island");
        let v = hand(&mut g, 0, "Vraska, the Cutting Glare");
        cast_with(&mut g, v, pick(vec![Target::Object(theirs)]));
        let hit = lands == 6;
        assert_eq!(g.obj(theirs).zone == Zone::Graveyard, hit);
        assert_eq!(tokens(&g, 1, "Treasure").len(), hit as usize);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 0);
    }
}

#[test]
fn archive_arbiter_destroys_a_noncreature_or_gains_life() {
    for mode in 0..2u8 {
        let mut g = game2();
        let m = put(&mut g, 1, "Manalith");
        let b = put(&mut g, 1, "Grizzly Bears");
        let l = life(&g)[0];
        let c = hand(&mut g, 0, "Archive Arbiter");
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(mode)) {
                return Action::Mode(mode);
            }
            assert!(!l.contains(&Action::Target(Target::Object(b))), "not a creature");
            pick(vec![Target::Object(m)])(g)
        });
        assert_eq!(g.obj(m).zone == Zone::Graveyard, mode == 0);
        assert_eq!(life(&g)[0], l + 4 * mode as i32);
    }
}

#[test]
fn academic_ascent_pumps_and_empowers_jace() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    for loyalty in [2, 4] {
        let c = hand(&mut g, 0, "Academic Ascent");
        cast_with(&mut g, c, pick(vec![Target::Object(b)]));
        let j = jaces(&g);
        assert_eq!(j.len(), 1, "one Jace, grown the second time");
        assert_eq!(g.obj(j[0]).loyalty, loyalty);
        assert_eq!(g.power(b), 2 + loyalty);
    }
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn shatterwing_pegasus_pumps_your_creatures() {
    let mut g = game2();
    let p = put(&mut g, 0, "Shatterwing Pegasus");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!((g.power(p), g.toughness(b), g.power(t)), (3, 3, 2));
}

#[test]
fn proteges_awakening_makes_a_six_loyalty_jace_and_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Protege's Awakening");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(jaces(&g)[0]).loyalty, 6);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn extended_absence_exiles_and_drains() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let l = life(&g);
    let c = hand(&mut g, 0, "Extended Absence");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(life(&g), vec![l[0] + 1, l[1] - 1]);
}

#[test]
fn void_extrapolator_mills_three_and_grows_at_threshold() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Void Extrapolator // Omit Variables");
    cast_with(&mut g, c, first);
    assert!(g.is_prepared(c));
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert!(!g.is_prepared(c));
    assert_eq!(g.players[0].graveyard.len(), 6);
    assert_eq!(g.power(c), 2, "six cards");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
}

#[test]
fn no_admittance_burns_and_empowers_jace() {
    let mut g = game2();
    let l = life(&g)[1];
    let c = hand(&mut g, 0, "No Admittance");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], l - 3);
    assert_eq!(g.obj(jaces(&g)[0]).loyalty, 1);
}

#[test]
fn emergency_phytomedic_sutures_once() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = life(&g)[0];
    let c = hand(&mut g, 0, "Emergency Phytomedic // Seed Suture");
    cast_with(&mut g, c, first);
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), life(&g)[0]), (3, l + 1));
    assert!(!g.legal_actions().contains(&Action::CastOmen(c)), "unprepared");
}

#[test]
fn afterthought_sentry_flies_and_exiles_a_graveyard_card() {
    let mut g = game2();
    let c = put(&mut g, 0, "Afterthought Sentry");
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    assert!(!g.keywords(c).has(Keywords::FLYING));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(g.keywords(c).has(Keywords::FLYING));
    attack(&mut g, &[c]);
    run(&mut g, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Exile);
}

#[test]
fn dains_company_has_lifelink_with_another_dwarf_and_digs() {
    let mut g = game2();
    library_top(&mut g, 0, "Grizzly Bears");
    let spear = library_top(&mut g, 0, "Ragged Short Spear");
    let c = hand(&mut g, 0, "Dáin's Company");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        assert!(
            l.iter().filter(|a| matches!(a, Action::Pick(_))).count() <= 1,
            "only the Equipment"
        );
        picking(spear)(g)
    });
    assert_eq!(g.obj(spear).zone, Zone::Hand);
    assert!(!g.keywords(c).has(Keywords::LIFELINK), "no other Dwarf");
    put(&mut g, 1, "Nori, Teller of Tales");
    assert!(!g.keywords(c).has(Keywords::LIFELINK), "an opponent's Dwarf");
    put(&mut g, 0, "Nori, Teller of Tales");
    assert!(g.keywords(c).has(Keywords::LIFELINK));
}

#[test]
fn gollum_the_abandoned_drains_exiles_and_comes_back() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let l = life(&g)[1];
    let c = hand(&mut g, 0, "Gollum the Abandoned");
    cast_with(&mut g, c, |g: &Game| {
        assert!(!object_targets(g).contains(&mine), "an opponent's graveyard");
        pick(vec![Target::Object(x)])(g)
    });
    assert_eq!((g.obj(x).zone, life(&g)[1]), (Zone::Exile, l - 2));
    // Back from the graveyard for {2} and a sacrifice; no life loss from that.
    let c2 = graveyard(&mut g, 0, "Gollum the Abandoned");
    let elves = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(c2, 0, elves));
    settle(&mut g);
    assert_eq!((g.obj(c2).zone, g.obj(elves).zone), (Zone::Hand, Zone::Graveyard));
    assert_eq!(life(&g)[1], l - 2);
    // With no target ("up to one") each opponent still loses 2 life.
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let l = life(&g)[1];
    let c = hand(&mut g, 0, "Gollum the Abandoned");
    cast_with(&mut g, c, no_or_first);
    assert_eq!((g.obj(x).zone, life(&g)[1]), (Zone::Graveyard, l - 2));
}

#[test]
fn gloin_adds_red_mana_and_pings_their_creatures() {
    const GLOIN: &str = "Glóin the Mighty // Easy Pickings";
    let mut g = game2();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let l = life(&g);
    let c = hand(&mut g, 0, GLOIN);
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(
        (g.obj(theirs).zone, g.obj(mine).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(life(&g), l);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    untap_all(&mut g, 0);
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "castable from exile"
    );
    let mut g = game_with(2, 0);
    put(&mut g, 0, GLOIN);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].pool.len(), 2, "the trigger's mana");
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "red mana");
}

#[test]
fn ragged_short_spear_rummages_and_equips() {
    for yes in [true, false] {
        let mut g = game2();
        hand(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Ragged Short Spear");
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            if !yes && l.contains(&Action::No) {
                Action::No
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(
            hand_len(&g, 0),
            if yes { n } else { n - 1 },
            "-1 cast, then -1 +2"
        );
        act(&mut g, Action::Activate(c, 0));
        run(&mut g, pick(vec![Target::Object(b)]));
        assert_eq!((g.power(b), g.toughness(b)), (4, 2));
    }
}

#[test]
fn nori_gives_an_attacker_first_strike() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nori, Teller of Tales");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Llanowar Elves");
    attack(&mut g, &[n, b]);
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&home), "not attacking");
        pick(vec![Target::Object(b)])(g)
    });
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE) && !g.keywords(n).has(Keywords::FIRST_STRIKE));
}

#[test]
fn pym_particles_make_a_creature_unblockable_and_draw() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pym Particles");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::VIGILANCE) && g.keywords(b).has(Keywords::UNBLOCKABLE));
    assert_eq!(hand_len(&g, 0), n);
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert!(!g.keywords(b).has(Keywords::UNBLOCKABLE), "only this turn");
}

#[test]
fn dark_deed_shrinks_a_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let w = put(&mut g, 1, "Quilled Greatwurm");
    let (p, t) = (g.power(w), g.toughness(w));
    for x in [b, w] {
        let c = hand(&mut g, 0, "Dark Deed");
        cast_with(&mut g, c, pick(vec![Target::Object(x)]));
    }
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!((g.power(w), g.toughness(w)), (p - 4, t - 4));
}

#[test]
fn web_up_holds_a_permanent_until_it_leaves() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Web Up");
    cast_with(&mut g, c, |g: &Game| {
        assert!(object_targets(g).iter().all(|&x| !g.types_of(x).land));
        first(g)
    });
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 0);
    let k = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, k, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1, "back");
}

#[test]
fn futurist_forge_draws_one_then_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Futurist Forge");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.obj(c).zone), (n + 2, Zone::Graveyard));
}

#[test]
fn red_room_recruit_connives() {
    for card in ["Grizzly Bears", "Island"] {
        let mut g = game2();
        let x = hand(&mut g, 0, card);
        let c = hand(&mut g, 0, "Red Room Recruit");
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            *l.iter()
                .find(|a| matches!(a, Action::Pick(y) | Action::Discard(y) if *y == x))
                .unwrap_or(&l[0])
        });
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), n - 1, "-1 cast, +1, -1");
        assert_eq!(g.power(c), if card == "Island" { 1 } else { 2 });
    }
}

#[test]
fn hire_a_crew_makes_a_villain_and_pumps_it_too() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hire a Crew");
    cast_with(&mut g, c, first);
    let v = tokens(&g, 0, "Villain");
    assert_eq!(v.len(), 1);
    assert!(g.keywords(v[0]).has(Keywords::MENACE));
    assert_eq!((g.power(v[0]), g.toughness(v[0]), g.power(b)), (3, 1, 3));
}

#[test]
fn super_speed_gives_haste_and_first_strike_this_turn() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Super Speed");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::HASTE) && g.keywords(b).has(Keywords::FIRST_STRIKE));
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert!(g.keywords(b).has(Keywords::HASTE) && !g.keywords(b).has(Keywords::FIRST_STRIKE));
}

#[test]
fn lrell_makes_a_klingon_each_combat_and_sacrifices_another_to_surveil() {
    let mut g = game2();
    let c = put(&mut g, 0, "L'Rell, Fierce Visionary");
    let victims = |g: &Game| -> Vec<ObjId> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateWith(x, 0, v) if x == c => Some(v),
                _ => None,
            })
            .collect()
    };
    assert!(victims(&g).is_empty(), "never herself");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let stone = put(&mut g, 0, "Mind Stone");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let v = victims(&g);
    assert!(v.contains(&bears) && v.contains(&stone) && v.len() == 2, "{v:?}");
    assert!(!v.contains(&theirs));
    let top = library_top(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(c, 0, stone));
    assert_eq!(g.obj(stone).zone, Zone::Graveyard, "paid as a cost");
    let mut asked = false;
    run(&mut g, |g| {
        asked |= matches!(g.decision, Some(Decision::Surveil { ref cards }) if cards == &[top]);
        first(g)
    });
    assert!(asked, "surveil 1");
    // Her combat trigger, on your turn only; the token goes at the end step.
    assert!(tokens(&g, 0, "Klingon Warrior").is_empty());
    advance(&mut g, |g| g.step == Step::Main2);
    let k = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(k.len(), 1);
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (2, 1));
    assert!(g.keywords(k[0]).has(Keywords::HASTE));
    advance(&mut g, |g| g.active == 1);
    assert!(tokens(&g, 0, "Klingon Warrior").is_empty(), "sacrificed");
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main2);
    assert!(tokens(&g, 0, "Klingon Warrior").is_empty() && tokens(&g, 1, "Klingon Warrior").is_empty());
}
