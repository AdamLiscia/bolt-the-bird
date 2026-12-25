//! Cards push 5, lane PD: Commander precon cards (src/scripts/w5_pd.rs). Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

/// Answers with the first of `want` that's legal now (else the first legal action).
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Picks a card when one is offered (a search), else the first legal action.
fn pick_any(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn commander(g: &Game, p: usize) -> ObjId {
    (0..g.objects.len() as u32)
        .map(ObjId)
        .find(|&x| g.is_commander(x) && g.obj(x).owner == p)
        .expect("a commander")
}

/// Casts `card` at the targets, then resolves everything with the first legal answers.
fn cast_at(g: &mut Game, card: ObjId, targets: &[Target]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

// ---- Batch 1 ----

#[test]
fn fertilid_enters_with_two_counters_and_a_target_player_fetches_a_basic() {
    supported("Fertilid");
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Fertilid");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 2);
    let (before, library) = (lands(&g, 2), g.players[2].library.len());
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, pick_any);
    assert_eq!(g.obj(c).counters, 1, "a counter removed as the cost");
    assert_eq!(lands(&g, 2), before + 1, "the non-adjacent seat's land");
    assert_eq!(g.players[2].library.len(), library - 1);
    let new = g
        .permanents(2)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count();
    assert_eq!(new, 1, "onto the battlefield tapped");
    for p in [0, 1, 3] {
        assert_eq!(lands(&g, p), 25, "seat {p} unchanged");
    }
    g.objects[c.0 as usize].counters = 0;
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no counter to remove"
    );
}

#[test]
fn wickerbough_elder_spends_its_minus_counter_on_an_artifact() {
    supported("Wickerbough Elder");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Wickerbough Elder");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, -1, "a -1/-1 counter");
    assert_eq!(pt(&g, c), (3, 3));
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(pt(&g, c), (4, 4), "the counter is gone");
    put(&mut g, 1, "Pacifism");
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no -1/-1 counter left"
    );
}

#[test]
fn wolfbriar_elemental_makes_a_wolf_per_kick() {
    supported("Wolfbriar Elemental");
    // Few lands: every kick count is checked for payment, so a big mana base is slow.
    let small = || {
        let mut g = game_with(2, 1);
        for _ in 0..3 {
            put(&mut g, 0, "Forest");
        }
        g
    };
    let mut g = small();
    let c = hand(&mut g, 0, "Wolfbriar Elemental");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 2);
    assert_eq!(pt(&g, wolves[0]), (2, 2));
    let colors = g.def_of(wolves[0]).colors;
    assert_eq!(colors, [false, false, false, false, true], "green");
    let mut g = small();
    let c = hand(&mut g, 0, "Wolfbriar Elemental");
    act(&mut g, Action::CastX(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Wolf").is_empty(), "not kicked: no Wolf");
}

#[test]
fn helitrooper_gives_another_attacker_flying_and_cheapens_its_equip() {
    supported("Helitrooper");
    let mut g = game2();
    let h = put(&mut g, 0, "Helitrooper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    // Equip {1}: free onto Helitrooper, {1} onto another creature.
    let b = put(&mut g, 0, "Bonesplitter");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    act(&mut g, Action::Target(obj(h)));
    settle(&mut g);
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(h));
    assert_eq!(untapped_lands(&g, 0), before, "{{2}} less: nothing to pay");
    let b2 = put(&mut g, 0, "Bonesplitter");
    act(&mut g, Action::Activate(b2, 0));
    act(&mut g, Action::Target(obj(home)));
    settle(&mut g);
    assert_eq!(
        untapped_lands(&g, 0),
        before - 1,
        "full price on another creature"
    );
    let mut offered = vec![];
    attack_with(&mut g, &[h, bears], 1, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) && offered.is_empty() {
            offered = object_targets(g);
        }
        pick(vec![obj(bears)])(g)
    });
    assert!(offered.contains(&bears));
    assert!(!offered.contains(&h), "another");
    assert!(!offered.contains(&home), "attacking");
    assert!(kw(&g, bears, Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!kw(&g, bears, Keywords::FLYING), "until end of turn");
}

#[test]
fn barret_makes_rebels_for_equipment_and_suits_one_up_at_combat() {
    supported("Barret, Avalanche Leader");
    let mut g = game2();
    let barret = put(&mut g, 0, "Barret, Avalanche Leader");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, b, first);
    let rebels = tokens(&g, 0, "Rebel");
    assert_eq!(rebels.len(), 1);
    let rebel = rebels[0];
    assert_eq!(pt(&g, rebel), (2, 2));
    assert_eq!(g.def_of(rebel).colors, [false, false, false, true, false], "red");
    put(&mut g, 1, "Bonesplitter");
    assert_eq!(tokens(&g, 0, "Rebel").len(), 1, "only your Equipment");
    // Beginning of combat.
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&rebel) && offered.contains(&barret),
        "Barret is a Rebel too"
    );
    assert!(!offered.contains(&bears), "a Rebel");
    run(&mut g, pick(vec![obj(rebel), obj(b)]));
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(rebel));
    assert_eq!(pt(&g, rebel), (4, 2));
}

#[test]
fn drown_in_dreams_draws_or_mills_and_both_with_a_commander() {
    supported("Drown in Dreams");
    let mut g = game_with(4, 10);
    let x2 = |g: &Game| choose(vec![Action::Amount(2), Action::Target(Target::Player(2))])(g);
    let c = hand(&mut g, 0, "Drown in Dreams");
    let h = g.players[2].hand.len();
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, x2);
    assert_eq!(g.players[2].hand.len(), h + 2, "the non-adjacent seat draws X");
    let c = hand(&mut g, 0, "Drown in Dreams");
    let gy = g.players[2].graveyard.len();
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, x2);
    assert_eq!(g.players[2].graveyard.len(), gy + 4, "mills twice X");
    for p in [1, 3] {
        assert!(g.players[p].graveyard.is_empty(), "seat {p} untouched");
    }
    let c = hand(&mut g, 0, "Drown in Dreams");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 2)),
        "both modes need a commander"
    );
    let cmd = commander(&g, 0);
    act(&mut g, Action::Cast(cmd));
    settle(&mut g);
    let (h, gy) = (g.players[2].hand.len(), g.players[2].graveyard.len());
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, x2);
    assert_eq!(
        (g.players[2].hand.len(), g.players[2].graveyard.len()),
        (h + 2, gy + 4),
        "both, the same player for both"
    );
}

#[test]
fn restore_takes_a_land_from_any_graveyard() {
    supported("Restore");
    let mut g = game2();
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let wilds = graveyard(&mut g, 1, "Evolving Wilds");
    let c = hand(&mut g, 0, "Restore");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&wilds));
    assert!(!offered.contains(&bears), "a land card");
    act(&mut g, Action::Target(obj(wilds)));
    settle(&mut g);
    assert_eq!(g.obj(wilds).zone, Zone::Battlefield);
    assert_eq!(g.obj(wilds).controller, 0, "under your control");
}

#[test]
fn gleaming_overseer_amasses_and_shields_zombie_tokens() {
    supported("Gleaming Overseer");
    let mut g = game2();
    let reaver = put(&mut g, 0, "Lazotep Reaver");
    let c = hand(&mut g, 0, "Gleaming Overseer");
    cast_with(&mut g, c, first);
    let army = tokens(&g, 0, "Zombie Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 1);
    for k in [Keywords::HEXPROOF, Keywords::MENACE] {
        assert!(kw(&g, army[0], k), "a Zombie token");
        assert!(!kw(&g, reaver, k), "not a token");
        assert!(!kw(&g, c, k), "itself");
    }
}

#[test]
fn aethersquall_ancient_banks_energy_and_clears_the_board() {
    supported("Aethersquall Ancient");
    let mut g = game2();
    let a = put(&mut g, 0, "Aethersquall Ancient");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.players[0].energy = 0;
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].energy, 0, "your upkeep only");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].energy, 3);
    g.players[0].energy = 7;
    assert!(
        !g.legal_actions().contains(&Action::Activate(a, 0)),
        "eight {{E}}"
    );
    g.players[0].energy = 8;
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert_eq!(g.obj(a).zone, Zone::Battlefield, "other creatures");
}

#[test]
fn sun_droplet_stores_damage_and_pays_it_back_a_life_at_a_time() {
    supported("Sun Droplet");
    let mut g = game2();
    let s = put(&mut g, 0, "Sun Droplet");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, &[Target::Player(0)]);
    assert_eq!(g.obj(s).kind_counters, 3, "that many charge counters");
    assert_eq!(life(&g), [37, 40]);
    // Each upkeep, the opponent's too.
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.active, 1);
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 2);
    assert_eq!(life(&g), [38, 40]);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.active, 0);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 2, "declined");
    assert_eq!(life(&g), [38, 40]);
}

#[test]
fn every_lane_w5_pd_card_is_supported() {
    // Parked, one line per card (what's missing in bolt-core):
    // Study Hall: [needs:other] "When you spend this mana to cast your commander" (LpPbSpend has no commander case), then scry X = its command-zone casts.
    // Assault Suit: [needs:other][needs:multiplayer] equipped "can't attack you or planeswalkers you control" and "can't be sacrificed"; each opponent's upkeep "you may have that player gain control of equipped creature until end of turn. If you do, untap it".
    // Marshal's Anthem: [needs:count] "return up to X target creature cards", X the times it was kicked, on an enters trigger (no recipe ties a trigger's up-to-X slots to the kick count).
    // Abundance: [needs:other] draw replacement: choose land or nonland, reveal until one, the rest on the bottom in any order.
    // Millikin: [needs:cost] "Mill a card" as part of a mana ability's cost.
    // Extractor Demon: [needs:other] "Whenever another creature leaves the battlefield" (anyone's; only another-permanent, your-creature and token variants exist).
    // Enduring Scalelord: [needs:other] "one or more +1/+1 counters are put on another creature you control" (PlusCountersOnYourCreature has no object to leave out the source; CountersOnAnotherNonHydraYouControl leaves out Hydras).
    // Oblivion Sower: [needs:other][needs:choice] cast trigger: target opponent exiles their top four, then you may put any number of land cards that player owns from among them onto the battlefield under your control.
    // Sidar Kondo of Jamuraa: [needs:keyword-trigger][needs:other] flanking; "creatures your opponents control without flying or reach can't block creatures with power 2 or less".
    // Oversimplify: [needs:count] each player's Fractal gets counters equal to the total power of the creatures THEY controlled that were exiled (ThisWayTotal is one number for the whole resolution).
    // Master Warcraft: [needs:other] "you choose which creatures attack" and "which creatures block and how".
    // Murkfiend Liege: [needs:other] "other green / other blue creatures you control" (LpPaYourCreaturesOfColor includes the source) and untapping only green and/or blue creatures during each other player's untap step.
    // Fresh Meat: [needs:count] creatures put into YOUR graveyard from the battlefield this turn, tokens included (CreaturesPutIntoGraveyard is nontoken only; CreaturesDied counts by controller).
    // Kessig Cagebreakers: [needs:choice][needs:multiplayer] N Wolves tapped and attacking, each attacking a player of your choice (CR 508.4); W3cH Tokens' attacking picks the defender.
    // Bane of the Living: [needs:cost] a morph cost with {X} (turning face up needs cost.x == 0), and "-X/-X" from that X.
    // Izzet Chemister: [needs:zone-cast] "cast any number of cards exiled with this creature without paying their mana costs".
    // Geode Golem: [needs:zone-cast] "you may cast your commander from the command zone without paying its mana cost".
    // Jace, Architect of Thought: [needs:other] +1 until your next turn per-attacker -1/-0 trigger; -2 piles (one to hand, the other to the library bottom); -8 each player's library search and free casts.
    // Ruins of Oran-Rief: [needs:other] "target colorless creature that entered this turn" (no colorless target filter).
    // Summon: Yojimbo: [needs:other] II, III "until your next turn, creatures can't attack you unless their controller pays {2}" (Ghostly Prison exists only as a static); I's "artifact, enchantment, or tapped creature" target.
    // Espers to Magicite: [needs:copy] reflexive copy token of a creature card exiled this way, "except it's an artifact and it loses all other card types".
    // Strago and Relm: [needs:zone-cast] target opponent exiles until an instant, sorcery or creature card; you may cast it free; a creature gains haste and an end-step sacrifice.
    // Observed Stasis: [needs:other] Aura enters: remove enchanted creature from combat, then draw a card for each tapped creature its controller controls.
    // Manaform Hellkite: [needs:token=X/X red Dragon Illusion creature token with flying and haste] X the mana spent on the noncreature spell; exiled at the next end step.
    // River Kelpie: [needs:other] "this creature or another permanent enters from a graveyard" and "a player casts a spell from a graveyard" triggers.
    // Arixmethes, Slumbering Isle: [needs:counters] slumber counters: enters tapped with five, a land and not a creature while it has one; "may remove one" on each spell you cast.
    // Portent: [needs:other] look at and reorder the top three of TARGET PLAYER's library, may have them shuffle; the delayed draw exists.
    // Slipstream Eel: [needs:other][needs:multiplayer] "can't attack unless defending player controls an Island".
    // Cleansing Beam: [needs:other] radiance: also each other creature that shares a color with the target.
    // Malfegor: [needs:count] each opponent sacrifices a creature for each card discarded this way (no counted sacrifice effect).
    // Conundrum Sphinx: [needs:other] each player chooses a card name, then reveals their top card.
    // Thunderstaff: [needs:other] "as long as this artifact is untapped, if a creature would deal combat damage to you, prevent 1 of that damage".
    // Rubinia Soulsinger: [needs:other] "you may choose not to untap" and control "for as long as you control Rubinia and Rubinia remains tapped".
    // Bitter Feud: [needs:choice][needs:multiplayer] choose two players as it enters; double damage between them and their permanents.
    // Wren's Run Packmaster: [needs:keyword-trigger] champion an Elf.
    for name in [
        "Fertilid",
        "Wickerbough Elder",
        "Wolfbriar Elemental",
        "Helitrooper",
        "Barret, Avalanche Leader",
        "Drown in Dreams",
        "Restore",
        "Gleaming Overseer",
        "Aethersquall Ancient",
        "Sun Droplet",
    ] {
        supported(name);
    }
}
