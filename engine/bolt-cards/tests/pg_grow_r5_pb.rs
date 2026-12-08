//! pool-grow round 5 (pb). Scripts in src/scripts/pg_grow_r5_pb.rs, engine in bolt-core game/grow5.rs.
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
            for _ in 0..5 {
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

#[test]
fn every_round_five_card_is_supported_and_grown() {
    let set = set("CMD").unwrap();
    for &name in bolt_cards::scripts::PG_GROW_R5_PB_SCRIPTED {
        let c = cid(name);
        assert!(c >= 4108, "{name} is grown: {c}");
        assert!(set.supported[c], "{name}");
    }
}

#[test]
fn extra_turn_spells() {
    for seats in [2, 4] {
        for name in [
            "Capture of Jingzhou",
            "Nexus of Fate",
            "Temporal Trespass",
            "Alrund's Epiphany",
        ] {
            let mut g = game(seats);
            for _ in 0..8 {
                g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard); // Temporal Trespass's delve
            }
            let c = hand(&mut g, 0, name);
            play(&mut g, Action::Cast(c), &[]);
            match name {
                "Nexus of Fate" => assert_eq!(g.obj(c).zone, Zone::Library, "shuffled in instead"),
                "Temporal Trespass" | "Alrund's Epiphany" => assert_eq!(g.obj(c).zone, Zone::Exile, "{name}"),
                _ => assert_eq!(g.obj(c).zone, Zone::Graveyard),
            }
            if name == "Alrund's Epiphany" {
                assert_eq!(named(&g, 0, "Bird"), 2);
            }
            assert_eq!(
                next_turn_of(&mut g).1,
                0,
                "{seats} seats: {name} gives seat 0 another turn"
            );
        }
    }
}

#[test]
fn city_of_traitors_goes_when_you_play_another_land() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let city = put(&mut g, 0, "City of Traitors");
        let theirs = put(&mut g, 1, "City of Traitors");
        let land = hand(&mut g, 0, "Wastes");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(g.obj(city).zone, Zone::Graveyard, "{seats} seats");
        assert_eq!(
            g.obj(theirs).zone,
            Zone::Battlefield,
            "only its controller's land plays"
        );
        assert_eq!(g.obj(land).zone, Zone::Battlefield);
    }
}

#[test]
fn orims_chant_kicked_stops_spells_and_attacks() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = ready(&mut g, 0, "Grizzly Bears");
        let chant = hand(&mut g, 0, "Orim's Chant");
        play(&mut g, Action::CastKicked(chant), &[player(0)]);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        assert!(
            !g.legal_actions().contains(&Action::Cast(bolt)),
            "{seats} seats: can't cast"
        );
        while !matches!(g.pending, Pending::DeclareAttackers(_)) && g.step != Step::Main2 {
            step(&mut g);
        }
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Attack(bears)) && !legal.contains(&Action::AttackPlayer(bears, 1)),
            "{seats} seats: kicked, nothing attacks"
        );
    }
}

#[test]
fn stubborn_denial_taxes_unless_ferocious() {
    for ferocious in [false, true] {
        let mut g = game(2);
        if ferocious {
            put(&mut g, 1, "Colossal Dreadmaw");
        }
        let div = hand(&mut g, 0, "Divination");
        act(&mut g, Action::Cast(div));
        let denial = hand(&mut g, 1, "Stubborn Denial");
        while g.pending != Pending::Priority(1) {
            step(&mut g);
        }
        act(&mut g, Action::Cast(denial));
        act(&mut g, Action::Target(Target::Object(div)));
        let mut asked = false;
        settle_with(&mut g, |g, _| {
            if kind(g) == "PayOrCountered" {
                asked = true;
                return Some(Action::No);
            }
            None
        });
        assert_eq!(asked, !ferocious, "ferocious: no chance to pay");
        assert_eq!(g.obj(div).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len() > 0, true);
    }
}

#[test]
fn lay_down_arms_counts_plains() {
    for seats in [2, 4] {
        let mut g = game(seats); // five Plains each
        let bears = put(&mut g, 1, "Grizzly Bears");
        let hoof = put(&mut g, 1, "Craterhoof Behemoth");
        let arms = hand(&mut g, 0, "Lay Down Arms");
        act(&mut g, Action::Cast(arms));
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::Target(Target::Object(bears))));
        assert!(
            !legal.contains(&Action::Target(Target::Object(hoof))),
            "mana value 8 > 5 Plains"
        );
        let before = g.players[1].life;
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Exile, "{seats} seats");
        assert_eq!(g.players[1].life, before + 3);
    }
}

#[test]
fn merchant_scroll_finds_a_blue_instant() {
    let mut g = game(2);
    let cs = g.add_card(0, cid("Counterspell"), Zone::Library);
    let scroll = hand(&mut g, 0, "Merchant Scroll");
    act(&mut g, Action::Cast(scroll));
    settle_with(&mut g, |g, _| {
        g.legal_actions()
            .contains(&Action::Pick(cs))
            .then_some(Action::Pick(cs))
    });
    assert_eq!(g.obj(cs).zone, Zone::Hand);
}

#[test]
fn primevals_glorious_rebirth_returns_legendary_permanents() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Thrasios, Triton Hero"); // a legendary creature to cast it
        let lotus = g.add_card(0, cid("Timeless Lotus"), Zone::Graveyard);
        let ghalta = g.add_card(0, cid("Ghalta, Primal Hunger"), Zone::Graveyard);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let rebirth = hand(&mut g, 0, "Primevals' Glorious Rebirth");
        play(&mut g, Action::Cast(rebirth), &[]);
        assert_eq!(g.obj(lotus).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(ghalta).zone, Zone::Battlefield);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    }
    let mut g = game(2);
    let rebirth = hand(&mut g, 0, "Primevals' Glorious Rebirth");
    assert!(!g.legal_actions().contains(&Action::Cast(rebirth)), "CR 205.4e");
}

#[test]
fn resculpt_gives_its_controller_an_elemental() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let stone = put(&mut g, seats - 1, "Mind Stone");
        let r = hand(&mut g, 0, "Resculpt");
        play(&mut g, Action::Cast(r), &[Target::Object(stone)]);
        assert_eq!(g.obj(stone).zone, Zone::Exile);
        let e = find(&g, seats - 1, "Elemental");
        assert_eq!((g.power(e), g.toughness(e)), (4, 4), "{seats} seats");
    }
}

#[test]
fn sarkhan_ultimate_puts_any_number_of_dragons() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let s = put(&mut g, 0, "Sarkhan Unbroken");
        g.objects[s.0 as usize].loyalty = 8;
        let d1 = g.add_card(0, cid("Smaug the Impenetrable"), Zone::Library);
        let d2 = g.add_card(0, cid("Dragonlord Kolaghan"), Zone::Library);
        act(&mut g, Action::Loyalty(s, 2));
        settle_with(&mut g, |g, _| {
            (why(g) == "G5Pick").then(|| {
                let legal = g.legal_actions();
                assert!(legal.contains(&Action::No));
                if legal.contains(&Action::Pick(d1)) {
                    Action::Pick(d1)
                } else {
                    Action::No
                }
            })
        });
        assert_eq!(g.obj(d1).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(d2).zone, Zone::Library, "any number: stopped after one");
    }
}

#[test]
fn serenity_destroys_artifacts_and_enchantments_at_upkeep() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let serenity = put(&mut g, 0, "Serenity");
        let stone = put(&mut g, 1, "Mind Stone");
        let bears = put(&mut g, 1, "Grizzly Bears");
        through_end(&mut g);
        g.start_turn(5, 0);
        settle(&mut g);
        assert_eq!(g.obj(serenity).zone, Zone::Graveyard, "{seats} seats: itself too");
        assert_eq!(g.obj(stone).zone, Zone::Graveyard);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    }
}

#[test]
fn up_the_beanstalk_draws_on_entering_and_big_spells() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let up = hand(&mut g, 0, "Up the Beanstalk");
        let before = g.players[0].hand.len();
        play(&mut g, Action::Cast(up), &[]);
        assert_eq!(g.players[0].hand.len(), before, "cast one, drew one");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let before = g.players[0].hand.len();
        play(&mut g, Action::Cast(bears), &[]);
        play(&mut g, Action::Cast(maw), &[]);
        assert_eq!(
            g.players[0].hand.len(),
            before - 2 + 1,
            "{seats} seats: only mana value 5+"
        );
    }
}

#[test]
fn kiora_draws_for_big_creatures_and_untaps() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let k = put(&mut g, 0, "Kiora, Behemoth Beckoner");
        g.objects[k.0 as usize].loyalty = 7;
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        let before = g.players[0].hand.len();
        play(&mut g, Action::Cast(maw), &[]);
        assert_eq!(g.players[0].hand.len(), before, "{seats} seats: drew for the 6/6");
        let f = find(&g, 0, "Forest");
        g.objects[f.0 as usize].tapped = true;
        play(&mut g, Action::Loyalty(k, 0), &[Target::Object(f)]);
        assert!(!g.obj(f).tapped);
    }
}

#[test]
fn erode_lets_the_controller_fetch_a_basic() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = put(&mut g, 1, "Grizzly Bears");
        g.add_card(1, cid("Forest"), Zone::Library);
        let lands = g.permanents(1).filter(|&x| g.types_of(x).land).count();
        let e = hand(&mut g, 0, "Erode");
        act(&mut g, Action::Cast(e));
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(
            g.permanents(1).filter(|&x| g.types_of(x).land).count(),
            lands + 1,
            "{seats} seats"
        );
    }
}

#[test]
fn klauths_will_breathe_flame_and_both_with_a_commander() {
    let mut g = game(2);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let k = hand(&mut g, 0, "Klauth's Will");
    act(&mut g, Action::CastModal(k, 0));
    settle_with(&mut g, |g, _| {
        (kind(g) == "ChooseCastX").then_some(Action::Amount(2))
    });
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield, "flying: spared");
    let k = hand(&mut g, 0, "Klauth's Will");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(k, 2)),
        "both modes need a commander on the battlefield"
    );
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

#[test]
fn sivitri_taxes_attacks_on_its_controller_in_life() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let s = put(&mut g, 1, "Sivitri, Dragon Master");
        g.objects[s.0 as usize].loyalty = 4;
        to_main1(&mut g, 4, 1);
        play(&mut g, Action::Loyalty(s, 0), &[]);
        through_end(&mut g);
        to_main1(&mut g, 5, 0);
        let bears = ready(&mut g, 0, "Grizzly Bears");
        let before = g.players[0].life;
        attack(&mut g, bears, 1, |_| None);
        assert_eq!(
            g.players[0].life,
            before - 2,
            "{seats} seats: 2 life for the attacker"
        );
        if seats == 4 {
            let mut g2 = g.clone();
            to_main1(&mut g2, 9, 0);
            let before = g2.players[0].life;
            attack(&mut g2, bears, 2, |_| None);
            assert_eq!(g2.players[0].life, before, "no tax on attacks at another player");
        }
    }
}

#[test]
fn smaug_makes_treasures_from_noncombat_damage() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let smaug = put(&mut g, 0, "Smaug the Impenetrable");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(smaug)]);
        assert_eq!(named(&g, 0, "Treasure"), 3, "{seats} seats");
    }
}

#[test]
fn steely_resolve_gives_the_chosen_type_shroud_on_both_sides() {
    let mut g = game(2);
    let r = put(&mut g, 0, "Steely Resolve");
    g.objects[r.0 as usize].chosen_type = Some("Bear".into());
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let dragon = put(&mut g, 1, "Shivan Dragon");
    assert!(has(&g, mine, Keywords::SHROUD) && has(&g, theirs, Keywords::SHROUD));
    assert!(!has(&g, dragon, Keywords::SHROUD));
}

#[test]
fn kyodai_keeps_another_permanent_indestructible_while_you_control_it() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let stone = put(&mut g, 0, "Mind Stone");
        let k = hand(&mut g, 0, "Kyodai, Soul of Kamigawa");
        act(&mut g, Action::Cast(k));
        settle_with(&mut g, |g, _| {
            g.legal_actions()
                .contains(&Action::Target(Target::Object(stone)))
                .then_some(Action::Target(Target::Object(stone)))
        });
        assert!(has(&g, stone, Keywords::INDESTRUCTIBLE), "{seats} seats");
        assert!(!has(&g, k, Keywords::INDESTRUCTIBLE), "another permanent");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(k)]);
        assert_eq!(g.obj(k).zone, Zone::Graveyard);
        assert!(!has(&g, stone, Keywords::INDESTRUCTIBLE), "gone with Kyodai");
    }
}

#[test]
fn imoti_gives_big_spells_cascade() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Imoti, Celebrant of Bounty");
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        let small = hand(&mut g, 0, "Colossal Dreadmaw");
        play(&mut g, Action::Cast(small), &[]);
        assert_eq!(g.obj(bears).zone, Zone::Library, "mana value 6 or greater only");
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        act(&mut g, Action::Cast(shivan));
        for _ in 0..50 {
            if g.legal_actions().contains(&Action::Cast(bears)) {
                act(&mut g, Action::Cast(bears));
                break;
            }
            step(&mut g);
        }
        settle(&mut g);
        assert_eq!(
            g.obj(bears).zone,
            Zone::Battlefield,
            "{seats} seats: cascaded into"
        );
    }
}

#[test]
fn kolaghan_punishes_a_repeat_creature() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, seats - 1, "Dragonlord Kolaghan");
        let mine = put(&mut g, 0, "Dragonlord Kolaghan");
        let other = put(&mut g, 0, "Grizzly Bears");
        assert!(
            has(&g, other, Keywords::HASTE) && has(&g, mine, Keywords::HASTE),
            "its own is printed"
        );
        g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let before = g.players[0].life;
        let bears = hand(&mut g, 0, "Grizzly Bears");
        play(&mut g, Action::Cast(bears), &[]);
        assert_eq!(
            g.players[0].life,
            before - 10,
            "{seats} seats: once, from the opponent's"
        );
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        play(&mut g, Action::Cast(shivan), &[]);
        assert_eq!(
            g.players[0].life,
            before - 10,
            "no Shivan Dragon in the graveyard"
        );
    }
}

#[test]
fn horizon_of_progress_costs_life_and_puts_lands() {
    let mut g = game(2);
    let h = put(&mut g, 0, "Horizon of Progress");
    let before = g.players[0].life;
    play(&mut g, Action::Activate(h, 4), &[]);
    assert_eq!(g.players[0].life, before - 1);
    let mut g = game(2);
    let h = put(&mut g, 0, "Horizon of Progress");
    let wastes = hand(&mut g, 0, "Wastes");
    act(&mut g, Action::Activate(h, 6));
    settle_with(&mut g, |g, _| {
        g.legal_actions()
            .contains(&Action::Pick(wastes))
            .then_some(Action::Pick(wastes))
    });
    assert_eq!(g.obj(wastes).zone, Zone::Battlefield);
    assert!(g.obj(wastes).tapped);
}

#[test]
fn majestic_genesis_reveals_the_commanders_mana_value() {
    for seats in [2, 4] {
        let mut g = game(seats); // Bello: mana value 3, in the command zone
        let deep = on_top(&mut g, 0, "Shivan Dragon");
        let bolt = on_top(&mut g, 0, "Lightning Bolt");
        let stone = on_top(&mut g, 0, "Mind Stone");
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        let m = hand(&mut g, 0, "Majestic Genesis");
        act(&mut g, Action::Cast(m));
        settle_with(&mut g, |g, _| {
            let legal = g.legal_actions();
            assert!(!legal.contains(&Action::Pick(deep)), "only the top three");
            assert!(!legal.contains(&Action::Pick(bolt)), "permanent cards only");
            [bears, stone]
                .into_iter()
                .map(Action::Pick)
                .find(|a| legal.contains(a))
        });
        assert_eq!(
            (g.obj(bears).zone, g.obj(stone).zone),
            (Zone::Battlefield, Zone::Battlefield),
            "{seats} seats"
        );
        assert_eq!(g.players[0].library[0], bolt, "the rest on the bottom");
        assert_eq!(g.obj(deep).zone, Zone::Library);
    }
}

#[test]
fn angelic_skirmisher_grants_the_chosen_keyword_each_combat() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Angelic Skirmisher");
        let bears = ready(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        while !matches!(g.pending, Pending::Decide(_)) {
            step(&mut g);
        }
        assert_eq!(g.step, Step::BeginCombat);
        assert_eq!(
            g.legal_actions(),
            vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)]
        );
        act(&mut g, Action::Mode(2));
        settle(&mut g);
        assert!(has(&g, bears, Keywords::LIFELINK), "{seats} seats");
        assert!(!has(&g, bears, Keywords::FIRST_STRIKE) && !has(&g, theirs, Keywords::LIFELINK));
    }
}

#[test]
fn battle_angels_compare_the_damaged_player_with_everyone() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let angels = ready(&mut g, 0, "Battle Angels of Tyr");
        for _ in 0..10 {
            hand(&mut g, 1, "Plains");
        }
        put(&mut g, 1, "Wastes");
        g.players[1].life = 80;
        let (h, life) = (g.players[0].hand.len(), g.players[0].life);
        attack(&mut g, angels, 1, |_| None);
        assert_eq!(g.players[0].hand.len(), h + 1, "{seats} seats: most cards");
        assert_eq!(named(&g, 0, "Treasure"), 1, "most lands");
        assert_eq!(g.players[0].life, life + 3, "most life, even after the damage");
    }
    let mut g = game(2);
    let angels = ready(&mut g, 0, "Battle Angels of Tyr");
    let (h, life) = (g.players[0].hand.len(), g.players[0].life);
    attack(&mut g, angels, 1, |_| None);
    assert_eq!(
        (
            g.players[0].hand.len(),
            named(&g, 0, "Treasure"),
            g.players[0].life
        ),
        (h, 0, life),
        "ties: nothing"
    );
}

#[test]
fn dragon_arch_puts_a_multicolored_creature() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let arch = put(&mut g, 0, "Dragon Arch");
        let niv = hand(&mut g, 0, "Niv-Mizzet, Parun");
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        act(&mut g, Action::Activate(arch, 0));
        settle_with(&mut g, |g, _| {
            (why(g) == "G5Pick").then(|| {
                assert!(!g.legal_actions().contains(&Action::Pick(shivan)), "monocolored");
                Action::Pick(niv)
            })
        });
        assert_eq!(g.obj(niv).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(shivan).zone, Zone::Hand);
    }
}

#[test]
fn gandalf_chooses_each_mode_once() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let gandalf = put(&mut g, 0, "Gandalf the Grey");
        let cast = |g: &mut Game| -> Vec<Action> {
            let bears = put(g, 0, "Grizzly Bears");
            let bolt = hand(g, 0, "Lightning Bolt");
            act(g, Action::Cast(bolt));
            act(g, Action::Target(Target::Object(bears)));
            let mut offered = Vec::new();
            settle_with(g, |g, _| {
                let legal = g.legal_actions();
                if legal.iter().any(|a| matches!(a, Action::Mode(_))) && offered.is_empty() {
                    offered = legal.clone();
                    return Some(if legal.contains(&Action::Mode(1)) {
                        Action::Mode(1)
                    } else {
                        Action::Mode(3)
                    });
                }
                None
            });
            offered
        };
        let was: Vec<i32> = life(&g);
        assert_eq!(cast(&mut g).len(), 4);
        assert!(
            life(&g).iter().zip(&was).skip(1).all(|(a, b)| *a == b - 3),
            "{seats} seats: 3 to each opponent"
        );
        let second = cast(&mut g);
        assert!(!second.contains(&Action::Mode(1)) && second.contains(&Action::Mode(3)));
        assert_eq!(g.obj(gandalf).zone, Zone::Library, "on top");
        assert_eq!(*g.players[0].library.last().unwrap(), gandalf);
    }
}

#[test]
fn aetherspouts_lets_owners_choose_top_or_bottom() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let a = ready(&mut g, 0, "Grizzly Bears");
        let b = ready(&mut g, 0, "Shivan Dragon");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        let multi = g.multi_combat;
        for x in [a, b] {
            act(
                &mut g,
                if multi {
                    Action::AttackPlayer(x, 1)
                } else {
                    Action::Attack(x)
                },
            );
        }
        act(&mut g, Action::FinishAttacks);
        priority_to(&mut g, 0);
        let spouts = hand(&mut g, 0, "Aetherspouts");
        act(&mut g, Action::Cast(spouts));
        let mut n = 0;
        settle_with(&mut g, |g, _| {
            (why(g) == "G5Pick").then(|| {
                n += 1;
                if n == 1 {
                    Action::Yes
                } else {
                    Action::No
                }
            })
        });
        assert_eq!(n, 2, "{seats} seats: one question each");
        let lib = &g.players[0].library;
        assert_eq!((*lib.last().unwrap(), lib[0]), (a, b));
    }
}

#[test]
fn show_and_tell_lets_each_player_put_one() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let hoof = hand(&mut g, 0, "Craterhoof Behemoth");
        let stone = hand(&mut g, 1, "Mind Stone");
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        let st = hand(&mut g, 0, "Show and Tell");
        act(&mut g, Action::Cast(st));
        let asked = settle_with(&mut g, |g, p| {
            (why(g) == "G5Pick").then(|| {
                let legal = g.legal_actions();
                assert!(!legal.contains(&Action::Pick(bolt)));
                match p {
                    0 => Action::Pick(hoof),
                    1 => Action::Pick(stone),
                    _ => Action::No,
                }
            })
        });
        assert_eq!(
            (g.obj(hoof).zone, g.obj(stone).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
        assert_eq!(g.obj(stone).controller, 1);
        let mut order = asked.clone();
        order.dedup();
        assert_eq!(order, (0..seats).collect::<Vec<_>>(), "{seats} seats: APNAP");
    }
}

#[test]
fn intuition_lets_the_opponent_choose() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let cards =
            ["Shivan Dragon", "Mind Stone", "Grizzly Bears"].map(|n| g.add_card(0, cid(n), Zone::Library));
        let i = hand(&mut g, 0, "Intuition");
        let them = seats - 1;
        act(&mut g, Action::Cast(i));
        act(&mut g, Action::Target(player(them)));
        let asked = settle_with(&mut g, |g, p| {
            (why(g) == "G5Pick").then(|| {
                let legal = g.legal_actions();
                if p == 0 {
                    *cards
                        .iter()
                        .map(|&c| Action::Pick(c))
                        .find(|a| legal.contains(a))
                        .as_ref()
                        .unwrap()
                } else {
                    assert_eq!(legal.len(), 3, "one of the three, no passing");
                    Action::Pick(cards[1])
                }
            })
        });
        assert!(
            asked.contains(&them),
            "{seats} seats: the target opponent chooses"
        );
        assert_eq!(g.obj(cards[1]).zone, Zone::Hand);
        assert_eq!(
            (g.obj(cards[0]).zone, g.obj(cards[2]).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

#[test]
fn sylvia_gives_your_dragons_double_strike() {
    let mut g = game(2);
    put(&mut g, 0, "Sylvia Brightspear");
    let (mine, theirs) = (put(&mut g, 0, "Shivan Dragon"), put(&mut g, 1, "Shivan Dragon"));
    assert!(has(&g, mine, Keywords::DOUBLE_STRIKE) && !has(&g, theirs, Keywords::DOUBLE_STRIKE));
}

#[test]
fn zurgo_and_ojutai_digs_and_may_return_a_dragon() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let fresh = put(&mut g, 0, "Zurgo and Ojutai");
        g.objects[fresh.0 as usize].since_turn = g.turn;
        assert!(has(&g, fresh, Keywords::HEXPROOF), "entered this turn");
        let zo = ready(&mut g, 0, "Zurgo and Ojutai");
        assert!(!has(&g, zo, Keywords::HEXPROOF));
        let shivan = ready(&mut g, 0, "Shivan Dragon");
        let top = on_top(&mut g, 0, "Mind Stone");
        let mut bounced = false;
        attack(&mut g, shivan, 1, |g| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Pick(top)) {
                return Some(Action::Pick(top));
            }
            if why(g) == "G5Pick" && legal.contains(&Action::Pick(shivan)) {
                bounced = true;
                return Some(Action::Pick(shivan));
            }
            None
        });
        assert!(bounced, "{seats} seats");
        assert_eq!((g.obj(top).zone, g.obj(shivan).zone), (Zone::Hand, Zone::Hand));
    }
}

#[test]
fn angels_grace_keeps_you_at_one_and_in_the_game() {
    for seats in [2, 4] {
        let mut g = game(seats);
        g.players[0].life = 3;
        let grace = hand(&mut g, 0, "Angel's Grace");
        play(&mut g, Action::Cast(grace), &[]);
        for _ in 0..2 {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            play(&mut g, Action::Cast(bolt), &[player(0)]);
            assert_eq!(g.players[0].life, 1, "{seats} seats: reduced to 1 instead");
        }
        g.players[0].life = 0;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[player(1)]);
        assert!(!g.players[0].lost, "can't lose this turn");
        let mut g = game(seats);
        g.players[0].life = 3;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[player(0)]);
        assert_eq!(g.players[0].life, 0, "without it");
    }
}

#[test]
fn flare_of_fortitude_locks_life_and_protects_permanents() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let knight = put(&mut g, 0, "Savannah Lions"); // nontoken white
        let bears = put(&mut g, 0, "Grizzly Bears");
        let flare = hand(&mut g, 0, "Flare of Fortitude");
        act(&mut g, Action::CastWith(flare, knight));
        settle(&mut g);
        assert_eq!(
            g.obj(knight).zone,
            Zone::Graveyard,
            "{seats} seats: the alternative cost"
        );
        assert!(has(&g, bears, Keywords::HEXPROOF) && has(&g, bears, Keywords::INDESTRUCTIBLE));
        let before = g.players[0].life;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[player(0)]);
        assert_eq!(g.players[0].life, before, "life can't change");
    }
}

#[test]
fn archangel_of_strife_war_and_peace() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears: Vec<ObjId> = (0..seats).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        let angel = hand(&mut g, 0, "Archangel of Strife");
        act(&mut g, Action::Cast(angel));
        let asked = settle_with(&mut g, |g, p| {
            (why(g) == "G5Pick").then(|| if p % 2 == 0 { Action::Yes } else { Action::No })
        });
        assert_eq!(
            asked,
            (0..seats).collect::<Vec<_>>(),
            "{seats} seats: each player, APNAP"
        );
        for (q, &b) in bears.iter().enumerate() {
            let want = if q % 2 == 0 { (5, 2) } else { (2, 5) };
            assert_eq!((g.power(b), g.toughness(b)), want, "seat {q}");
        }
        assert_eq!((g.power(angel), g.toughness(angel)), (9, 6), "its own too");
    }
}

#[test]
fn patriarchs_bidding_returns_every_chosen_type_for_everyone() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let my_bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let my_dragon = g.add_card(0, cid("Shivan Dragon"), Zone::Graveyard);
        let their_dragon = g.add_card(1, cid("Shivan Dragon"), Zone::Graveyard);
        let their_bears = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
        let pb = hand(&mut g, 0, "Patriarch's Bidding");
        act(&mut g, Action::Cast(pb));
        settle_with(&mut g, |g, p| {
            (why(g) == "G5Pick").then(|| {
                let options = &g.lppb.g5.pick.as_ref().unwrap().options;
                let want = if p == 0 { "Bear" } else { "Dragon" };
                let i = options.iter().position(|t| t == want).unwrap_or(0);
                Action::Mode(i as u8)
            })
        });
        for c in [my_bears, my_dragon, their_dragon, their_bears] {
            assert_eq!(g.obj(c).zone, Zone::Battlefield, "{seats} seats");
        }
        assert_eq!(g.obj(their_bears).controller, 1);
    }
}

#[test]
fn crucible_and_desolation_mana_only_for_dragons() {
    let mut g = game(2);
    let cr = put(&mut g, 0, "Crucible of the Spirit Dragon");
    g.objects[cr.0 as usize].kind_counters = 3;
    tap_lands(&mut g, 0, &["Mountain", "Mountain", "Mountain", "Mountain"]);
    g.objects[cr.0 as usize].tapped = false;
    let shivan = hand(&mut g, 0, "Shivan Dragon");
    let maw = hand(&mut g, 0, "Colossal Dreadmaw");
    assert!(!can(&g, Action::Cast(shivan)));
    play(&mut g, Action::Activate(cr, 2), &[]); // X = 2
    assert_eq!(g.obj(cr).kind_counters, 1);
    assert!(can(&g, Action::Cast(shivan)), "Dragon spell");
    assert!(!can(&g, Action::Cast(maw)), "not for other spells");
    play(&mut g, Action::Cast(shivan), &[]);
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield);

    for seats in [2, 4] {
        let mut g = game(seats);
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let dragon = put(&mut g, 1, "Shivan Dragon");
        let d = hand(&mut g, 0, "Desolation of Smaug");
        tap_lands(&mut g, 0, &["Mountain", "Mountain", "Mountain", "Mountain"]);
        play(&mut g, Action::Cast(d), &[]);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "{seats} seats");
        assert_eq!(g.obj(dragon).zone, Zone::Battlefield, "Dragons spared");
        let hellkite = hand(&mut g, 0, "Magmatic Hellkite");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(bears)), "only Dragon spells");
        play(&mut g, Action::Cast(hellkite), &[]);
        assert_eq!(g.obj(hellkite).zone, Zone::Battlefield, "four mana, any colors");
    }
}

#[test]
fn helga_draws_for_big_creatures_and_makes_big_creature_mana() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let helga = put(&mut g, 0, "Helga, Skittish Seer");
        let (h, life) = (g.players[0].hand.len(), g.players[0].life);
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        play(&mut g, Action::Cast(shivan), &[]);
        assert_eq!(g.players[0].hand.len(), h + 1, "{seats} seats");
        assert_eq!((g.players[0].life, g.power(helga)), (life + 1, 2));
        let bears = hand(&mut g, 0, "Grizzly Bears");
        play(&mut g, Action::Cast(bears), &[]);
        assert_eq!(g.players[0].hand.len(), h + 1, "mana value 2: no trigger");
        tap_lands(&mut g, 0, &["Forest", "Forest"]);
        play(&mut g, Action::Activate(helga, 4), &[]); // {G}{G}
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        let _ = bears;
        assert!(!can(&g, Action::Cast(maw)), "six needed, four there");
        tap_lands(&mut g, 0, &[]);
        assert!(!can(&g, Action::Cast(bears)), "not for a small creature");
    }
}

#[test]
fn leyline_of_the_guildpact_colors_and_land_types() {
    let mut g = game(2);
    put(&mut g, 0, "Leyline of the Guildpact");
    let (mine, theirs) = (put(&mut g, 0, "Mind Stone"), put(&mut g, 1, "Mind Stone"));
    let wastes = put(&mut g, 0, "Wastes");
    assert_eq!(g.colors_of(mine), [true; 5]);
    assert_eq!(g.colors_of(theirs), [false; 5]);
    assert_eq!(g.colors_of(wastes), [false; 5], "lands aren't");
    assert!(g.has_subtype(wastes, "Island") && g.has_subtype(wastes, "Forest"));
}

#[test]
fn lorehold_grants_miracle_and_rummages_on_their_upkeep() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Lorehold, the Historian");
        through_end(&mut g);
        let bolt = on_top(&mut g, 0, "Lightning Bolt");
        let target = seats - 1;
        let before = g.players[target].life;
        g.start_turn(4 + seats as u32, 0);
        let mut revealed = false;
        let mut cast = false;
        for _ in 0..400 {
            if g.step == Step::Main1 && g.items.is_empty() {
                break;
            }
            let legal = g.legal_actions();
            if kind(&g) == "LpNsMiracleReveal" {
                revealed = true;
                act(&mut g, Action::Yes);
            } else if legal.contains(&Action::CastAlternative(bolt)) {
                cast = true;
                let lands = untapped_lands(&g, 0);
                act(&mut g, Action::CastAlternative(bolt));
                act(&mut g, Action::Target(player(target)));
                assert_eq!(untapped_lands(&g, 0), lands - 2, "miracle {{2}}");
            } else {
                step(&mut g);
            }
        }
        assert!(revealed && cast, "{seats} seats");
        assert_eq!(g.players[target].life, before - 3);
    }
    let mut g = game(2);
    put(&mut g, 0, "Lorehold, the Historian");
    through_end(&mut g);
    g.start_turn(4, 1);
    let mut rummaged = false;
    while g.step != Step::Main1 {
        if matches!(g.pending, Pending::Decide(0)) {
            rummaged = true;
        }
        step(&mut g);
    }
    assert!(rummaged, "asked on the opponent's upkeep");
}

#[test]
fn tannuk_grants_warp_to_artifacts_and_red_creatures() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Tannuk, Steadfast Second");
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        assert!(
            can(&g, Action::CastAlternative(shivan)),
            "{seats} seats: red creature"
        );
        assert!(!can(&g, Action::CastAlternative(bears)), "green");
        tap_lands(&mut g, 0, &["Mountain", "Mountain", "Mountain"]);
        play(&mut g, Action::CastAlternative(shivan), &[]);
        assert_eq!(g.obj(shivan).zone, Zone::Battlefield, "for {{2}}{{R}}");
        assert!(g.keywords(shivan).has(Keywords::HASTE));
        through_end(&mut g);
        assert_eq!(g.obj(shivan).zone, Zone::Exile, "warped: exiled at the end step");
        assert!(g.obj(shivan).playable.is_some_and(|e| e.0 == 0));
    }
}

#[test]
fn leyline_of_mutation_wubrg_for_any_spell() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Leyline of Mutation");
        let hoof = hand(&mut g, 0, "Craterhoof Behemoth");
        tap_lands(&mut g, 0, &["Plains", "Island", "Swamp", "Mountain", "Forest"]);
        assert!(!can(&g, Action::Cast(hoof)));
        assert!(can(&g, Action::CastAlternative(hoof)), "{seats} seats");
        let life = g.players[0].life;
        play(&mut g, Action::CastAlternative(hoof), &[]);
        assert_eq!(g.obj(hoof).zone, Zone::Battlefield);
        assert_eq!(g.players[0].life, life, "no life paid");
        assert_eq!(untapped_lands(&g, 0), 0);
    }
}

#[test]
fn lightstall_inquisitor_exiles_a_card_each_opponent_may_play() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = hand(&mut g, 1, "Grizzly Bears");
        let wastes = hand(&mut g, seats - 1, "Wastes");
        let inq = hand(&mut g, 0, "Lightstall Inquisitor");
        act(&mut g, Action::Cast(inq));
        let asked = settle_with(&mut g, |g, p| {
            (why(g) == "G5Pick").then(|| {
                assert!(!g.legal_actions().contains(&Action::No), "must exile one");
                match p {
                    1 => Action::Pick(bears),
                    q if q == seats - 1 => Action::Pick(wastes),
                    _ => g.legal_actions()[0],
                }
            })
        });
        assert!(!asked.contains(&0), "{seats} seats: opponents only");
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        let want = if seats == 4 { Zone::Exile } else { Zone::Hand };
        assert_eq!(g.obj(wastes).zone, want, "one card each");
        through_end(&mut g);
        to_main1(&mut g, 4, 1);
        tap_lands(&mut g, 1, &["Forest", "Forest"]);
        assert!(!can(&g, Action::Cast(bears)), "{{1}} more: three needed");
        let x = g
            .permanents(1)
            .find(|&x| g.types_of(x).land && g.obj(x).tapped)
            .unwrap();
        g.objects[x.0 as usize].tapped = false;
        assert!(
            can(&g, Action::Cast(bears)),
            "playable from exile for {{1}}{{G}} and {{1}}"
        );
        if seats == 4 {
            through_end(&mut g);
            to_main1(&mut g, 7, 3);
            act(&mut g, Action::PlayLand(wastes));
            settle(&mut g);
            assert_eq!(g.obj(wastes).zone, Zone::Battlefield);
            assert!(g.obj(wastes).tapped, "enters tapped");
        }
    }
}
