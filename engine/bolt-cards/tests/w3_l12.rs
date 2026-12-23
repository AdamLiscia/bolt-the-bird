//! Cards push 3, lane L12. Scripts in src/scripts/w3_l12.rs. Helpers copied from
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Picks mode `m` when offered, else the first offered target of `want`, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut targets = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            targets(g)
        }
    }
}

#[test]
fn every_lane_w3_l12_card_is_supported() {
    // Parked (each needs a bolt-core piece): Hydroelectric Specimen (no change-the-target), Liliana,
    // Untouched by Death (no if-a-Zombie-milled rider, no cast-Zombies-from-graveyard), Howlsquad
    // Heavy (no speed), Caesar (no reflexive sacrifice with choose two), Bladegraft Aspirant (no
    // Equipment spell / equip-this discount), Ishgard (no artifact-and/or-enchantment card filter),
    // Beorn (no becomes-a-Bear trample counter), Galion (no base P/T set to the source's), Sword
    // Coast Sailor (no granted commander attack trigger), Mikey & Leo (the once-a-turn counter
    // trigger counts opponents' counters too), Daxos (no toughness from devotion), Emberwilde
    // Captain (no opponent-attacks-the-monarch trigger), Firebender Ascension (no attack-trigger
    // copy), Island Sanctuary (no skip-draw protection), Cantankerous Keepers (no mill-put-Elves),
    // Replication Technique (no demonstrate), Angel of Indemnity (no encore), Misfortune Teller (no
    // branch on the exiled card's type), Domineering Will, Thundercloud Shaman (no non-Giant
    // damage), Oona, Hooded Hydra (no "as turned face up" counters), Thieving Amalgam, Havengul
    // Lich, Ironsoul Enforcer (no commander-attacks-alone trigger), Harsh Mercy, Venture Forth,
    // Betor, Perrie (no pump by counter kinds), Shadow Kin, Exterminator Magmarch, Epistolary
    // Librarian, Strong, Thought Sponge, Gimli (no another-legendary-enters trigger), Coastal Breach
    // (no undaunted), Gruff Triplets, Wyleth (no draw per attachment), V.A.T.S., Lier, Hildibrand
    // Manderville, Breath of the Sleepless (no Spirit-only flash), Aetheric Amplifier (no doubling of
    // a player's counters), Kurbis, Inniaz, Gorex, Chandra, Legacy of Fire, Sanctuary Blade (no
    // color choice on attach), Owlin Spiralmancer (no first-X-spell copy), Balefire Liege (no
    // other-creatures-of-a-color scope), Angel of Glory's Rise.
    // Token parks: The Earth King ("a 4/4 green Bear creature token"; its attack trigger is core too),
    // Trostani's Summoner ("a 3/3 green Centaur creature token", "a 4/4 green Rhino creature token
    // with trample"), Recon Craft Theta ("a 0/0 blue Alien creature token"), Visions of Glory ("a 1/1
    // white Human creature token"; its flashback discount is core too).
    let list = bolt_cards::scripts::W3_L12_SCRIPTED;
    assert!(
        list.contains(&"Knight of Autumn") && list.contains(&"Demon of Wailing Agonies"),
        "this lane's own list"
    );
    for name in list {
        supported(name);
    }
}

#[test]
fn rimewood_falls_enters_tapped() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Rimewood Falls");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
}

#[test]
fn creosote_heath_pings_an_opponent() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Creosote Heath");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), vec![40, 39]);
}

#[test]
fn blighted_cataract_sacrifices_to_draw_two() {
    let mut g = game2();
    let c = put(&mut g, 0, "Blighted Cataract");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn spectral_procession_makes_three_flying_spirits() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Spectral Procession");
    cast_with(&mut g, c, first);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 3);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
}

#[test]
fn knight_of_autumn_destroys_an_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let k = hand(&mut g, 0, "Knight of Autumn");
    cast_with(&mut g, k, mode_then(1, vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn jaces_sanctum_discounts_instants_and_sorceries() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Jace's Sanctum");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Divination");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{{1}}{{U}} with the discount"
    );
    let h = hand_len(&g, 0);
    let mut scried = false;
    cast_with(&mut g, c, |g: &Game| {
        scried |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert_eq!(hand_len(&g, 0), h + 1, "cast one, drew two");
    assert!(scried, "the scry asks");
}

#[test]
fn dawn_to_dusk_does_both() {
    let mut g = game2();
    let back = graveyard(&mut g, 0, "Jace's Sanctum");
    let theirs = put(&mut g, 1, "Glorious Anthem");
    let c = hand(&mut g, 0, "Dawn to Dusk");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Object(back), Target::Object(theirs)]));
    assert_eq!(g.obj(back).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn retreat_to_hagra_drains_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Retreat to Hagra");
    let l = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, mode_then(1, vec![]));
    assert_eq!(life(&g), vec![41, 39]);
}

#[test]
fn shalai_and_hallar_deals_the_counters_as_damage() {
    let mut g = game2();
    put(&mut g, 0, "Shalai and Hallar");
    let k = hand(&mut g, 0, "Knight of Autumn");
    cast_with(&mut g, k, mode_then(0, vec![Target::Player(1)]));
    assert_eq!(g.power(k), 4);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn mold_shambler_destroys_only_when_kicked() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let m = hand(&mut g, 0, "Mold Shambler");
    act(&mut g, Action::CastKicked(m));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let ring2 = put(&mut g, 1, "Sol Ring");
    let m2 = hand(&mut g, 0, "Mold Shambler");
    cast_with(&mut g, m2, first);
    assert_eq!(g.obj(ring2).zone, Zone::Battlefield);
}

#[test]
fn cryptothrall_gives_other_artifact_creatures_hexproof() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cryptothrall");
    let o = put(&mut g, 0, "Ornithopter");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(o).has(Keywords::HEXPROOF));
    assert!(!g.keywords(c).has(Keywords::HEXPROOF));
    assert!(!g.keywords(b).has(Keywords::HEXPROOF));
}

/// Player 0 attacks with `attackers` and plays on to its second main phase (no blocks; first
/// legal answer to anything else).
fn attack_through(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn nantuko_vigilante_destroys_when_turned_face_up() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let v = hand(&mut g, 0, "Nantuko Vigilante");
    act(&mut g, Action::CastAlternative(v));
    settle(&mut g);
    assert!(g.obj(v).face_down);
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert!(!g.obj(v).face_down);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn graham_obrien_makes_food_for_a_commander_cast() {
    let mut g = game2();
    put(&mut g, 0, "Graham O'Brien");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert!(tokens(&g, 0, "Food").is_empty(), "cast from hand");
    let bello = g.commanders[0].expect("a commander");
    cast_with(&mut g, bello, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn demon_of_wailing_agonies_needs_your_commander() {
    let mut g = game2();
    let d = put(&mut g, 0, "Demon of Wailing Agonies");
    let bear = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.power(d), 4);
    attack_through(&mut g, &[d]);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "no commander, no trigger");
    let mut g = game2();
    let d = put(&mut g, 0, "Demon of Wailing Agonies");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let bello = g.commanders[0].expect("a commander");
    cast_with(&mut g, bello, first);
    assert_eq!(g.power(d), 6);
    attack_through(&mut g, &[d]);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}
