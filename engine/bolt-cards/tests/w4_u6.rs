//! Cards push 4, lane U6. Scripts in src/scripts/w4_u6.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks); stops when `done`.
fn attack_until(g: &mut Game, attacker: ObjId, q: usize, done: impl Fn(&Game) -> bool) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    advance(g, done);
}

#[test]
fn every_lane_w4_u6_card_is_supported() {
    for name in bolt_cards::scripts::W4_U6_SCRIPTED {
        supported(name);
    }
    // Tocasia's Welcome: [needs:other] no "one or more creatures with mana value 3 or less enter" trigger with once each turn.
    // Bastion Protector: [needs:other] no commander-creatures-you-control static scope.
    // Deep Analysis: [needs:cost] flashback with a life payment.
    // Darksteel Angel: [needs:counters] no "can't have -1/-1 counters put on them".
    // Tragic Arrogance: [needs:choice] the engine's Tragic-style effect lets you choose only when mana was recorded as spent; cast free, each player would choose.
    // Resourceful Defense: [needs:counters] moving a leaving permanent's counters, and any number of counters.
    // Tamiyo, Upriser Crowned: [needs:counters] combat-damage batch while you're the monarch, stunning those creatures.
    // The Eternal Wanderer: [needs:other] attacker limit on itself, and keep one creature per player of your choice.
    // Patrolling Peacemaker: [needs:other] no "an opponent commits a crime" trigger.
    // Multani, Yavimaya's Avatar: [needs:cost] lands plus land cards in graveyard as a scale, and returning two lands as a cost.
    // Inscription of Abundance: [needs:branch] kicked "choose any number" modes.
    // Divine Visitation: [needs:other] no replacement of created creature tokens by Angels.
    // Titan of Industry: [needs:counters] a shield counter on an untargeted creature you choose.
    // Wrecking Ball Arm: [needs:other] base 7/7 with "can't be blocked by power 2 or less" from an Equipment.
    // Turtle Lair: [needs:other] no mana restricted to spells of either of two subtypes.
    // Insurrection: [needs:other] no mass untap, control and haste of every creature.
    // Creakwood Liege: [needs:other] the creatures-of-a-color scope includes the source; no "other" version.
    // Prosperous Thief: [needs:multiplayer] one-or-more trigger for either of two subtypes, once per damaged player.
    // Rousing Refrain: [needs:other] mana kept through steps, and exiling itself with time counters.
    // Folk Hero: [needs:other] no abilities granted to commander creatures you own.
    // Fire Covenant: [needs:other] damage divided by the X paid in life.
    // Beorn's Hospitality: [needs:other] "P/T each equal to" on an animated permanent adds to a 0/0 base.
    // Marshal's Anthem: [needs:count] "up to X" on an enters trigger with X the times kicked (the trigger's X is 0).
    // Mistveil Plains: [needs:other] no "two or more white permanents" activation condition.
    // Vizier of Many Faces: [needs:copy] embalm's copy exceptions.
    // Wave of Reckoning: [needs:other] no "each creature deals damage to itself equal to its power".
    // Leechridden Swamp: [needs:other] no "two or more black permanents" activation condition.
    // Wickerbough Elder: [needs:cost] the remove-a-counter cost takes any kind of counter, not only -1/-1.
    // Yuriko, the Tiger's Shadow: [needs:cost] commander ninjutsu.
    // Crossway Troublemakers: [needs:other] no attacking-creatures-of-a-subtype static scope.
    // Hanna, Ship's Navigator: [needs:other] no graveyard filter for "artifact or enchantment card" (the one there skips Auras).
    // Thieving Skydiver: [needs:cost] kicker {X}.
    // Case of the Shifting Visage: [needs:copy] fifteen-cards solve condition and copying a creature spell.
    // On Wings of Gold: [needs:other] no "Zombies and/or tokens" static scope.
    // Twinning Staff: [needs:copy] replacement adding one more copy.
    // Skyhunter Strike Force: [needs:keyword-trigger] granting melee.
    // Solar Array: [needs:other] delayed sunburst for the next artifact spell.
    // Encroaching Mycosynth: [needs:other] cards and spells become artifacts off the battlefield.
    // Freya Crescent: [needs:other] mana only for Equipment spells and equip abilities.
    // Strixhaven Stadium: [needs:counters] point counters, and the damaged player losing at ten.
    // Spirit of the Labyrinth: [needs:other] draw limit for every player, its controller included.
    // Tori D'Avenant, Fury Rider: [needs:other] effects on other attackers by color.
    // Muxus, Goblin Grandee: [needs:other] every matching card among the top six onto the battlefield.
    // Minion of the Mighty: [needs:other] pack tactics' total-power condition.
    // Locke, Treasure Hunter: [needs:zone-cast] casting one spell from among cards each player milled.
    // Tasha, the Witch Queen: [needs:zone-cast] page counters on exiled cards and casting from among them.
    // Everybody Lives!: [needs:other] players can't lose life, lose or win this turn.
    // Giggling Skitterspike: [needs:other] monstrosity with a fixed number, and damage equal to its power to each opponent.
    // Song of Eärendil: [needs:counters][needs:token=bird_2_2_blue_flying] a flying counter on each creature without flying.
    // Etched Oracle: [needs:count] sunburst.
    // Raid Bombardment: [needs:other] the small-attacker trigger is fixed at power 1 or less.
    // Mass of Mysteries: [needs:keyword-trigger] granting myriad.
    // Sphinx of Uthuun: [needs:choice] an opponent separates piles.
    // Marauding Raptor: [needs:branch] "if a Dinosaur is dealt damage this way".
    // Trinisphere: [needs:cost] minimum total cost of three.
    // Vincent Valentine // Galian Beast: [needs:count] counters equal to a dying creature's power on a transforming card.
    // Agent Frank Horrigan: [needs:other] no static condition "as long as it attacked this turn".
    // Gisa and Geralf: [needs:zone-cast] once each turn, a Zombie creature spell from your graveyard.
    // Mechanized Warfare: [needs:other] plus-one damage for red or artifact sources.
    // Akki Battle Squad: [needs:other] modified-attackers trigger and untap.
    // Quandrix Command: [needs:other] counter target artifact or enchantment spell.
    // Hateful Eidolon: [needs:count] Auras you controlled on a creature that died.
    // Steel-Plume Marshal: [needs:other] pump of other attackers with flying.
    // Eruth, Tormented Prophet: [needs:other] draw replaced by exiling two playable cards.
    // Vampire Socialite: [needs:counters] Vampires entering with a counter while an opponent has lost life.
    // Teysa, Envoy of Ghosts: [needs:other] protection from creatures on the card itself.
    // Reconstruct History: [needs:other] no graveyard filters for instant, sorcery or planeswalker cards alone.
    // Burning Curiosity: [needs:multiplayer] play until the end of your next turn closes early at three or more players.
    // Altar of the Pantheon: [needs:other] devotion raised by one.
    // And They Shall Know No Fear: [needs:other] a pump for a creature type chosen on resolution.
    // Primo, the Unbounded: [needs:counters] twice X counters, and base-power-0 damage counted per player.
    // Age of Ultron: [needs:other][needs:token=robot_villain_2_2_artifact] deathtouch for artifact creatures only (the existing grant covers every artifact), and the token.
    // Machine God's Effigy: [needs:copy] copy that is an artifact with an added mana ability.
    // Dihada, Binder of Wills: [needs:choice] any number of legendary cards among four, with a token per card not taken.
    // Guff Rewrites History: [needs:multiplayer] a target per player, shuffled away for free casts.
    // Murderous Rider // Swift End: [needs:other] no "put this card on the bottom of its owner's library" as it dies.
    // Challenger Troll: [needs:other] at most one blocker for each creature with power 4 or greater.
    // Raiyuu, Storm's Edge: [needs:other] attacks-alone trigger for either of two subtypes.
    // Anrakyr the Traveller: [needs:zone-cast] casting an artifact spell for life.
    // Opportunistic Dragon: [needs:other] control with lost abilities while the source stays.
    // Kang Dynasty: [needs:multiplayer] a card-drawing effect on goaded creatures until your next turn.
    // Gate to the Afterlife: [needs:other] search of graveyard, hand and library for a named card.
    // Ainok Survivalist: [needs:cost] megamorph.
    // Glowing One: [needs:counters] life for each nonland card milled by any player (the trigger is batched).
    // Hercules, Olympian Hero: [needs:other] dealt damage for the first time each turn.
    // Harbinger of the Tides: [needs:cost] flash for {2} more.
    // March of the Canonized: [needs:count][needs:token=vampire_1_1_white_lifelink][needs:token=vampire_demon_4_3_white_black_flying] devotion to two colors, and both tokens.
    // Steward of the Harvest: [needs:other] creatures gain the exiled land cards' abilities.
    // Too Greedily, Too Deep: [needs:other] the existing effect also damages opponents.
    // Sylvan Messenger: [needs:other] every Elf card among the top four to hand.
    // Battle of Hoover Dam: [needs:counters] returning a target with a finality counter.
    // Dark Impostor: [needs:other] abilities of the creature cards exiled with it.
    // Bloodsworn Steward: [needs:other] no commander-creatures-you-control static scope.
}

#[test]
fn perpetual_timepiece_mills_two_then_shuffles_only_the_chosen_cards_back() {
    let mut g = game2();
    let t = put(&mut g, 0, "Perpetual Timepiece");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let lib = |g: &Game, p: usize| g.players[p].library.len();
    let (mine0, theirs0) = (lib(&g, 0), lib(&g, 1));
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!((lib(&g, 0), g.players[0].graveyard.len()), (mine0 - 2, 2));
    assert_eq!(lib(&g, 1), theirs0);
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let kept = graveyard(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(t, 1)); // tapped, and it has no {T}
    assert!(!object_targets(&g).contains(&theirs), "your graveyard");
    assert_eq!(object_targets(&g).len(), 5);
    act(&mut g, Action::Target(Target::Object(bolt)));
    act(&mut g, Action::Target(Target::Object(bear)));
    assert!(!object_targets(&g).contains(&bolt), "each card once");
    act(&mut g, Action::No);
    assert_eq!(g.obj(t).zone, Zone::Exile, "a cost");
    settle(&mut g);
    assert_eq!(
        (g.obj(bolt).zone, g.obj(bear).zone),
        (Zone::Library, Zone::Library)
    );
    assert_eq!(g.obj(kept).zone, Zone::Graveyard);
    assert_eq!((lib(&g, 0), g.players[0].graveyard.len()), (mine0, 3));
    let bottom: Vec<ObjId> = g.players[0].library[..2].to_vec();
    assert!(!(bottom.contains(&bolt) && bottom.contains(&bear)), "shuffled");
}

#[test]
fn aunt_may_gains_life_and_only_spiders_grow() {
    let mut g = game2();
    let may = hand(&mut g, 0, "Aunt May");
    cast_with(&mut g, may, first);
    assert_eq!(life(&g), vec![40, 40], "another creature");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(life(&g), vec![41, 40]);
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 2), "not a Spider");
    let spider = hand(&mut g, 0, "Penumbra Spider"); // 2/4
    cast_with(&mut g, spider, first);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!((g.power(spider), g.toughness(spider)), (3, 5));
    assert_eq!((g.power(bear), g.toughness(may)), (2, 2));
    // An opponent's creature does nothing.
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Penumbra Spider");
    cast_with(&mut g, theirs, first);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn abundant_countryside_colors_only_creature_spells_and_makes_a_changeling() {
    let mut g = game_with(2, 0);
    let land = put(&mut g, 0, "Abundant Countryside");
    let elf = hand(&mut g, 0, "Llanowar Elves"); // {G}
    let growth = hand(&mut g, 0, "Giant Growth"); // {G}
    let ring = hand(&mut g, 0, "Sol Ring"); // {1}
    assert!(can(&g, Action::Cast(ring)), "{{C}} is unrestricted");
    act(&mut g, Action::Activate(land, 4)); // green
    assert!(g.obj(land).tapped);
    assert!(can(&g, Action::Cast(elf)));
    assert!(
        !can(&g, Action::Cast(growth)) && !can(&g, Action::Cast(ring)),
        "creature spells only"
    );
    cast_with(&mut g, elf, first);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);

    // {6} from other lands: five aren't enough, and it can't pay for itself.
    let mut g = game_with(2, 1);
    let land = put(&mut g, 0, "Abundant Countryside");
    assert!(!can(&g, Action::Activate(land, 5)));
    put(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(land, 5));
    settle(&mut g);
    let t = tokens(&g, 0, "Shapeshifter");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
    assert_eq!(g.colors_of(t[0]), [false; 5]);
    assert!(
        g.has_subtype(t[0], "Elf") && g.has_subtype(t[0], "Sliver"),
        "changeling"
    );
    assert!(tokens(&g, 1, "Shapeshifter").is_empty());
}

#[test]
fn trygon_predator_may_destroy_the_damaged_players_artifact_or_enchantment() {
    for yes in [true, false] {
        let mut g = multi(4);
        let t = put(&mut g, 0, "Trygon Predator");
        assert!(g.keywords(t).has(Keywords::FLYING));
        let rings: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Sol Ring")).collect();
        let ench = put(&mut g, 2, "Glorious Anthem");
        let bear = put(&mut g, 2, "Grizzly Bears");
        attack_until(&mut g, t, 2, |g| {
            matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_)) || !g.items.is_empty()
        });
        let mut offered = Vec::new();
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
                if can(g, Action::Target(Target::Object(ench))) {
                    return Action::Target(Target::Object(ench));
                }
            }
            if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(life(&g), vec![40, 40, 38, 40]);
        offered.sort_by_key(|x| x.0);
        let mut want = vec![rings[2], ench];
        want.sort_by_key(|x| x.0);
        assert_eq!(offered, want, "only that player's artifacts and enchantments");
        let gone = if yes { Zone::Graveyard } else { Zone::Battlefield };
        assert_eq!(g.obj(ench).zone, gone);
        for &r in rings.iter().chain([&bear]) {
            assert_eq!(g.obj(r).zone, Zone::Battlefield);
        }
    }
}

#[test]
fn putrid_imp_discards_to_fly_and_threshold_grows_it_but_stops_blocks() {
    let mut g = game2();
    let imp = put(&mut g, 0, "Putrid Imp");
    assert!(!can(&g, Action::Activate(imp, 0)), "no card to discard");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::ActivateWith(imp, 0, land));
    assert_eq!(g.obj(land).zone, Zone::Graveyard, "a cost");
    settle(&mut g);
    assert!(g.keywords(imp).has(Keywords::FLYING));
    for _ in 0..5 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    for _ in 0..9 {
        graveyard(&mut g, 1, "Grizzly Bears");
    }
    assert_eq!((g.power(imp), g.toughness(imp)), (1, 1), "six in yours");
    // Seat 1 attacks: the Imp can block at six cards, not at seven.
    let bear = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(imp).has(Keywords::FLYING), "until end of turn");
    // Seat 0's cleanup discarded down to seven cards in hand: back to six in the graveyard.
    g.players[0].graveyard.truncate(6);
    assert_eq!((g.power(imp), g.toughness(imp)), (1, 1));
    for seven in [false, true] {
        let mut g = g.clone();
        if seven {
            graveyard(&mut g, 0, "Grizzly Bears");
            assert_eq!((g.power(imp), g.toughness(imp)), (2, 2));
        }
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::Attack(bear));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
        });
        let blocks = matches!(g.pending, Pending::DeclareBlockers(_))
            && g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == imp));
        assert_eq!(blocks, !seven);
    }
}

#[test]
fn conversion_apparatus_stores_energy_and_makes_three_colors() {
    let mut g = game_with(2, 0);
    let a = put(&mut g, 0, "Conversion Apparatus");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(can(&g, Action::Cast(ring)), "{{T}}: Add {{C}}");
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    assert!(!can(&g, Action::Activate(a, 0)), "it can't pay for itself");
    let third = put(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!((g.players[0].energy, g.players[1].energy), (3, 0));
    assert!(g.obj(a).tapped && g.obj(third).tapped);
    g.objects[a.0 as usize].tapped = false;
    g.players[0].energy = 2;
    assert!(!can(&g, Action::Activate(a, 1)), "three energy");
    g.players[0].energy = 4;
    let rider = hand(&mut g, 0, "Jenara, Asura of War"); // {G}{W}{U}
    act(&mut g, Action::Activate(a, 1));
    assert_eq!(g.players[0].energy, 1);
    assert!(g.obj(a).tapped);
    cast_with(&mut g, rider, first);
    assert_eq!(g.obj(rider).zone, Zone::Battlefield, "three different colors");
    assert!(!can(&g, Action::Cast(ring)), "exactly three mana");
}
