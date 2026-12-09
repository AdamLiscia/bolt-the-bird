//! Mac lane PB: the missing cards of DonSpider's The Lich King (NL 138) and Spr3adsh33t's Wheel of
//! Snakes (NL 82), at a 4-seat Commander table (the cards about players or opponents) and two
//! seats where it matters. Engine pieces in game/lp_pb.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

// Parked (see the commit messages): Crawlspace, Diminishing Returns, Keranos, God of Storms;
// Mogis, God of Slaughter; Ojer Axonil, Deepest Might // Temple of Power; Sycorax Commander;
// Whispering Madness; Collective Defiance; Game Plan; Khorvath's Fury; Minds Aglow; Wheel of
// Misfortune.

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

#[test]
fn every_lane_lp_pb_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_PB_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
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

// ---- wheels ----

#[test]
fn windfall_and_jaces_archivist_draw_the_greatest_number_discarded() {
    let mut g = game4();
    for _ in 0..4 {
        hand(&mut g, 2, "Plains");
    }
    let wf = hand(&mut g, 0, "Windfall");
    let before = hands(&g);
    play(&mut g, Action::Cast(wf), &[]);
    let greatest = (0..4).map(|q| before[q] - usize::from(q == 0)).max().unwrap();
    for q in 0..4 {
        assert_eq!(g.players[q].hand.len(), greatest, "seat {q}");
    }
    let arch = ready(&mut g, 0, "Jace's Archivist");
    hand(&mut g, 3, "Plains");
    let n = g.players[3].hand.len();
    play(&mut g, Action::Activate(arch, 0), &[]);
    assert!(hands(&g).iter().all(|&h| h == n));
}

#[test]
fn magus_and_reforge_wheel_every_player_to_seven() {
    let mut g = game4();
    let magus = ready(&mut g, 0, "Magus of the Wheel");
    play(&mut g, Action::Activate(magus, 0), &[]);
    assert_eq!(g.obj(magus).zone, Zone::Graveyard);
    assert!(hands(&g).iter().all(|&h| h == 7));
    let rf = hand(&mut g, 0, "Reforge the Soul");
    hand(&mut g, 2, "Plains");
    play(&mut g, Action::Cast(rf), &[]);
    assert!(hands(&g).iter().all(|&h| h == 7));
}

#[test]
fn reforge_the_soul_miracle_offers_the_reveal() {
    let mut g = game4();
    let rf = g.add_card(0, cid("Reforge the Soul"), Zone::Library); // the top
    g.start_turn(7, 0);
    let mut offered = false;
    while g.step != Step::Main1
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_))
    {
        if let (Pending::Decide(0), Some(Decision::LpNsMiracleReveal { card })) = (&g.pending, &g.decision) {
            assert_eq!(*card, rf);
            offered = true;
            act(&mut g, Action::No);
        } else {
            step(&mut g);
        }
    }
    assert!(offered);
}

#[test]
fn megrim_and_waste_not_punish_each_opponent_that_discards() {
    let mut g = game4();
    put(&mut g, 0, "Megrim");
    put(&mut g, 0, "Waste Not");
    g.players[2].hand.clear();
    hand(&mut g, 2, "Grizzly Bears");
    hand(&mut g, 2, "Forest");
    hand(&mut g, 2, "Lightning Bolt");
    let mine = g.players[0].hand.len();
    let before = life(&g);
    let magus = ready(&mut g, 0, "Magus of the Wheel");
    let pool_before = g.players[0].pool.len();
    act(&mut g, Action::Activate(magus, 0));
    settle(&mut g);
    assert_eq!(
        g.players[2].life,
        before[2] - 2 * 3,
        "Megrim: 2 per card seat 2 discarded"
    );
    let seat1_discarded = 7; // the opening hand
    assert_eq!(g.players[1].life, before[1] - 2 * seat1_discarded);
    assert_eq!(g.players[0].life, before[0], "not for your own discards");
    // Waste Not: a Zombie per creature card, a card per noncreature nonland card.
    assert_eq!(named(&g, 0, "Zombie"), 1);
    assert_eq!(g.players[0].hand.len(), 7 + 1, "seven, then a card for the Bolt");
    assert!(
        g.players[0].pool.len() >= pool_before + 2,
        "{{B}}{{B}} for the Forest"
    );
    let _ = mine;
}

// ---- draw punishers ----

#[test]
fn nekusar_and_kami_give_each_player_an_extra_draw_and_ping_opponents() {
    let mut g = game4();
    put(&mut g, 0, "Nekusar, the Mindrazer");
    put(&mut g, 0, "Kami of the Crescent Moon");
    let (before, h) = (life(&g), hands(&g));
    to_main1(&mut g, 4, 2);
    assert_eq!(g.players[2].hand.len(), h[2] + 3, "1 + Nekusar + Kami");
    assert_eq!(g.players[2].life, before[2] - 3);
    assert_eq!(g.players[3].life, before[3]);
    to_main1(&mut g, 5, 0);
    assert_eq!(g.players[0].life, before[0], "your own draws don't hurt you");
}

#[test]
fn spiteful_visions_hurts_every_drawing_player() {
    let mut g = game4();
    put(&mut g, 1, "Spiteful Visions");
    let before = life(&g);
    to_main1(&mut g, 4, 2);
    assert_eq!(g.players[2].life, before[2] - 2);
    to_main1(&mut g, 5, 1);
    assert_eq!(g.players[1].life, before[1] - 2, "its controller too");
    assert_eq!(g.players[3].life, before[3]);
}

#[test]
fn phyrexian_tyranny_asks_each_drawing_player_to_pay() {
    let mut g = game4();
    put(&mut g, 0, "Phyrexian Tyranny");
    let bell = put(&mut g, 0, "Temple Bell");
    let before = life(&g);
    act(&mut g, Action::Activate(bell, 0));
    let asked = settle_with(&mut g, |g, p| {
        matches!(g.decision, Some(Decision::PayToStop { .. })).then_some(if p == 3 {
            Action::Yes
        } else {
            Action::No
        })
    });
    let mut seats = asked.clone();
    seats.sort();
    assert_eq!(seats, vec![0, 1, 2, 3], "each player who drew: {asked:?}");
    for q in 0..3 {
        assert_eq!(g.players[q].life, before[q] - 2, "seat {q}");
    }
    assert_eq!(g.players[3].life, before[3], "seat 3 paid");
}

#[test]
fn kederekt_parasite_needs_a_red_permanent_and_hits_the_drawing_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Kederekt Parasite");
    let bell = put(&mut g, 0, "Temple Bell");
    let before = life(&g);
    play(&mut g, Action::Activate(bell, 0), &[]);
    assert_eq!(life(&g), before, "no red permanent: no trigger");
    put(&mut g, 0, "Magus of the Wheel");
    let bell2 = put(&mut g, 0, "Temple Bell");
    act(&mut g, Action::Activate(bell2, 0));
    let asked = settle_with(&mut g, |g, p| {
        matches!(g.decision, Some(Decision::May)).then_some(if p == 0 { Action::Yes } else { Action::No })
    });
    assert_eq!(asked, vec![0, 0, 0]);
    for q in 1..4 {
        assert_eq!(g.players[q].life, before[q] - 1, "seat {q}");
    }
}

#[test]
fn niv_mizzet_pings_any_target_per_draw() {
    let mut g = game4();
    let niv = ready(&mut g, 0, "Niv-Mizzet, the Firemind");
    let before = life(&g);
    act(&mut g, Action::Activate(niv, 0));
    settle_with(&mut g, |_, _| Some(Action::Target(player(3))));
    assert_eq!(g.players[3].life, before[3] - 1);
}

#[test]
fn the_locust_god_makes_hasty_insects_and_comes_back() {
    let mut g = game4();
    let god = put(&mut g, 0, "The Locust God");
    let m = put(&mut g, 0, "Mikokoro, Center of the Sea");
    play(&mut g, Action::Activate(m, 0), &[]);
    let insects: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Insect")
        .collect();
    assert_eq!(insects.len(), 1);
    let k = g.keywords(insects[0]);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::HASTE));
    assert_eq!(g.colors_of(insects[0]), [false, true, false, true, false]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    g.objects[god.0 as usize].damage = 3;
    play(&mut g, Action::Cast(bolt), &[obj(god)]);
    assert_eq!(g.obj(god).zone, Zone::Graveyard);
    while g.step != Step::Cleanup {
        step(&mut g);
    }
    assert_eq!(g.obj(god).zone, Zone::Hand);
}

#[test]
fn iron_maiden_hits_each_opponent_on_their_upkeep() {
    let mut g = game4();
    put(&mut g, 0, "Iron Maiden");
    for _ in 0..3 {
        hand(&mut g, 2, "Plains");
    }
    let before = life(&g);
    let n = g.players[2].hand.len() as i32;
    to_main1(&mut g, 4, 2);
    assert_eq!(g.players[2].life, before[2] - (n - 4));
    to_main1(&mut g, 5, 0);
    assert_eq!(g.players[0].life, before[0], "not on your own upkeep");
}

#[test]
fn molten_psyche_shuffles_and_burns_each_opponent_with_metalcraft() {
    let mut g = game4();
    for _ in 0..3 {
        put(&mut g, 0, "Sol Ring");
    }
    let m = put(&mut g, 0, "Mikokoro, Center of the Sea");
    let bell = put(&mut g, 0, "Temple Bell");
    play(&mut g, Action::Activate(m, 0), &[]);
    play(&mut g, Action::Activate(bell, 0), &[]);
    let mp = hand(&mut g, 0, "Molten Psyche");
    let (before, h) = (life(&g), hands(&g));
    play(&mut g, Action::Cast(mp), &[]);
    for q in 1..4 {
        assert_eq!(g.players[q].hand.len(), h[q], "seat {q}: that many");
        // 2 drawn before, then 9 from Molten Psyche: 11 this turn.
        assert_eq!(g.players[q].life, before[q] - (2 + h[q] as i32), "seat {q}");
    }
}

#[test]
fn nightscape_familiar_discounts_blue_and_red_spells() {
    let mut g = game4();
    put(&mut g, 0, "Nightscape Familiar");
    let magus = hand(&mut g, 0, "Magus of the Wheel");
    let before = untapped_lands(&g, 0);
    play(&mut g, Action::Cast(magus), &[]);
    assert_eq!(before - untapped_lands(&g, 0), 2, "{{2}}{{R}} for {{1}}{{R}}");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let before = untapped_lands(&g, 0);
    play(&mut g, Action::Cast(bears), &[]);
    assert_eq!(before - untapped_lands(&g, 0), 2, "green: full price");
}

#[test]
fn phyresis_gives_infect() {
    let mut g = game4();
    let bear = ready(&mut g, 0, "Grizzly Bears");
    let ph = hand(&mut g, 0, "Phyresis");
    play(&mut g, Action::Cast(ph), &[obj(bear)]);
    let before = g.players[2].life;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.players[2].poison, 2);
    assert_eq!(g.players[2].life, before);
}

#[test]
fn reality_shift_its_controller_manifests() {
    let mut g = game4();
    let bear = put(&mut g, 3, "Grizzly Bears");
    let rs = hand(&mut g, 0, "Reality Shift");
    let n = g.creatures(3).count();
    play(&mut g, Action::Cast(rs), &[obj(bear)]);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.creatures(3).count(), n, "a face-down 2/2 for seat 3");
    let m = g.creatures(3).find(|&c| g.obj(c).face_down).expect("manifested");
    assert_eq!((g.power(m), g.toughness(m)), (2, 2));
}

#[test]
fn nicol_bolas_destroys_steals_and_ruins_one_player() {
    let mut g = game4();
    let nb = hand(&mut g, 0, "Nicol Bolas, Planeswalker");
    play(&mut g, Action::Cast(nb), &[]);
    let ring = put(&mut g, 2, "Sol Ring");
    play(&mut g, Action::Loyalty(nb, 0), &[obj(ring)]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    to_main1(&mut g, 5, 0);
    let bear = put(&mut g, 3, "Grizzly Bears");
    play(&mut g, Action::Loyalty(nb, 1), &[obj(bear)]);
    assert_eq!(g.obj(bear).controller, 0);
    to_main1(&mut g, 7, 0);
    g.objects[nb.0 as usize].loyalty = 9;
    let before = life(&g);
    act(&mut g, Action::Loyalty(nb, 2));
    act(&mut g, Action::Target(player(2)));
    let asked = settle(&mut g);
    assert!(asked.iter().all(|&p| p == 2), "{asked:?}");
    assert_eq!(g.players[2].life, before[2] - 7);
    assert!(g.players[2].hand.is_empty());
    assert_eq!(g.permanents(2).count(), 25 - 7);
    assert_eq!(g.permanents(3).count(), 25);
}

#[test]
fn hour_of_devastation_ignores_indestructible_and_spares_bolas() {
    let mut g = game4();
    put(&mut g, 1, "Avacyn, Angel of Hope");
    let bear = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
    let ajani = put(&mut g, 2, "Ajani Goldmane");
    g.objects[ajani.0 as usize].loyalty = 4;
    let bolas = put(&mut g, 0, "Nicol Bolas, Planeswalker");
    g.objects[bolas.0 as usize].loyalty = 5;
    let hod = hand(&mut g, 0, "Hour of Devastation");
    play(&mut g, Action::Cast(hod), &[]);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(ajani).zone, Zone::Graveyard);
    assert_eq!(g.obj(bolas).zone, Zone::Battlefield);
    to_main1(&mut g, 4, 0);
    let bear2 = put(&mut g, 1, "Grizzly Bears");
    assert!(
        g.keywords(bear2).has(Keywords::INDESTRUCTIBLE),
        "until end of turn only"
    );
}

#[test]
fn incendiary_command_burns_a_player_and_wheels_that_many() {
    let mut g = game4();
    let ic = hand(&mut g, 0, "Incendiary Command");
    for _ in 0..2 {
        hand(&mut g, 2, "Plains");
    }
    let (before, h) = (life(&g), hands(&g));
    play(&mut g, Action::CastModal(ic, 2), &[player(2)]); // modes 1 and 4
    assert_eq!(g.players[2].life, before[2] - 4);
    for q in 1..4 {
        assert_eq!(g.players[q].hand.len(), h[q], "seat {q}");
    }
    assert_eq!(g.players[0].hand.len(), h[0] - 1);
}

#[test]
fn folio_of_fancies_draws_mills_and_lifts_hand_size() {
    let mut g = game4();
    let folio = put(&mut g, 0, "Folio of Fancies");
    let h = hands(&g);
    play(
        &mut g,
        Action::ActivateX {
            id: folio,
            n: 0,
            victim: None,
            x: 2,
        },
        &[],
    );
    for q in 0..4 {
        assert_eq!(g.players[q].hand.len(), h[q] + 2);
    }
    let folio2 = put(&mut g, 0, "Folio of Fancies");
    let lib: Vec<usize> = g.players.iter().map(|p| p.library.len()).collect();
    play(&mut g, Action::Activate(folio2, 1), &[]);
    for q in 1..4 {
        assert_eq!(g.players[q].library.len(), lib[q] - g.players[q].hand.len());
    }
    assert_eq!(g.players[0].library.len(), lib[0]);
    to_main1(&mut g, 4, 2);
    while g.active == 2 {
        step(&mut g);
    }
    assert!(g.players[2].hand.len() > 7, "no discard to seven");
}

#[test]
fn vial_smasher_hits_a_random_opponent_on_your_first_spell_only() {
    let mut g = game4();
    put(&mut g, 0, "Vial Smasher the Fierce");
    let before = life(&g);
    let magus = hand(&mut g, 0, "Magus of the Wheel");
    play(&mut g, Action::Cast(magus), &[]);
    let lost: Vec<i32> = (0..4).map(|q| before[q] - g.players[q].life).collect();
    assert_eq!(lost[0], 0);
    assert_eq!(
        lost.iter().filter(|&&n| n == 3).count(),
        1,
        "one opponent, 3 damage: {lost:?}"
    );
    let now = life(&g);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, Action::Cast(bear), &[]);
    assert_eq!(life(&g), now, "only the first spell each turn");
}

#[test]
fn solphim_doubles_noncombat_damage_to_opponents() {
    let mut g = game4();
    let s = ready(&mut g, 0, "Solphim, Mayhem Dominus");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g);
    play(&mut g, Action::Cast(bolt), &[player(2)]);
    assert_eq!(g.players[2].life, before[2] - 6);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[player(0)]);
    assert_eq!(g.players[0].life, before[0] - 3, "not to you");
    let now = g.players[3].life;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(s, 3));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.players[3].life, now - 5, "combat damage isn't doubled");
}

#[test]
fn solphim_discards_two_for_an_indestructible_counter() {
    let mut g = game4();
    let s = put(&mut g, 0, "Solphim, Mayhem Dominus");
    let a = hand(&mut g, 0, "Plains");
    hand(&mut g, 0, "Plains");
    let pick = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::ActivateWith(id, 0, c) if *id == s && *c == a))
        .expect("discard two");
    let h = g.players[0].hand.len();
    play(&mut g, pick, &[]);
    assert_eq!(g.players[0].hand.len(), h - 2);
    assert!(g.keywords(s).has(Keywords::INDESTRUCTIBLE));
}

// ---- Wheel of Snakes ----

#[test]
fn prosperity_and_jace_beleren_draw_for_players() {
    let mut g = game4();
    let pr = hand(&mut g, 0, "Prosperity");
    let h = hands(&g);
    play(&mut g, Action::CastX(pr, 2), &[]);
    assert_eq!(g.players[0].hand.len(), h[0] + 1);
    for q in 1..4 {
        assert_eq!(g.players[q].hand.len(), h[q] + 2);
    }
    let jb = hand(&mut g, 0, "Jace Beleren");
    play(&mut g, Action::Cast(jb), &[]);
    let h = hands(&g);
    play(&mut g, Action::Loyalty(jb, 0), &[]);
    assert!((0..4).all(|q| g.players[q].hand.len() == h[q] + 1));
    to_main1(&mut g, 5, 0);
    let h = hands(&g);
    play(&mut g, Action::Loyalty(jb, 1), &[player(3)]);
    assert_eq!(g.players[3].hand.len(), h[3] + 1);
    to_main1(&mut g, 7, 0);
    g.objects[jb.0 as usize].loyalty = 10;
    let lib = g.players[2].library.len();
    play(&mut g, Action::Loyalty(jb, 2), &[player(2)]);
    assert_eq!(g.players[2].library.len(), lib - 20);
}

#[test]
fn echo_of_eons_and_days_undoing_reset_every_player() {
    let mut g = game4();
    for q in 0..4 {
        g.add_card(q, cid("Grizzly Bears"), Zone::Graveyard);
    }
    let echo = hand(&mut g, 0, "Echo of Eons");
    play(&mut g, Action::Cast(echo), &[]);
    for q in 0..4 {
        assert_eq!(g.players[q].hand.len(), 7, "seat {q}");
        let rest: Vec<ObjId> = g.players[q].graveyard.clone();
        assert!(rest.iter().all(|&c| c == echo), "seat {q}: {rest:?}");
    }
    assert!(g.legal_actions().contains(&Action::CastFlashback(echo)));
    let du = hand(&mut g, 0, "Day's Undoing");
    let turn = g.turn;
    act(&mut g, Action::Cast(du));
    while g.turn == turn && g.step != Step::Cleanup && !g.items.is_empty() {
        step(&mut g);
    }
    assert!(hands(&g).iter().all(|&h| h == 7));
    assert!(g.step == Step::Cleanup || g.turn != turn, "your turn ended");
}

#[test]
fn commit_puts_a_spell_or_permanent_second_from_the_top_and_memory_is_aftermath() {
    let mut g = game4();
    let ring = put(&mut g, 2, "Sol Ring");
    let cm = hand(&mut g, 0, "Commit // Memory");
    play(&mut g, Action::Cast(cm), &[obj(ring)]);
    let lib = &g.players[2].library;
    assert_eq!(lib[lib.len() - 2], ring);
    assert_eq!(g.obj(cm).zone, Zone::Graveyard);
    assert!(g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::CastOmen(x) | Action::CastFromGraveyard(x) if *x == cm)));
}

#[test]
fn forced_fruition_only_the_caster_draws_seven() {
    let mut g = game4();
    put(&mut g, 0, "Forced Fruition");
    to_main1(&mut g, 4, 2);
    let h = hands(&g);
    let bear = hand(&mut g, 2, "Grizzly Bears");
    play(&mut g, Action::Cast(bear), &[]);
    assert_eq!(g.players[2].hand.len(), h[2] + 7);
    assert_eq!(g.players[3].hand.len(), h[3]);
}

#[test]
fn fevered_visions_each_end_step() {
    let mut g = game4();
    put(&mut g, 0, "Fevered Visions");
    to_main1(&mut g, 4, 2);
    let (before, h) = (life(&g), hands(&g));
    while g.step != Step::End || !g.items.is_empty() || !g.triggered.is_empty() {
        step(&mut g);
    }
    assert_eq!(g.players[2].hand.len(), h[2] + 1);
    assert_eq!(g.players[2].life, before[2] - 2, "an opponent with four or more");
    to_main1(&mut g, 5, 0);
    let before = life(&g);
    while g.step != Step::End || !g.items.is_empty() || !g.triggered.is_empty() {
        step(&mut g);
    }
    assert_eq!(g.players[0].life, before[0], "not you");
}

#[test]
fn witty_roastmaster_and_throne_hit_each_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Witty Roastmaster");
    put(&mut g, 0, "Throne of the God-Pharaoh");
    let before = life(&g);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, Action::Cast(bear), &[]);
    for q in 1..4 {
        assert_eq!(g.players[q].life, before[q] - 1);
    }
    for c in g.creatures(0).collect::<Vec<_>>() {
        g.objects[c.0 as usize].tapped = true;
    }
    let before = life(&g);
    while g.step != Step::End || !g.items.is_empty() || !g.triggered.is_empty() {
        step(&mut g);
    }
    for q in 1..4 {
        assert_eq!(g.players[q].life, before[q] - 2, "two tapped creatures");
    }
}

#[test]
fn seshiro_and_sosuke_pump_snakes() {
    let mut g = game4();
    let sosuke = ready(&mut g, 0, "Sosuke, Son of Seshiro");
    put(&mut g, 0, "Seshiro the Anointed");
    assert_eq!((g.power(sosuke), g.toughness(sosuke)), (5, 6), "Seshiro's +2/+2");
    let blocker = put(&mut g, 2, "Avacyn, Angel of Hope");
    let _ = blocker;
    let h = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(sosuke, 3));
    act(&mut g, Action::FinishAttacks);
    let asked = {
        let mut asked = Vec::new();
        while g.step != Step::Main2 {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
                act(&mut g, Action::Yes);
            } else {
                step(&mut g);
            }
        }
        asked
    };
    assert_eq!(asked, vec![0], "Seshiro: a Snake hit a player");
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn sosukes_warrior_destroys_what_it_damaged_at_end_of_combat() {
    // Seat 0's Sosuke (a Warrior) attacks seat 2; seat 2's Sosuke blocks. Each deals 3 to the other
    // (3/4s): neither dies from the damage, and at end of combat each controller's delayed trigger
    // destroys the creature its Warrior damaged.
    let mut g = game4();
    let mine = ready(&mut g, 0, "Sosuke, Son of Seshiro");
    let theirs = put(&mut g, 2, "Sosuke, Son of Seshiro");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(mine, 2));
    act(&mut g, Action::FinishAttacks);
    let mut in_end_of_combat = false;
    while g.step != Step::Main2 {
        match g.pending {
            Pending::DeclareBlockers(2) => {
                act(
                    &mut g,
                    Action::Block {
                        blocker: theirs,
                        attacker: mine,
                    },
                );
                act(&mut g, Action::FinishBlocks);
            }
            _ => {
                if g.step == Step::EndCombat && !in_end_of_combat {
                    in_end_of_combat = true;
                    assert_eq!(
                        g.obj(theirs).zone,
                        Zone::Battlefield,
                        "not destroyed by the damage"
                    );
                    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
                }
                step(&mut g);
            }
        }
    }
    assert!(in_end_of_combat);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
}

#[test]
fn vial_smasher_may_hit_a_planeswalker_of_the_chosen_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Vial Smasher the Fierce");
    let walkers: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Ajani Goldmane")).collect();
    for &w in &walkers {
        g.objects[w.0 as usize].loyalty = 3; // the Magus's mana value
    }
    let before = life(&g);
    let magus = hand(&mut g, 0, "Magus of the Wheel");
    let asked = settle_with(&mut g, |_, _| None);
    assert!(asked.is_empty());
    act(&mut g, Action::Cast(magus));
    let asked = settle_with(&mut g, |g, _| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Pick(_)))
    });
    assert_eq!(
        asked,
        vec![0],
        "you choose the player or one of their planeswalkers"
    );
    assert_eq!(life(&g), before);
    assert_eq!(
        walkers
            .iter()
            .filter(|&&w| g.obj(w).zone == Zone::Graveyard)
            .count(),
        1
    );
}

#[test]
fn biomass_mutation_sets_your_creatures_base_x() {
    let mut g = game4();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let bm = hand(&mut g, 0, "Biomass Mutation");
    play(&mut g, Action::CastX(bm, 5), &[]);
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn xyris_snakes_for_extra_draws_and_draws_on_combat_damage() {
    let mut g = game4();
    let x = ready(&mut g, 0, "Xyris, the Writhing Storm");
    let bell = put(&mut g, 0, "Temple Bell");
    play(&mut g, Action::Activate(bell, 0), &[]);
    assert_eq!(
        named(&g, 0, "Snake"),
        3,
        "each opponent drew outside their draw step"
    );
    let h = hands(&g);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(x, 2));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.players[0].hand.len(), h[0] + 3);
    assert_eq!(g.players[2].hand.len(), h[2] + 3);
    assert_eq!(g.players[3].hand.len(), h[3]);
}

#[test]
fn wheel_of_fate_is_suspended_with_four_time_counters() {
    let mut g = game4();
    let wf = hand(&mut g, 0, "Wheel of Fate");
    assert!(!g.legal_actions().contains(&Action::Cast(wf)), "no mana cost");
    play(&mut g, Action::Activate(wf, 0), &[]);
    assert_eq!(g.obj(wf).zone, Zone::Exile);
    assert_eq!(g.obj(wf).time_counters, 4);
}

#[test]
fn ominous_seas_counts_draws_and_cycles() {
    let mut g = game4();
    let os = put(&mut g, 0, "Ominous Seas");
    let m = put(&mut g, 0, "Mikokoro, Center of the Sea");
    play(&mut g, Action::Activate(m, 0), &[]);
    assert_eq!(g.obj(os).kind_counters, 1);
    g.objects[os.0 as usize].kind_counters = 8;
    play(&mut g, Action::Activate(os, 0), &[]);
    assert_eq!(named(&g, 0, "Kraken"), 1);
    assert_eq!(g.obj(os).kind_counters, 0);
    let c = hand(&mut g, 0, "Ominous Seas");
    let h = g.players[0].hand.len();
    play(&mut g, Action::Activate(c, 1), &[]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h);
}

#[test]
fn roar_of_resistance_pumps_attackers_at_your_opponents() {
    let mut g = game4();
    put(&mut g, 0, "Roar of Resistance");
    let at_three = ready(&mut g, 2, "Grizzly Bears");
    let at_you = ready(&mut g, 2, "Grizzly Bears");
    to_main1(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(at_three, 3));
    act(&mut g, Action::AttackPlayer(at_you, 0));
    act(&mut g, Action::FinishAttacks);
    let mut asked = Vec::new();
    while g.step == Step::DeclareAttackers {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
            act(&mut g, Action::Yes);
        } else {
            step(&mut g);
        }
    }
    assert_eq!(asked, vec![0]);
    assert_eq!(g.power(at_three), 4, "attacking seat 3, your opponent");
    assert_eq!(g.power(at_you), 2, "attacking you");
}

#[test]
fn roar_of_resistance_gives_your_creature_tokens_haste() {
    let mut g = game4();
    put(&mut g, 0, "Roar of Resistance");
    put(&mut g, 0, "Xyris, the Writhing Storm");
    let bell = put(&mut g, 0, "Temple Bell");
    play(&mut g, Action::Activate(bell, 0), &[]);
    let snake = g.permanents(0).find(|&x| g.def_of(x).name == "Snake").unwrap();
    assert!(g.keywords(snake).has(Keywords::HASTE));
}

#[test]
fn wheel_and_deal_wheels_only_the_targeted_opponents() {
    let mut g = game4();
    for q in 1..4 {
        hand(&mut g, q, "Plains");
    }
    let wd = hand(&mut g, 0, "Wheel and Deal");
    let h = hands(&g);
    act(&mut g, Action::Cast(wd));
    act(&mut g, Action::Target(player(2)));
    act(&mut g, Action::Target(player(3)));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::Target(player(2))), "each opponent once");
        assert!(!legal.contains(&Action::Target(player(0))), "opponents only");
        let done = *legal
            .iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .expect("stop choosing");
        act(&mut g, done);
    }
    settle(&mut g);
    assert_eq!(g.players[2].hand.len(), 7);
    assert_eq!(g.players[3].hand.len(), 7);
    assert_eq!(g.players[1].hand.len(), h[1]);
    assert_eq!(g.players[0].hand.len(), h[0] - 1 + 1);
}

#[test]
fn two_player_wheel_and_punisher_sanity() {
    let mut g = game(2);
    put(&mut g, 0, "Nekusar, the Mindrazer");
    let wf = hand(&mut g, 0, "Windfall");
    let before = life(&g);
    play(&mut g, Action::Cast(wf), &[]);
    assert_eq!(g.players[1].life, before[1] - g.players[1].hand.len() as i32);
    assert_eq!(g.players[0].life, before[0]);
}
