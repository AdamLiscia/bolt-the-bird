//! Cards push 5, lane cost2: the cards core lane cost2's pieces unlock (src/scripts/w5_cost2.rs).
//! Helpers copied from tests/w5_post1.rs; tests/w5_core_cost2.rs plays the pieces themselves.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn bears(g: &mut Game, p: usize, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, "Grizzly Bears")).collect()
}

fn asks_waterbend(g: &Game) -> bool {
    matches!(
        g.decision,
        Some(Decision::PayWithObjects {
            cost: bolt_core::game::s16::ObjectsCost::W5cCost2Waterbend,
            ..
        })
    )
}

/// Picks `helpers` for the waterbend being asked, then `Yes` if it's still asked (mana pays the rest).
fn bend(g: &mut Game, helpers: &[ObjId]) {
    assert!(asks_waterbend(g), "{:?}", g.decision);
    for &h in helpers {
        act(g, Action::Pick(h));
    }
    if asks_waterbend(g) {
        act(g, Action::Yes);
    }
}

/// Activates waterbend ability `n` of `id` with `helpers`, then resolves with `f`.
fn waterbend(g: &mut Game, id: ObjId, n: usize, helpers: &[ObjId], f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    bend(g, helpers);
    run(g, f);
}

/// Seat 0 attacks seat `q` with a Llanowar Elves, then sneaks `card` in returning it at the
/// declare blockers step; then passes to the second main phase.
fn sneak_in(g: &mut Game, card: ObjId, q: usize) {
    let elf = put(g, 0, "Llanowar Elves");
    to_attacks(g);
    let at = Action::AttackPlayer(elf, q);
    act(g, if legal(g, at) { at } else { Action::Attack(elf) });
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0) && g.items.is_empty()
    });
    assert!(legal(g, Action::CastWith(card, elf)), "{:?}", g.legal_actions());
    act(g, Action::CastWith(card, elf));
    settle(g);
    assert_eq!(zone(g, elf), Zone::Hand);
    assert_eq!(zone(g, card), Zone::Battlefield);
    assert!(tapped(g, card), "it enters tapped");
    advance(g, |g| g.step == Step::Main2);
}

/// A tapped Grizzly Bears for seat `p` (for web-slinging).
fn tapped_bear(g: &mut Game, p: usize) -> ObjId {
    let b = put(g, p, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    b
}

/// Answers each target choice with the next of `want` (else yes, else the first legal action).
fn in_order(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut next = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(&t) = want.get(next) {
            if l.contains(&Action::Target(t)) {
                next += 1;
                return Action::Target(t);
            }
        }
        yes_or_first(g)
    }
}

fn target(x: ObjId) -> Target {
    Target::Object(x)
}

#[test]
fn every_lane_w5_cost2_card_is_supported() {
    for name in bolt_cards::scripts::W5_COST2_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Hatchery Sliver: [needs:copy] replicate granted to Sliver spells.
    // Tegwyll's Scouring: [needs:cost] flash by tapping three untapped fliers.
    // Catharsis, Vibrance: [needs:choice] which colors pay the hybrid pips (the payer's choice).
    // Celestial Reunion: [needs:choice] choose a creature type, then behold two of it.
    // Eirdu, Carrier of Dawn: [needs:cost] convoke granted to creature spells.
    // Jo Grant: [needs:cost] cycling granted to historic cards in hand.
    // Soul Immolation: [needs:cost] blight X as an additional cost.
    // Exterminate!: [needs:cost] replicate by tapping a Dalek.
    // Lunar Hatchling: [needs:cost] escape exiling a land you control.
    // Impending Flux, Frost Fair Lure Fish, Haunting Voyage: [needs:cost] foretell.
    // Raiding Schemes: [needs:copy] conspire granted to noncreature spells.
    // As Foretold: [needs:cost] {0} alternative cost by time counters.
    // Kindle the Inner Flame: [needs:other] a hasty token copy sacrificed at end step (its
    //   flashback-and-behold cost fits core lane meta4).
    // Arm-Mounted Anchor: [needs:other] discard two unless you discard a Pirate card.
    // Voldaren Estate, Master of Dark Rites, Hermitic Herbalist, White Lotus Hideout, Steelswarm
    //   Operator: [needs:mana] mana spendable only on these spells or abilities.
    // Singer of Swift Rivers: [needs:timing] flash for Merfolk spells.
    // Avatar Aang: [needs:trigger] "whenever you waterbend, earthbend, firebend, or airbend".
    // Secret of Bloodbending, The Dominion Bracelet: [needs:other] controlling another player.
    // Tezzeret, Betrayer of Flesh: [needs:cost] the first artifact ability each turn costs {2} less.
    // Foggy Swamp Visions, Crashing Wave: [needs:cost] waterbend {X} as an additional cost.
    // Katara, Water Tribe's Hope: [needs:cost] waterbend {X} on an activated ability.
    // Hama, the Bloodbender: [needs:cost] waterbend {X} as an alternative cost for an exiled card.
    // Yue, the Moon Spirit: [needs:cast] cast a noncreature spell from hand free (its waterbend fits).
    // Waterbending Lesson: [needs:cost] waterbend as a payment on resolution.
    // Watery Grasp: [needs:other] the enchanted creature's owner shuffles it into their library.
    // Invasion Submersible: [needs:other] exhaust that makes the Vehicle a creature for good.
    // Vault 112: Sadistic Simulation: [needs:cost] pay any amount of energy.
    // The Last Agni Kai, Electro, Assaulting Battery: [needs:mana] red mana kept between steps.
    // Grim Reaper's Sprint: [needs:cost] morbid cost reduction.
    // Moxite Refinery: [needs:cost] remove X counters as a cost.
    // Serpent of the Pass: [needs:timing] flash with three Lessons in your graveyard.
    // Conspiracy Theorist: [needs:other] cast a discarded card this turn.
    // Pearl-Ear, Imperial Advisor, Sami, Wildcat Captain: [needs:cost] affinity granted to spells.
    // Ultimate Nullification: [needs:other] exile all graveyards, then itself to the library bottom
    //   (its legendary-creature sacrifice fits W5cCost2Kind::LegendaryCreature).
    // Gwenom, Remorseless: [needs:cast] playing from the top paying life.
    // Iron Spider, Stark Upgrade: [needs:cost] remove counters from among artifacts.
    // Rite of Oblivion: [needs:cost] an additional sacrifice with flashback.
    // Urban Retreat: [needs:other] put this card from your hand onto the battlefield.
    // Weftwalking: [needs:cost] the first spell each turn free.
    // Close Encounter: [needs:choice] a creature or a warped card chosen as a cost.
    // Comet Crawler, Reno and Rude: [needs:other] "may sacrifice another creature or artifact" on
    //   a trigger.
    // Temporal Intervention: [needs:cost] void (a permanent left or a spell was warped this turn).
    // Raubahn, Bull of Ala Mhigo: [needs:cost] ward paying life equal to its power.
    // Serah Farron: [needs:cost] the first legendary creature spell each turn costs {2} less.
    // Chocobo Kick: [needs:other] twice the damage when kicked (its land-return kicker fits).
    // Radiant Lotus: [needs:cost] sacrifice one or more artifacts.
    // Basri, Tomorrow's Champion: [needs:cost] exert as a cost.
    // Cursecloth Wrappings: [needs:other] embalm granted to a graveyard card.
    // Skyseer's Chariot: [needs:cost] a tax on abilities of a chosen name.
    // Winter, Cursed Rider: [needs:other] ward for your artifacts; exile X artifact cards.
    // Boom Scholar: [needs:cost] other permanents' exhaust abilities cost {2} less.
    // Wickerfolk Indomitable: [needs:cost] a graveyard cast paying life and a sacrifice.
    // Wildborn Preserver: [needs:other] pay {X} as a trigger resolves.
    // Leyline Dowser: [needs:other] mill, then an instant or sorcery milled into hand.
    // Lashwhip Predator, Chitin Gravestalker: already scripted in w5_post1.rs.
}

#[test]
fn only_lane_w5_cost2_cards_use_the_cost2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_COST2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_cost2 != Default::default()
                || f.activated.iter().any(|a| a.w5c_cost2 != Default::default())
                || {
                    let s = format!(
                        "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                        f.spell,
                        f.kicked_spell,
                        f.modes,
                        f.triggers,
                        f.activated,
                        f.statics,
                        f.mana_ext.w3c_d,
                        f.lp_pb.w5c_meta4
                    );
                    s.contains("LaneW5cCost2") || s.contains("W5cCost2(")
                }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane cost2's pieces",
                d.name
            );
        }
    }
}

// ---- sneak on a permanent spell ----

#[test]
fn splinter_sneaks_in_attacking_and_pumps_other_ninjas_four_seats() {
    let mut g = game_with(4, 2);
    let s = hand(&mut g, 0, "Splinter, Hamato Yoshi");
    let saki = put(&mut g, 0, "Oroku Saki, Shredder Rising");
    assert_eq!(g.power(saki), 3);
    let lands = untapped_lands(&g, 0);
    sneak_in(&mut g, s, 2);
    assert_eq!(untapped_lands(&g, 0), lands - 1, "sneak {{B}}");
    assert_eq!(life(&g), vec![40, 40, 39, 40], "Splinter attacked seat 2");
    assert_eq!(g.power(s), 1, "not itself");
    assert_eq!(g.power(saki), 4, "another Ninja: +1/+1");
}

#[test]
fn foot_ninjas_sneak_in_and_gain_three_four_seats() {
    let mut g = game_with(4, 2);
    let f = hand(&mut g, 0, "Foot Ninjas");
    sneak_in(&mut g, f, 3);
    assert_eq!(life(&g), vec![43, 40, 40, 35]);
}

#[test]
fn oroku_saki_sneaks_in_and_draws_on_combat_damage_four_seats() {
    let mut g = game_with(4, 2);
    let o = hand(&mut g, 0, "Oroku Saki, Shredder Rising");
    let h = hand_size(&g, 0);
    sneak_in(&mut g, o, 2);
    assert_eq!(life(&g), vec![39, 40, 37, 40]);
    // -Saki +the returned Elf +a card
    assert_eq!(hand_size(&g, 0), h - 1 + 1 + 1);
}

// ---- waterbend on an activated ability ----

#[test]
fn waterbender_ascension_waterbends_unblockable_and_counts_quests() {
    let mut g = game_with(4, 0);
    let w = put(&mut g, 0, "Waterbender Ascension");
    let b = bears(&mut g, 0, 4);
    assert!(legal(&g, Action::Activate(w, 0)), "four helpers pay {{4}}");
    waterbend(&mut g, w, 0, &b, pick(vec![target(b[0])]));
    assert!(g.keywords(b[0]).has(Keywords::UNBLOCKABLE));
    // A creature deals combat damage to seat 2: a quest counter; the fourth draws.
    let mut g = game_with(4, 0);
    let w = put(&mut g, 0, "Waterbender Ascension");
    g.objects[w.0 as usize].quest = 3;
    let elf = put(&mut g, 0, "Llanowar Elves");
    let h = hand_size(&g, 0);
    attack_seat(&mut g, &[elf], 2);
    assert_eq!(g.objects[w.0 as usize].quest, 4);
    assert_eq!(hand_size(&g, 0), h + 1);
}

#[test]
fn katara_bending_prodigy_draws_and_grows_when_tapped() {
    let mut g = game_with(2, 0);
    let k = put(&mut g, 0, "Katara, Bending Prodigy");
    let b = bears(&mut g, 0, 5);
    assert!(
        legal(&g, Action::Activate(k, 0)),
        "Katara and five Bears pay {{6}}"
    );
    let h = hand_size(&g, 0);
    let mut helpers = b.clone();
    helpers.push(k);
    waterbend(&mut g, k, 0, &helpers, first);
    assert_eq!(hand_size(&g, 0), h + 1);
    assert!(tapped(&g, k), "she helped");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.objects[k.0 as usize].counters, 1, "tapped at your end step");
}

#[test]
fn north_pole_patrol_waterbends_to_tap_an_opponents_creature_four_seats() {
    let mut g = game_with(4, 0);
    let n = put(&mut g, 0, "North Pole Patrol");
    let b = bears(&mut g, 0, 3);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    waterbend(&mut g, n, 1, &b, pick(vec![target(theirs)]));
    assert!(tapped(&g, theirs) && tapped(&g, n));
    // {T}: untap another permanent you control.
    let n2 = put(&mut g, 0, "North Pole Patrol");
    act(&mut g, Action::Activate(n2, 0));
    run(&mut g, pick(vec![target(b[0])]));
    assert!(!tapped(&g, b[0]));
}

#[test]
fn water_tribe_rallier_finds_a_small_creature() {
    let mut g = game_with(2, 0);
    let r = put(&mut g, 0, "Water Tribe Rallier");
    for _ in 0..4 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    }
    let b = bears(&mut g, 0, 4);
    let mut helpers = b.clone();
    helpers.push(r);
    let h = hand_size(&g, 0);
    waterbend(&mut g, r, 0, &helpers, pick_card);
    assert_eq!(hand_size(&g, 0), h + 1);
}

#[test]
fn flexible_waterbender_becomes_five_two() {
    let mut g = game_with(2, 1);
    let f = put(&mut g, 0, "Flexible Waterbender");
    waterbend(&mut g, f, 0, &[f], first);
    assert_eq!((g.power(f), g.toughness(f)), (5, 2));
    assert!(g.keywords(f).has(Keywords::VIGILANCE));
}

#[test]
fn foggy_swamp_vinebender_grows_only_on_your_turn() {
    let mut g = game_with(2, 1);
    let v = put(&mut g, 0, "Foggy Swamp Vinebender");
    assert!(legal(&g, Action::Activate(v, 0)));
    act(&mut g, Action::Activate(v, 0));
    bend(&mut g, &[]);
    settle(&mut g);
    assert_eq!(g.objects[v.0 as usize].counters, 1);
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    for _ in 0..5 {
        put(&mut g, 0, "Forest");
    }
    assert!(!legal(&g, Action::Activate(v, 0)), "only during your turn");
}

#[test]
fn geyser_leaper_loots() {
    let mut g = game_with(2, 0);
    let l = put(&mut g, 0, "Geyser Leaper");
    let b = bears(&mut g, 0, 3);
    let mut helpers = b.clone();
    helpers.push(l);
    let h = hand_size(&g, 0);
    let gy = g.players[0].graveyard.len();
    waterbend(&mut g, l, 0, &helpers, first);
    assert_eq!(hand_size(&g, 0), h);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn giant_koi_waterbends_unblockable() {
    let mut g = game_with(2, 0);
    let k = put(&mut g, 0, "Giant Koi");
    let b = bears(&mut g, 0, 2);
    assert!(legal(&g, Action::Activate(k, 0)));
    waterbend(&mut g, k, 0, &[b[0], b[1], k], first);
    assert!(g.keywords(k).has(Keywords::UNBLOCKABLE));
}

// ---- waterbend as a spell's additional cost ----

#[test]
fn benevolent_river_spirit_waterbends_five() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Benevolent River Spirit");
    let b = bears(&mut g, 0, 4);
    assert!(!legal(&g, Action::Cast(c)), "{{U}}{{U}} + {{5}}: four helpers");
    let r = put(&mut g, 0, "Darksteel Relic");
    assert!(legal(&g, Action::Cast(c)));
    act(&mut g, Action::Cast(c));
    let mut helpers = b.clone();
    helpers.push(r);
    bend(&mut g, &helpers);
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn ruinous_waterbending_paid_gains_a_life_per_death_four_seats() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Swamp");
    bears(&mut g, 1, 1);
    bears(&mut g, 2, 1);
    let c = hand(&mut g, 0, "Ruinous Waterbending");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(life(&g)[0], 40, "not paid: no life");
    assert!(g.permanents(1).all(|x| g.def_of(x).name != "Grizzly Bears"));
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Swamp");
    bears(&mut g, 1, 1);
    bears(&mut g, 2, 2);
    let mine = bears(&mut g, 0, 4);
    let c = hand(&mut g, 0, "Ruinous Waterbending");
    assert!(legal(&g, Action::CastKicked(c)));
    act(&mut g, Action::CastKicked(c));
    bend(&mut g, &mine);
    settle(&mut g);
    assert_eq!(life(&g), vec![47, 40, 40, 40], "seven creatures died");
    put(&mut g, 0, "Mountain");
    let dies_later = put(&mut g, 3, "Llanowar Elves");
    bolt(&mut g, target(dies_later));
    assert_eq!(life(&g)[0], 48, "this turn");
}

#[test]
fn spirit_water_revival_draws_two_or_seven() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Spirit Water Revival");
    let h = hand_size(&g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h - 1 + 2);
    assert_eq!(zone(&g, c), Zone::Exile);
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Spirit Water Revival");
    let gy = graveyard(&mut g, 0, "Grizzly Bears");
    let b = bears(&mut g, 0, 6);
    let h = hand_size(&g, 0);
    act(&mut g, Action::CastKicked(c));
    bend(&mut g, &b);
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h - 1 + 7);
    assert_ne!(zone(&g, gy), Zone::Graveyard, "shuffled in");
    assert_eq!(zone(&g, c), Zone::Exile);
    assert!(format!("{:?}", g.emblems).contains("NoMaxHandSize"));
}

// ---- web-slinging ----

#[test]
fn silk_web_slings_and_makes_citizens() {
    let mut g = game_with(2, 2);
    let tb = tapped_bear(&mut g, 0);
    let s = hand(&mut g, 0, "Silk, Web Weaver");
    act(&mut g, Action::CastWith(s, tb));
    settle(&mut g);
    assert_eq!(zone(&g, s), Zone::Battlefield);
    assert_eq!(zone(&g, tb), Zone::Hand);
    act(&mut g, Action::Cast(tb));
    settle(&mut g);
    assert_eq!(
        g.permanents(0).filter(|&x| g.is_token(x)).count(),
        1,
        "a Human Citizen"
    );
}

#[test]
fn spider_man_india_grows_a_creature_on_each_creature_spell() {
    let mut g = game_with(2, 2);
    let i = put(&mut g, 0, "Spider-Man India");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![target(i)]));
    assert_eq!(g.objects[i.0 as usize].counters, 1);
    assert!(g.keywords(i).has(Keywords::FLYING));
    let tb = tapped_bear(&mut g, 0);
    let i2 = hand(&mut g, 0, "Spider-Man India");
    assert!(
        legal(&g, Action::CastWith(i2, tb)),
        "web-slinging {{1}}{{G}}{{W}}"
    );
}

#[test]
fn spider_uk_draws_after_two_creatures_entered() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Spider-UK");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    let lib = library(&g, 0);
    let mut g2 = g.clone();
    advance(&mut g, |g| g.active == 1);
    assert_eq!((library(&g, 0), life(&g)[0]), (lib, 40), "only one entered");
    let e = hand(&mut g2, 0, "Llanowar Elves");
    act(&mut g2, Action::Cast(e));
    settle(&mut g2);
    advance(&mut g2, |g| g.active == 1);
    assert_eq!((library(&g2, 0), life(&g2)[0]), (lib - 1, 42));
}

#[test]
fn spiders_man_gains_and_makes_spiders_only_when_web_slung() {
    let mut g = game_with(2, 3);
    let s = hand(&mut g, 0, "Spiders-Man, Heroic Horde");
    act(&mut g, Action::Cast(s));
    settle(&mut g);
    assert_eq!(life(&g)[0], 40);
    let tb = tapped_bear(&mut g, 0);
    let s2 = hand(&mut g, 0, "Spiders-Man, Heroic Horde");
    act(&mut g, Action::CastWith(s2, tb));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 2);
}

#[test]
fn spider_man_brooklyn_visionary_web_slings_for_a_land() {
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Forest"), Zone::Library);
    let tb = tapped_bear(&mut g, 0);
    let s = hand(&mut g, 0, "Spider-Man, Brooklyn Visionary");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::CastWith(s, tb));
    run(&mut g, pick_card);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
}

#[test]
fn spider_man_web_slinger_web_slings_for_white() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let tb = tapped_bear(&mut g, 0);
    let s = hand(&mut g, 0, "Spider-Man, Web-Slinger");
    assert!(!legal(&g, Action::Cast(s)));
    act(&mut g, Action::CastWith(s, tb));
    settle(&mut g);
    assert_eq!(zone(&g, s), Zone::Battlefield);
}

// ---- cost conditions ----

#[test]
fn mental_modulation_costs_one_less_on_your_turn() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    let theirs = put(&mut g, 1, "Darksteel Relic");
    let c = hand(&mut g, 0, "Mental Modulation");
    let c2 = hand(&mut g, 0, "Mental Modulation");
    let h = hand_size(&g, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![target(theirs)]));
    assert!(tapped(&g, theirs));
    assert_eq!(hand_size(&g, 0), h - 1 + 1);
    put(&mut g, 0, "Island");
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(!legal(&g, Action::Cast(c2)), "{{1}}{{U}} on their turn");
    put(&mut g, 0, "Island");
    assert!(legal(&g, Action::Cast(c2)));
}

#[test]
fn swampsnare_trap_costs_one_less_at_a_flier() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Swamp");
    put(&mut g, 0, "Swamp");
    let c = hand(&mut g, 0, "Swampsnare Trap");
    let bear = put(&mut g, 2, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(c)), "{{2}}{{B}}");
    let angel = put(&mut g, 2, "Serra Angel");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![target(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (-1, 1));
    let _ = bear;
}

#[test]
fn grow_extra_arms_costs_one_less_at_a_spider() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Grow Extra Arms");
    put(&mut g, 1, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(c)));
    let spider = put(&mut g, 1, "Spider-Man, Web-Slinger");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![target(spider)]));
    assert_eq!(g.power(spider), 7);
}

#[test]
fn roadside_blowout_costs_two_less_at_mana_value_one_four_seats() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Roadside Blowout");
    put(&mut g, 2, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(c)));
    let elf = put(&mut g, 2, "Llanowar Elves");
    put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![target(elf)]));
    assert_eq!(zone(&g, elf), Zone::Hand);
    assert_eq!(g.objects[elf.0 as usize].owner, 2);
}

#[test]
fn razorlash_transmogrant_returns_cheaply_against_one_opponents_nonbasics_four_seats() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Swamp");
    put(&mut g, 0, "Swamp");
    let r = graveyard(&mut g, 0, "Razorlash Transmogrant");
    for p in [1, 3] {
        put(&mut g, p, "Command Tower");
        put(&mut g, p, "Reliquary Tower");
    }
    assert!(!legal(&g, Action::Activate(r, 0)), "two and two: {{4}}{{B}}{{B}}");
    for name in ["Command Tower", "Reliquary Tower", "Ancient Den", "Command Tower"] {
        put(&mut g, 2, name);
    }
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(zone(&g, r), Zone::Battlefield);
    assert_eq!(g.objects[r.0 as usize].counters, 1);
}

#[test]
fn thaumaton_torpedo_destroys_a_nonland_permanent() {
    let mut g = game_with(4, 0);
    let t = put(&mut g, 0, "Thaumaton Torpedo");
    for _ in 0..5 {
        put(&mut g, 0, "Plains");
    }
    assert!(
        !legal(&g, Action::Activate(t, 0)),
        "no Spacecraft attacked: {{6}}"
    );
    put(&mut g, 0, "Plains");
    let anthem = put(&mut g, 2, "Glorious Anthem");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![target(anthem)]));
    assert_eq!(zone(&g, anthem), Zone::Graveyard);
    assert_eq!(zone(&g, t), Zone::Graveyard);
}

// ---- sacrifice and exile costs ----

#[test]
fn nyxborn_behemoth_costs_less_for_enchantments_and_sacrifices_one() {
    let mut g = game_with(2, 0);
    for _ in 0..5 {
        put(&mut g, 0, "Forest");
    }
    let c = hand(&mut g, 0, "Nyxborn Behemoth");
    let a1 = put(&mut g, 0, "Glorious Anthem");
    assert!(!legal(&g, Action::Cast(c)));
    for _ in 0..3 {
        put(&mut g, 0, "Glorious Anthem");
    }
    // {10}{G}{G} less 12.
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    for _ in 0..2 {
        put(&mut g, 0, "Forest");
    }
    assert!(!legal(&g, Action::ActivateWith(c, 0, c)), "another enchantment");
    act(&mut g, Action::ActivateWith(c, 0, a1));
    settle(&mut g);
    assert_eq!(zone(&g, a1), Zone::Graveyard);
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn ice_cream_kitty_sacrifices_another_creature_or_token() {
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Ice Cream Kitty");
    let b = put(&mut g, 0, "Grizzly Bears");
    let relic = put(&mut g, 0, "Darksteel Relic");
    assert!(!legal(&g, Action::ActivateWith(k, 0, k)) && !legal(&g, Action::ActivateWith(k, 0, relic)));
    let h = hand_size(&g, 0);
    act(&mut g, Action::ActivateWith(k, 0, b));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), h + 1);
    act(&mut g, Action::Activate(k, 1));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn reclamation_specialist_sacrifices_an_artifact_creature() {
    let mut g = game_with(2, 1);
    let r = put(&mut g, 0, "Reclamation Specialist");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 0, "Ornithopter");
    assert!(!legal(&g, Action::ActivateWith(r, 0, b)));
    assert!(legal(&g, Action::ActivateWith(r, 0, r)), "itself");
    act(&mut g, Action::ActivateWith(r, 0, t));
    settle(&mut g);
    assert_eq!(zone(&g, t), Zone::Graveyard);
}

#[test]
fn slagdrill_scrapper_sacrifices_another_artifact_or_land() {
    let mut g = game_with(2, 1);
    let s = put(&mut g, 0, "Slagdrill Scrapper");
    let b = put(&mut g, 0, "Grizzly Bears");
    let land = g.permanents(0).find(|&x| g.has_subtype(x, "Forest")).unwrap();
    assert!(!legal(&g, Action::ActivateWith(s, 0, b)) && !legal(&g, Action::ActivateWith(s, 0, s)));
    let h = hand_size(&g, 0);
    act(&mut g, Action::ActivateWith(s, 0, land));
    settle(&mut g);
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), h + 1);
}

#[test]
fn rust_harvester_exiles_an_artifact_card_and_pings_four_seats() {
    let mut g = game_with(4, 1);
    let r = put(&mut g, 0, "Rust Harvester");
    let relic = graveyard(&mut g, 0, "Darksteel Relic");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::ActivateWith(r, 0, b)));
    act(&mut g, Action::ActivateWith(r, 0, relic));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, relic), Zone::Exile);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn earthrumbler_exiles_an_artifact_or_creature_card_to_animate() {
    let mut g = game_with(2, 0);
    let e = put(&mut g, 0, "Earthrumbler");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::ActivateWith(e, 0, bolt)));
    act(&mut g, Action::ActivateWith(e, 0, b));
    settle(&mut g);
    assert!(g.types_of(e).creature);
    assert_eq!(zone(&g, b), Zone::Exile);
}

// ---- core lane meta4's object costs ----

#[test]
fn stomped_by_the_foot_kicked_by_an_artifact() {
    let mut g = game_with(2, 1);
    let relic = put(&mut g, 0, "Darksteel Relic");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Stomped by the Foot");
    act(&mut g, Action::CastWith(c, relic));
    run(&mut g, pick(vec![target(big)]));
    assert_eq!(zone(&g, relic), Zone::Graveyard);
    assert_eq!(g.toughness(big), 1, "-5/-5");
}

#[test]
fn vaynes_treachery_kicked_gives_minus_six() {
    let mut g = game_with(2, 2);
    let b = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Vayne's Treachery");
    act(&mut g, Action::CastWith(c, b));
    run(&mut g, pick(vec![target(big)]));
    assert_eq!(zone(&g, big), Zone::Graveyard);
    let c2 = hand(&mut g, 0, "Vayne's Treachery");
    let big2 = put(&mut g, 1, "Colossal Dreadmaw");
    act(&mut g, Action::Cast(c2));
    run(&mut g, pick(vec![target(big2)]));
    assert_eq!(g.toughness(big2), 4);
}

#[test]
fn pumpkin_bombardment_discards_or_pays_two() {
    let mut g = game_with(2, 1);
    let card = hand(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Pumpkin Bombardment");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastWith(c, card));
    run(&mut g, pick(vec![target(b)]));
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    let c = hand(&mut g, 0, "Pumpkin Bombardment");
    let lands = untapped_lands(&g, 0);
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![target(b)]));
    assert_eq!(untapped_lands(&g, 0), lands - 3);
}

#[test]
fn magmatic_insight_discards_a_land_card() {
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Magmatic Insight");
    let spell = hand(&mut g, 0, "Divination");
    assert!(!legal(&g, Action::CastWith(c, spell)) && !legal(&g, Action::Cast(c)));
    let land = hand(&mut g, 0, "Mountain");
    let h = hand_size(&g, 0);
    act(&mut g, Action::CastWith(c, land));
    settle(&mut g);
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), h - 2 + 2);
}

// ---- lane D counts ----

#[test]
fn rime_chill_costs_less_per_color_and_stuns_two() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Rime Chill");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Spider-Man India");
    put(&mut g, 0, "Oroku Saki, Shredder Rising");
    put(&mut g, 0, "Geyser Leaper");
    // Green, white, black, blue: {6}{U} less 4 is {2}{U}.
    assert!(!legal(&g, Action::Cast(c)));
    put(&mut g, 0, "Island");
    let a = put(&mut g, 2, "Serra Angel");
    let d = put(&mut g, 3, "Colossal Dreadmaw");
    act(&mut g, Action::Cast(c));
    run(&mut g, in_order(vec![target(a), target(d)]));
    assert!(tapped(&g, a) && tapped(&g, d));
    assert_eq!(
        (g.objects[a.0 as usize].stun, g.objects[d.0 as usize].stun),
        (1, 1)
    );
}

#[test]
fn wildvine_pummeler_costs_less_per_color() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Forest");
    }
    let c = hand(&mut g, 0, "Wildvine Pummeler");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Spider-Man India");
    put(&mut g, 0, "Oroku Saki, Shredder Rising");
    put(&mut g, 0, "Geyser Leaper");
    put(&mut g, 0, "Ice Cream Kitty");
    assert!(
        !legal(&g, Action::Cast(c)),
        "green, white, black, blue: {{2}}{{G}}"
    );
    put(&mut g, 0, "Rust Harvester");
    assert!(legal(&g, Action::Cast(c)), "red too: {{1}}{{G}}");
}

#[test]
fn fungal_colossus_costs_less_per_differently_named_land() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Fungal Colossus");
    for name in ["Island", "Plains", "Swamp", "Mountain", "Command Tower"] {
        put(&mut g, 0, name);
    }
    // Six names: {6}{G} less 6, though seven lands are untapped.
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), lands - 1);
}

#[test]
fn survey_mechan_costs_less_per_differently_named_land_four_seats() {
    let mut g = game_with(4, 1);
    let m = put(&mut g, 0, "Survey Mechan");
    // Five names: {10} less 5.
    assert!(legal(&g, Action::Activate(m, 0)));
    let h = hand_size(&g, 2);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, in_order(vec![Target::Player(3), Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 43, 37]);
    assert_eq!(hand_size(&g, 2), h + 3);
    assert_eq!(untapped_lands(&g, 0), 0);
}

#[test]
fn sanguine_indulgence_costs_three_less_after_three_life() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    let c = hand(&mut g, 0, "Sanguine Indulgence");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let e = graveyard(&mut g, 0, "Llanowar Elves");
    assert!(!legal(&g, Action::Cast(c)));
    let k = put(&mut g, 0, "Ice Cream Kitty");
    put(&mut g, 0, "Swamp");
    put(&mut g, 0, "Swamp");
    act(&mut g, Action::Activate(k, 1));
    settle(&mut g);
    assert!(legal(&g, Action::Cast(c)), "gained 3: {{B}}");
    act(&mut g, Action::Cast(c));
    run(&mut g, in_order(vec![target(b), target(e)]));
    assert_eq!((zone(&g, b), zone(&g, e)), (Zone::Hand, Zone::Hand));
}

#[test]
fn tamiyos_logbook_costs_less_per_other_artifact() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    let l = put(&mut g, 0, "Tamiyo's Logbook");
    for _ in 0..4 {
        put(&mut g, 0, "Darksteel Relic");
    }
    assert!(!legal(&g, Action::Activate(l, 0)), "{{5}}{{U}} less 4");
    put(&mut g, 0, "Ornithopter");
    assert!(legal(&g, Action::Activate(l, 0)));
}

#[test]
fn pteramander_adapts_cheaper_per_instant_and_sorcery() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    let p = put(&mut g, 0, "Pteramander");
    for name in [
        "Lightning Bolt",
        "Divination",
        "Opt",
        "Shock",
        "Lightning Bolt",
        "Divination",
    ] {
        graveyard(&mut g, 0, name);
    }
    assert!(!legal(&g, Action::Activate(p, 0)), "{{7}}{{U}} less 6");
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.objects[p.0 as usize].counters, 4);
}

#[test]
fn starport_security_costs_less_with_a_countered_creature() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    let s = put(&mut g, 0, "Starport Security");
    let b = put(&mut g, 1, "Grizzly Bears");
    assert!(!legal(&g, Action::Activate(s, 0)));
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![target(b)]));
    assert!(tapped(&g, b));
}

#[test]
fn own_the_day_costs_less_per_opponent_attacked_four_seats() {
    let mut g = game_with(4, 0);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let elf2 = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Own the Day");
    for _ in 0..4 {
        put(&mut g, 0, "Mountain");
    }
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(elf, 1));
    act(&mut g, Action::AttackPlayer(elf2, 3));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(tapped(&g, elf));
    // Two opponents attacked: {4}{R}{R} less 2.
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(!tapped(&g, elf) && !tapped(&g, elf2));
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.active != 0
    });
    assert_eq!(g.active, 0, "an additional combat");
}

#[test]
fn terrific_team_up_two_creatures_bite_one() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Terrific Team-Up");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    assert!(!legal(&g, Action::Cast(c)), "{{3}}{{G}}");
    put(&mut g, 0, "Spider-Man India");
    act(&mut g, Action::Cast(c));
    run(&mut g, in_order(vec![target(big), target(a), target(b)]));
    assert_eq!(g.objects[big.0 as usize].damage, 3 + 2, "each +1/+0 first");
}
