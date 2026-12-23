//! Cards push 3, lane T (the token lane). Scripts in src/scripts/w3_tok.rs. Helpers copied from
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

fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Picks the first permanent offered while a named-tap or sacrifice cost is being paid.
fn pay_cost(g: &mut Game) {
    while matches!(
        g.decision,
        Some(Decision::TapNamedForCost { .. }) | Some(Decision::SacrificeCreaturesForCost { .. })
    ) {
        let pick = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Pick(_)))
            .expect("a pick");
        act(g, pick);
    }
}

/// Multi-combat: `attackers` attack seat `q`, then on to the second main phase.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

fn untap_all(g: &mut Game, p: usize) {
    let mine: Vec<ObjId> = g.permanents(p).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

const WHITE: [bool; 5] = [true, false, false, false, false];
const BLACK: [bool; 5] = [false, false, true, false, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

#[test]
fn every_lane_w3_tok_card_is_supported() {
    // Parked (one line each):
    // Rekindling Phoenix: [needs:other] its Elemental's "sacrifice this, return target card named Rekindling Phoenix, it gains haste until end of turn" (no plain reanimate-with-haste-until-EOT); token not grown.
    // Prodigy's Prototype: [needs:other] the base Pilot also saddles at +2 (crew_power is shared); a crew-only Pilot needs a flag.
    // Kari Zev, Skyship Raider: [needs:other] no token tapped and attacking that's exiled at end of combat.
    // Wingmate Roc: [needs:count] GainLifePerAttacking needs a subtype; no "for each attacking creature".
    // Ghired, Conclave Exile: [needs:copy] no populate that enters tapped and attacking.
    // Thunderhawk Gunship: [needs:other] no "attacking creatures you control gain flying until end of turn".
    // Recon Craft Theta: [needs:counters] no +1/+1 counter on just the token created.
    // Prismari Pianist: [needs:branch] no cast trigger branching on the spell's mana value.
    // Spoils of Blood: [needs:count] no X/X token with X the creatures that died this turn.
    // Song of Earendil: [needs:counters] no flying counter on each creature you control without flying (III).
    // Birth of the Imperium: [needs:count] III, draw two for each opponent with fewer creatures than you.
    // Belisarius Cawl: [needs:cost] "Tap two untapped artifacts" plus "Tap X untapped creatures" costs.
    // Vault 101: Birthday Party: [needs:zone-cast] Aura or Equipment from hand or graveyard onto the battlefield, then attach.
    // Alistair, the Brigadier: [needs:count] attack pay {8} for +X/+X per historic permanent.
    // Heidegger, Shinra Executive: [needs:count] tokens per opponent controlling more creatures; pump per Soldier.
    // SOLDIER Military Program: [needs:choice] "choose both if you control a commander" modal trigger.
    // Kate Stewart: [needs:keyword-trigger] no trigger on putting time counters on a permanent.
    // Radagast, Wizard of Wilds: [needs:branch] Beasts and Birds ward {1}; cast-MV-5 modal trigger.
    // Quintorius, History Chaser: [needs:other] planeswalker -4 Spirits double strike; Loremaster: [needs:zone-cast] cast the card exiled with it.
    // The Earth King: [needs:count] search for up to that many basics per attacking power-4 creature.
    // Visions of Glory: [needs:cost] flashback reduced by your commander's mana value.
    // Mister Gutsy: [needs:keyword-trigger] no "whenever you cast an Aura or Equipment spell".
    // Rose, Cutthroat Raider: [needs:count] Junk per opponent attacked; "whenever you sacrifice a Junk".
    // Veronica, Dissident Scribe: [needs:keyword-trigger] first nonland discard each turn.
    // Thranduil, Sindarin Liege: [needs:other] Silvan Rally's "up to two land cards" (only creature-or-land exists).
    // Down in the Valley: [needs:other] a Saga that gains a landfall ability (II).
    // Farid, Enterprising Salvager: [needs:keyword-trigger] nontoken artifact to graveyard trigger + modal sacrifice ability.
    // Doomsday Confluence: [needs:choice] choose X modes, the same more than once.
    // Brimaz, King of Oreskos: [needs:other] a token that's blocking the blocked creature.
    // Sophia, Dogged Detective: [needs:cost] "Sacrifice an artifact token" (only any-token).
    // Lord of the Nazgul: [needs:other] protection from Ring-bearers; nine-Wraiths base 9/9.
    // In the Darkness Bind Them: [needs:multiplayer] IV, for each opponent gain control of up to one target creature.
    // Preston Garvey, Minuteman: [needs:other] untap each enchanted permanent you control (Settlement token grown).
    // Kimoyo Beads: [needs:choice] "choose one that hasn't been chosen".
    // Wasitora, Nekoru Queen: [needs:branch] sacrifice, or if the player can't, you create the Cat Dragon (token grown).
    // Wickersmith's Tools: [needs:keyword-trigger] -1/-1 counters put on a creature (Scarecrow token grown).
    // Topography Tracker: [needs:other] explore twice replacement (Map grown); Storm Fleet Negotiator: [needs:other] parley Maps.
    // Commander Sofia Daguerre: [needs:other] the destroyed permanent's controller creates the Junk.
    // Chishiro, the Shattered Blade: [needs:keyword-trigger] Aura or Equipment you control enters; counters on modified creatures.
    // Mortarion, Daemon Primarch: [needs:cost] pay X capped by life lost this turn.
    // Genesis Effect: [needs:other] its creature and land-you-control slots can be the same land creature.
    // Aerid Konstrari: [needs:count] +X/+0 per artifact you control.
    // Doctor Doom: [needs:other] indestructible while you control an artifact creature or a Plan.
    // Way of the Deathbringer: [needs:other] empower Jace and a granted planeswalker ability; Garruk, Veiled Butcher: [needs:other] until your next turn -4/-1 and the each-player-sacrifices branch.
    // Splinter, the Mentor: [needs:keyword-trigger] "this or another nontoken creature you control leaves".
    // Grismold, the Dreadsower: [needs:keyword-trigger] "whenever a creature token dies".
    // Launch the Fleet: [needs:cost] strive. Ulasht: [needs:counters] enters with counters per other red and green creature. Night Soil: [needs:cost] exile two creature cards from a single graveyard.
    // Trynn, Champion of Freedom: already on lane-w3-d2.
    for name in bolt_cards::scripts::W3_TOK_SCRIPTED {
        supported(name);
    }
}

/// The grown tokens of this lane are exactly as printed (name, colour, types, P/T, keywords).
#[test]
fn w3_tok_grown_tokens_match_their_print() {
    use bolt_cards::scripts::grown_token_def as def;
    let c = |k: &str| def(k).unwrap_or_else(|| panic!("{k}"));
    let demon = c("demon_5_5_black_flying");
    assert_eq!(
        (demon.power, demon.toughness, demon.colors),
        (5, 5, [false, false, true, false, false])
    );
    assert!(demon.keywords.has(Keywords::FLYING) && demon.token);
    let a = c("astartes_warrior_2_2_white_vigilance");
    assert_eq!(a.subtypes, vec!["Astartes".to_string(), "Warrior".to_string()]);
    assert!(a.keywords.has(Keywords::VIGILANCE) && a.colors[0]);
    let carnivore = c("carnivore");
    assert_eq!(
        (carnivore.name.as_str(), carnivore.power, carnivore.toughness),
        ("Carnivore", 3, 1)
    );
    assert_eq!(carnivore.subtypes, vec!["Beast".to_string()]);
    let ragavan = c("ragavan");
    assert!(ragavan.types.legendary && ragavan.colors[3] && ragavan.subtypes == vec!["Monkey".to_string()]);
    let tiny = c("tiny");
    assert!(tiny.types.legendary && tiny.keywords.has(Keywords::TRAMPLE) && tiny.colors[4]);
    let robot = c("robot_3_3_artifact");
    assert!(robot.types.artifact && robot.types.creature && robot.colors == [false; 5]);
    let scrap = c("scrap");
    assert!(
        scrap.types.artifact
            && !scrap.types.creature
            && scrap.subtypes.is_empty()
            && scrap.activated.is_empty()
    );
    let junk = c("junk");
    assert!(junk.activated.len() == 1 && junk.activated[0].sorcery && junk.activated[0].sacrifice_self);
    let map = c("map");
    assert!(map.activated.len() == 1 && map.activated[0].sorcery && map.activated[0].tap);
    let role = c("monster_role");
    assert!(role.aura && role.subtypes.contains(&"Role".to_string()));
    let s = c("settlement");
    assert!(s.aura && s.colors[4] && s.gr_pd.enchanted_land_any_color);
    let cd = c("cat_dragon_3_3_brg_flying");
    assert_eq!(cd.colors, [false, false, true, true, true]);
    // Every one of them has a pool row.
    let set = set("CMD").unwrap();
    for key in [
        "demon_5_5_black_flying",
        "soldier_1_1_white",
        "junk",
        "map",
        "monster_role",
        "tyranid_1_1_green",
    ] {
        assert!(set.defs.iter().any(|d| d.token && d.name == c(key).name), "{key}");
    }
}

// ---- Batch 1 ----

#[test]
fn roc_egg_dies_into_a_white_flying_bird() {
    let mut g = game2();
    let e = put(&mut g, 0, "Roc Egg");
    murder(&mut g, e, first);
    let b = tokens(&g, 0, "Bird");
    assert_eq!(b.len(), 1);
    assert_eq!(
        (g.power(b[0]), g.toughness(b[0]), g.def_of(b[0]).colors),
        (3, 3, WHITE)
    );
    assert!(g.keywords(b[0]).has(Keywords::FLYING));
}

#[test]
fn sprouting_thrinax_dies_into_three_green_saprolings() {
    let mut g = game2();
    let x = put(&mut g, 0, "Sprouting Thrinax");
    murder(&mut g, x, first);
    let s = tokens(&g, 0, "Saproling");
    assert_eq!(s.len(), 3);
    assert_eq!(g.def_of(s[0]).colors, GREEN);
}

#[test]
fn zendikars_roil_makes_an_elemental_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Zendikar's Roil");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert_eq!((g.power(e[0]), g.def_of(e[0]).colors), (2, GREEN));
}

#[test]
fn walker_of_the_grove_evoked_leaves_a_4_4() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Walker of the Grove");
    act(&mut g, Action::CastAlternative(w));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Graveyard, "sacrificed for evoke");
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert_eq!(
        (g.power(e[0]), g.toughness(e[0]), g.def_of(e[0]).colors),
        (4, 4, GREEN)
    );
}

#[test]
fn trostanis_summoner_makes_knight_centaur_and_rhino() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Trostani's Summoner");
    cast_with(&mut g, c, first);
    let k = tokens(&g, 0, "Knight");
    let ce = tokens(&g, 0, "Centaur");
    let r = tokens(&g, 0, "Rhino");
    assert_eq!((k.len(), ce.len(), r.len()), (1, 1, 1));
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE) && g.def_of(k[0]).colors == WHITE);
    assert_eq!((g.power(ce[0]), g.def_of(ce[0]).colors), (3, GREEN));
    assert!(g.keywords(r[0]).has(Keywords::TRAMPLE) && g.power(r[0]) == 4);
}

#[test]
fn biogenic_ooze_grows_its_oozes_at_end_step() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Biogenic Ooze");
    cast_with(&mut g, c, first);
    let o = tokens(&g, 0, "Ooze");
    assert_eq!(o.len(), 1);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ooze").len(), 2);
    advance(&mut g, |g| g.obj(c).counters >= 1);
    for x in tokens(&g, 0, "Ooze") {
        assert_eq!(g.obj(x).counters, 1);
    }
}

#[test]
fn termagant_swarm_dies_into_tyranids_equal_to_its_power() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Termagant Swarm");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    assert_eq!(g.power(c), 2);
    murder(&mut g, c, first);
    let t = tokens(&g, 0, "Tyranid");
    assert_eq!(t.len(), 2);
    assert_eq!(g.def_of(t[0]).colors, GREEN);
}

#[test]
fn sekkuar_makes_a_graveborn_when_another_nontoken_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Sek'Kuar, Deathkeeper");
    let b = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, b, first);
    let t = tokens(&g, 0, "Graveborn");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (3, 1));
}

#[test]
fn mardu_strike_leader_attacks_for_a_black_warrior() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mardu Strike Leader");
    attack_with(&mut g, &[m]);
    let t = tokens(&g, 0, "Warrior");
    assert_eq!(t.len(), 1);
    assert_eq!(
        (g.power(t[0]), g.toughness(t[0]), g.def_of(t[0]).colors),
        (2, 1, BLACK)
    );
}

#[test]
fn skirsdag_high_priest_needs_a_death_and_two_taps_for_a_demon() {
    let mut g = game2();
    let p = put(&mut g, 0, "Skirsdag High Priest");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 1, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(p, 0, a)),
        "no creature died"
    );
    murder(&mut g, v, first);
    act(&mut g, Action::ActivateWith(p, 0, a));
    pay_cost(&mut g);
    settle(&mut g);
    assert!(g.obj(a).tapped && g.obj(b).tapped && g.obj(p).tapped);
    let d = tokens(&g, 0, "Demon");
    assert_eq!(d.len(), 1);
    assert_eq!((g.power(d[0]), g.def_of(d[0]).colors), (5, BLACK));
}

#[test]
fn grove_of_the_guardian_sacrifices_for_an_8_8() {
    let mut g = game2();
    let l = put(&mut g, 0, "Grove of the Guardian");
    let a = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(l, 0, a));
    pay_cost(&mut g);
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert_eq!(
        (g.power(e[0]), g.def_of(e[0]).colors),
        (8, [true, false, false, false, true])
    );
    assert!(g.keywords(e[0]).has(Keywords::VIGILANCE));
}

#[test]
fn voice_of_the_woods_taps_five_elves_for_a_7_7() {
    let mut g = game2();
    let v = put(&mut g, 0, "Voice of the Woods");
    for _ in 0..4 {
        put(&mut g, 0, "Llanowar Elves");
    }
    act(&mut g, Action::ActivateWith(v, 0, v));
    pay_cost(&mut g);
    settle(&mut g);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert!(g.keywords(e[0]).has(Keywords::TRAMPLE) && g.power(e[0]) == 7);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.has_subtype(x, "Elf") && g.obj(x).tapped)
            .count(),
        5
    );
}

#[test]
fn white_glove_gourmand_makes_food_after_a_human_dies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "White Glove Gourmand");
    cast_with(&mut g, c, first);
    let h = tokens(&g, 0, "Human Soldier");
    assert_eq!(h.len(), 2);
    assert_eq!(g.def_of(h[0]).colors, WHITE);
    murder(&mut g, h[0], first);
    advance(&mut g, |g| !tokens(g, 0, "Food").is_empty() || g.turn > 3);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn captain_of_the_watch_pumps_its_three_soldiers() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Captain of the Watch");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 3);
    assert_eq!(
        (g.power(s[0]), g.toughness(s[0]), g.def_of(s[0]).colors),
        (2, 2, WHITE)
    );
    assert!(g.keywords(s[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.power(c), 3, "not itself");
}

#[test]
fn mobilization_makes_soldiers_and_gives_every_soldier_vigilance() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mobilization");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert!(g.keywords(s[0]).has(Keywords::VIGILANCE) && g.def_of(s[0]).colors == WHITE);
    let theirs = put(&mut g, 1, "Captain of the Watch");
    assert!(g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn company_commander_makes_a_soldier_per_opponent() {
    // Four seats: three opponents, the non-adjacent one included.
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Company Commander");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 3);
}

#[test]
fn big_mother_mouser_dies_into_a_robot_per_counter() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Big Mother Mouser");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 2);
    murder(&mut g, c, first);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 2);
    assert!(g.def_of(r[0]).types.artifact && g.power(r[0]) == 1);
}

#[test]
fn architect_of_the_untamed_pays_eight_energy_for_a_beast() {
    let mut g = game2();
    let a = put(&mut g, 0, "Architect of the Untamed");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    assert!(!g.legal_actions().contains(&Action::Activate(a, 0)));
    g.players[0].energy = 8;
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    let b = tokens(&g, 0, "Beast");
    assert_eq!(b.len(), 1);
    assert!(g.def_of(b[0]).types.artifact && g.power(b[0]) == 6);
}

#[test]
fn automated_assembly_line_makes_a_tapped_robot() {
    let mut g = game2();
    let a = put(&mut g, 0, "Automated Assembly Line");
    g.players[0].energy = 3;
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 1);
    assert!(g.obj(r[0]).tapped && g.power(r[0]) == 3 && g.def_of(r[0]).types.artifact);
}

#[test]
fn marneus_calgar_draws_once_for_two_astartes() {
    let mut g = game2();
    let m = put(&mut g, 0, "Marneus Calgar");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    let a = tokens(&g, 0, "Astartes Warrior");
    assert_eq!(a.len(), 2);
    assert!(g.keywords(a[0]).has(Keywords::VIGILANCE) && g.def_of(a[0]).colors == WHITE);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn quintorius_makes_a_spirit_when_cards_leave_the_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Quintorius, Field Historian");
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (4, 2), "3/2 and +1/+0");
    assert_eq!(g.def_of(s[0]).colors, [true, false, false, true, false]);
}

#[test]
fn break_down_destroys_and_makes_a_junk_that_impulses() {
    let mut g = game2();
    let r = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Break Down");
    cast_with(&mut g, c, pick(vec![Target::Object(r)]));
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    let j = tokens(&g, 0, "Junk");
    assert_eq!(j.len(), 1);
    let top = *g.players[0].library.last().expect("a library");
    act(&mut g, Action::Activate(j[0], 0));
    settle(&mut g);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    assert!(tokens(&g, 0, "Junk").is_empty());
}

// ---- Batch 2 ----

#[test]
fn vitu_ghazi_guildmage_makes_a_centaur_then_populates_it() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vitu-Ghazi Guildmage");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Centaur").len(), 1);
    untap_all(&mut g, 0);
    act(&mut g, Action::Activate(v, 1));
    run(&mut g, first);
    let c = tokens(&g, 0, "Centaur");
    assert_eq!(c.len(), 2);
    assert_eq!((g.power(c[1]), g.def_of(c[1]).colors), (3, GREEN));
}

#[test]
fn tooth_and_claw_sacrifices_two_for_carnivore() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tooth and Claw");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    pay_cost(&mut g);
    settle(&mut g);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    let c = tokens(&g, 0, "Carnivore");
    assert_eq!(c.len(), 1);
    assert_eq!(
        (g.power(c[0]), g.toughness(c[0]), g.def_of(c[0]).colors),
        (3, 1, [false, false, false, true, false])
    );
    assert!(g.has_subtype(c[0], "Beast"));
}

#[test]
fn stable_wormhole_makes_a_tapped_new_planet_on_attack() {
    let mut g = game2();
    put(&mut g, 0, "Stable Wormhole");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b]);
    let p = tokens(&g, 0, "New Planet");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped && g.def_of(p[0]).types.land);
    assert!(g.has_subtype(p[0], "Planet"));
}

#[test]
fn new_planet_taps_for_any_color() {
    let mut g = game2();
    let d = hand(&mut g, 0, "David and Carol Marcus, Creators");
    cast_with(&mut g, d, first);
    let p = tokens(&g, 0, "New Planet");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
    g.objects[p[0].0 as usize].tapped = false;
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(p[0], 2));
    assert!(g.players[0].pool[0].colors[2]);
}

#[test]
fn subspace_anomaly_sacrifices_for_two_officers_and_a_planet() {
    let mut g = game2();
    let l = put(&mut g, 0, "Subspace Anomaly");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let o = tokens(&g, 0, "Officer");
    assert_eq!(o.len(), 2);
    assert_eq!(g.def_of(o[0]).colors, [false, false, false, true, false]);
    assert_eq!(tokens(&g, 0, "New Planet").len(), 1);
}

#[test]
fn iron_hills_blacksmith_makes_an_axe_that_equips_for_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Iron Hills Blacksmith");
    cast_with(&mut g, c, first);
    let axe = tokens(&g, 0, "Axe");
    assert_eq!(axe.len(), 1);
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(axe[0], 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
}

#[test]
fn crimson_caravaneer_makes_junk_hitting_a_far_opponent() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Crimson Caravaneer");
    attack_seat(&mut g, &[c], 2);
    assert_eq!(g.players[2].life, 40 - 2, "double strike, one each");
    assert_eq!(tokens(&g, 0, "Junk").len(), 2, "one per combat damage step");
}

#[test]
fn hero_of_precinct_one_makes_a_human_for_a_multicolored_spell() {
    let mut g = game2();
    put(&mut g, 0, "Hero of Precinct One");
    let c = hand(&mut g, 0, "Iraxxa, Empress of Mars");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Human").is_empty(), "Iraxxa is mono-red");
    let s = hand(&mut g, 0, "Sek'Kuar, Deathkeeper");
    cast_with(&mut g, s, first);
    let h = tokens(&g, 0, "Human");
    assert_eq!(h.len(), 1);
    assert_eq!(g.def_of(h[0]).colors, WHITE);
}

#[test]
fn iraxxa_battle_cries_its_attack() {
    let mut g = game2();
    let i = put(&mut g, 0, "Iraxxa, Empress of Mars");
    let b = put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(i));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((g.power(b), g.power(i)), (3, 5), "each other attacker gets +1/+0");
}

#[test]
fn lossarnach_captain_taps_and_makes_human_soldiers() {
    // Four seats: the target is the non-adjacent opponent's creature.
    let mut g = multi(4);
    put(&mut g, 1, "Grizzly Bears");
    let v = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lossarnach Captain");
    cast_with(&mut g, c, pick(vec![Target::Object(v)]));
    assert!(g.obj(v).tapped);
    turn_of(&mut g, 5, 0);
    let h = tokens(&g, 0, "Human Soldier");
    assert_eq!(h.len(), 1);
    assert_eq!(g.def_of(h[0]).colors, WHITE);
}

#[test]
fn patient_instructor_recruits_a_white_human_soldier() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Patient Instructor");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    let mut guard = 0;
    while !(g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)))
        || guard == 0
    {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Discard(_) => Action::Discard(b),
            Pending::Priority(_) => Action::PassPriority,
            _ => {
                let l = g.legal_actions();
                if l.contains(&Action::Pick(b)) {
                    Action::Pick(b)
                } else {
                    l[0]
                }
            }
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let h = tokens(&g, 0, "Human Soldier");
    assert_eq!(h.len(), 1);
    assert_eq!(g.def_of(h[0]).colors, WHITE);
}

#[test]
fn boomer_scrapper_makes_junk_and_grows_when_a_token_leaves() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Boomer Scrapper");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 39);
    let j = tokens(&g, 0, "Junk");
    assert_eq!(j.len(), 1);
    act(&mut g, Action::Activate(j[0], 0));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn syr_armont_puts_a_monster_role_on_another_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Syr Armont, the Redeemer");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(tokens(&g, 0, "Monster Role").len(), 1);
    assert_eq!(
        (g.power(b), g.toughness(b)),
        (4, 4),
        "2/2, +1/+1 Role, +1/+1 Armont"
    );
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert_eq!(g.power(c), 4, "not enchanted");
}

#[test]
fn charisma_bobblehead_makes_a_soldier_per_bobblehead() {
    let mut g = game2();
    let a = put(&mut g, 0, "Charisma Bobblehead");
    put(&mut g, 0, "Charisma Bobblehead");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 2);
    assert_eq!(g.def_of(s[0]).colors, WHITE);
}

#[test]
fn midnight_angel_armor_arrives_on_its_soldier() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Midnight Angel Armor");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (4, 4));
    assert!(g.keywords(s[0]).has(Keywords::FLYING) && g.keywords(s[0]).has(Keywords::VIGILANCE));
}

#[test]
fn ardoz_pumps_entering_creatures_and_makes_hasty_goblins() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Ardoz, Cobbler of War");
    cast_with(&mut g, a, first);
    assert_eq!(g.power(a), 3);
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    let gob = tokens(&g, 0, "Goblin");
    assert_eq!(gob.len(), 1);
    assert_eq!(g.power(gob[0]), 3, "1/1 +2/+0");
    assert!(
        g.keywords(gob[0]).has(Keywords::HASTE)
            && g.def_of(gob[0]).colors == [false, false, false, true, false]
    );
}

// ---- Batch 3 ----

#[test]
fn oath_of_eorl_makes_soldiers_then_knights_then_a_monarch() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Oath of Eorl");
    cast_with(&mut g, o, first);
    let h = tokens(&g, 0, "Human Soldier");
    assert_eq!(h.len(), 2);
    assert_eq!(g.def_of(h[0]).colors, WHITE);
    turn_of(&mut g, 5, 0);
    let k = tokens(&g, 0, "Human Knight");
    assert_eq!(k.len(), 2);
    assert!(g.keywords(k[0]).has(Keywords::HASTE) && g.keywords(k[0]).has(Keywords::TRAMPLE));
    g.start_turn(7, 0);
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => Action::Target(Target::Object(h[0])),
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.monarch.map(|(p, _)| p), Some(0));
    assert!(g.keywords(h[0]).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn sigarda_herons_grace_exiles_a_card_for_a_human_soldier() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sigarda, Heron's Grace");
    let x = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(s, 0, x));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Exile);
    let h = tokens(&g, 0, "Human Soldier");
    assert_eq!(h.len(), 1);
    assert!(
        g.keywords(h[0]).has(Keywords::HEXPROOF),
        "Humans you control have hexproof"
    );
    assert!(!g.keywords(s).has(Keywords::HEXPROOF), "Sigarda is an Angel");
}

#[test]
fn broodhatch_nantuko_makes_insects_for_damage_dealt() {
    let mut g = game2();
    let n = put(&mut g, 0, "Broodhatch Nantuko");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Object(n)));
    run(&mut g, yes_or_first);
    let i = tokens(&g, 0, "Insect");
    assert_eq!(i.len(), 3);
    assert_eq!(g.def_of(i[0]).colors, GREEN);
}

#[test]
fn restless_anchorage_attacks_for_a_map() {
    let mut g = game2();
    let l = put(&mut g, 0, "Restless Anchorage");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.keywords(l).has(Keywords::FLYING) && g.power(l) == 2);
    attack_with(&mut g, &[l]);
    let m = tokens(&g, 0, "Map");
    assert_eq!(m.len(), 1);
    assert!(g.def_of(m[0]).types.artifact);
}

#[test]
fn stingerquill_charm_makes_a_hasty_cadet() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Stingerquill Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    let cadet = tokens(&g, 0, "Cadet");
    assert_eq!(cadet.len(), 1);
    assert!(g.keywords(cadet[0]).has(Keywords::HASTE));
    assert!(g.has_subtype(cadet[0], "Wizard") && g.has_subtype(cadet[0], "Soldier"));
    assert_eq!((g.power(cadet[0]), g.def_of(cadet[0]).colors), (2, [false; 5]));
}

#[test]
fn semester_foreseer_casts_peer_review_for_a_cadet() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Semester Foreseer // Peer Review");
    cast_with(&mut g, c, first);
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    run(&mut g, first);
    assert!(!g.is_prepared(c));
    assert_eq!(tokens(&g, 0, "Cadet").len(), 1);
}

#[test]
fn fatehold_chronologist_enters_prepared_for_peer_review() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Fatehold Chronologist // Peer Review");
    cast_with(&mut g, c, first);
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    run(&mut g, first);
    assert_eq!(tokens(&g, 0, "Cadet").len(), 1);
}

#[test]
fn temporal_anomaly_mills_four_and_leaves_a_new_planet() {
    let mut g = game2();
    let l = put(&mut g, 0, "Temporal Anomaly");
    let lib = g.players[0].library.len();
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, first);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib - 4);
    let p = tokens(&g, 0, "New Planet");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
}
