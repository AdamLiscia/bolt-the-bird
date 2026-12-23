//! Lane bugs8: an Aura that returns from a graveyard or exile without being cast enters attached to
//! what its controller chooses (CR 303.4f), and stays where it is if it can't enchant anything
//! (CR 303.4g). Engine in bolt-core/src/game/w4c_bugs8.rs. Table helpers copied from w3_c_e.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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
    // No opening hands or draw: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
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

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

/// `name` on the battlefield under `p`'s control, attached to `on`.
fn enchant(g: &mut Game, p: usize, name: &str, on: ObjId) -> ObjId {
    let a = hand(g, p, name);
    let z = g.obj(on).zcc;
    assert!(g.put_aura_attached(a, on, z, p), "{name} attaches");
    a
}

fn attached(g: &Game, aura: ObjId, to: ObjId) -> bool {
    g.obj(aura).zone == Zone::Battlefield && g.obj(aura).attached_to == Some((to, g.obj(to).zcc))
}

/// How a test answers: its targets, its other choices (each taken whenever it's offered; else Yes,
/// else No, else the first), and what a returning Aura is attached to.
#[derive(Default)]
struct Plan {
    targets: Vec<ObjId>,
    prefer: Vec<Action>,
    host: Vec<Action>,
}

/// A returning Aura's question: who was asked, the Aura, and what was offered.
type Asked = (usize, ObjId, Vec<Action>);

/// Resolves everything by `plan`; returns the questions about returning Auras.
fn resolve(g: &mut Game, plan: &Plan) -> Vec<Asked> {
    let mut asked: Vec<Asked> = Vec::new();
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::ChooseTarget(_) => plan
                .targets
                .iter()
                .map(|&t| Action::Target(obj(t)))
                .chain([Action::No, Action::PassPriority])
                .find(|a| l.contains(a))
                .unwrap_or(l[0]),
            Pending::Decide(p) => match g.decision {
                Some(
                    Decision::AuraEntersAttachedTo { aura, .. }
                    | Decision::ExiledAuraEntersAttachedTo { aura, .. }
                    | Decision::GraveyardAuraEntersAttachedTo { aura, .. },
                ) => {
                    asked.push((p, aura, l.clone()));
                    let host = plan.host.iter().copied().find(|a| l.contains(a));
                    host.unwrap_or_else(|| panic!("no wanted host in {l:?}"))
                }
                _ => plan
                    .prefer
                    .iter()
                    .copied()
                    .chain([Action::Yes, Action::No])
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0]),
            },
            Pending::Divide(_) => l[0],
            _ if g.items.is_empty() && g.triggered.is_empty() => return asked,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn cast(g: &mut Game, card: ObjId, plan: &Plan) -> Vec<Asked> {
    act(g, Action::Cast(card));
    resolve(g, plan)
}

/// Seat 0 suspends Resurgent Belief, and casts it at its next upkeep.
fn belief(g: &mut Game, plan: &Plan) -> Vec<Asked> {
    let card = hand(g, 0, "Resurgent Belief");
    act(g, Action::Activate(card, 0));
    assert_eq!(resolve(g, &Plan::default()), []);
    assert_eq!(g.obj(card).zone, Zone::Exile, "suspended");
    g.objects[card.0 as usize].time_counters = 1;
    advance(g, |g| g.pending == Pending::FreeCast(0));
    let asked = cast(g, card, plan);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    asked
}

// ---- Resurgent Belief ----

#[test]
fn resurgent_belief_lets_you_choose_what_a_returning_aura_enchants() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, foe, "Grizzly Bears");
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        let honden = graveyard(&mut g, 0, "Honden of Seeing Winds");
        let other = graveyard(&mut g, foe, "Honden of Seeing Winds");
        let plan = Plan {
            host: vec![Action::Pick(theirs)],
            ..Plan::default()
        };
        let asked = belief(&mut g, &plan);
        assert_eq!(asked.len(), 1);
        assert_eq!((asked[0].0, asked[0].1), (0, stride));
        assert_eq!(
            asked[0].2,
            [Action::Pick(mine), Action::Pick(theirs)],
            "each creature on the battlefield, and it has to be one of them"
        );
        assert!(attached(&g, stride, theirs));
        assert_eq!(g.obj(stride).controller, 0);
        assert!(g.keywords(theirs).has(Keywords::FLYING));
        assert_eq!((g.power(theirs), g.power(mine)), (3, 2));
        assert_eq!(g.obj(honden).zone, Zone::Battlefield);
        assert_eq!(g.obj(other).zone, Zone::Graveyard, "your graveyard only");
    }
}

/// CR 303.4f-g: Courser of Kruphix enters at the same time, so the Aura can't enchant it.
#[test]
fn resurgent_belief_leaves_an_aura_with_nothing_to_enchant() {
    for n in [2, 4] {
        let mut g = multi(n);
        let courser = graveyard(&mut g, 0, "Courser of Kruphix");
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        assert_eq!(belief(&mut g, &Plan::default()), []);
        assert_eq!(g.obj(courser).zone, Zone::Battlefield);
        assert_eq!(g.obj(stride).zone, Zone::Graveyard);
    }
}

#[test]
fn an_aura_cant_choose_a_creature_that_returns_with_it() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let theirs = put(&mut g, foe, "Grizzly Bears");
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        let courser = graveyard(&mut g, 0, "Courser of Kruphix");
        let mantle = graveyard(&mut g, 0, "Spirit Mantle");
        let plan = Plan {
            host: vec![Action::Pick(theirs)],
            ..Plan::default()
        };
        let asked = belief(&mut g, &plan);
        assert_eq!(asked.len(), 2, "one Aura at a time");
        for (_, _, offered) in asked {
            assert_eq!(offered, [Action::Pick(theirs)]);
        }
        assert_eq!(g.obj(courser).zone, Zone::Battlefield);
        assert!(attached(&g, stride, theirs) && attached(&g, mantle, theirs));
    }
}

#[test]
fn a_returning_curse_enchants_the_player_you_choose() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears"); // no player: not offered
        let haze = graveyard(&mut g, 0, "Paradox Haze");
        let plan = Plan {
            host: vec![Action::ChoosePlayer(foe)],
            ..Plan::default()
        };
        let asked = belief(&mut g, &plan);
        let players: Vec<Action> = (0..n).map(Action::ChoosePlayer).collect();
        assert_eq!(asked, [(0, haze, players)]);
        assert_eq!(g.obj(haze).zone, Zone::Battlefield);
        assert_eq!(g.obj(haze).enchanted_player, Some(foe));
        assert_eq!(g.obj(haze).attached_to, None);
    }
}

// ---- one card returned ----

/// Wingspan Stride returned by `how` (given the Aura and the plan's host), with `foe`'s creature to
/// enchant and then with nothing to enchant.
fn returns_one(seats: &[(usize, usize)], how: impl Fn(&mut Game, ObjId, Plan) -> Vec<Asked>) {
    for &(n, foe) in seats {
        let mut g = multi(n);
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        let bears = put(&mut g, foe, "Grizzly Bears");
        let plan = Plan {
            host: vec![Action::Pick(bears)],
            ..Plan::default()
        };
        let asked = how(&mut g, stride, plan);
        assert_eq!(asked.len(), 1);
        assert!(asked[0].2.contains(&Action::Pick(bears)));
        assert!(attached(&g, stride, bears));
        assert_eq!(g.obj(stride).controller, 0);
    }
}

#[test]
fn sevinnes_reclamation_and_perennation_return_an_aura_attached() {
    returns_one(&[(2, 1), (4, 2)], |g, stride, mut plan| {
        let card = hand(g, 0, "Sevinne's Reclamation");
        plan.targets = vec![stride];
        cast(g, card, &plan)
    });
    returns_one(&[(2, 1), (4, 2)], |g, stride, mut plan| {
        let card = hand(g, 0, "Perennation");
        plan.targets = vec![stride];
        let asked = cast(g, card, &plan);
        let k = g.keywords(stride);
        assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
        asked
    });
    // Nothing to enchant: it stays in the graveyard.
    for name in ["Sevinne's Reclamation", "Perennation"] {
        let mut g = multi(2);
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        let card = hand(&mut g, 0, name);
        let plan = Plan {
            targets: vec![stride],
            ..Plan::default()
        };
        assert_eq!(cast(&mut g, card, &plan), []);
        assert_eq!(g.obj(stride).zone, Zone::Graveyard, "{name}");
        assert!(!g.keywords(stride).has(Keywords::HEXPROOF));
    }
}

#[test]
fn sun_titan_returns_an_aura_attached_and_other_cards_as_before() {
    returns_one(&[(2, 1), (4, 2)], |g, stride, mut plan| {
        let titan = hand(g, 0, "Sun Titan");
        plan.targets = vec![stride];
        cast(g, titan, &plan)
    });
    let mut g = multi(2);
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let titan = hand(&mut g, 0, "Sun Titan");
    let plan = Plan {
        targets: vec![ring],
        ..Plan::default()
    };
    assert_eq!(cast(&mut g, titan, &plan), []);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

/// "Enchant creature card in a graveyard": Animate Dead chooses among those.
#[test]
fn sun_titan_returns_animate_dead_onto_a_creature_card() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let dead = graveyard(&mut g, foe, "Serra Angel");
        let animate = graveyard(&mut g, 0, "Animate Dead");
        let titan = hand(&mut g, 0, "Sun Titan");
        let plan = Plan {
            targets: vec![animate],
            host: vec![Action::Pick(dead)],
            ..Plan::default()
        };
        let asked = cast(&mut g, titan, &plan);
        assert_eq!(asked, [(0, animate, vec![Action::Pick(dead)])]);
        assert_eq!(g.obj(dead).zone, Zone::Battlefield);
        assert_eq!(g.obj(dead).controller, 0);
        assert!(attached(&g, animate, dead));
        assert_eq!((g.power(dead), g.power(bears)), (3, 2));
    }
}

#[test]
fn rise_of_the_witch_king_and_emeria_shepherd_return_an_aura_attached() {
    returns_one(&[(2, 1), (4, 2)], |g, stride, mut plan| {
        let food = put(g, 0, "Hungry Ghoul");
        // The opponent with the wanted host keeps it: it has another creature to sacrifice.
        let foe = (1..g.n_players())
            .find(|&p| g.permanents(p).any(|x| Action::Pick(x) == plan.host[0]))
            .expect("the host's controller");
        let spare = put(g, foe, "Hungry Ghoul");
        plan.prefer = vec![Action::Pick(food), Action::Pick(spare), Action::Pick(stride)];
        let rise = hand(g, 0, "Rise of the Witch-king");
        cast(g, rise, &plan)
    });
    returns_one(&[(2, 1), (4, 2)], |g, stride, mut plan| {
        put(g, 0, "Emeria Shepherd");
        let plains = hand(g, 0, "Plains");
        plan.targets = vec![stride];
        act(g, Action::PlayLand(plains));
        resolve(g, &plan)
    });
}

#[test]
fn desecrate_reality_returns_an_aura_attached() {
    returns_one(&[(2, 1), (4, 2)], |g, stride, mut plan| {
        // Seven colorless mana for adamant.
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        for _ in 0..4 {
            put(g, 0, "Sol Ring");
        }
        let card = hand(g, 0, "Desecrate Reality");
        assert_eq!(g.def_of(stride).cost.mana_value() % 2, 1);
        plan.prefer = vec![Action::Pick(stride)];
        cast(g, card, &plan)
    });
}

// ---- several cards returned ----

#[test]
fn brought_back_returns_an_aura_and_a_creature_tapped_and_together() {
    for (n, foe) in [(2, 1), (4, 2)] {
        for flip in [false, true] {
            let mut g = multi(n);
            let theirs = put(&mut g, foe, "Grizzly Bears");
            let ghoul = graveyard(&mut g, 0, "Hungry Ghoul");
            let stride = graveyard(&mut g, 0, "Wingspan Stride");
            for c in [ghoul, stride] {
                let turn = g.turn;
                let o = &mut g.objects[c.0 as usize];
                (o.graveyard_turn, o.graveyard_from_battlefield) = (turn, true);
            }
            let card = hand(&mut g, 0, "Brought Back");
            let order = if flip { [stride, ghoul] } else { [ghoul, stride] };
            act(&mut g, Action::Cast(card));
            for c in order {
                act(&mut g, Action::Target(obj(c)));
            }
            let plan = Plan {
                host: vec![Action::Pick(theirs)],
                ..Plan::default()
            };
            let asked = resolve(&mut g, &plan);
            assert_eq!(asked, [(0, stride, vec![Action::Pick(theirs)])]);
            assert!(attached(&g, stride, theirs));
            assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
            assert!(g.obj(stride).tapped && g.obj(ghoul).tapped);
        }
    }
}

#[test]
fn eerie_ultimatum_attaches_its_auras_once_everything_is_chosen() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let theirs = put(&mut g, foe, "Grizzly Bears");
        let ghoul = graveyard(&mut g, 0, "Hungry Ghoul");
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let mantle = graveyard(&mut g, 0, "Spirit Mantle"); // not chosen
        let card = hand(&mut g, 0, "Eerie Ultimatum");
        let plan = Plan {
            prefer: vec![Action::Pick(ghoul), Action::Pick(stride), Action::Pick(ring)],
            host: vec![Action::Pick(theirs)],
            ..Plan::default()
        };
        let asked = cast(&mut g, card, &plan);
        assert_eq!(asked, [(0, stride, vec![Action::Pick(theirs)])]);
        assert!(attached(&g, stride, theirs));
        assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
        assert_eq!(g.obj(mantle).zone, Zone::Graveyard);
    }
}

#[test]
fn primevals_glorious_rebirth_returns_a_legendary_aura_attached() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let lady = put(&mut g, 0, "Ms. Bumbleflower"); // a legendary creature to cast it with
        let theirs = put(&mut g, foe, "Grizzly Bears");
        let wings = graveyard(&mut g, 0, "On Serra's Wings");
        let honden = graveyard(&mut g, 0, "Honden of Seeing Winds");
        let card = hand(&mut g, 0, "Primevals' Glorious Rebirth");
        let plan = Plan {
            host: vec![Action::Pick(lady)],
            ..Plan::default()
        };
        let asked = cast(&mut g, card, &plan);
        let both = vec![Action::Pick(lady), Action::Pick(theirs)];
        assert_eq!(asked, [(0, wings, both)]);
        assert!(attached(&g, wings, lady));
        assert_eq!(g.obj(honden).zone, Zone::Battlefield);
    }
}

#[test]
fn gerrards_hourglass_pendant_returns_an_aura_tapped_and_attached() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let theirs = put(&mut g, foe, "Grizzly Bears");
        let ghoul = graveyard(&mut g, 0, "Hungry Ghoul");
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        for c in [ghoul, stride] {
            let turn = g.turn;
            let o = &mut g.objects[c.0 as usize];
            (o.graveyard_turn, o.graveyard_from_battlefield) = (turn, true);
        }
        let pendant = put(&mut g, 0, "Gerrard's Hourglass Pendant");
        act(&mut g, Action::Activate(pendant, 0));
        let plan = Plan {
            host: vec![Action::Pick(theirs)],
            ..Plan::default()
        };
        let asked = resolve(&mut g, &plan);
        assert_eq!(asked, [(0, stride, vec![Action::Pick(theirs)])]);
        assert!(attached(&g, stride, theirs));
        assert!(g.obj(stride).tapped && g.obj(ghoul).tapped);
        assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
    }
}

#[test]
fn open_the_vaults_returns_a_curse_onto_a_player() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let bears = put(&mut g, foe, "Grizzly Bears");
        let haze = graveyard(&mut g, 0, "Paradox Haze");
        let stride = graveyard(&mut g, 0, "Wingspan Stride");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let vaults = hand(&mut g, 0, "Open the Vaults");
        let plan = Plan {
            host: vec![Action::ChoosePlayer(foe), Action::Pick(bears)],
            ..Plan::default()
        };
        assert_eq!(cast(&mut g, vaults, &plan).len(), 2);
        assert_eq!(g.obj(haze).enchanted_player, Some(foe));
        assert_eq!(g.obj(haze).zone, Zone::Battlefield);
        assert!(attached(&g, stride, bears));
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    }
}

#[test]
fn cleansing_meditation_returns_your_curse_onto_a_player() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let haze = put(&mut g, 0, "Paradox Haze");
        g.objects[haze.0 as usize].enchanted_player = Some(0);
        for _ in 0..7 {
            graveyard(&mut g, 0, "Opt");
        }
        let card = hand(&mut g, 0, "Cleansing Meditation");
        let plan = Plan {
            host: vec![Action::ChoosePlayer(foe)],
            ..Plan::default()
        };
        assert_eq!(cast(&mut g, card, &plan).len(), 1);
        assert_eq!(g.obj(haze).zone, Zone::Battlefield);
        assert_eq!(g.obj(haze).enchanted_player, Some(foe));
    }
}

// ---- from exile ----

#[test]
fn a_blinked_aura_can_move_to_another_creature() {
    for (n, foe) in [(2, 1), (4, 2)] {
        for name in ["Flicker of Fate", "Displacer Kitten"] {
            let mut g = multi(n);
            let mine = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, foe, "Grizzly Bears");
            let stride = enchant(&mut g, 0, "Wingspan Stride", mine);
            let spell = if name == "Displacer Kitten" {
                put(&mut g, 0, name);
                hand(&mut g, 0, "Divination")
            } else {
                hand(&mut g, 0, name)
            };
            let plan = Plan {
                targets: vec![stride],
                host: vec![Action::Pick(theirs)],
                ..Plan::default()
            };
            let asked = cast(&mut g, spell, &plan);
            assert_eq!(asked.len(), 1, "{name}");
            assert!(asked[0].2.contains(&Action::Pick(mine)));
            assert!(attached(&g, stride, theirs), "{name}");
            assert_eq!((g.power(mine), g.power(theirs)), (2, 3));
        }
    }
}

#[test]
fn oblivion_rings_aura_comes_back_where_its_owner_chooses() {
    for (n, foe) in [(2, 1), (4, 2)] {
        for hosts in [true, false] {
            let mut g = multi(n);
            let theirs = put(&mut g, foe, "Grizzly Bears");
            let stride = enchant(&mut g, foe, "Wingspan Stride", theirs);
            let ring = hand(&mut g, 0, "Oblivion Ring");
            let mut plan = Plan {
                targets: vec![stride],
                host: vec![Action::Pick(theirs)],
                ..Plan::default()
            };
            assert_eq!(cast(&mut g, ring, &plan), []);
            assert_eq!(g.obj(stride).zone, Zone::Exile);
            if !hosts {
                let murder = hand(&mut g, 0, "Murder");
                plan.targets = vec![theirs];
                cast(&mut g, murder, &plan);
            }
            let disenchant = hand(&mut g, 0, "Disenchant");
            plan.targets = vec![ring];
            let asked = cast(&mut g, disenchant, &plan);
            if hosts {
                assert_eq!(asked, [(foe, stride, vec![Action::Pick(theirs)])]);
                assert!(attached(&g, stride, theirs));
                assert_eq!(g.obj(stride).controller, foe);
            } else {
                assert_eq!(asked, []);
                assert_eq!(g.obj(stride).zone, Zone::Exile, "nothing to enchant");
            }
        }
    }
}

#[test]
fn primal_surge_goes_on_after_an_aura_and_stops_at_one_that_cant_enter() {
    for (n, foe) in [(2, 1), (4, 2)] {
        for hosts in [true, false] {
            let mut g = multi(n);
            let think = library(&mut g, 0, "Divination");
            let ring = library(&mut g, 0, "Sol Ring");
            let stride = library(&mut g, 0, "Wingspan Stride"); // on top
            let mut plan = Plan::default();
            if hosts {
                let theirs = put(&mut g, foe, "Grizzly Bears");
                plan.host = vec![Action::Pick(theirs)];
            }
            let card = hand(&mut g, 0, "Primal Surge");
            assert_eq!(cast(&mut g, card, &plan).len(), hosts as usize);
            if hosts {
                assert!(g.obj(stride).attached_to.is_some());
                assert_eq!(g.obj(ring).zone, Zone::Battlefield);
                assert_eq!(g.obj(think).zone, Zone::Exile, "not a permanent: it stops");
            } else {
                assert_eq!(g.obj(stride).zone, Zone::Exile);
                assert_eq!(g.obj(ring).zone, Zone::Library, "\"If you do\"");
            }
        }
    }
}
