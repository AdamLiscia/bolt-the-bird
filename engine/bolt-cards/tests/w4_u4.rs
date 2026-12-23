//! Cards push 4, lane U4. Scripts in src/scripts/w4_u4.rs. Helpers copied from handoff/push4/test_helpers.rs.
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

#[test]
fn every_lane_w4_u4_card_is_supported() {
    // Parked, one line per card:
    // Anger: [needs:other] "as long as this card is in your graveyard and you control a Mountain" haste: statics work only from the battlefield.
    // Colossus Hammer: [needs:other] "loses flying" on the equipped creature: a static can only add keywords.
    // Marvin, Murderous Mimic: [needs:other] has all activated abilities of your other creatures: no such static.
    // Silvan Reveler: [needs:zone-cast] puts the land discarded this way onto the battlefield, and no "you may pay, return this from your graveyard" on its own landfall there.
    // Gimli of the Glittering Caves: [needs:keyword-trigger] "another legendary creature you control enters": a restricting filter on "that creature" doesn't stop the trigger from going on the stack.
    // Lord of the Accursed: [needs:other] all Zombies gain menace: PumpAllSubtypeEot takes no keywords.
    // Hit the Mother Lode: [needs:count] tokens equal to 10 minus the discovered card's mana value: Discover doesn't report it.
    // Hostage Taker: [needs:zone-cast] cast the exiled card for as long as it stays exiled, with mana of any type.
    // Brave the Sands: [needs:other] each creature can block an additional creature.
    // Necromantic Selection: [needs:choice] return a creature card put into a graveyard this way.
    // Gollum, Obsessed Stalker: [needs:count] each opponent dealt combat damage this game by a creature with this name: not tracked.
    // Shadrix Silverquill: [needs:branch][needs:token=2/1 white and black Inkling with flying] choose two, each mode targeting a different player.
    // Leyline Tyrant: [needs:cost] keeps only unspent red mana, and "pay any amount of {R}" with a reflexive target.
    // Planar Genesis: [needs:choice] no "land onto the battlefield, else a card to hand" look.
    // Kefka, Dancing Mad: [needs:zone-cast] casts any number from cards exiled at random, then each owner loses life equal to the mana value.
    // Arixmethes, Slumbering Isle: [needs:counters] a land and not a creature while it has slumber counters.
    // Parapet Thrasher: [needs:multiplayer] "deal combat damage to an opponent": YourSubtypeDealCombatDamageToPlayer triggers once a step and doesn't know which opponent.
    // Rampaging Yao Guai: [needs:choice] any number of targets with total mana value X or less.
    // Ultima, Origin of Oblivion: [needs:counters] a blight counter that keeps changing the land, and an extra {C} for each land tapped for {C}.
    // Rooftop Storm: [needs:cost] free_subtype_spells ignores changelings, isn't limited to creature spells and is always free, not "you may".
    // Through the Forest Gate: [needs:choice] any number of lands from the top twenty onto the battlefield tapped, then shuffle: TopLandsTappedProliferateShort can also proliferate and doesn't shuffle.
    // Charred Foyer // Warped Space: [needs:cost] once each turn {0} instead of the mana cost for a spell cast from exile.
    // Clockspinning: [needs:counters] choose a kind of counter on a permanent or suspended card, then add or remove one.
    // Guardian Augmenter: [needs:other] no static scope for commanders you control.
    // Hooded Hydra: [needs:counters] five counters as it's turned face up (not a trigger), and a morph that can also be cast for {X}.
    // Waterlogged Teachings // Inundated Archive: [needs:choice] SearchFor has no "instant card or card with flash".
    // Kinetic Ooze: [needs:branch] rest of the trigger only if X is 5 or 10 or more, and doubling counters on any number of targets.
    // Satoru, the Infiltrator: [needs:keyword-trigger] one trigger for this and/or other nontoken creatures entering, if none was cast or no mana was spent.
    // Weathered Sentinels: [needs:multiplayer] attacks, despite defender, only players who attacked you during their last turn.
    // Ruxa, Patient Professor: [needs:other] no filter or scope for "no abilities", nor damage as though it weren't blocked.
    // Songbirds' Blessing: [needs:choice] reveal until an Aura card, then onto the battlefield or into hand.
    // The Wanderer: [needs:other] prevent noncombat damage to you and to your other permanents: prevent_noncombat_to_others is creatures only.
    // Selective Obliteration: [needs:choice] each player chooses a color, then exile permanents by it.
    // Clive, Ifrit's Dominant // Ifrit, Warden of Inferno: [needs:count] draw cards equal to your devotion to red after an optional discard of your hand.
    // Inquisitor's Flail: [needs:other] doubles combat damage dealt by, and dealt to, the equipped creature.
    // Fiendlash: [needs:keyword-trigger] no "equipped creature is dealt damage" trigger.
    // K-9, Mark I: [needs:other] ward {1} for other legendary creatures only while it's untapped: no legendary scope.
    // Kulrath Knight: [needs:counters] opponents' creatures with counters on them can't attack or block.
    // Mikey & Leo, Chaos & Order: scripted on core-w3-h
    // Nils, Discipline Enforcer: [needs:cost] an attack tax of {X} per creature by its counters.
    // Archnemesis: [needs:multiplayer] an Aura on an opponent that triggers on attacks and can move to the player who attacked you.
    // Agility Bobblehead: [needs:other] up to X targets by Bobbleheads, unblockable except by creatures with haste.
    // Sigarda's Splendor: [needs:other] notes a life total and compares with it later.
    // Angel of Sanctions: [needs:copy] embalm: only eternalize (a 4/4 black Zombie) exists.
    // Curtains' Call: [needs:cost] undaunted.
    // Amoeboid Changeling: [needs:other] one target gains, or loses, all creature types until end of turn.
    // Wizened Mentor: [needs:keyword-trigger][needs:token=1/1 white Zombie] an opponent activates an ability of any permanent: only creatures and lands.
    // Evendo Brushrazer: [needs:zone-cast] play the cards exiled with it only during your turn while you've sacrificed a nontoken permanent this turn.
    // Dancer's Chakrams: [needs:other] the equipped creature's own bonus for your other commanders.
    // Sadistic Shell Game: [needs:choice] each player in turn order chooses a creature you don't control.
    // Enterprising Scallywag: [needs:branch] no "if you descended this turn" condition.
    // Gideon Jura: [needs:multiplayer] creatures of the target opponent must attack this planeswalker during that player's next turn.
    // Compulsive Research: [needs:branch] the target player discards two cards unless they discard a land card.
    // Aligned Heart: [needs:token=1/1 white Monk with prowess] the shared Monk is colorless.
    // Nissa, Steward of Elements: [needs:choice] puts the top card onto the battlefield by her loyalty counters.
    // Titan of Littjara: [needs:count] draw for each other creature you control sharing a creature type with it.
    // Curator's Ward: [needs:keyword-trigger] enchanted permanent leaves the battlefield, if it was historic.
    // Find // Finality: [needs:choice] "you may put two +1/+1 counters on a creature you control" without a target: the picks that exist put one counter or also give lifelink.
    // Yidaro, Wandering Monster: [needs:count] how many times cards with this name were cycled this game.
    // Glass-Cast Heart: [needs:cost][needs:token=1/1 white and black Vampire with lifelink] sacrifice this and thirteen Bloods as a cost.
    // Myth Unbound: [needs:cost] the commander's cost cut by its casts from the command zone, and a trigger for it going there.
    // Vivi's Persistence: [needs:keyword-trigger][needs:token=0/1 black Wizard that pings each opponent when you cast a noncreature spell] a commander trigger from the graveyard.
    // Day of Destiny: [needs:other] legendary creatures you control get +2/+2: only power has a static.
    // Killer Service: [needs:cost] "pay {2} and sacrifice a token" as one payment: two separate choices could pay only half.
    // Ellivere of the Wild Court: [needs:keyword-trigger][needs:token=Virtuous Role] an enchanted creature you control deals combat damage to a player.
    // Sun Droplet: [needs:branch] "you may remove a charge counter. If you do": no such optional removal, and a trigger condition would skip upkeeps that start with no counters.
    // Hatchery Sliver: [needs:copy] gives replicate to your Sliver spells.
    // Halo Forager: [needs:zone-cast] pay {X}, then a reflexive target with mana value X in any graveyard.
    // Felothar the Steadfast: [needs:other] each creature assigns damage by toughness; draw by the sacrificed creature's toughness, then discard by its power.
    // Domineering Will: [needs:other] a target player gains control of up to three creatures, which block this turn if able.
    // Foe-Razer Regent: [needs:keyword-trigger] a creature you control fights.
    // Aboleth Spawn: [needs:copy] copies a triggered ability of a creature an opponent had enter.
    // Oona, Queen of the Fae: [needs:count][needs:token=1/1 blue and black Faerie Rogue with flying] a token for each exiled card of the chosen color.
    // Velomachus Lorehold: [needs:zone-cast] cast one of the top seven free, by this creature's power.
    // Syphon Flesh: [needs:count] a Zombie for each creature sacrificed this way.
    // Oni-Cult Anvil: [needs:keyword-trigger][needs:token=1/1 colorless Construct artifact creature] artifacts you control leave the battlefield during your turn.
    // Synapse Sliver: [needs:keyword-trigger] any player's Sliver deals combat damage to a player, and its controller may draw.
    // Goblin Grenade: [needs:cost] sacrifice a Goblin as an additional cost: ExtraCost has no subtype.
    // Gemcutter Buccaneer: [needs:other] Treasures you control are Equipment with equip abilities.
    // Hydroelectric Specimen // Hydroelectric Laboratory: scripted by u5
    // Muraganda Raceway: core lane N (speed) is building it.
    // Ishgard, the Holy See // Faith & Grief: card lane U3 has it.
    // Elegy Acolyte: another lane has it. [needs:keyword-trigger][needs:token=robot_2_2_artifact] no void condition (a nonland permanent left the battlefield or a spell was warped this turn); ready once both are merged.
    // Summon: Knights of Round: [needs:counters] an indestructible counter on each other creature you control: only on a target or the source.
    // Spider-Ham, Peter Porker: [needs:other] a lord over several subtypes: stacking one per type counts a creature with two types twice.
    // Syphon Mind: scripted on core-w3-a
    // Daxos, Blessed by the Sun: scripted on core-w3-a
    // Battle Hymn: scripted on core-w3-a
    // Blossoming Bogbeast: scripted on core-w3-a
    // Siegfried, Famed Swordsman: scripted on core-w3-a
    // Splinterfright: scripted on core-w3-a
    // Lier, Disciple of the Drowned: scripted on core-w3-e
    // Improvised Arsenal: scripted on core-w3-a, core-w3-c, lane-w3-s15
    // Redoubled Stormsinger: scripted on core-w3-c
    // Astral Dragon: scripted on core-w3-c
    // Clone Legion: scripted on core-w3-c
    // Aerith, Last Ancient: scripted on core-w3-b
    // Instant Ramen: scripted on lane-w3-s10, sweep-w3-y4
    // Common Crook: scripted on lane-w3-s12
    // Asylum Visitor: scripted on lane-w3-d6, sweep-w3-x1, sweep-w3-y1, sweep-w3-y4 (a madness card, held back until the engine's madness fix is live)
    // Cosmic Cube: scripted on core-w3-e, not pushed yet
    // Earthshaker Dreadmaw: scripted on core-w3-a, not pushed yet
    // Tavern Scoundrel: scripted on core-w3-g, not pushed yet
    // Lightning Runner: scripted on core-w3-h, not pushed yet
    // Wight of Precinct Six: scripted on core-w3-a, not pushed yet
    // Liliana, Death Wielder: scripted on core-w3-h, not pushed yet
    // Smirking Spelljacker: scripted on core-w3-e, not pushed yet
    // Kimahri, Valiant Guardian: scripted on core-w3-c, not pushed yet
    // Hoard-Smelter Dragon: scripted on core-w3-a, not pushed yet
    // Soul of Eternity: scripted on core-w3-f, not pushed yet
    for name in bolt_cards::scripts::W4_U4_SCRIPTED {
        supported(name);
    }
}

/// Resolves the stack: each target prompt takes the next of `targets` (then stops choosing), a may
/// is `Yes`, and a division is `amounts` in turn.
fn with_targets(g: &mut Game, targets: Vec<Target>, amounts: Vec<u8>) {
    let (t, a) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    run(g, |g| match g.pending {
        Pending::ChooseTarget(_) => {
            let k = t.get();
            t.set(k + 1);
            targets.get(k).map_or(Action::No, |&x| Action::Target(x))
        }
        Pending::Divide(_) => {
            let k = a.get();
            a.set(k + 1);
            Action::Amount(amounts[k])
        }
        _ => yes_or_first(g),
    });
}

/// The mode of Sublime Epiphany with these printed modes (0 to 4).
fn epiphany(modes: &[u8]) -> u8 {
    modes.iter().map(|m| 1 << m).sum::<u8>() - 1
}

#[test]
fn sublime_epiphany_does_every_chosen_mode() {
    let mut g = game_n(4);
    let fertilid = hand(&mut g, 0, "Fertilid");
    cast_with(&mut g, fertilid, first);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let e = hand(&mut g, 0, "Sublime Epiphany");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Activate(fertilid, 0));
    act(&mut g, Action::Target(Target::Player(3)));
    let lands = named(&g, 3, "Plains").len();
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(3)));
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    act(&mut g, Action::CastModal(e, epiphany(&[0, 1, 2, 3, 4])));
    // Each target prompt offers only its own mode's targets.
    assert!(!object_targets(&g).contains(&fertilid) && object_targets(&g).contains(&shock));
    act(&mut g, Action::Target(obj(shock)));
    let abilities = object_targets(&g);
    assert!(
        abilities.iter().all(|&x| x == fertilid) && !abilities.is_empty(),
        "the ability"
    );
    act(&mut g, Action::Target(obj(fertilid)));
    act(&mut g, Action::Target(obj(angel)));
    let mine = object_targets(&g);
    assert!(mine.len() == 2 && mine.contains(&bears) && mine.contains(&fertilid));
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40; 4], "Shock is countered");
    assert_eq!(named(&g, 3, "Plains").len(), lands, "and the ability");
    assert_eq!(g.obj(shock).zone, Zone::Graveyard);
    assert_eq!(g.obj(fertilid).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(now, vec![hands[0] - 1, hands[1] + 1, hands[2] + 1, hands[3]]);
}

#[test]
fn sublime_epiphany_does_only_the_chosen_modes() {
    // Only the draw.
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Sublime Epiphany");
    let before = g.players[2].hand.len();
    act(&mut g, Action::CastModal(e, epiphany(&[4])));
    with_targets(&mut g, vec![Target::Player(2)], vec![]);
    assert_eq!(g.players[2].hand.len(), before + 1);
    assert_eq!(named(&g, 0, "Grizzly Bears"), vec![bears]);
    // Two "target"s may be the same creature: returned to hand, then copied as it last existed.
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Sublime Epiphany");
    act(&mut g, Action::CastModal(e, epiphany(&[2, 3])));
    with_targets(&mut g, vec![obj(bears), obj(bears)], vec![]);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn fertilid_fetches_a_basic_for_the_target_player() {
    let mut g = game_n(4);
    let f = hand(&mut g, 0, "Fertilid");
    cast_with(&mut g, f, first);
    assert_eq!((g.power(f), g.toughness(f)), (2, 2));
    let count = |g: &Game| -> Vec<usize> { (0..4).map(|p| named(g, p, "Plains").len()).collect() };
    let before = count(&g);
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, |g: &Game| match g.pending {
        Pending::ChooseTarget(p) => {
            assert_eq!(p, 0);
            Action::Target(Target::Player(2))
        }
        Pending::Decide(p) => {
            assert_eq!(p, 2, "the target player searches");
            first(g)
        }
        _ => first(g),
    });
    assert_eq!(g.obj(f).counters, 1, "the counter is the cost");
    assert_eq!(count(&g), vec![before[0], before[1], before[2] + 1, before[3]]);
    let new = *named(&g, 2, "Plains").last().unwrap();
    assert!(g.obj(new).tapped);
    // The last counter: a 0/0 dies, and the ability still resolves.
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(named(&g, 0, "Plains").len(), before[0] + 1);
}

#[test]
fn fury_divides_four_damage() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let f = hand(&mut g, 0, "Fury");
    act(&mut g, Action::Cast(f));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Player(1))),
        "not a player"
    );
    with_targets(&mut g, vec![obj(bears), obj(angel)], vec![2]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!((g.obj(angel).zone, g.obj(angel).damage), (Zone::Battlefield, 2));
    assert_eq!(g.obj(f).zone, Zone::Battlefield, "hard cast, it stays");
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn fury_evoked_by_a_red_card_is_sacrificed() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let f = hand(&mut g, 0, "Fury");
    let red = hand(&mut g, 0, "Shock");
    let blue = hand(&mut g, 0, "Opt");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::CastWith(f, red)) && !legal.contains(&Action::CastWith(f, blue)));
    act(&mut g, Action::CastWith(f, red));
    let hit = Action::Target(obj(angel));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&hit) {
            hit
        } else if matches!(g.pending, Pending::ChooseTarget(_)) && l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(red).zone, Zone::Exile);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard, "4 damage to one target");
    assert_eq!(g.obj(f).zone, Zone::Graveyard, "evoked");
}

/// Mindless Automaton, cast and resolved.
fn automaton(g: &mut Game) -> ObjId {
    let a = hand(g, 0, "Mindless Automaton");
    cast_with(g, a, first);
    a
}

#[test]
fn bone_miser_answers_each_kind_of_discard() {
    let mut g = game2();
    put(&mut g, 0, "Bone Miser");
    let a = automaton(&mut g);
    let state = |g: &Game| {
        let p = &g.players[0];
        (tokens(g, 0, "Zombie").len(), p.pool.len(), p.hand.len())
    };
    let creature = hand(&mut g, 0, "Grizzly Bears");
    let land = hand(&mut g, 0, "Forest");
    let other = hand(&mut g, 0, "Divination");
    let n = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(a, 0, creature));
    settle(&mut g);
    assert_eq!(state(&g), (1, 0, n - 1));
    let z = tokens(&g, 0, "Zombie")[0];
    assert_eq!((g.power(z), g.toughness(z)), (2, 2));
    assert_eq!(g.colors_of(z), [false, false, true, false, false]);
    act(&mut g, Action::ActivateWith(a, 0, other));
    settle(&mut g);
    assert_eq!(state(&g), (1, 0, n - 1), "discarded one, drew one");
    act(&mut g, Action::ActivateWith(a, 0, land));
    settle(&mut g);
    assert_eq!(state(&g), (1, 2, n - 2), "only two black mana");
    // Another player's discard isn't yours.
    let mut g = game2();
    put(&mut g, 1, "Bone Miser");
    let a = automaton(&mut g);
    let creature = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(a, 0, creature));
    settle(&mut g);
    assert!(tokens(&g, 0, "Zombie").is_empty() && tokens(&g, 1, "Zombie").is_empty());
}

#[test]
fn mindless_automaton_trades_cards_and_counters() {
    let mut g = game2();
    let a = automaton(&mut g);
    assert_eq!(g.obj(a).counters, 2);
    let card = hand(&mut g, 0, "Divination");
    act(&mut g, Action::ActivateWith(a, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!((g.obj(a).counters, g.power(a)), (3, 3));
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(a, 1));
    settle(&mut g);
    assert_eq!((g.obj(a).counters, g.players[0].hand.len()), (1, n + 1));
    assert!(
        !g.legal_actions().contains(&Action::Activate(a, 1)),
        "one counter isn't two"
    );
}

#[test]
fn persistent_constrictor_squeezes_each_opponent_in_their_upkeep() {
    let mut g = multi(4);
    put(&mut g, 0, "Persistent Constrictor");
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Serra Angel")).collect();
    // Everyone's upkeep, through seat 0's next one.
    let start = g.turn;
    let mut asked = Vec::new();
    while g.turn < start + 4 || g.step != Step::Main1 {
        let a = match g.pending {
            Pending::ChooseTarget(p) => {
                assert_eq!((p, g.step), (0, Step::Upkeep));
                assert_eq!(
                    object_targets(&g),
                    vec![theirs[g.active - 1]],
                    "only that player's"
                );
                asked.push(g.active);
                // "Up to one": none for seat 3.
                if g.active == 3 {
                    Action::No
                } else {
                    Action::Target(obj(theirs[g.active - 1]))
                }
            }
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(asked, vec![1, 2, 3], "not in your own upkeep");
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    let sizes: Vec<i32> = theirs.iter().map(|&x| g.toughness(x)).collect();
    assert_eq!((sizes, g.toughness(mine)), (vec![3, 3, 4], 4));
}

#[test]
fn persistent_constrictor_persists_once() {
    let mut g = game2();
    let c = put(&mut g, 0, "Persistent Constrictor");
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!((g.power(c), g.toughness(c)), (4, 2));
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "it had a -1/-1 counter");
}

/// `card` enters under seat 0 in an `n`-seat game with a `partner` in every library; its "Partner
/// with" trigger targets seat `q`, who takes their copy or not (as tests/w3_d2.rs).
fn partner_with(card: &str, partner: &str, n: usize, q: usize, take: bool) {
    let mut g = multi(n);
    let copies: Vec<ObjId> = (0..n)
        .map(|p| g.add_card(p, cid(partner), Zone::Library))
        .collect();
    let c = hand(&mut g, 0, card);
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    for p in 0..n {
        assert!(g.legal_actions().contains(&Action::Target(Target::Player(p))));
    }
    act(&mut g, Action::Target(Target::Player(q)));
    while matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(q), "the target player decides");
    let mut offered = g.legal_actions();
    assert!(offered.contains(&Action::No), "may");
    offered.retain(|a| matches!(a, Action::Pick(_)));
    assert_eq!(offered, vec![Action::Pick(copies[q])], "their own library's copy");
    act(&mut g, if take { Action::Pick(copies[q]) } else { Action::No });
    settle(&mut g);
    for (p, &x) in copies.iter().enumerate() {
        let want = if take && p == q { Zone::Hand } else { Zone::Library };
        assert_eq!((g.obj(x).zone, g.obj(x).owner), (want, p));
    }
}

#[test]
fn merry_partner_with_pippin_targets_any_player() {
    for (n, q, take) in [
        (2, 1, true),
        (2, 1, false),
        (2, 0, true),
        (4, 2, true),
        (4, 2, false),
    ] {
        partner_with(
            "Merry, Warden of Isengard",
            "Pippin, Warden of Isengard",
            n,
            q,
            take,
        );
    }
}

#[test]
fn merry_makes_one_soldier_a_turn_for_your_artifacts() {
    let mut g = game2();
    put(&mut g, 0, "Merry, Warden of Isengard");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Soldier").is_empty(), "not an artifact");
    for name in ["Sol Ring", "Mind Stone"] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(tokens(&g, 0, "Soldier").len(), 1, "once each turn");
    }
    let s = tokens(&g, 0, "Soldier")[0];
    assert_eq!((g.power(s), g.toughness(s)), (1, 1));
    assert_eq!(g.colors_of(s), [true, false, false, false, false]);
    assert!(g.keywords(s).has(Keywords::LIFELINK));
    let next = g.turn + 2;
    turn_of(&mut g, next, 0);
    let c = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2, "again on a later turn");
}

#[test]
fn eye_of_nidhogg_makes_a_goaded_black_dragon_and_returns() {
    let mut g = multi(4);
    let angel = put(&mut g, 1, "Serra Angel");
    let other = put(&mut g, 1, "Grizzly Bears");
    let eye = hand(&mut g, 0, "Eye of Nidhogg");
    cast_with(&mut g, eye, pick(vec![obj(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (4, 2));
    assert_eq!(g.colors_of(angel), [false, false, true, false, false]);
    assert!(g.has_subtype(angel, "Dragon") && !g.has_subtype(angel, "Angel"));
    let k = g.keywords(angel);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::DEATHTOUCH) && k.has(Keywords::VIGILANCE));
    assert!(g.is_goaded(angel) && !g.is_goaded(other));
    // Its controller must attack with it, and not the Aura's controller.
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::FinishAttacks), "goaded");
    assert!(!legal.contains(&Action::AttackPlayer(angel, 0)), "{legal:?}");
    assert!(legal.contains(&Action::AttackPlayer(angel, 2)), "{legal:?}");
    assert!(legal.contains(&Action::AttackPlayer(other, 0)), "{legal:?}");
    act(&mut g, Action::AttackPlayer(angel, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main2 && g.pending == Pending::Priority(1)
    });
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    // The creature dies: the Eye goes to the graveyard, then to its owner's hand.
    let kill = hand(&mut g, 1, "Murder");
    cast_with(&mut g, kill, pick(vec![obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(eye).zone, Zone::Hand);
    assert!(g.players[0].hand.contains(&eye));
}

#[test]
fn otepec_huntmaster_discounts_and_hastens_dinosaurs() {
    // Five untapped lands, two of them Forests, for a {4}{G}{G} Dinosaur.
    let table = |huntmaster: bool| {
        let mut g = game_with(2, 1);
        put(&mut g, 0, "Forest");
        let plains = named(&g, 0, "Plains")[0];
        g.objects[plains.0 as usize].tapped = true;
        let h = huntmaster.then(|| put(&mut g, 0, "Otepec Huntmaster"));
        let dino = hand(&mut g, 0, "Colossal Dreadmaw");
        (g, h, dino)
    };
    let (g, _, dino) = table(false);
    assert!(!g.legal_actions().contains(&Action::Cast(dino)));
    let (mut g, h, dino) = table(true);
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, dino, first);
    assert_eq!(g.obj(dino).zone, Zone::Battlefield);
    act(&mut g, Action::Activate(h.unwrap(), 0));
    assert_eq!(object_targets(&g), vec![dino], "only a Dinosaur");
    act(&mut g, Action::Target(obj(dino)));
    settle(&mut g);
    assert!(g.keywords(dino).has(Keywords::HASTE) && !g.keywords(bears).has(Keywords::HASTE));
    let next = g.turn + 1;
    turn_of(&mut g, next, 1);
    assert!(!g.keywords(dino).has(Keywords::HASTE), "until end of turn");
}

#[test]
fn otepec_huntmaster_only_discounts_dinosaurs() {
    // {3}{W}{W} with four untapped lands, two of them Plains; a fifth is enough.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Otepec Huntmaster");
    put(&mut g, 0, "Plains");
    for land in ["Island", "Swamp"] {
        let x = named(&g, 0, land)[0];
        g.objects[x.0 as usize].tapped = true;
    }
    let angel = hand(&mut g, 0, "Serra Angel");
    assert!(!g.legal_actions().contains(&Action::Cast(angel)));
    put(&mut g, 0, "Island");
    assert!(g.legal_actions().contains(&Action::Cast(angel)));
}

#[test]
fn phoenix_down_returns_a_cheap_creature_tapped() {
    let mut g = game2();
    let p = put(&mut g, 0, "Phoenix Down");
    let hawk = graveyard(&mut g, 0, "Vampire Nighthawk");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let no = [
        graveyard(&mut g, 0, "Serra Angel"), // mana value 5
        graveyard(&mut g, 0, "Opt"),
        graveyard(&mut g, 1, "Llanowar Elves"),
    ];
    act(&mut g, Action::Activate(p, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&hawk) && offered.contains(&bears));
    assert!(no.iter().all(|x| !offered.contains(x)));
    act(&mut g, Action::Target(obj(hawk)));
    assert_eq!(g.obj(p).zone, Zone::Exile, "exiled as the cost");
    settle(&mut g);
    assert_eq!((g.obj(hawk).zone, g.obj(hawk).tapped), (Zone::Battlefield, true));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn phoenix_down_exiles_an_undead() {
    let mut g = game2();
    let p = put(&mut g, 0, "Phoenix Down");
    let ghoul = put(&mut g, 1, "Diregraf Ghoul");
    let snake = put(&mut g, 1, "Persistent Constrictor");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 1));
    let offered = object_targets(&g);
    assert!(offered.contains(&ghoul) && offered.contains(&snake));
    assert!(
        !offered.contains(&bears) && offered.len() == 2,
        "only the Zombies"
    );
    act(&mut g, Action::Target(obj(ghoul)));
    settle(&mut g);
    assert_eq!((g.obj(ghoul).zone, g.obj(p).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(g.obj(snake).zone, Zone::Battlefield);
}
