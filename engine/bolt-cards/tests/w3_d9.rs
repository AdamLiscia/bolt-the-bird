//! Cards push 3, desktop lane D9. Scripts in src/scripts/w3_d9.rs. Helpers copied from
//! tests/trc_tb.rs.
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

/// `p`'s untapped lands (what's left to pay with).
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 attacks (the player on the left) with `who`; stops with the attack triggers waiting.
fn attack_with(g: &mut Game, who: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Everything unblocked, to the second main phase.
fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Passes until blockers are declared (or combat ends without them).
fn to_blocks_or_main2(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) && g.step != Step::Main2 {
        act(g, Action::PassPriority);
    }
}

fn can_block(g: &Game, id: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Block { blocker, .. } if blocker == id))
}

/// Goes to the active player's declare attackers and reads whether `id` may attack.
fn can_attack(g: &mut Game, id: ObjId) -> bool {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) && g.step != Step::Main2 {
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Attack(x) | Action::AttackPlayer(x, _) if x == id))
}

/// `advance`, saying yes to every "you may".
fn advance_yes(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

/// Player `p`, whose turn it is, attacks with `a` alone.
fn attack_as(g: &mut Game, p: usize, a: ObjId) {
    while g.pending != Pending::DeclareAttackers(p) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
}

fn untap_lands(g: &mut Game, p: usize) {
    for l in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(l).land {
            g.objects[l.0 as usize].tapped = false;
        }
    }
}

#[test]
fn every_lane_w3_d9_card_is_supported() {
    // Parked, one line per card (what each is missing):
    // Redemption Choir: a coven condition (three or more creatures you control with different powers)
    // Lobelia, Defender of Bag End: exile the top of each opponent's library face down linked to the source, then "you may play a card exiled with it this turn for free"
    // Electrosiphon: energy equal to the countered spell's mana value
    // Brotherhood Scribe: a "whenever you get one or more {E}" trigger
    // Prismatic Strands: prevent all damage from sources of a chosen color this turn; a flashback cost of tapping a white creature
    // Lasting Tarfire: a "you put a counter on a creature this turn" condition
    // Cormela, Glamour Thief: a {1}, {T} mana ability whose {U}{B}{R} is spent only on instants and sorceries
    // Mizzix of the Izmagnus: a cast trigger comparing mana value with your experience counters; an instant/sorcery discount per experience counter
    // Adipose Offspring: emerge (and X from the sacrificed creature's toughness); token "2/2 white Alien creature token"
    // Ludevic, Necrogenius: exiling X creature cards from your graveyard as an activation cost
    // Neriv, Crackling Vanguard: counting differently named tokens you control; cards playable only during turns you attacked with a commander
    // Bounty Board: bounty counters and a "creature with a bounty counter dies" trigger
    // Estrid, the Masked: untap your enchanted permanents; token "Mask, a white Aura enchantment token with enchant permanent and umbra armor"; mill then return non-Auras, then Auras
    // Scarlet Witch, Chaotic Avenger: look at two and exile them face down linked to the source; cast a Hero or noncreature spell from among them for free
    // Infinite Reflection: your nontoken creatures become (and enter as) copies of the enchanted creature
    // Triarch Praetorian: an "enters from a graveyard" trigger condition
    // Dark Apostle: "the next noncreature spell you cast this turn has cascade"
    // Gargoyle Flock: a "creature entered under your control this turn" condition; token "1/1 blue Tyranid Gargoyle creature token with flying"
    // Lazotep Reaver: amass that lets the player choose which Army gets the counter (Effect::Amass takes the first)
    // Resurrection Orb: the "equipped creature dies" trigger putting that card in a target slot, so it can return under its owner's control at the next end step
    // Fiery Encore: a "when you discard a nonland card this way" reflexive trigger carrying the discarded card's mana value
    // Setzer, Wandering Gambler: a coin-flip "whenever you win" trigger; token "The Blackjack, a legendary 3/3 colorless Vehicle artifact token with flying and crew 2"
    // Lothlórien Blade: the equipped creature dealing damage equal to its power to a target when it attacks (the trigger doesn't carry the creature)
    // Pristine Angel: protection from artifacts and from each color only as long as it's untapped
    // Alela, Cunning Conqueror: the "one or more Faeries deal combat damage to a player" trigger doesn't carry the damaged player, so "that player controls" is wrong with three or more seats
    // Requiem Angel: an "another non-Spirit creature you control dies" trigger that counts tokens
    // W'Kabi, Shield of the Nation: a "you attack with your commander" trigger; a control-an-artifact-with-mana-value-4 condition; token "4/4 green Rhino creature token with trample"
    // Kalitas, Traitor of Ghet: exiling an opponent's dying nontoken creature and making a Zombie as the replacement
    // Killmonger, Ruthless Usurper: +1/+0 per artifact the defending player controls; the damaged player sacrificing an artifact of their choice
    // Thor, Asgard's Avenger: damage plus 1 from another source you control, any color (only Torbran's red plus 2 exists)
    // Ensign Harry Kim, Operations: a greater-power-only check on the entering creature; removing two +1/+1 counters from among your creatures as a cost
    // Age of Ultron: destroying up to one target per opponent plus deathtouch for artifact creatures; token "2/2 colorless Robot Villain artifact creature token"
    // Oubliette: phasing a creature out until the source leaves the battlefield, and tapping it as it phases in
    // Jenny, Generated Anomaly: exploring with the source on its own combat damage trigger (Explore needs the creature in a slot, which this trigger doesn't fill)
    // Ruxa, Patient Professor: "creature with no abilities" as a filter and static scope; assigning combat damage as though unblocked
    // Their Number Is Legion: casting itself from the graveyard with X; X tapped tokens
    // One with the Kami: a "modified creature you control dies" trigger; X tokens by the dead creature's power
    // Wort, the Raidmother: granting conspire to red or green instants and sorceries; token "1/1 red and green Goblin Warrior creature token"
    // Kasla, the Broken Halo: a "you cast another spell that has convoke" trigger
    // March from Velis Vel: choosing a nonbasic land type; those lands becoming copies of a creature until end of turn
    // Chandra, Torch of Defiance: "you may cast that card; if you don't, 2 damage to each opponent"
    // Doomed Artisan: Sculptures you control can't attack or block; token "0/0 colorless Sculpture artifact creature token with power and toughness each equal to the number of Sculptures you control"
    // Turf War: contested counters on one target land per player, and giving a contested land to the attacker's controller
    // Cmdr. Troi, Outgoing Empath: an opponent casting a spell from hand for free, which you copy, else you draw
    // Interplanar Beacon: mana of two different colors spent only on planeswalker spells
    // Rumbleweed: a cost reduction per land card in your graveyard
    // Satya, Aetherflux Genius: a tapped and attacking token copy sacrificed at the next end step unless you pay energy equal to its mana value
    // Helmut Zemo, Mastermind: casting a targeted instant or sorcery from the graveyard by paying for it, with a counter if you do
    // Elemental Spectacle: tokens per color among permanents you control
    // Evangel of Heliod: tokens equal to your devotion
    // Space Marine Devastator: squad
    // Zephyrim: squad
    // Nantuko Cultivator: discarding any number of land cards for that many counters and cards
    // Syr Armont, the Redeemer: token "Monster Role, a colorless Aura Role enchantment token with enchant creature and enchanted creature gets +1/+1 and has trample"
    // Felothar the Steadfast: all your creatures assigning combat damage by toughness and attacking despite defender; drawing by the sacrificed creature's toughness, then discarding by its power
    // Felix Five-Boots: doubling triggers caused by your creatures' combat damage to a player
    // Peema Trailblazer: energy equal to the combat damage dealt
    // Ordeal of Nylea: sacrificing the Aura at three +1/+1 counters; a "when you sacrifice this Aura" trigger
    // Emissary of Grudges: choosing new targets for the secretly chosen player's spell or ability, once
    // Sentinel Sarah Lyons: an "artifact entered under your control this turn" static; damage equal to your artifacts
    // Ramirez DePietro, Pillager: exiling the damaged player's top card, castable for as long as it stays exiled, on a Pirates combat damage trigger
    // Jar of Eyeballs: removing all eyeball counters as a cost and looking at that many cards
    // Monstrosity of the Lake: tapping all opponents' creatures and putting a stun counter on each
    // Ion Storm: removing a +1/+1 or charge counter from any permanent you control as a cost
    // Volrath, the Shapestealer: becoming a copy until your next turn, except 7/5 and with this ability
    // New Perspectives: paying {0} for cycling with seven or more cards in hand
    // Coram, the Undertaker: power from the greatest creature card in all graveyards; playing a land and a spell from cards milled this turn
    // Will Kenrith: base 0/3 and no abilities until your next turn; a cost reduction and a copying emblem for a target player; needs target-player choice for Partner with (no hard-wired "you")
    // Obscuring Aether: a discount for face-down creature spells; turning itself face down
    // Firebird, Blazing Ranger: other attacking creatures getting +X/+0 by its power
    // Animal Friend: a token with a counter per other Aura and Equipment attached to the creature
    // Elbrus, the Binding Blade: unattaching and then transforming on the equipped creature's combat damage
    for name in bolt_cards::scripts::W3_D9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn woodland_chasm_enters_tapped_and_taps_for_black_or_green() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Woodland Chasm");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let l = put(&mut g, 0, "Woodland Chasm");
    g.manual_mana[0] = true;
    let legal = g.legal_actions();
    let colors: Vec<u8> = (0..5)
        .filter(|&c| legal.contains(&Action::TapForMana(l, c)))
        .collect();
    assert_eq!(colors, [2, 4], "black and green only");
    act(&mut g, Action::TapForMana(l, 4));
    assert!(g.players[0].pool[0].colors[4]);
}

#[test]
fn carnage_altar_sacrifices_a_creature_to_draw() {
    let mut g = game2();
    let c = put(&mut g, 0, "Carnage Altar");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let uses = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == c))
            .collect::<Vec<_>>()
    };
    assert!(uses(&g).is_empty(), "no creature of yours to sacrifice");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    let a = uses(&g)[0];
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(untapped_lands(&g, 0), 22);
    assert!(!g.obj(c).tapped, "no tap in the cost");
}

#[test]
fn frost_titan_freezes_a_permanent_entering_and_attacking() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Grizzly Bears");
    let free = put(&mut g, 1, "Llanowar Elves");
    g.objects[free.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Frost Titan");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert!(g.obj(a).tapped);
    g.objects[c.0 as usize].since_turn = 0;
    attack_with(&mut g, &[c]);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(b).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(a).tapped && g.obj(b).tapped, "neither untaps this time");
    assert!(!g.obj(free).tapped, "the others do");
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(a).tapped && !g.obj(b).tapped, "only the next untap step");
}

#[test]
fn frost_titan_counters_an_opponents_spell_unless_they_pay_two() {
    for (lands, pay, dies) in [(5, true, true), (5, false, false), (4, true, false)] {
        let mut g = game2();
        let t = put(&mut g, 0, "Frost Titan");
        let m = hand(&mut g, 1, "Murder");
        turn_of(&mut g, 4, 1);
        // Leave the opponent `lands` untapped lands, three of them Swamps for Murder.
        let swamps: Vec<ObjId> = named(&g, 1, "Swamp").into_iter().take(lands).collect();
        for l in g.permanents(1).collect::<Vec<_>>() {
            g.objects[l.0 as usize].tapped = !swamps.contains(&l);
        }
        act(&mut g, Action::Cast(m));
        act(&mut g, Action::Target(Target::Object(t)));
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(t).zone == Zone::Graveyard, dies, "{lands} lands, pay {pay}");
        assert_eq!(g.obj(m).zone, Zone::Graveyard);
    }
}

#[test]
fn april_oneil_investigates_for_mutants_ninjas_and_turtles() {
    let mut g = game2();
    put(&mut g, 0, "April O'Neil, Live on the Scene");
    let mut want = 0;
    // A Mutant, a Ninja, a Turtle, then neither.
    for (name, hit) in [
        ("Mona Lisa, Science Geek", true),
        ("Fang of Shigeki", true),
        ("Aegis Turtle", true),
        ("Grizzly Bears", false),
    ] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        want += hit as usize;
        assert_eq!(tokens(&g, 0, "Clue").len(), want, "{name}");
    }
    let c = hand(&mut g, 1, "Aegis Turtle");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), want, "an opponent's Turtle");
}

#[test]
fn mirror_of_galadriel_costs_less_for_your_legendary_creatures() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mirror of Galadriel");
    put(&mut g, 0, "Captain Lannery Storm");
    put(&mut g, 0, "Mona Lisa, Science Geek");
    put(&mut g, 0, "Grizzly Bears"); // not legendary
    put(&mut g, 1, "Captain Lannery Storm"); // not yours
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    assert_eq!(untapped_lands(&g, 0), 25 - 3, "{{5}} less two");
    let mut scried = false;
    run(&mut g, |g| {
        scried |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert!(scried, "a choice for the scry");
    assert_eq!(hand_len(&g, 0), h + 1);
    assert!(g.obj(m).tapped);
    let _ = bolt;
}

#[test]
fn notion_rain_surveils_draws_two_and_burns_you() {
    let mut g = game2();
    let deep = on_top(&mut g, 0, "Grizzly Bears");
    let next = on_top(&mut g, 0, "Llanowar Elves");
    let a = on_top(&mut g, 0, "Lightning Bolt");
    let b = on_top(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Notion Rain");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    // Bin both cards looked at.
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(a), Action::Pick(b), Action::Yes]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(next).zone, Zone::Hand);
    assert_eq!(g.obj(deep).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(life(&g), [38, 40]);
}

#[test]
fn bounty_agent_destroys_a_legendary_permanent() {
    let mut g = game2();
    let a = put(&mut g, 0, "Bounty Agent");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let walker = put(&mut g, 1, "Vivien on the Hunt");
    let legend = put(&mut g, 1, "Captain Lannery Storm");
    let relic = put(&mut g, 1, "Mirror of Galadriel");
    act(&mut g, Action::Activate(a, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&legend) && offered.contains(&relic));
    assert!(
        !offered.contains(&bear) && !offered.contains(&ring),
        "not legendary"
    );
    assert!(
        !offered.contains(&walker),
        "a planeswalker isn't one of the types"
    );
    act(&mut g, Action::Target(Target::Object(relic)));
    settle(&mut g);
    assert_eq!(g.obj(relic).zone, Zone::Graveyard);
    assert_eq!(g.obj(legend).zone, Zone::Battlefield);
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "sacrificed");
}

#[test]
fn triskelion_pings_with_its_counters() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Triskelion");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    for t in [Target::Object(elf), Target::Player(1), Target::Player(1)] {
        act(&mut g, Action::Activate(c, 0));
        act(&mut g, Action::Target(t));
        settle(&mut g);
    }
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(life(&g), [40, 38]);
    assert_eq!((g.power(c), g.toughness(c)), (1, 1));
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no counters left"
    );
}

#[test]
fn mnemonic_wall_may_return_an_instant_or_sorcery() {
    for take in [true, false] {
        let mut g = game2();
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Lightning Bolt");
        let c = hand(&mut g, 0, "Mnemonic Wall");
        act(&mut g, Action::Cast(c));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(bolt))) {
                return Action::Target(Target::Object(bolt));
            }
            if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(offered, [bolt]);
        assert_eq!(g.obj(bolt).zone, if take { Zone::Hand } else { Zone::Graveyard });
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    }
}

#[test]
fn floriferous_vinewall_finds_a_land_in_the_top_six() {
    let mut g = game2();
    let seventh = on_top(&mut g, 0, "Mountain");
    let mut six = vec![on_top(&mut g, 0, "Swamp")];
    for name in [
        "Lightning Bolt",
        "Grizzly Bears",
        "Sol Ring",
        "Murder",
        "Divination",
    ] {
        six.push(on_top(&mut g, 0, name));
    }
    let c = hand(&mut g, 0, "Floriferous Vinewall");
    act(&mut g, Action::Cast(c));
    let mut picks = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        picks.extend(l.iter().filter_map(|a| match a {
            Action::Pick(x) => Some(*x),
            _ => None,
        }));
        l.into_iter()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(Action::No)
    });
    assert_eq!(picks, [six[0]], "only the land among the six");
    assert_eq!(g.obj(six[0]).zone, Zone::Hand);
    assert_eq!(g.players[0].library.last(), Some(&seventh));
    let bottom: Vec<ObjId> = g.players[0].library[..5].to_vec();
    assert!(
        six[1..].iter().all(|x| bottom.contains(x)),
        "the rest on the bottom"
    );
}

/// Casts `card` face down for {3}, then turns it up with its morph action, answering with `f`.
fn morph_up(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastAlternative(card));
    settle(g);
    assert_eq!((g.power(card), g.toughness(card)), (2, 2), "face down");
    act(g, Action::Activate(card, 0));
    run(g, f);
}

#[test]
fn skinthinner_turned_up_destroys_a_nonblack_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let black = put(&mut g, 1, "Vampire Nighthawk");
    let c = hand(&mut g, 0, "Skinthinner");
    let mut offered = Vec::new();
    morph_up(&mut g, c, |g| {
        offered.extend(object_targets(g));
        pick(vec![Target::Object(bear)])(g)
    });
    assert_eq!(offered, [bear], "neither the Nighthawk nor itself");
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(black).zone, Zone::Battlefield);
    assert_eq!((g.power(c), g.toughness(c)), (2, 1));
    assert_eq!(untapped_lands(&g, 0), 25 - 3 - 5);
    // Cast face up, it does nothing.
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Skinthinner");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
}

#[test]
fn riptide_survivor_turned_up_discards_two_and_draws_three() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Riptide Survivor");
    let a = hand(&mut g, 0, "Lightning Bolt");
    let b = hand(&mut g, 0, "Sol Ring");
    let keep = hand(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    morph_up(&mut g, c, |g| {
        let l = g.legal_actions();
        [a, b]
            .into_iter()
            .flat_map(|x| [Action::Discard(x), Action::Pick(x)])
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(keep).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), h - 1 - 2 + 3);
    assert_eq!(untapped_lands(&g, 0), 25 - 3 - 3);
}

#[test]
fn boon_satyr_bestowed_pumps_then_becomes_a_creature_again() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boon Satyr");
    act(&mut g, Action::CastAlternative(c));
    act(&mut g, Action::Target(Target::Object(b)));
    assert_eq!(untapped_lands(&g, 0), 20, "the bestow cost");
    settle(&mut g);
    assert_eq!((g.power(b), g.toughness(b)), (6, 4));
    assert!(!g.types_of(c).creature, "an Aura");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.types_of(c).creature);
    assert_eq!((g.power(c), g.toughness(c)), (4, 2));
}

#[test]
fn boon_satyr_has_flash_and_pumps_nothing_as_a_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boon Satyr");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0), "the opponent's turn");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.types_of(c).creature);
    assert_eq!(g.power(b), 2);
}

#[test]
fn maestros_charm_takes_one_of_five_or_drains_or_burns() {
    let mut g = game2();
    let sixth = on_top(&mut g, 0, "Island");
    let five: Vec<ObjId> = [
        "Lightning Bolt",
        "Grizzly Bears",
        "Sol Ring",
        "Murder",
        "Divination",
    ]
    .into_iter()
    .map(|n| on_top(&mut g, 0, n))
    .collect();
    let c = hand(&mut g, 0, "Maestros Charm");
    act(&mut g, Action::CastModal(c, 0));
    let want = five[2];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(want)) {
            Action::Pick(want)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(want).zone, Zone::Hand);
    for &x in five.iter().filter(|&&x| x != want) {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.players[0].library.last(), Some(&sixth));

    let mut g = multi(3);
    let c = hand(&mut g, 0, "Maestros Charm");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(life(&g), [43, 37, 37]);
    let w = put(&mut g, 1, "Vivien on the Hunt");
    let t = put(&mut g, 1, "Frost Titan");
    let c = hand(&mut g, 0, "Maestros Charm");
    act(&mut g, Action::CastModal(c, 2));
    let offered = object_targets(&g);
    assert!(offered.contains(&w) && offered.contains(&t));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Player(1))));
    let b = put(&mut g, 1, "Kogla, the Titan Ape");
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "7/6");
    assert_eq!(g.objects[b.0 as usize].damage, 5);
}

#[test]
fn sanctuary_lockdown_pumps_humans_and_taps_two_to_tap_one() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sanctuary Lockdown");
    let a = put(&mut g, 0, "Captain Lannery Storm");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Captain Lannery Storm");
    assert_eq!((g.power(a), g.toughness(a)), (3, 3));
    assert_eq!(g.power(bear), 2, "not a Human");
    assert_eq!(g.power(theirs), 2, "not yours");
    let uses = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == s))
            .collect::<Vec<_>>()
    };
    assert!(uses(&g).is_empty(), "one Human isn't two");
    // Summoning sick Humans can pay: it isn't a {T} ability.
    let b = g.add_card(0, cid("Weathered Wayfarer"), Zone::Battlefield);
    let u = uses(&g)[0];
    act(&mut g, u);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        pick(vec![Target::Object(theirs)])(g)
    });
    assert_eq!(offered, [theirs]);
    assert!(g.obj(theirs).tapped && g.obj(a).tapped && g.obj(b).tapped);
    assert!(!g.obj(bear).tapped);
    assert_eq!(untapped_lands(&g, 0), 23);
}

#[test]
fn selesnya_eulogist_exiles_a_creature_card_and_populates() {
    let mut g = game2();
    let e = put(&mut g, 0, "Selesnya Eulogist");
    let rally = hand(&mut g, 0, "Goblin Rally");
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    let bolt = graveyard(&mut g, 1, "Lightning Bolt");
    // No creature token: the exile happens anyway.
    act(&mut g, Action::Activate(e, 0));
    assert_eq!(object_targets(&g), [dead], "creature cards only");
    act(&mut g, Action::Target(Target::Object(dead)));
    settle(&mut g);
    assert_eq!(g.obj(dead).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(g.creatures(0).count(), 1, "nothing to populate");
    cast_with(&mut g, rally, first);
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    act(&mut g, Action::Target(Target::Object(mine)));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 5);
}

#[test]
fn cage_of_hands_stops_attacks_and_blocks_and_returns_to_hand() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cage of Hands");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    attack_with(&mut g, &[mine]);
    to_blocks_or_main2(&mut g);
    assert!(!can_block(&g, bear), "caged");
    turn_of(&mut g, 4, 1);
    assert!(!can_attack(&mut g, bear));
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    turn_of(&mut g, 6, 1);
    assert!(can_attack(&mut g, bear), "free again");
}

#[test]
fn an_uncaged_bear_could_have_blocked() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[mine]);
    to_blocks_or_main2(&mut g);
    assert!(can_block(&g, bear), "what Cage of Hands' test rules out");
}

#[test]
fn sentinel_sliver_gives_your_slivers_vigilance() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sentinel Sliver");
    let other = put(&mut g, 0, "Necrotic Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Necrotic Sliver");
    assert!(g.keywords(s).has(Keywords::VIGILANCE));
    assert!(g.keywords(other).has(Keywords::VIGILANCE));
    assert!(!g.keywords(bear).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
    attack_with(&mut g, &[other, bear]);
    assert!(!g.obj(other).tapped && g.obj(bear).tapped);
}

#[test]
fn wydwen_returns_to_its_owners_hand_for_a_life() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wydwen, the Biting Gale");
    act(&mut g, Action::Activate(w, 0));
    assert_eq!(life(&g), [39, 40], "life is a cost");
    assert_eq!(untapped_lands(&g, 0), 23);
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Hand);
    assert!(g.players[0].hand.contains(&w));
}

#[test]
fn embodiment_of_insight_animates_a_land_on_landfall() {
    for take in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Embodiment of Insight");
        let land = named(&g, 0, "Forest")[0];
        let plain = named(&g, 1, "Forest")[0];
        let bear = put(&mut g, 0, "Grizzly Bears");
        let drop = hand(&mut g, 0, "Mountain");
        act(&mut g, Action::PlayLand(drop));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(land))) {
                Action::Target(Target::Object(land))
            } else if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert!(offered.contains(&drop) && !offered.contains(&plain) && !offered.contains(&bear));
        assert_eq!(g.types_of(land).creature, take);
        assert!(g.types_of(land).land);
        if take {
            assert_eq!((g.power(land), g.toughness(land)), (3, 3));
            assert!(g.has_subtype(land, "Elemental"));
            assert!(g.keywords(land).has(Keywords::HASTE));
            assert!(g.keywords(land).has(Keywords::VIGILANCE), "a land creature");
            turn_of(&mut g, 4, 1);
            assert!(!g.types_of(land).creature, "until end of turn");
        }
        assert!(!g.keywords(bear).has(Keywords::VIGILANCE), "not a land");
    }
}

#[test]
fn laser_screwdriver_taps_surveils_goads_and_makes_mana() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let use_ = |g: &mut Game, n: usize| {
        let s = put(g, 0, "Laser Screwdriver");
        act(g, Action::Activate(s, n));
        s
    };
    let s = use_(&mut g, 0);
    assert!(!object_targets(&g).contains(&bear), "artifacts only");
    act(&mut g, Action::Target(Target::Object(ring)));
    settle(&mut g);
    assert!(g.obj(ring).tapped && g.obj(s).tapped);
    let top = on_top(&mut g, 0, "Lightning Bolt");
    use_(&mut g, 1);
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(top), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
    use_(&mut g, 2);
    assert!(!object_targets(&g).contains(&ring), "creatures only");
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert!(g.is_goaded(bear));
    assert_eq!(untapped_lands(&g, 0), 25 - 1 - 2 - 3);
    let s = put(&mut g, 0, "Laser Screwdriver");
    g.manual_mana[0] = true;
    let legal = g.legal_actions();
    assert!((0..5).all(|c| legal.contains(&Action::TapForMana(s, c))));
}

#[test]
fn conclave_evangelist_copies_itself_when_it_connects() {
    let mut g = game2();
    let c = put(&mut g, 0, "Conclave Evangelist");
    attack_with(&mut g, &[c]);
    to_main2(&mut g);
    assert_eq!(life(&g)[1], 36);
    let t = tokens(&g, 0, "Conclave Evangelist");
    assert_eq!(t.len(), 1, "no other opponent for myriad");
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (4, 4));
    assert!(!g.obj(t[0]).tapped);
    // Blocked, it makes none.
    let mut g = game2();
    let c = put(&mut g, 0, "Conclave Evangelist");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[c]);
    to_blocks_or_main2(&mut g);
    act(
        &mut g,
        Action::Block {
            blocker: bear,
            attacker: c,
        },
    );
    act(&mut g, Action::FinishBlocks);
    to_main2(&mut g);
    assert!(tokens(&g, 0, "Conclave Evangelist").is_empty());
}

#[test]
fn conclave_evangelists_myriad_attacks_each_other_opponent() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Conclave Evangelist");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    advance_yes(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g), [40, 36, 36, 36]);
    // The two myriad tokens are gone; each of the three hits left a copy.
    assert_eq!(tokens(&g, 0, "Conclave Evangelist").len(), 3);
}

#[test]
fn gryffs_boon_pumps_and_comes_back_attached() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gryff's Boon");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert_eq!((g.power(a), g.toughness(a)), (3, 2));
    assert!(g.keywords(a).has(Keywords::FLYING));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(untapped_lands(&g, 0), lands - 4);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::FLYING));
    // Only as a sorcery, and only from the graveyard.
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
    let c = graveyard(&mut g, 0, "Gryff's Boon");
    untap_lands(&mut g, 0);
    assert!(g.legal_actions().contains(&Action::Activate(c, 0)));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
}

#[test]
fn cosmic_crucible_adds_four_mana_and_copies_one_spell_a_turn() {
    let mut g = game2();
    put(&mut g, 0, "Cosmic Crucible");
    let cast_bolt = |g: &mut Game, yes: bool| {
        let c = hand(g, 0, "Lightning Bolt");
        let mut asked = false;
        cast_with(g, c, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                asked = true;
                return if yes { Action::Yes } else { Action::No };
            }
            pick(vec![Target::Player(1)])(g)
        });
        asked
    };
    assert!(cast_bolt(&mut g, false));
    assert_eq!(life(&g)[1], 37, "declined");
    assert!(cast_bolt(&mut g, true), "declining doesn't use it up");
    assert_eq!(life(&g)[1], 31, "the spell and its copy");
    assert!(!cast_bolt(&mut g, true), "once each turn");
    assert_eq!(life(&g)[1], 28);
    // A creature spell isn't copied; next turn it works again, and a permanent's copy is a token.
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.players[0].pool.len(), 4);
    assert!(g.players[0].pool.iter().all(|m| m.colors == [true; 5]));
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let mut asked = false;
    cast_with(&mut g, bear, |g| {
        asked = true;
        first(g)
    });
    assert!(!asked);
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(named(&g, 0, "Sol Ring").len(), 2);
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 1);
}

#[test]
fn cosmic_crucible_copy_may_have_new_targets() {
    let mut g = game2();
    put(&mut g, 0, "Cosmic Crucible");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let there = Action::Target(Target::Object(bear));
        if l.contains(&there) {
            there
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn svyelun_is_indestructible_with_two_other_merfolk() {
    let mut g = game2();
    let s = put(&mut g, 0, "Svyelun of Sea and Sky");
    put(&mut g, 0, "Merfolk Looter");
    put(&mut g, 1, "Merfolk Looter");
    put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.keywords(s).has(Keywords::INDESTRUCTIBLE),
        "one other Merfolk of yours"
    );
    put(&mut g, 0, "Merfolk Looter");
    assert!(g.keywords(s).has(Keywords::INDESTRUCTIBLE));
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[s]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn svyelun_wards_your_other_merfolk() {
    // (the target, whether paying nothing stops Murder)
    for (name, warded) in [
        ("Merfolk Looter", true),
        ("Llanowar Elves", false),
        ("Svyelun of Sea and Sky", false),
    ] {
        let mut g = game2();
        let s = put(&mut g, 0, "Svyelun of Sea and Sky");
        let t = if name == "Svyelun of Sea and Sky" {
            s
        } else {
            put(&mut g, 0, name)
        };
        let murder = hand(&mut g, 1, "Murder");
        turn_of(&mut g, 4, 1);
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(Target::Object(t)));
        run(&mut g, no_or_first);
        assert_eq!(g.obj(t).zone == Zone::Battlefield, warded, "{name}");
    }
}

#[test]
fn redcap_gutter_dweller_makes_rats_and_eats_one_each_upkeep() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Redcap Gutter-Dweller");
    cast_with(&mut g, c, first);
    let rats = tokens(&g, 0, "Rat");
    assert_eq!(rats.len(), 2);
    assert_eq!((g.power(rats[0]), g.toughness(rats[0])), (1, 1));
    turn_of(&mut g, 4, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack_as(&mut g, 1, bear);
    to_blocks_or_main2(&mut g);
    assert!(!can_block(&g, rats[0]) && can_block(&g, c), "Rats can't block");
    // Your upkeep: sacrifice one, or not.
    for take in [false, true] {
        let turn = if take { 7 } else { 5 };
        let power = g.power(c);
        let top = on_top(&mut g, 0, "Lightning Bolt");
        g.start_turn(turn, 0);
        let mut guard = 0;
        while g.step != Step::Main1 || !g.items.is_empty() || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 200);
            let l = g.legal_actions();
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ if !take && l.contains(&Action::No) => Action::No,
                _ => l
                    .iter()
                    .copied()
                    .find(|a| matches!(*a, Action::Pick(x) if x == rats[1]))
                    .unwrap_or_else(|| yes_or_first(&g)),
            };
            act(&mut g, a);
        }
        assert_eq!(g.power(c), power + take as i32);
        if take {
            assert_eq!(g.obj(top).zone, Zone::Exile);
            assert_eq!(tokens(&g, 0, "Rat"), [rats[0]]);
            let play = Action::Cast(top);
            assert!(g.legal_actions().contains(&play), "playable this turn");
            turn_of(&mut g, 9, 0);
            assert!(!g.legal_actions().contains(&play), "only that turn");
        } else {
            assert_eq!(tokens(&g, 0, "Rat").len(), 2);
            assert_ne!(g.obj(top).zone, Zone::Exile);
        }
    }
}

#[test]
fn channeled_force_discards_x_draws_x_and_burns_x() {
    for aim in [true, false] {
        let mut g = game2();
        let t = put(&mut g, 1, "Frost Titan");
        put(&mut g, 1, "Grizzly Bears");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Channeled Force");
        for _ in 0..3 {
            hand(&mut g, 0, "Sol Ring");
        }
        let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
        act(&mut g, Action::CastX(c, 2));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let two = [Target::Player(1), Target::Object(bear)].map(Action::Target);
            if l.contains(&two[0]) {
                two[0]
            } else if aim && l.contains(&two[1]) {
                two[1]
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(hand_len(&g, 0), h0 - 3, "cast it and discarded two");
        assert_eq!(hand_len(&g, 1), h1 + 2, "target player draws");
        assert_eq!(
            g.obj(bear).zone,
            if aim { Zone::Graveyard } else { Zone::Battlefield }
        );
        assert_eq!(g.obj(t).zone, Zone::Battlefield);
        assert_eq!(life(&g), [40, 40]);
        assert_eq!(untapped_lands(&g, 0), 21, "X isn't mana");
    }
}

#[test]
fn surgehacker_mech_hits_for_twice_your_vehicles_and_is_crewed() {
    let mut g = game2();
    put(&mut g, 0, "Rolling Hamsphere");
    put(&mut g, 1, "Rolling Hamsphere"); // not yours
    let titan = put(&mut g, 1, "Kogla, the Titan Ape");
    let mine = put(&mut g, 0, "Frost Titan");
    let c = hand(&mut g, 0, "Surgehacker Mech");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        offered.extend(object_targets(g));
        pick(vec![Target::Object(titan)])(g)
    });
    assert_eq!(offered, [titan], "an opponent's creature or planeswalker");
    assert_eq!(g.objects[titan.0 as usize].damage, 4, "two Vehicles");
    assert!(!g.types_of(c).creature);
    let crew: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == c))
        .collect();
    act(&mut g, crew[0]);
    settle(&mut g);
    assert!(g.types_of(c).creature && g.obj(mine).tapped);
    assert_eq!((g.power(c), g.toughness(c)), (5, 5));
    // Power 2 isn't enough.
    let mut g = game2();
    let c = put(&mut g, 0, "Surgehacker Mech");
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == c)));
}

#[test]
fn hoverguard_sweepers_bounces_up_to_two_different_creatures() {
    for n in 0..=2 {
        let mut g = game2();
        let a = put(&mut g, 1, "Grizzly Bears");
        let b = put(&mut g, 0, "Llanowar Elves");
        let ring = put(&mut g, 1, "Sol Ring");
        let c = hand(&mut g, 0, "Hoverguard Sweepers");
        let mut picked = Vec::new();
        cast_with(&mut g, c, |g| {
            let offered = object_targets(g);
            assert!(!offered.contains(&ring));
            assert!(
                picked.iter().all(|x| !offered.contains(x)),
                "not the same one twice"
            );
            match [a, b].into_iter().find(|x| offered.contains(x)) {
                Some(x) if picked.len() < n => {
                    picked.push(x);
                    Action::Target(Target::Object(x))
                }
                _ => no_or_first(g),
            }
        });
        assert_eq!(picked.len(), n);
        assert_eq!(g.players[1].hand.contains(&a), n >= 1);
        assert_eq!(g.players[0].hand.contains(&b), n >= 2);
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
}
