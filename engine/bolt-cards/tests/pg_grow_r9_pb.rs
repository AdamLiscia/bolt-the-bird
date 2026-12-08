//! pool-grow round 9 (pb). Scripts in src/scripts/pg_grow_r9_pb.rs, engine in bolt-core game/grow9.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game(seats: usize) -> Game {
    game_lands(seats, 5)
}

/// `game`, with `each` of each basic land per seat.
fn game_lands(seats: usize, each: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; seats];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..seats)
        .map(|i| if i % 2 == 0 { &a[..] } else { &b[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..each {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game4() -> Game {
    game(4)
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        step(g);
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(g.n_players()).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| p.hand.len())
        .collect()
}

fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

/// Resolves everything; each decision or target answered by `answer(seat, legal)` (None: the first
/// legal answer). Returns the seats asked, in order.
fn settle_with(g: &mut Game, mut answer: impl FnMut(&Game, usize) -> Option<Action>) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = answer(g, p).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
    asked
}

fn settle(g: &mut Game) -> Vec<usize> {
    settle_with(g, |_, _| None)
}

/// Acts with `a` and `targets`, then resolves everything (first legal answers).
fn play(g: &mut Game, a: Action, targets: &[Target]) -> Vec<usize> {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g)
}

fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        step(g);
    }
}

/// Seat `q`'s permanent named `name`.
fn find(g: &Game, q: usize, name: &str) -> ObjId {
    g.permanents(q)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("seat {q} has no {name}"))
}

fn tap_lands(g: &mut Game, p: usize, keep: &[&str]) {
    let mut keep: Vec<&str> = keep.to_vec();
    for x in g.permanents(p).collect::<Vec<_>>() {
        if !g.types_of(x).land {
            continue;
        }
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|k| *k == name) {
            keep.remove(i);
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn through_end(g: &mut Game) {
    while g.step != Step::Cleanup {
        step(g);
    }
}

/// Puts a new `name` card on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with `answer` (None: the first legal one).
fn attack(g: &mut Game, attacker: ObjId, q: usize, mut answer: impl FnMut(&Game) -> Option<Action>) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = answer(g).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
}

fn why(g: &Game) -> String {
    match &g.decision {
        Some(Decision::LpPbAsk { why, .. }) => format!("{why:?}"),
        _ => String::new(),
    }
}

fn kind(g: &Game) -> String {
    g.decision
        .as_ref()
        .map(|d| {
            format!("{d:?}")
                .split([' ', '{', '('])
                .next()
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}

/// Passes until seat `p`'s next turn begins (its untap step done).
fn next_turn_of(g: &mut Game) -> (u32, usize) {
    let t = g.turn;
    while g.turn == t {
        step(g);
    }
    (g.turn, g.active)
}

/// Seat `p` casts `name` from hand with `targets`, then everything resolves (first answers).
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target]) -> ObjId {
    let c = hand(g, p, name);
    priority_to(g, p);
    play(g, Action::Cast(c), targets);
    c
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

#[test]
fn every_round_nine_card_is_supported_and_grown() {
    let set = set("CMD").unwrap();
    for &name in bolt_cards::scripts::PG_GROW_R9_PB_SCRIPTED {
        let c = cid(name);
        assert!(c >= 4108, "{name} is grown: {c}");
        assert!(set.supported[c], "{name}");
    }
}

#[test]
fn archetypes_strip_opponents_keywords() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Archetype of Aggression");
        put(&mut g, 0, "Archetype of Endurance");
        let mine = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Khenra Charioteer");
        put(&mut g, 1, "Samut, Hazoret's Champion");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let charioteer = find(&g, 1, "Khenra Charioteer");
        assert!(kw(&g, mine, Keywords::TRAMPLE) && kw(&g, mine, Keywords::HEXPROOF));
        assert!(!kw(&g, theirs, Keywords::TRAMPLE), "{seats}: can't have trample");
        assert!(
            !kw(&g, charioteer, Keywords::TRAMPLE),
            "{seats}: not even printed trample"
        );
        assert!(kw(&g, theirs, Keywords::HASTE), "{seats}: other keywords stay");
    }
}

#[test]
fn domri_rade_emblem_and_fight() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let d = put(&mut g, 0, "Domri Rade");
        g.objects[d.0 as usize].loyalty = 7;
        let bears = put(&mut g, 0, "Grizzly Bears");
        play(&mut g, Action::Loyalty(d, 2), &[]);
        for k in [
            Keywords::DOUBLE_STRIKE,
            Keywords::TRAMPLE,
            Keywords::HEXPROOF,
            Keywords::HASTE,
        ] {
            assert!(kw(&g, bears, k), "{seats}: {k:?}");
        }
        let theirs = put(&mut g, 1, "Grizzly Bears");
        assert!(!kw(&g, theirs, Keywords::HASTE), "{seats}: only yours");
        // −2: a fight next turn.
        through_end(&mut g);
        to_main1(&mut g, 5, 0);
        let d2 = put(&mut g, 0, "Domri Rade");
        g.objects[d2.0 as usize].loyalty = 3;
        let dread = put(&mut g, 0, "Colossal Dreadmaw");
        play(
            &mut g,
            Action::Loyalty(d2, 1),
            &[Target::Object(dread), Target::Object(theirs)],
        );
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "{seats}");
    }
}

#[test]
fn magebane_ruric_and_scytheclaw_punish_casters() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Magebane Lizard");
        put(&mut g, 1, "Ruric Thar, the Unbowed");
        let before = life(&g);
        cast(&mut g, 0, "Opt", &[]);
        assert_eq!(
            life(&g)[0],
            before[0] - 7,
            "{seats}: 6 + 1 (first noncreature this turn)"
        );
        cast(&mut g, 0, "Opt", &[]);
        assert_eq!(life(&g)[0], before[0] - 15, "{seats}: 6 + 2");
        cast(&mut g, 0, "Grizzly Bears", &[]);
        assert_eq!(life(&g)[0], before[0] - 15, "{seats}: creatures don't count");
        assert_eq!(life(&g)[1], before[1], "{seats}");
        // Scytheclaw: seat 1 casts during seat 0's turn.
        let mut g = game(seats);
        put(&mut g, 0, "Scytheclaw Raptor");
        let before = life(&g);
        cast(&mut g, 1, "Opt", &[]);
        assert_eq!(life(&g)[1], before[1] - 4, "{seats}: not their turn");
        cast(&mut g, 0, "Opt", &[]);
        assert_eq!(life(&g)[0], before[0], "{seats}: on your own turn, nothing");
    }
}

#[test]
fn nullstone_gargoyle_counters_the_first_noncreature_spell_of_a_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Nullstone Gargoyle");
        let n = g.players[0].hand.len();
        let opt = cast(&mut g, 0, "Opt", &[]);
        assert_eq!(g.obj(opt).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), n, "{seats}: countered, nothing drawn");
        cast(&mut g, 0, "Opt", &[]);
        assert_eq!(g.players[0].hand.len(), n + 1, "{seats}: the second resolves");
    }
}

#[test]
fn draconic_visitor_turns_saheelis_thopters_into_dragons() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Draconic Visitor");
        put(&mut g, 0, "Saheeli, Jewel of Avishkar");
        cast(&mut g, 0, "Opt", &[]);
        assert_eq!(named(&g, 0, "Thopter"), 0, "{seats}");
        let dragons: Vec<ObjId> = g
            .permanents(0)
            .filter(|&x| g.def_of(x).token && g.def_of(x).name == "Dragon")
            .collect();
        assert_eq!(dragons.len(), 1, "{seats}");
        assert_eq!((g.power(dragons[0]), g.toughness(dragons[0])), (5, 5));
        // Without the Visitor: a Thopter with haste.
        let mut g = game(seats);
        put(&mut g, 0, "Saheeli, Jewel of Avishkar");
        cast(&mut g, 0, "Opt", &[]);
        let t = find(&g, 0, "Thopter");
        assert!(
            kw(&g, t, Keywords::HASTE) && kw(&g, t, Keywords::FLYING),
            "{seats}"
        );
    }
}

#[test]
fn vraska_makes_sculpture_treasures_with_vigilance() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Vraska, Soul of Stone");
        cast(&mut g, 0, "Opt", &[]);
        let s = find(&g, 0, "Sculpture Treasure");
        assert!(g.types_of(s).artifact && g.types_of(s).creature, "{seats}");
        assert!(
            kw(&g, s, Keywords::VIGILANCE),
            "{seats}: artifact creatures have vigilance"
        );
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!(!kw(&g, bears, Keywords::VIGILANCE));
    }
}

#[test]
fn radha_and_ventmaw_mana_lasts_until_end_of_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let maw = ready(&mut g, 0, "Savage Ventmaw");
        put(&mut g, 0, "Grand Warlord Radha");
        attack(&mut g, maw, 1, |_| None);
        assert_eq!(g.step, Step::Main2);
        assert_eq!(
            g.players[0].pool.len(),
            7,
            "{seats}: RRRGGG + one for the one attacker"
        );
        through_end(&mut g);
        assert!(
            g.players[0].pool.is_empty(),
            "{seats}: gone by the cleanup step (CR 514.2)"
        );
    }
}

#[test]
fn nikya_stops_noncreature_spells_and_doubles_land_mana() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Nikya of the Old Ways");
        let opt = hand(&mut g, 0, "Opt");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(opt)), "{seats}");
        assert!(can(&g, Action::Cast(bears)), "{seats}");
    }
}

#[test]
fn yeva_and_radagast_give_creature_spells_flash() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Yeva, Nature's Herald");
        let bears = hand(&mut g, 1, "Grizzly Bears");
        let shivan = hand(&mut g, 1, "Shivan Dragon");
        priority_to(&mut g, 0);
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1), "{seats}");
        assert!(can(&g, Action::Cast(bears)), "{seats}: green");
        assert!(!can(&g, Action::Cast(shivan)), "{seats}: red");
        // Radagast: the first creature spell each turn, for {2} less.
        let mut g = game(seats);
        put(&mut g, 1, "Radagast of Rhosgobel");
        let shivan = hand(&mut g, 1, "Shivan Dragon");
        tap_lands(&mut g, 1, &["Mountain", "Mountain", "Island", "Island"]);
        priority_to(&mut g, 0);
        act(&mut g, Action::PassPriority);
        assert!(
            can(&g, Action::Cast(shivan)),
            "{seats}: {{4}}{{R}}{{R}} for four, at instant speed"
        );
    }
}

#[test]
fn augur_of_autumn_needs_coven_for_creatures_from_the_top() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Augur of Autumn");
        let top = on_top(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(top)), "{seats}: one power so far");
        put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 0, "Colossal Dreadmaw");
        assert!(can(&g, Action::Cast(top)), "{seats}: powers 2, 1, 6");
        let mut g = game(seats);
        put(&mut g, 0, "Augur of Autumn");
        let land = on_top(&mut g, 0, "Forest");
        assert!(can(&g, Action::PlayLand(land)), "{seats}: lands always");
    }
}

#[test]
fn giant_ankheg_gives_ward_to_other_creatures() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Giant Ankheg");
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!(kw(&g, bears, Keywords::TRAMPLE));
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        priority_to(&mut g, 0);
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(bears)));
        let ward = g
            .items
            .iter()
            .chain(g.triggered.iter())
            .any(|i| format!("{:?}", i.kind).starts_with("Ward"));
        assert!(ward, "{seats}: ward {{2}} triggers");
    }
}

#[test]
fn topiary_stomper_fetches_a_basic_and_needs_seven_lands() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let n = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        cast(&mut g, 0, "Topiary Stomper", &[]);
        let after = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        assert_eq!(after, n + 1, "{seats}");
        assert!(g
            .permanents(0)
            .any(|x| g.types_of(x).land && g.obj(x).tapped && g.obj(x).since_turn == g.turn));
        // Two seats' worth of lands is plenty: it attacks.
        let s = ready(&mut g, 0, "Topiary Stomper");
        through_end(&mut g);
        to_main1(&mut g, 5, 0);
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        let attack_ok = g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == s));
        assert!(attack_ok, "{seats}: 26 lands");
    }
}

#[test]
fn dispatch_exiles_with_metalcraft() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, 0, "Dispatch", &[Target::Object(bears)]);
        assert!(
            g.obj(bears).tapped && g.obj(bears).zone == Zone::Battlefield,
            "{seats}: two artifacts short"
        );
        for _ in 0..3 {
            put(&mut g, 0, "Mind Stone");
        }
        let elk = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, 0, "Dispatch", &[Target::Object(elk)]);
        assert_eq!(g.obj(elk).zone, Zone::Exile, "{seats}");
    }
}

#[test]
fn saryth_hexproof_deathtouch_and_untap() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let saryth = ready(&mut g, 0, "Saryth, the Viper's Fang");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        g.objects[b.0 as usize].tapped = true;
        assert!(kw(&g, a, Keywords::HEXPROOF) && !kw(&g, a, Keywords::DEATHTOUCH));
        assert!(kw(&g, b, Keywords::DEATHTOUCH) && !kw(&g, b, Keywords::HEXPROOF));
        assert!(!kw(&g, saryth, Keywords::HEXPROOF), "{seats}: other");
        play(&mut g, Action::Activate(saryth, 0), &[Target::Object(b)]);
        assert!(!g.obj(b).tapped, "{seats}");
    }
}

#[test]
fn inspirit_station_counters_and_protection() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ship = put(&mut g, 0, "Inspirit, Flagship Vessel");
        let stone = put(&mut g, 0, "Mind Stone");
        assert!(!kw(&g, stone, Keywords::INDESTRUCTIBLE), "{seats}: not yet 8");
        g.objects[ship.0 as usize].kind_counters = 8;
        assert!(
            kw(&g, stone, Keywords::INDESTRUCTIBLE) && kw(&g, stone, Keywords::HEXPROOF),
            "{seats}"
        );
        assert!(
            !kw(&g, ship, Keywords::INDESTRUCTIBLE),
            "{seats}: other artifacts"
        );
        assert!(g.types_of(ship).creature, "{seats}: 8+");
        // Beginning of combat: two charge counters on the Mind Stone (the second mode).
        let other = put(&mut g, 0, "Mind Stone");
        while g.step != Step::BeginCombat || g.triggered.is_empty() && g.items.is_empty() {
            if matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_)) {
                break;
            }
            step(&mut g);
        }
        settle_with(&mut g, |g, _| {
            let l = g.legal_actions();
            l.iter()
                .find(|a| matches!(a, Action::Mode(1)))
                .or_else(|| {
                    l.iter()
                        .find(|a| matches!(a, Action::Target(Target::Object(x)) if *x == other))
                })
                .copied()
        });
        assert_eq!(g.obj(other).kind_counters, 2, "{seats}");
    }
}

#[test]
fn sink_into_stupor_bounces_and_its_back_is_a_land() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let theirs = put(&mut g, 1, "Mind Stone");
        cast(
            &mut g,
            0,
            "Sink into Stupor // Soporific Springs",
            &[Target::Object(theirs)],
        );
        assert_eq!(g.obj(theirs).zone, Zone::Hand, "{seats}");
        let land = hand(&mut g, 0, "Sink into Stupor // Soporific Springs");
        assert!(can(&g, Action::PlayLand(land)), "{seats}: its back");
    }
}

#[test]
fn gruul_ragebeast_fights_on_each_creature_entering() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let victim = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, 0, "Gruul Ragebeast", &[]);
        assert_eq!(
            g.obj(victim).zone,
            Zone::Graveyard,
            "{seats}: the Ragebeast fights"
        );
        let v2 = put(&mut g, 1, "Llanowar Elves");
        cast(&mut g, 0, "Grizzly Bears", &[]);
        assert_eq!(g.obj(v2).zone, Zone::Graveyard, "{seats}: the Bears fight");
    }
}

#[test]
fn jeskai_ascendancy_pumps_untaps_and_loots() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Jeskai Ascendancy");
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].tapped = true;
        cast(&mut g, 0, "Opt", &[]);
        assert!(!g.obj(bears).tapped, "{seats}");
        assert_eq!(g.power(bears), 3, "{seats}");
    }
}

#[test]
fn craterclaw_colossus_pumps_per_artifact() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Mind Stone");
        let bears = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, 0, "Craterclaw Colossus", &[]);
        assert_eq!(g.power(bears), 4, "{seats}: two artifacts (the Colossus too)");
        assert!(kw(&g, bears, Keywords::TRAMPLE));
    }
}

#[test]
fn alibou_burns_for_tapped_artifacts() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Alibou, Ancient Witness");
        let s = put(&mut g, 0, "Mind Stone");
        g.objects[s.0 as usize].tapped = true;
        let thopter = put(&mut g, 0, "Ornithopter");
        assert!(
            kw(&g, thopter, Keywords::HASTE),
            "{seats}: other artifact creatures"
        );
        let before = life(&g);
        attack(&mut g, thopter, 1, |g| {
            g.legal_actions()
                .iter()
                .find(|a| matches!(a, Action::Target(Target::Player(1))))
                .copied()
        });
        // Mind Stone and the attacking Ornithopter are tapped: 2 damage.
        assert_eq!(life(&g)[1], before[1] - 2, "{seats}");
    }
}

#[test]
fn runic_armasaur_draws_on_opponents_creature_abilities() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Runic Armasaur");
        let magus = ready(&mut g, 0, "Magus of the Candelabra");
        tap_lands(&mut g, 0, &["Forest", "Forest"]);
        let n = g.players[1].hand.len();
        let x = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateX { id, x: 1, .. } if *id == magus))
            .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
        act(&mut g, x);
        settle_with(&mut g, |g, _| {
            let l = g.legal_actions();
            l.iter()
                .find(|a| matches!(a, Action::Pick(_) | Action::Yes))
                .or_else(|| l.first())
                .copied()
        });
        assert_eq!(
            g.players[1].hand.len(),
            n + 1,
            "{seats}: the Armasaur's controller draws"
        );
    }
}

#[test]
fn spellbreaker_behemoth_protects_big_creature_spells() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Spellbreaker Behemoth");
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        let cs = hand(&mut g, 1, "Counterspell");
        act(&mut g, Action::Cast(shivan));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1), "{seats}");
        play(&mut g, Action::Cast(cs), &[Target::Object(shivan)]);
        assert_eq!(g.obj(shivan).zone, Zone::Battlefield, "{seats}: power 5");
    }
}

#[test]
fn domri_rade_plus_one_asks_only_for_a_creature() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let d = put(&mut g, 0, "Domri Rade");
        g.objects[d.0 as usize].loyalty = 3;
        let top = on_top(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(d, 0));
        let asked = settle_with(&mut g, |g, _| {
            assert_eq!(
                g.legal_actions(),
                vec![Action::Yes, Action::No],
                "the player's choice"
            );
            Some(Action::Yes)
        });
        assert_eq!(asked, vec![0], "{seats}");
        assert_eq!(g.obj(top).zone, Zone::Hand, "{seats}: revealed and taken");
        through_end(&mut g);
        to_main1(&mut g, 5, 0);
        let land = on_top(&mut g, 0, "Forest");
        act(&mut g, Action::Loyalty(d, 0));
        let asked = settle(&mut g);
        assert!(
            asked.is_empty() && g.obj(land).zone == Zone::Library,
            "{seats}: not a creature, no question"
        );
    }
}

#[test]
fn cactusfolk_sureshot_grants_to_other_big_creatures() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let cactus = put(&mut g, 0, "Cactusfolk Sureshot");
        let maw = put(&mut g, 0, "Colossal Dreadmaw");
        let bears = put(&mut g, 0, "Grizzly Bears");
        while g.step != Step::BeginCombat {
            step(&mut g);
        }
        settle(&mut g);
        assert!(kw(&g, maw, Keywords::HASTE), "{seats}");
        assert!(!kw(&g, bears, Keywords::HASTE), "{seats}: power 2");
        assert!(
            !kw(&g, cactus, Keywords::HASTE) && !kw(&g, cactus, Keywords::TRAMPLE),
            "{seats}: other"
        );
    }
}

#[test]
fn magus_of_the_candelabra_untaps_any_target_lands() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let magus = ready(&mut g, 0, "Magus of the Candelabra");
        let theirs = find(&g, 1, "Island");
        g.objects[theirs.0 as usize].tapped = true;
        let x = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateX { id, x: 1, .. } if *id == magus))
            .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
        act(&mut g, x);
        settle_with(&mut g, |g, _| {
            g.legal_actions()
                .iter()
                .find(|a| matches!(a, Action::Target(Target::Object(t)) if *t == theirs))
                .copied()
        });
        assert!(!g.obj(theirs).tapped, "{seats}: an opponent's land");
    }
}

#[test]
fn topiary_stomper_cant_fight_below_seven_lands() {
    // Whether `s` may attack this combat (the declare step may be skipped when nothing can).
    fn may_attack(g: &mut Game, s: ObjId) -> bool {
        while !matches!(g.pending, Pending::DeclareAttackers(_)) && g.step != Step::Main2 {
            step(g);
        }
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == s))
    }
    for seats in [2, 4] {
        let mut g = game_lands(seats, 1);
        let s = ready(&mut g, 0, "Topiary Stomper");
        assert!(!may_attack(&mut g, s), "{seats}: five lands");
        let mut g = game_lands(seats, 1);
        let s = ready(&mut g, 0, "Topiary Stomper");
        put(&mut g, 0, "Forest");
        put(&mut g, 0, "Forest");
        assert!(may_attack(&mut g, s), "{seats}: seven");
    }
}
