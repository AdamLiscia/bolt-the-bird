//! Cards push 2, lane L5. Scripts in src/scripts/w2_l5.rs. Helpers copied from
//! tests/nl_na.rs.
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

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

#[test]
fn every_lane_w2_l5_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token):
    // Dragon Fodder: needs a "1/1 red Goblin creature token" (the shared Goblin token is colourless).
    // Hunting Pack: needs a "4/4 green Beast creature token" (the shared 4/4 Beast is colourless).
    // Null Elemental Blast: no "multicolored permanent" target filter.
    // Mavren Fein, Dusk Apostle: no "one or more nontoken <subtype> you control attack" trigger.
    // Elvish Champion: no scope for other Elves of every player with +1/+1 and forestwalk.
    // Glint-Sleeve Siphoner: no "you may pay {E}{E}" in a trigger.
    // Syr Elenora, the Discerning: no power-only hand-size P/T (pt_hand_size sets both).
    // Desolation Giant: no "destroy all other creatures you control".
    // Riveteers Charm: no "exile the top three, play them until your next end step".
    // Tanglespan Lookout: no "an Aura you control enters" trigger (only the cast-Aura one).
    // Hobgoblin Bandit Lord: no count of Goblins that entered under your control this turn.
    // Mabel, Heir to Cragflame: needs the "Cragflame" legendary Equipment token.
    for name in bolt_cards::scripts::W2_L5_SCRIPTED {
        supported(name);
    }
}

#[test]
fn highland_lake_enters_tapped_and_taps_for_blue_or_red() {
    let g = game2();
    let def = &g.defs[cid("Highland Lake")];
    assert!(def.enters_tapped);
    let m = def.mana.as_ref().expect("mana source");
    assert_eq!(
        m,
        &bolt_core::ManaSource::of(&[bolt_core::Color::Blue, bolt_core::Color::Red])
    );
}

#[test]
fn whitemane_lion_returns_a_creature_you_control() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lion = hand(&mut g, 0, "Whitemane Lion");
    cast_with(&mut g, lion, pick_obj(bear));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.obj(lion).zone, Zone::Battlefield);
}

fn pick_obj(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(x), Action::Target(Target::Object(x))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn stinkdrinker_daredevil_makes_giants_two_cheaper() {
    let mut g = game2();
    put(&mut g, 0, "Stinkdrinker Daredevil");
    let giant = hand(&mut g, 0, "Elfsworn Giant");
    cast_with(&mut g, giant, first);
    assert_eq!(g.obj(giant).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 3, "{{3}}{{G}}{{G}} for three");
}

#[test]
fn goblin_warchief_discounts_goblins_and_gives_them_haste() {
    let mut g = game2();
    let chief = put(&mut g, 0, "Goblin Warchief");
    let gob = hand(&mut g, 0, "Shock Brigade");
    cast_with(&mut g, gob, first);
    assert_eq!(tapped_lands(&g, 0), 1, "{{1}}{{R}} for one");
    assert!(g.keywords(gob).has(Keywords::HASTE));
    assert!(g.keywords(chief).has(Keywords::HASTE));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bear).has(Keywords::HASTE));
}

#[test]
fn pheres_band_warchief_pumps_other_centaurs() {
    let mut g = game2();
    let chief = put(&mut g, 0, "Pheres-Band Warchief");
    let courser = put(&mut g, 0, "Courser of Kruphix");
    let theirs = put(&mut g, 1, "Courser of Kruphix");
    assert_eq!((g.power(courser), g.toughness(courser)), (3, 5));
    assert!(g.keywords(courser).has(Keywords::VIGILANCE) && g.keywords(courser).has(Keywords::TRAMPLE));
    assert_eq!(g.power(theirs), 2);
    assert_eq!(g.power(chief), 3);
}

#[test]
fn chromatic_star_makes_mana_and_draws_when_it_goes_to_the_graveyard() {
    let mut g = game2();
    let s = put(&mut g, 0, "Chromatic Star");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn valley_rannet_mountaincycles_and_forestcycles() {
    for (ability, land) in [(0, "Mountain"), (1, "Forest")] {
        let mut g = game2();
        let found = g.add_card(0, cid(land), Zone::Library);
        let v = hand(&mut g, 0, "Valley Rannet");
        act(&mut g, Action::Activate(v, ability));
        run(&mut g, pick_obj(found));
        assert!(g.players[0].graveyard.contains(&v), "{land}");
        assert_eq!(g.obj(found).zone, Zone::Hand, "{land}");
    }
}

#[test]
fn moon_blessed_cleric_puts_an_enchantment_on_top() {
    let mut g = game2();
    let ench = g.add_card(0, cid("Anthem of Champions"), Zone::Library);
    let c = hand(&mut g, 0, "Moon-Blessed Cleric");
    let mut picked = false;
    cast_with(&mut g, c, move |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if !picked && l.contains(&Action::Pick(ench)) {
            picked = true;
            Action::Pick(ench)
        } else {
            l[0]
        }
    });
    assert_eq!(top_cards(&g, 0, 1), vec![ench]);
}

#[test]
fn sage_of_mysteries_mills_target_player_on_constellation() {
    let mut g = game2();
    put(&mut g, 0, "Sage of Mysteries");
    let lib = g.players[1].library.len();
    let a = hand(&mut g, 0, "Anthem of Champions");
    cast_with(&mut g, a, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].library.len(), lib - 2);
}

#[test]
fn mizzium_mortars_hits_one_or_overloads_all_of_theirs() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mizzium Mortars");
    cast_with(&mut g, m, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);

    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Courser of Kruphix");
    let m = hand(&mut g, 0, "Mizzium Mortars");
    act(&mut g, Action::CastAlternative(m));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn honor_worn_shaku_untaps_by_tapping_a_legendary_permanent() {
    let mut g = game2();
    let shaku = put(&mut g, 0, "Honor-Worn Shaku");
    g.objects[shaku.0 as usize].tapped = true;
    let krenko = put(&mut g, 0, "Krenko, Mob Boss");
    let ring = put(&mut g, 0, "Sol Ring");
    let l = g.legal_actions();
    assert!(
        !l.contains(&Action::ActivateWith(shaku, 0, ring)),
        "Sol Ring isn't legendary"
    );
    act(&mut g, Action::ActivateWith(shaku, 0, krenko));
    settle(&mut g);
    assert!(g.obj(krenko).tapped);
    assert!(!g.obj(shaku).tapped);
    assert!(!g.obj(ring).tapped);
}

#[test]
fn bloodmark_mentor_gives_red_creatures_first_strike() {
    let mut g = game2();
    let m = put(&mut g, 0, "Bloodmark Mentor");
    let red = put(&mut g, 0, "Shock Brigade");
    let green = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Shock Brigade");
    assert!(g.keywords(m).has(Keywords::FIRST_STRIKE));
    assert!(g.keywords(red).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(green).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::FIRST_STRIKE));
}

#[test]
fn krark_clan_stoker_sacrifices_an_artifact_for_two_red() {
    let mut g = game2();
    let k = put(&mut g, 0, "Krark-Clan Stoker");
    let ring = put(&mut g, 0, "Sol Ring");
    let n = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(k, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert!(g.obj(k).tapped);
    assert_eq!(g.players[0].pool.len(), n + 2);
}

#[test]
fn codex_shredder_mills_and_regrows() {
    let mut g = game2();
    let c = put(&mut g, 0, "Codex Shredder");
    let lib = g.players[1].library.len();
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].library.len(), lib - 1);

    let mut g = game2();
    let c = put(&mut g, 0, "Codex Shredder");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 1));
    run(&mut g, pick_obj(bear));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn defiant_strike_pumps_and_draws() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Defiant Strike");
    let before = g.players[0].hand.len();
    cast_with(&mut g, d, pick_obj(bear));
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 2));
    assert_eq!(g.players[0].hand.len(), before); // -1 cast, +1 draw
}

#[test]
fn memory_guardian_costs_one_less_per_artifact() {
    let mut g = game2();
    for _ in 0..3 {
        let r = put(&mut g, 0, "Sol Ring");
        g.objects[r.0 as usize].tapped = true;
    }
    let m = hand(&mut g, 0, "Memory Guardian");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 2, "{{4}}{{U}} less three");
}

#[test]
fn aerial_responder_is_its_keywords() {
    let g = game2();
    let k = g.defs[cid("Aerial Responder")].keywords;
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE) && k.has(Keywords::LIFELINK));
}

#[test]
fn goblin_war_strike_deals_one_per_goblin() {
    let mut g = game2();
    put(&mut g, 0, "Shock Brigade");
    put(&mut g, 0, "Goblin Warchief");
    let w = hand(&mut g, 0, "Goblin War Strike");
    let before = life(&g)[1];
    cast_with(&mut g, w, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before - 2);
}

#[test]
fn aether_hub_gets_energy_and_spends_it_for_any_color() {
    let mut g = game2();
    let hub = hand(&mut g, 0, "Aether Hub");
    act(&mut g, Action::PlayLand(hub));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    let n = g.players[0].pool.len();
    act(&mut g, Action::Activate(hub, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.players[0].pool.len(), n + 1);
    assert!(!g.legal_actions().contains(&Action::Activate(hub, 0)));
}

#[test]
fn brass_squire_attaches_equipment_to_a_creature() {
    let mut g = game2();
    let sq = put(&mut g, 0, "Brass Squire");
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(sq, 0));
    run(&mut g, pick(vec![Target::Object(boots), Target::Object(bear)]));
    assert_eq!(g.obj(boots).attached_to.map(|(x, _)| x), Some(bear));
    assert!(g.obj(sq).tapped);
}

#[test]
fn scene_of_the_crime_taps_a_creature_for_any_color_and_cracks_for_a_card() {
    let g = game2();
    assert!(g.defs[cid("Scene of the Crime")].enters_tapped);
    let mut g = game2();
    let s = put(&mut g, 0, "Scene of the Crime");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(s, 0, bear));
    settle(&mut g);
    assert!(g.obj(bear).tapped && g.obj(s).tapped);
    assert_eq!(g.players[0].pool.len(), n + 1);

    let mut g = game2();
    let s = put(&mut g, 0, "Scene of the Crime");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn cultivators_caravan_taps_for_any_color_and_crews_for_three() {
    let g = game2();
    assert_eq!(
        g.defs[cid("Cultivator's Caravan")].mana,
        Some(bolt_core::ManaSource::of(&bolt_core::Color::ALL))
    );
    let mut g = game2();
    let c = put(&mut g, 0, "Cultivator's Caravan");
    let giant = put(&mut g, 0, "Elfsworn Giant");
    act(&mut g, Action::ActivateWith(c, 0, giant));
    run(&mut g, yes_or_first);
    assert!(g.types_of(c).creature, "crewed");
    assert!(g.obj(giant).tapped);
    assert_eq!(g.power(c), 5);
}

#[test]
fn charmbreaker_devils_regrows_at_upkeep_and_grows_on_instants() {
    let mut g = game2();
    let dev = put(&mut g, 0, "Charmbreaker Devils");
    let bolt = hand(&mut g, 0, "Burst Lightning");
    let bear = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(dev), 8);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    turn_of(&mut g, 5, 0);
    let in_hand = |g: &Game| {
        g.players[0]
            .hand
            .iter()
            .filter(|&&x| g.def_of(x).name == "Burst Lightning")
            .count()
    };
    assert_eq!(in_hand(&g), 1, "returned at upkeep: {:?}", g.obj(bolt).zone);
}
