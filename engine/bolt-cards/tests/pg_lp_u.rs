//! Mac lane U, The Ur-Dragon (Adam, NL 100): one behaviour test (or more) per card, the engine
//! pieces in game/lp_u.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone};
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

/// The CMD pool's token definition named `name` (the first one).
fn token_def(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3:
/// `lands` for player 0, five of each basic for player 1.
fn game(lands: &[&str]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for &l in lands {
        put(&mut g, 0, l);
    }
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 1, land);
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

/// Five of each basic for both players.
fn table() -> Game {
    let mut lands = Vec::new();
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        lands.extend([land; 5]);
    }
    game(&lands)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A permanent that has been under its controller's control since their turn began.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

/// A ready token from the CMD pool's token definitions.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// Casts `name` from `p`'s hand with these targets and answers, then passes until the stack is
/// empty.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
    c
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

/// Player 0 attacks with `attackers`, then the game runs until player 0's second main phase.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Starts player 0's turn `turn` and passes to its first main phase (the game may end on the way).
fn next_turn(g: &mut Game, turn: u32) {
    g.start_turn(turn, 0);
    while g.result.is_none() && g.step != Step::Main1 {
        act(g, Action::PassPriority);
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone())
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

#[test]
fn every_lane_lp_u_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_U_SCRIPTED {
        supported(name);
    }
}

// ---- Bladewing the Risen ----

#[test]
fn bladewing_returns_a_dragon_permanent_card_and_pumps_every_dragon() {
    let mut g = table();
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Graveyard);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let bw = hand(&mut g, 0, "Bladewing the Risen");
    act(&mut g, Action::Cast(bw));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(bears))),
        "only a Dragon permanent card"
    );
    resolve_all(&mut g, &[Action::Target(obj(shivan)), Action::Yes]);
    assert_eq!(zone(&g, shivan), Zone::Battlefield);
    assert_eq!(g.obj(shivan).controller, 0);
    let theirs = ready(&mut g, 1, "Utvara Hellkite");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Activate(bw, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, bw), (5, 5));
    assert_eq!(pt(&g, shivan), (6, 6));
    assert_eq!(pt(&g, theirs), (7, 7), "every Dragon creature, not only yours");
    assert_eq!(pt(&g, elf), (1, 1));
}

#[test]
fn bladewing_may_decline() {
    let mut g = table();
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Graveyard);
    let bw = hand(&mut g, 0, "Bladewing the Risen");
    act(&mut g, Action::Cast(bw));
    resolve_all(&mut g, &[Action::Target(obj(shivan)), Action::No]);
    assert_eq!(zone(&g, shivan), Zone::Graveyard);
}

// ---- Dragon's Hoard ----

#[test]
fn dragons_hoard_stores_gold_for_dragons_and_draws_with_it() {
    let mut g = table();
    let hoard = ready(&mut g, 0, "Dragon's Hoard");
    assert!(
        !g.legal_actions().contains(&Action::Activate(hoard, 0)),
        "no gold counter yet"
    );
    cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(g.obj(hoard).kind_counters, 0, "only Dragons");
    cast(&mut g, 0, "Shivan Dragon", &[], &[]);
    assert_eq!(g.obj(hoard).kind_counters, 1);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(hoard, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.obj(hoard).kind_counters, 0);
    assert!(g.obj(hoard).tapped);
    assert_eq!(g.def_of(hoard).mana.map(|m| m.colors), Some([true; 5]));
    their_turn(&mut g);
    cast(&mut g, 1, "Shivan Dragon", &[], &[]);
    assert_eq!(g.obj(hoard).kind_counters, 0, "only Dragons you control");
}

/// Starts player 1's turn and passes to its first main phase.
fn their_turn(g: &mut Game) {
    g.start_turn(4, 1);
    advance(g, |g| g.step == Step::Main1);
}

// ---- Dragonlord Dromoka ----

#[test]
fn dragonlord_dromoka_cant_be_countered_and_silences_opponents_on_your_turn() {
    let mut g = table();
    let dd = hand(&mut g, 0, "Dragonlord Dromoka");
    let cs = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::Cast(dd));
    // Even its own controller's Counterspell can't counter it.
    act(&mut g, Action::Cast(cs));
    act(&mut g, Action::Target(obj(dd)));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, cs), Zone::Graveyard);
    assert_eq!(zone(&g, dd), Zone::Battlefield, "can't be countered");
    // On your turn, the opponent can't cast anything.
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
    resolve_all(&mut g, &[]);
    // On their turn they can.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(g.legal_actions().contains(&Action::Cast(bolt)));
}

// ---- Dragonspeaker Shaman ----

#[test]
fn dragonspeaker_shaman_makes_dragons_two_cheaper() {
    let mut g = game(&["Mountain", "Mountain", "Mountain", "Mountain"]);
    ready(&mut g, 0, "Dragonspeaker Shaman");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let shivan = hand(&mut g, 0, "Shivan Dragon");
    assert!(
        g.legal_actions().contains(&Action::Cast(shivan)),
        "{{4}}{{R}}{{R}} for four"
    );
    act(&mut g, Action::Cast(shivan));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, shivan), Zone::Battlefield);
    assert!(!g.legal_actions().contains(&Action::Cast(bears)));
}

// ---- Dromoka, the Eternal ----

#[test]
fn dromoka_bolsters_the_least_toughness_creature_for_each_attacking_dragon() {
    let mut g = table();
    let dromoka = ready(&mut g, 0, "Dromoka, the Eternal");
    let shivan = ready(&mut g, 0, "Shivan Dragon");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[dromoka, shivan]);
    resolve_all(&mut g, &[]);
    // Two Dragons attacked: the Elves (1/1) get two, then the Elves (3/3) and Bears (2/2): the Bears.
    assert_eq!(g.obj(elf).counters, 2);
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn dromoka_asks_which_tied_creature_gets_the_counters() {
    let mut g = table();
    let dromoka = ready(&mut g, 0, "Dromoka, the Eternal");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let mystic = ready(&mut g, 0, "Elvish Mystic");
    attack(&mut g, &[dromoka]);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(matches!(decision(&g), Decision::LpUBolster { n: 2, .. }));
    let picks: Vec<Action> = g.legal_actions();
    assert!(picks.contains(&Action::Pick(elf)) && picks.contains(&Action::Pick(mystic)));
    assert_eq!(picks.len(), 2);
    resolve_all(&mut g, &[Action::Pick(mystic)]);
    assert_eq!(g.obj(mystic).counters, 2);
    assert_eq!(g.obj(elf).counters, 0);
}

// ---- Elemental Bond ----

#[test]
fn elemental_bond_draws_for_power_three_or_more() {
    let mut g = table();
    put(&mut g, 0, "Elemental Bond");
    let before = hand_len(&g, 0);
    cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(hand_len(&g, 0), before);
    cast(&mut g, 0, "Serra Angel", &[], &[]);
    assert_eq!(hand_len(&g, 0), before + 1);
    their_turn(&mut g);
    cast(&mut g, 1, "Shivan Dragon", &[], &[]);
    assert_eq!(hand_len(&g, 0), before + 1, "creatures you control");
}

// ---- Fervor ----

#[test]
fn fervor_gives_your_creatures_haste() {
    let mut g = table();
    put(&mut g, 0, "Fervor");
    let bears = cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(g.legal_actions().contains(&Action::Attack(bears)));
}

// ---- Hellkite Charger ----

#[test]
fn hellkite_charger_pays_for_an_untap_and_an_extra_combat() {
    let mut g = table();
    let hk = ready(&mut g, 0, "Hellkite Charger");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[hk, bears]);
    resolve_all(&mut g, &[Action::Yes]);
    assert!(!g.obj(hk).tapped && !g.obj(bears).tapped, "attackers untap");
    assert_eq!(g.combats_after_this_phase, 1, "an additional combat phase");
}

#[test]
fn hellkite_charger_unpaid_does_nothing() {
    let mut g = table();
    let hk = ready(&mut g, 0, "Hellkite Charger");
    attack(&mut g, &[hk]);
    resolve_all(&mut g, &[Action::No]);
    assert!(g.obj(hk).tapped);
    assert_eq!(g.combats_after_this_phase, 0);
}

// ---- Ryusei, the Falling Star ----

#[test]
fn ryusei_deals_five_to_each_creature_without_flying_when_it_dies() {
    let mut g = table();
    let ryusei = ready(&mut g, 0, "Ryusei, the Falling Star");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let angel = ready(&mut g, 1, "Serra Angel");
    let mine = ready(&mut g, 0, "Craterhoof Behemoth");
    cast(&mut g, 0, "Doom Blade", &[obj(ryusei)], &[]);
    assert_eq!(zone(&g, ryusei), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Graveyard, "yours too");
    assert_eq!(zone(&g, angel), Zone::Battlefield, "fliers are spared");
}

// ---- Silumgar, the Drifting Death ----

#[test]
fn silumgar_shrinks_the_defenders_creatures_for_each_attacking_dragon() {
    let mut g = table();
    let silumgar = ready(&mut g, 0, "Silumgar, the Drifting Death");
    let shivan = ready(&mut g, 0, "Shivan Dragon");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let angel = ready(&mut g, 1, "Serra Angel");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    attack(&mut g, &[silumgar, shivan]);
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, angel), (2, 2));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(pt(&g, elf), (1, 1), "only the defending player's");
}

// ---- Temur Ascendancy ----

#[test]
fn temur_ascendancy_gives_haste_and_may_draw_for_power_four() {
    let mut g = table();
    put(&mut g, 0, "Temur Ascendancy");
    let before = hand_len(&g, 0);
    let bears = cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert_eq!(hand_len(&g, 0), before);
    cast(&mut g, 0, "Serra Angel", &[], &[Action::Yes]);
    assert_eq!(hand_len(&g, 0), before + 1);
    cast(&mut g, 0, "Shivan Dragon", &[], &[Action::No]);
    assert_eq!(hand_len(&g, 0), before + 1, "you may decline");
}

// ---- Tyrant's Familiar ----

#[test]
fn tyrants_familiar_lieutenant_grows_and_burns_with_your_commander() {
    let mut g = table();
    let tf = ready(&mut g, 0, "Tyrant's Familiar");
    let angel = ready(&mut g, 1, "Serra Angel");
    assert_eq!(pt(&g, tf), (5, 5));
    attack(&mut g, &[tf]);
    resolve_all(&mut g, &[]);
    assert_eq!(
        zone(&g, angel),
        Zone::Battlefield,
        "no trigger without your commander"
    );
    let mut g = table();
    let tf = ready(&mut g, 0, "Tyrant's Familiar");
    let angel = ready(&mut g, 1, "Serra Angel");
    let bello = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(bello));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, tf), (7, 7));
    attack(&mut g, &[tf]);
    resolve_all(&mut g, &[Action::Target(obj(angel))]);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

/// A Commander game with The Ur-Dragon as player 0's commander, `lands` for player 0, five of
/// each basic for player 1, at player 0's first main phase on turn 3.
fn ur_dragon_game(lands: &[&str]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("The Ur-Dragon"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for &l in lands {
        put(&mut g, 0, l);
    }
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 1, land);
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

/// `name` on the battlefield for `p`, ready, with its creature type chosen.
fn chosen(g: &mut Game, p: usize, name: &str, ty: &str) -> ObjId {
    let c = ready(g, p, name);
    g.objects[c.0 as usize].chosen_type = Some(ty.to_string());
    c
}

/// Adds a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Whether `c` can attack this turn (turn 3): player 0's declare-attackers step this turn offers it.
fn can_attack_with(g: &mut Game, c: ObjId) -> bool {
    advance(g, |g| {
        g.pending == Pending::DeclareAttackers(0) || g.step == Step::Main2
    });
    g.turn == 3 && g.legal_actions().contains(&Action::Attack(c))
}

// ---- Carnelian Orb of Dragonkind ----

#[test]
fn carnelian_orb_gives_a_dragon_it_paid_for_haste() {
    let mut g = game(&["Mountain"; 5]);
    let orb = ready(&mut g, 0, "Carnelian Orb of Dragonkind");
    let shivan = cast(&mut g, 0, "Shivan Dragon", &[], &[]);
    assert!(g.obj(orb).tapped, "its mana paid for the Dragon");
    assert!(g.keywords(shivan).has(Keywords::HASTE));
    assert!(can_attack_with(&mut g, shivan), "the Dragon has haste");
    // "until end of turn": gone on a later turn.
    let t = g.turn;
    advance(&mut g, |g| g.turn != t || g.result.is_some());
    assert!(
        !g.keywords(shivan).has(Keywords::HASTE),
        "the haste ended with the turn"
    );
}

#[test]
fn carnelian_orb_gives_other_creatures_no_haste() {
    let mut g = game(&["Forest"]);
    let orb = ready(&mut g, 0, "Carnelian Orb of Dragonkind");
    let bears = cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert!(g.obj(orb).tapped);
    assert!(!g.keywords(bears).has(Keywords::HASTE), "not a Dragon");
    assert!(!can_attack_with(&mut g, bears));
}

// ---- Finale of Eternity ----

#[test]
fn finale_of_eternity_destroys_up_to_three_with_toughness_x_or_less() {
    let mut g = table();
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let elf = ready(&mut g, 1, "Llanowar Elves");
    let angel = ready(&mut g, 1, "Serra Angel");
    let mine = g.add_card(0, cid("Shivan Dragon"), Zone::Graveyard);
    let finale = hand(&mut g, 0, "Finale of Eternity");
    act(&mut g, Action::CastX(finale, 2));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(angel))),
        "toughness 4 is more than X"
    );
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::Target(obj(elf)));
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(zone(&g, mine), Zone::Graveyard, "X is less than 10");
}

#[test]
fn finale_of_eternity_with_x_ten_returns_your_creature_cards() {
    let mut g = table();
    let angel = ready(&mut g, 1, "Serra Angel");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Graveyard);
    let theirs = g.add_card(1, cid("Llanowar Elves"), Zone::Graveyard);
    let finale = hand(&mut g, 0, "Finale of Eternity");
    act(&mut g, Action::CastX(finale, 10));
    act(&mut g, Action::Target(obj(angel)));
    act(&mut g, Action::Target(obj(mine)));
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(zone(&g, shivan), Zone::Battlefield);
    assert_eq!(
        zone(&g, mine),
        Zone::Battlefield,
        "destroyed first, then returned"
    );
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "only your graveyard");
}

// ---- Herald's Horn ----

#[test]
fn heralds_horn_discounts_and_fetches_creatures_of_the_chosen_type() {
    let mut g = game(&["Mountain"; 5]);
    chosen(&mut g, 0, "Herald's Horn", "Dragon");
    let shivan = cast(&mut g, 0, "Shivan Dragon", &[], &[]);
    assert_eq!(zone(&g, shivan), Zone::Battlefield, "{{4}}{{R}}{{R}} for five");
    // Upkeep: a Dragon on top goes to hand (if you want), then the draw step draws the next card.
    let under = on_top(&mut g, 0, "Plains");
    let top = on_top(&mut g, 0, "Utvara Hellkite");
    g.start_turn(5, 0);
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.step, Step::Upkeep);
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(zone(&g, top), Zone::Hand);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(zone(&g, under), Zone::Hand, "drawn");
}

#[test]
fn heralds_horn_leaves_anything_else_on_top() {
    let mut g = table();
    chosen(&mut g, 0, "Herald's Horn", "Dragon");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    g.start_turn(5, 0);
    while g.step != Step::Draw {
        assert!(!matches!(g.pending, Pending::Decide(_)), "nothing to ask");
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(zone(&g, top), Zone::Hand, "it was drawn, not taken at upkeep");
    assert_eq!(g.players[0].hand.last(), Some(&top));
}

// ---- Kindred Discovery ----

#[test]
fn kindred_discovery_draws_when_the_chosen_type_enters_or_attacks() {
    let mut g = table();
    chosen(&mut g, 0, "Kindred Discovery", "Dragon");
    let old = ready(&mut g, 0, "Shivan Dragon");
    let before = hand_len(&g, 0);
    cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(hand_len(&g, 0), before);
    cast(&mut g, 0, "Hellkite Tyrant", &[], &[]);
    assert_eq!(hand_len(&g, 0), before + 1, "a Dragon entered");
    attack(&mut g, &[old]);
    resolve_all(&mut g, &[]);
    assert_eq!(hand_len(&g, 0), before + 2, "a Dragon attacked");
}

// ---- Mirror of the Forebears ----

#[test]
fn mirror_of_the_forebears_copies_a_creature_of_the_chosen_type_and_stays_an_artifact() {
    let mut g = table();
    let mirror = chosen(&mut g, 0, "Mirror of the Forebears", "Dragon");
    let shivan = ready(&mut g, 0, "Shivan Dragon");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(mirror, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(bears))),
        "not a Dragon"
    );
    act(&mut g, Action::Target(obj(shivan)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.def_of(mirror).name, "Shivan Dragon");
    assert!(g.types_of(mirror).creature && g.types_of(mirror).artifact);
    assert_eq!(pt(&g, mirror), (5, 5));
    assert!(g.keywords(mirror).has(Keywords::FLYING));
    // Until end of turn.
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!(g.def_of(mirror).name, "Mirror of the Forebears");
    assert!(!g.types_of(mirror).creature);
}

// ---- Morophon, the Boundless ----

#[test]
fn morophon_cuts_wubrg_from_the_chosen_type_and_pumps_the_others() {
    let mut g = game(&["Swamp", "Mountain", "Plains", "Plains", "Plains"]);
    let bladewing = hand(&mut g, 0, "Bladewing the Risen");
    assert!(
        !g.legal_actions().contains(&Action::Cast(bladewing)),
        "{{B}}{{B}}{{R}}{{R}} needed"
    );
    let moro = chosen(&mut g, 0, "Morophon, the Boundless", "Dragon");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Shivan Dragon");
    assert_eq!(pt(&g, moro), (6, 6), "other creatures");
    assert_eq!(pt(&g, bears), (2, 2));
    assert_eq!(pt(&g, theirs), (5, 5), "creatures you control");
    act(&mut g, Action::Cast(bladewing));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, bladewing), Zone::Battlefield, "{{3}}{{B}}{{R}}");
    assert_eq!(pt(&g, bladewing), (5, 5));
}

// ---- O-Kagachi, Vengeful Kami ----

/// Player 1's turn 4: they attack with `attackers` (no blocks), then player 0's turn 5 begins.
fn they_attack(g: &mut Game, attackers: &[ObjId]) {
    g.start_turn(4, 1);
    if !attackers.is_empty() {
        advance(g, |g| g.pending == Pending::DeclareAttackers(1));
        for &a in attackers {
            act(g, Action::Attack(a));
        }
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2);
    g.start_turn(5, 0);
    advance(g, |g| g.step == Step::Main1);
}

#[test]
fn o_kagachi_exiles_from_a_player_who_attacked_you_last_turn() {
    let mut g = table();
    let ok = ready(&mut g, 0, "O-Kagachi, Vengeful Kami");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let ring = ready(&mut g, 1, "Sol Ring");
    they_attack(&mut g, &[bears]);
    attack(&mut g, &[ok]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    resolve_all(&mut g, &[Action::Target(obj(ring))]);
    assert_eq!(zone(&g, ring), Zone::Exile);
}

#[test]
fn o_kagachi_spares_a_player_who_didnt_attack() {
    let mut g = table();
    let ok = ready(&mut g, 0, "O-Kagachi, Vengeful Kami");
    let ring = ready(&mut g, 1, "Sol Ring");
    they_attack(&mut g, &[]);
    let life = g.players[1].life;
    attack(&mut g, &[ok]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, life - 6, "the damage was dealt");
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

// ---- Ramos, Dragon Engine ----

#[test]
fn ramos_grows_per_spell_color_and_cashes_five_counters_once_a_turn() {
    let mut g = table();
    let ramos = ready(&mut g, 0, "Ramos, Dragon Engine");
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    assert_eq!(g.obj(ramos).counters, 1, "red");
    cast(&mut g, 0, "Dragonlord Dromoka", &[], &[]);
    assert_eq!(g.obj(ramos).counters, 3, "green and white");
    cast(&mut g, 0, "Sol Ring", &[], &[]);
    assert_eq!(g.obj(ramos).counters, 3, "colorless: none");
    g.objects[ramos.0 as usize].counters = 10;
    act(&mut g, Action::Activate(ramos, 0));
    assert_eq!(g.obj(ramos).counters, 5);
    assert_eq!(g.players[0].pool.len(), 10, "two of each color");
    for k in 0..5 {
        assert_eq!(g.players[0].pool.iter().filter(|m| m.colors[k]).count(), 2);
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(ramos, 0)),
        "once each turn"
    );
}

// ---- Scalelord Reckoner ----

#[test]
fn scalelord_reckoner_punishes_targeting_your_dragon() {
    let mut g = table();
    ready(&mut g, 0, "Scalelord Reckoner");
    let shivan = ready(&mut g, 0, "Shivan Dragon");
    let ring = ready(&mut g, 1, "Sol Ring");
    // Your own spell: nothing.
    cast(&mut g, 0, "Lightning Bolt", &[obj(shivan)], &[]);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    their_turn(&mut g);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(shivan)));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    resolve_all(&mut g, &[Action::Target(obj(ring))]);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

// ---- Scion of the Ur-Dragon ----

#[test]
fn scion_bins_a_dragon_and_becomes_it_until_end_of_turn() {
    let mut g = table();
    let scion = ready(&mut g, 0, "Scion of the Ur-Dragon");
    let shivan = bottom(&mut g, 0, "Shivan Dragon");
    let bears = bottom(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(scion, 0));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(matches!(decision(&g), Decision::LpUScionSearch));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(shivan)) && !legal.contains(&Action::Pick(bears)));
    assert!(legal.contains(&Action::No));
    resolve_all(&mut g, &[Action::Pick(shivan)]);
    assert_eq!(zone(&g, shivan), Zone::Graveyard);
    assert_eq!(g.def_of(scion).name, "Shivan Dragon");
    assert_eq!(pt(&g, scion), (5, 5));
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!(g.def_of(scion).name, "Scion of the Ur-Dragon");
}

// ---- The Ur-Dragon ----

#[test]
fn the_ur_dragon_discounts_other_dragons_from_the_command_zone() {
    let mut g = ur_dragon_game(&["Mountain"; 5]);
    let ur = g.commanders[0].expect("a commander");
    assert_eq!(zone(&g, ur), Zone::Command);
    let shivan = hand(&mut g, 0, "Shivan Dragon");
    assert!(
        g.legal_actions().contains(&Action::Cast(shivan)),
        "{{4}}{{R}}{{R}} for five"
    );
    act(&mut g, Action::Cast(shivan));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, shivan), Zone::Battlefield);
}

#[test]
fn the_ur_dragon_draws_per_attacking_dragon_then_puts_a_permanent_onto_the_battlefield() {
    let mut g = table();
    ready(&mut g, 0, "The Ur-Dragon");
    let shivan = ready(&mut g, 0, "Shivan Dragon");
    let utvara = ready(&mut g, 0, "Utvara Hellkite");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    let before = hand_len(&g, 0);
    attack(&mut g, &[shivan, utvara, bears]);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(hand_len(&g, 0), before + 2, "two Dragons attacked");
    assert!(g.legal_actions().contains(&Action::Pick(ring)));
    act(&mut g, Action::Pick(ring));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

// ---- Tiamat ----

#[test]
fn tiamat_tutors_up_to_five_dragons_when_cast() {
    let mut g = table();
    let shivan = bottom(&mut g, 0, "Shivan Dragon");
    let utvara = bottom(&mut g, 0, "Utvara Hellkite");
    let bears = bottom(&mut g, 0, "Grizzly Bears");
    let tiamat = hand(&mut g, 0, "Tiamat");
    act(&mut g, Action::Cast(tiamat));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let mut found = Vec::new();
    while matches!(g.pending, Pending::Decide(_)) {
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::Pick(bears)), "Dragon cards only");
        let a = legal
            .iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(Action::No);
        if let Action::Pick(c) = a {
            found.push(c);
        }
        act(&mut g, a);
    }
    resolve_all(&mut g, &[]);
    assert_eq!(found.len(), 2);
    assert_eq!(zone(&g, shivan), Zone::Hand);
    assert_eq!(zone(&g, utvara), Zone::Hand);
    assert_eq!(zone(&g, bears), Zone::Library);
}

/// Adds a card to the bottom of `p`'s library, so the draw step doesn't draw it.
fn bottom(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.rotate_right(1);
    c
}
