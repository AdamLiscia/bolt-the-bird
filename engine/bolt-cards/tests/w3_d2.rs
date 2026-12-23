//! Cards push 3, desktop lane D2. Scripts in src/scripts/w3_d2.rs. Helpers copied from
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

/// The start of seat `q`'s turn `turn`, played through so cleanup steps happen.
fn begin_turn(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active) == (turn, q)
    });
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

/// Attacks the other player (two seats) with `who`, answering attack triggers with `f`, and stops
/// with the triggers resolved.
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// To the second main phase, no blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Answers each target of `want` in turn as it is offered, then stops ("up to"), and says yes.
fn each_of(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(i) = left.iter().position(|&t| l.contains(&Action::Target(t))) {
            return Action::Target(left.remove(i));
        }
        if matches!(g.pending, Pending::ChooseTarget(_)) && l.contains(&Action::No) {
            return Action::No;
        }
        yes_or_first(g)
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().iter().any(|a| match *a {
        Action::Activate(x, _) | Action::ActivateWith(x, _, _) => x == id,
        Action::ActivateX { id: x, .. } => x == id,
        _ => false,
    })
}

fn can_cast(g: &Game, id: ObjId) -> bool {
    g.legal_actions().iter().any(|a| match *a {
        Action::Cast(x) | Action::CastX(x, _) | Action::CastModal(x, _) => x == id,
        _ => false,
    })
}

#[test]
fn every_lane_w3_d2_card_is_supported() {
    // Keywords only, supported before this lane:
    supported("Venomthrope");
    // Parked:
    // Burakos, Party Leader: no party-size count for an effect (only a cost reduction and a full-party check).
    // Curse of Conformity: no static on the enchanted player's nonlegendary creatures (base 3/3, no creature types).
    // Shard of the Nightbringer: no "loses half their life, you gain that much" without kicker.
    // Trash for Treasure: no plain "sacrifice an artifact" additional cost (only the X one, Reshape's).
    // Endless Foot Assault: no squad; token "a 1/1 black Ninja creature token".
    // Vexing Radgull: no "two rad counters if they have none, otherwise proliferate".
    // Ascendant Acolyte: no "enters with a +1/+1 counter for each +1/+1 counter among other creatures you control".
    // Cait, Cage Brawler: no you-and-defender loot that compares the discarded cards' mana values.
    // Seal of the Guildpact: no choice of two colors as it enters, nor a per-chosen-color discount.
    // War Cadence: no "creatures can't block unless their controller pays {X} each" this turn.
    // Goldwardens' Gambit: no "for each of those tokens, you may attach an Equipment you control to it".
    // Kosei, Penitent Warlord: no "enchanted, equipped, and has a counter" condition on its trigger.
    // Hero of Bretagard: no trigger on your cards exiled from hand or permanents your spells and abilities exile, with the count.
    // Truth or Consequences: no secret truth-or-consequences vote (Círdan's secret vote is for players), nor a random opponent.
    // Mari, the Killing Quill: no exile with a hit counter, nor the granted remove-a-hit-counter trigger.
    // Smelting Vat: no "up to two noncreature artifacts with total mana value at most the sacrificed one's" from the top eight.
    // Aetherborn Marauder: no "move any number of +1/+1 counters from other permanents you control onto this".
    // The Ninth Doctor: no additional upkeep after this one when it untaps in your untap step.
    // Oona's Blackguard: the plus-counter combat-damage trigger doesn't carry the damaged player ("that player", 3+ seats).
    // Haldir, Lórien Lieutenant: no pump of other Elves by the source's +1/+1 counters.
    // Archon of Valor's Reach: no card type chosen as it enters that players can't cast.
    // Mog, Moogle Warrior: no each-player-may-discard with the two riders; token "a 1/2 white Moogle creature token with lifelink".
    // Admiral Beckett Brass: no "controlled by a player dealt combat damage by three or more Pirates this turn" filter.
    // Abstract Performance: no face-down and face-up piles an opponent chooses from.
    // Master of Predicaments: no guess about a chosen card's mana value.
    // Vesuvan Drifter: no "may reveal your top card; become a copy of that creature card until end of turn, with flying".
    // Dusk Urchins: no "-1/-1 counter on this", nor a draw for each -1/-1 counter it died with.
    // Parnesse, the Subtle Brush: no counter-unless-pays-life for any target of yours, nor a copy trigger for opponents.
    // Massacre Girl, Known Killer: no wither for creatures you control, nor a died-with-toughness-below-1 trigger.
    // Chandra, Awakened Inferno: no untargeted emblem for each opponent, nor "if dealt damage this way would die, exile it" on X damage.
    // Ghalta and Mavren: no attacking X/X by the greatest power among other attackers; token "an X/X green Dinosaur creature token with trample".
    // Reincarnation: no "when that creature dies this turn" return of a chosen creature card from its owner's graveyard under that owner.
    // Aminatou, Veil Piercer: no miracle grant to enchantment cards at their cost less {4} (Lorehold's is instants and sorceries for {2}).
    // Plasm Capture: no any-combination mana at your next first main phase (Mana Drain's is colorless, any main phase).
    // Renegade Bull: no +X/+0 by the cast spell's mana value (Skittering Cicada's is +X/+X).
    // Wayta, Trainer Prodigy: no {2} less when both targets are yours, nor doubling of your creatures' damage triggers.
    // From the Ashes: no destroy-all-nonbasic-lands with a basic for each (Wave of Vitriol sacrifices, and other types too).
    // Firespout: no damage to each creature with flying alone.
    // Zenith Flare: no count of cards with cycling in your graveyard.
    // Zndrsplt, Eye of Wisdom: no flip-until-you-lose without copies, nor a player-wins-a-flip trigger.
    // Expansion Algorithm: no proliferate X times.
    // Gix, Yawgmoth Praetor: no pay-1-life-to-draw for the hitting creature's controller, nor a discard-X-cards cost.
    // Boromir, Gondor's Hope: no look-at-top pick of "a Human or artifact card".
    // Mole Module: no "mill four, may put a permanent card from among them onto the battlefield".
    // Nuka-Nuke Launcher: no "until end of their next turn, two rad counters whenever they cast a spell".
    // Cadric, Soul Kindler: no legend-rule exemption for tokens only, nor a nontoken legendary permanent enters trigger.
    // Saheeli's Directive: no "any number of artifact cards with mana value X or less" from the top X (Genesis Wave's is any permanent).
    // Wakka, Devoted Guardian: no "if a counter was put on this creature this turn" condition.
    // Haunting Imitation: no each-player top-card reveal that copies the creature cards as 1/1 flying Spirits.
    // Glissa Sunslayer: no "remove up to three counters from target permanent".
    // Turn to Frog: no "loses all abilities until end of turn" for one target (LoseAllAbilities lasts).
    // Bladegriff Prototype: no target chosen by the damaged player.
    // Tesak, Judith's Hellhound: no unleash grant to other Dogs, haste static by counters, nor {R} per attacker.
    // Ground Assault: no damage equal to the number of lands you control.
    // Teferi, Temporal Archmage: no emblem letting all your planeswalkers activate at instant speed on any turn.
    // Oft-Nabbed Goat: no opponents-only activated ability that gives them control, nor its dies trigger.
    // Rootha, Mastering the Moment: no greatest mana value among instants and sorceries cast this turn; token "an X/X blue and red Elemental creature token with flying and haste".
    // Rough // Tumble: no damage to each creature with flying alone (Tumble).
    // Counterflux: no "counter each spell you don't control" (overload).
    // Soulherder: no "whenever a creature is exiled from the battlefield" trigger.
    // Blazing Sunsteel: no +1/+0 for each opponent, nor an equipped-creature-is-dealt-damage trigger.
    // Vision, Synthezoid Avenger: no "a player casts a spell on a turn that isn't theirs" trigger (another opponent's turn, 3+ seats).
    // Onakke Oathkeeper: no attack tax for planeswalkers only.
    // Oath of Eorl: token "a 1/1 white Human Soldier creature token" (the shared one is colorless).
    // The Master, Multiplied: no legend-rule exemption for creature tokens only, nor "your triggers can't make you sacrifice or exile creature tokens".
    // Great Intelligence's Plan: no villainous choice of discard three or a free spell from hand.
    // Alicia Masters, Skilled Sculptor: no "if you've cast a noncreature spell this turn" condition.
    // Weeping Angel: no "isn't a creature until end of turn", nor combat damage replaced by a shuffle into the library.
    // Captain of the Watch: token "a 1/1 white Soldier creature token" (the shared one is colorless).
    // Architect of the Untamed: token "a 6/6 colorless Beast artifact creature token".
    // Clamavus: no +1/+1 per +1/+1 counter on each creature.
    // Tomik, Wielder of Law: no affinity for planeswalkers (the per-permanent discount reads subtypes only).
    // Behemoth of Vault 0: no "may pay {E} equal to the target's mana value; when you do, destroy it".
    for name in bolt_cards::scripts::W3_D2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn path_of_the_ghosthunter_makes_x_fliers() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Path of the Ghosthunter");
    act(&mut g, Action::CastX(c, 3));
    settle(&mut g);
    let sp = tokens(&g, 0, "Spirit");
    assert_eq!(sp.len(), 3);
    assert!(g.keywords(sp[0]).has(Keywords::FLYING));
    assert_eq!((g.power(sp[0]), g.toughness(sp[0])), (1, 1));
    assert_eq!(g.colors_of(sp[0]), [true, false, false, false, false]);
}

#[test]
fn drowner_of_hope_makes_scions_and_taps_by_sacrificing_one() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Drowner of Hope");
    cast_with(&mut g, c, first);
    assert_eq!(g.colors_of(c), [false; 5], "devoid");
    let sc = tokens(&g, 0, "Eldrazi Scion");
    assert_eq!(sc.len(), 2);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, c)),
        "Drowner is an Eldrazi, not a Scion"
    );
    act(&mut g, Action::ActivateWith(c, 0, sc[0]));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 1);
}

#[test]
fn fiery_fall_burns_a_creature_or_cycles_for_a_basic() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fiery Fall");
    act(&mut g, Action::Cast(c));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Player(1))),
        "creatures only"
    );
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).damage.max(5), 5);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "Fiery Fall");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "the Fall out, a basic in");
    let got = *g.players[0].hand.last().unwrap();
    assert!(g.types_of(got).basic);
}

#[test]
fn aethergeode_miner_gets_energy_and_blinks() {
    let mut g = game2();
    let m = put(&mut g, 0, "Aethergeode Miner");
    assert!(!can_activate(&g, m), "no energy");
    attack(&mut g, &[m], first);
    assert_eq!(g.players[0].energy, 2);
    g.objects[m.0 as usize].counters = 2;
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert_eq!(g.obj(m).counters, 0, "a new object");
    assert!(!g.obj(m).tapped);
}

#[test]
fn mind_spring_draws_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mind Spring");
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastX(c, 4));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 3);
}

#[test]
fn tocasias_dig_site_surveils() {
    for bin in [true, false] {
        let mut g = game2();
        let l = put(&mut g, 0, "Tocasia's Dig Site");
        let top = *g.players[0].library.last().unwrap();
        act(&mut g, Action::Activate(l, 0));
        run(&mut g, if bin { yes_or_first } else { no_or_first });
        assert!(g.obj(l).tapped);
        let to = if bin { Zone::Graveyard } else { Zone::Library };
        assert_eq!(g.obj(top).zone, to);
        assert!(!can_activate(&g, l), "tapped");
    }
}

#[test]
fn striding_shotcaller_prepares_on_a_hit_and_runs_the_play() {
    let mut g = game2();
    let s = put(&mut g, 0, "Striding Shotcaller");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.is_prepared(s));
    attack(&mut g, &[a], first);
    to_main2(&mut g);
    assert!(g.is_prepared(s));
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastOmen(s));
    let mut want = each_of(vec![Target::Object(a), Target::Object(b), Target::Object(c)]);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Amount(2)) {
            Action::Amount(2) // X = 2
        } else {
            want(g)
        }
    });
    assert_eq!((g.power(a), g.power(b), g.power(c)), (3, 3, 2), "at most X");
    assert!(g.keywords(a).has(Keywords::FLYING) && !g.keywords(c).has(Keywords::FLYING));
    assert_eq!(hand_len(&g, 0), h + 1);
    assert!(!g.is_prepared(s));
}

#[test]
fn painted_bluffs_filters_one_mana() {
    for (lands, ok) in [
        (&["Plains"][..], false),
        (&["Painted Bluffs"], false),
        (&["Painted Bluffs", "Plains"], true),
    ] {
        let mut g = game_with(2, 0);
        for l in lands {
            put(&mut g, 0, l);
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        assert_eq!(can_cast(&g, bolt), ok, "{lands:?}");
    }
}

#[test]
fn stoke_the_flames_convokes_for_four() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Mountain");
    }
    let c = hand(&mut g, 0, "Stoke the Flames");
    let a = put(&mut g, 0, "Grizzly Bears");
    assert!(!can_cast(&g, c), "three mana of four");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g)[1];
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before - 4);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
}

#[test]
fn turbulent_moor_checks_opponents_lands() {
    for (k, tapped) in [(1, true), (2, false)] {
        let mut g = game_with(2, k);
        let l = hand(&mut g, 0, "Turbulent Moor");
        act(&mut g, Action::PlayLand(l));
        assert_eq!(g.obj(l).tapped, tapped, "{} opposing lands", 5 * k);
    }
}

#[test]
fn chaos_terminator_lord_gives_another_creature_double_strike() {
    let mut g = game2();
    let l = put(&mut g, 0, "Chaos Terminator Lord");
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || g.step == Step::Main2
    });
    let t = object_targets(&g);
    assert!(!t.contains(&l) && !t.contains(&e) && t.contains(&b));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
}

/// Discards `card` to seat 0's Bitter Triumph aimed at `target`, and stops at the madness window.
fn madness_window(g: &mut Game, card: ObjId, target: ObjId) {
    let bt = hand(g, 0, "Bitter Triumph");
    act(g, Action::CastWith(bt, card));
    act(g, Action::Target(Target::Object(target)));
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(g, Action::PassPriority);
    }
    assert!(matches!(g.pending, Pending::FreeCast(0)), "the madness window");
    assert_eq!(g.obj(card).zone, Zone::Exile);
}

#[test]
fn their_name_is_death_spares_artifact_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 1, "Solemn Simulacrum");
    let s = hand(&mut g, 0, "Their Name Is Death");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn dark_withering_kills_a_nonblack_creature_and_has_madness() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let black = put(&mut g, 1, "Gray Merchant of Asphodel");
    let bait = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dark Withering");
    madness_window(&mut g, c, bait);
    let lands = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    act(&mut g, Action::CastAlternative(c));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&black));
    act(&mut g, Action::Target(Target::Object(bears)));
    let paid = g.permanents(0).filter(|&x| g.obj(x).tapped).count() - lands;
    assert_eq!(paid, 1, "madness {{B}}");
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(black).zone, Zone::Battlefield);
}

#[test]
fn obelisk_of_jund_taps_for_black_red_or_green_only() {
    for (card, ok) in [
        ("Lightning Bolt", true),
        ("Llanowar Elves", true),
        ("Dark Ritual", true),
        ("Opt", false),
    ] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Obelisk of Jund");
        let c = hand(&mut g, 0, card);
        assert_eq!(can_cast(&g, c), ok, "{card}");
    }
}

#[test]
fn white_orchid_phantom_destroys_a_nonbasic_and_its_controller_fetches() {
    let mut g = game2();
    let tower = put(&mut g, 1, "Command Tower");
    let basic = named(&g, 1, "Island")[0];
    let c = hand(&mut g, 0, "White Orchid Phantom");
    act(&mut g, Action::Cast(c));
    let lands = g.permanents(1).count();
    let mut seen = false;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let t = object_targets(g);
            assert!(t.contains(&tower) && !t.contains(&basic));
            seen = true;
            return Action::Target(Target::Object(tower));
        }
        yes_or_first(g)
    });
    assert!(seen);
    assert_eq!(g.obj(tower).zone, Zone::Graveyard);
    assert_eq!(g.permanents(1).count(), lands, "a basic for the Tower");
    let new = *g
        .battlefield
        .iter()
        .rfind(|&&x| g.obj(x).controller == 1)
        .unwrap();
    assert!(g.types_of(new).basic && g.obj(new).tapped);
}

#[test]
fn martha_jones_investigates_and_a_sacrificed_clue_makes_two_unblockable() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Martha Jones");
    cast_with(&mut g, m, first);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    assert!(!g.keywords(m).has(Keywords::UNBLOCKABLE));
    act(&mut g, Action::Activate(clue[0], 0));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&m), "another creature");
        Action::Target(Target::Object(b))
    });
    assert!(g.keywords(m).has(Keywords::UNBLOCKABLE));
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(other).has(Keywords::UNBLOCKABLE));
}

#[test]
fn baxter_grows_on_draws_and_lifts_creatures_with_counters() {
    let mut g = game2();
    let x = put(&mut g, 0, "Baxter, Fly in the Ointment");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[e.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Mind Spring");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    assert_eq!(g.obj(x).counters, 2, "one for each card");
    attack(&mut g, &[x], first);
    assert!(g.keywords(a).has(Keywords::FLYING) && g.keywords(x).has(Keywords::FLYING));
    assert!(!g.keywords(b).has(Keywords::FLYING), "no counter");
    assert!(!g.keywords(e).has(Keywords::FLYING), "not yours");
}

#[test]
fn five_hundred_year_diary_taps_for_blue_per_clue() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Five Hundred Year Diary");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).tapped);
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Five Hundred Year Diary");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(d, 1));
    assert_eq!(g.players[0].pool.len(), 1, "itself");
    let mut g = game2();
    let d = put(&mut g, 0, "Five Hundred Year Diary");
    let m = hand(&mut g, 0, "Martha Jones");
    cast_with(&mut g, m, first);
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(d, 1));
    assert_eq!(g.players[0].pool.len(), 2, "itself and the Clue token");
    assert!(g.players[0].pool.iter().all(|m| m.colors[1]));
    g.manual_mana[0] = false;
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn numot_pays_to_destroy_up_to_two_lands() {
    for pay in [true, false] {
        let mut g = game2();
        let n = put(&mut g, 0, "Numot, the Devastator");
        let l = named(&g, 1, "Island");
        attack(&mut g, &[n], first);
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        let mut want = each_of(vec![Target::Object(l[0]), Target::Object(l[1])]);
        run(&mut g, |g: &Game| {
            if !pay && !matches!(g.pending, Pending::ChooseTarget(_)) {
                return no_or_first(g);
            }
            want(g)
        });
        let gone = if pay { Zone::Graveyard } else { Zone::Battlefield };
        assert_eq!(g.obj(l[0]).zone, gone);
        assert_eq!(g.obj(l[1]).zone, gone);
        assert_eq!(g.obj(l[2]).zone, Zone::Battlefield);
    }
}

#[test]
fn lorthos_pays_eight_to_freeze_up_to_eight_permanents() {
    for pay in [true, false] {
        let mut g = game2();
        let x = put(&mut g, 0, "Lorthos, the Tidemaker");
        let theirs: Vec<ObjId> = g.permanents(1).take(9).collect();
        let mut want = each_of(theirs.iter().map(|&t| Target::Object(t)).collect());
        attack(&mut g, &[x], |g: &Game| {
            if !pay && !matches!(g.pending, Pending::ChooseTarget(_)) {
                return no_or_first(g);
            }
            want(g)
        });
        let tapped = theirs.iter().filter(|&&t| g.obj(t).tapped).count();
        assert_eq!(tapped, if pay { 8 } else { 0 });
        if pay {
            turn_of(&mut g, 4, 1);
            let still = theirs.iter().filter(|&&t| g.obj(t).tapped).count();
            assert_eq!(still, 8, "they skip one untap step");
            turn_of(&mut g, 6, 1);
            assert!(theirs.iter().all(|&t| !g.obj(t).tapped));
        }
    }
}

/// `card` enters under seat 0 in an `n`-seat game with a `partner` in every library; its "Partner
/// with" trigger targets seat `q`, who takes their copy or not (as tests/w3_d1.rs's Timin).
fn partner_with(card: &str, partner: &str, n: usize, q: usize, take: bool) {
    let mut g = multi(n);
    let copies: Vec<ObjId> = (0..n)
        .map(|p| g.add_card(p, cid(partner), Zone::Library))
        .collect();
    let c = hand(&mut g, 0, card);
    let size = g.players[q].library.len();
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(0),
        "its controller chooses the player"
    );
    for p in 0..n {
        assert!(
            g.legal_actions().contains(&Action::Target(Target::Player(p))),
            "any seat"
        );
    }
    act(&mut g, Action::Target(Target::Player(q)));
    while matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(q), "the target player decides");
    let mut offered = g.legal_actions();
    assert!(offered.contains(&Action::No), "may");
    offered.retain(|a| matches!(a, Action::Pick(_)));
    assert_eq!(
        offered,
        vec![Action::Pick(copies[q])],
        "only their own library's copy"
    );
    act(&mut g, if take { Action::Pick(copies[q]) } else { Action::No });
    settle(&mut g);
    for (p, &x) in copies.iter().enumerate() {
        let want = if take && p == q { Zone::Hand } else { Zone::Library };
        assert_eq!((g.obj(x).zone, g.obj(x).owner), (want, p));
        assert_eq!(g.players[p].hand.contains(&x), want == Zone::Hand);
    }
    assert_eq!(g.players[q].library.len(), size - take as usize);
}

/// An opponent, yourself, declined, and every seat of four.
fn partner_with_any_player(card: &str, partner: &str) {
    for q in 0..2 {
        partner_with(card, partner, 2, q, true);
        partner_with(card, partner, 2, q, false);
    }
    for q in 0..4 {
        partner_with(card, partner, 4, q, true);
    }
    partner_with(card, partner, 4, 2, false);
}

#[test]
fn rocksteady_partner_with_bebop_targets_any_player() {
    partner_with_any_player("Rocksteady, Mutant Marauder", "Bebop, Skull & Crossbones");
}

#[test]
fn silvar_partner_with_trynn_targets_any_player() {
    partner_with_any_player("Silvar, Devourer of the Free", "Trynn, Champion of Freedom");
}

#[test]
fn rocksteady_grows_a_creature_for_nontokens() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Rocksteady, Mutant Marauder");
    cast_with(&mut g, r, yes_or_first);
    assert_eq!(g.obj(r).counters, 0, "not for itself");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, pick(vec![Target::Object(r)]));
    assert_eq!(g.obj(r).counters, 1);
    let c = hand(&mut g, 0, "Path of the Ghosthunter");
    act(&mut g, Action::CastX(c, 1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
    assert_eq!(g.obj(r).counters + g.obj(b).counters, 1, "not for a token");
}

#[test]
fn silvar_eats_humans() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Silvar, Devourer of the Free");
    cast_with(&mut g, s, yes_or_first);
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = put(&mut g, 0, "Eternal Witness");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(s, 0, b)),
        "a Bear"
    );
    act(&mut g, Action::ActivateWith(s, 0, h));
    settle(&mut g);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
    assert_eq!(g.power(s), 5);
    assert!(g.keywords(s).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn bloodhall_priest_burns_with_an_empty_hand() {
    for extra in [false, true] {
        let mut g = game2();
        let p = put(&mut g, 0, "Bloodhall Priest");
        while let Some(&c) = g.players[0].hand.last() {
            g.players[0].hand.retain(|&x| x != c);
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
        if extra {
            hand(&mut g, 0, "Plains");
        }
        let before = life(&g)[1];
        attack(&mut g, &[p], pick(vec![Target::Player(1)]));
        assert_eq!(life(&g)[1], before - if extra { 0 } else { 2 });
    }
    let mut g = game2();
    let bait = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Bloodhall Priest");
    madness_window(&mut g, p, bait);
    act(&mut g, Action::CastAlternative(p));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
}

#[test]
fn unshakable_tail_investigates_for_milled_creatures_and_returns() {
    let mut g = game2();
    let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let t = hand(&mut g, 0, "Unshakable Tail");
    cast_with(&mut g, t, yes_or_first); // surveil: into the graveyard
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    assert!(!can_activate(&g, t), "only from the graveyard");
    // A noncreature card doesn't investigate.
    let (yard, held) = (g.players[0].graveyard.len(), hand_len(&g, 0));
    turn_of(&mut g, 4, 1);
    let discarded = held.saturating_sub(7);
    assert_eq!(hand_len(&g, 0), held - discarded);
    assert_eq!(
        g.players[0].graveyard.len(),
        yard + discarded,
        "only cleanup's discard"
    );
    begin_turn(&mut g, 5, 0);
    run(&mut g, yes_or_first);
    let up = g.players[0].graveyard.len();
    assert_eq!(up, yard + discarded + 1, "a Plains surveilled away");
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    let mut g2 = game2();
    let t = graveyard(&mut g2, 0, "Unshakable Tail");
    assert!(!can_activate(&g2, t), "no Clue");
    let m = hand(&mut g2, 0, "Martha Jones");
    cast_with(&mut g2, m, first);
    let clue = tokens(&g2, 0, "Clue")[0];
    act(&mut g2, Action::ActivateWith(t, 0, clue));
    settle(&mut g2);
    assert_eq!(g2.obj(t).zone, Zone::Hand);
}

#[test]
fn fantastic_elasticity_bounces_or_regrows_and_rebounds() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bear_card = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fantastic Elasticity");
    act(&mut g, Action::CastModal(c, 0));
    let t = object_targets(&g);
    assert!(
        t.contains(&b) && !t.contains(&named(&g, 1, "Island")[0]),
        "nonland"
    );
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Exile, "rebound");
    // The next upkeep: free, with the mode chosen anew.
    begin_turn(&mut g, 5, 0);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(0)) {
        guard += 1;
        assert!(guard < 50, "no rebound window");
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::CastModal(c, 1));
    let t = object_targets(&g);
    assert!(t.contains(&bolt) && !t.contains(&bear_card));
    run(&mut g, pick(vec![Target::Object(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "rebound only from hand");
    assert!(g.permanents(0).all(|x| !g.obj(x).tapped), "free");
}

#[test]
fn salvation_colossus_pumps_the_team_and_unearths_for_energy() {
    let mut g = game2();
    let s = graveyard(&mut g, 0, "Salvation Colossus");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.players[0].energy = 7;
    assert!(!can_activate(&g, s));
    g.players[0].energy = 8;
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert!(g.keywords(s).has(Keywords::HASTE));
    attack(&mut g, &[b], first);
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(s), 9, "other creatures");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(s).zone, Zone::Exile);
}

#[test]
fn markov_enforcer_fights_and_makes_blood() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Markov Enforcer");
    act(&mut g, Action::Cast(e));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&mine), "an opponent's");
        Action::Target(Target::Object(a))
    });
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(e).damage, 2, "a fight");
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
    let v = hand(&mut g, 0, "Markov Baron");
    cast_with(&mut g, v, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Blood").len(), 2);
    let c = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(c)]));
    assert_eq!(tokens(&g, 0, "Blood").len(), 2, "it didn't damage that one");
}

// ---- Token sweep Y1 ----

#[test]
fn trynn_partner_with_silvar_targets_any_player() {
    partner_with_any_player("Trynn, Champion of Freedom", "Silvar, Devourer of the Free");
}

#[test]
fn trynn_makes_a_human_soldier_only_after_you_attacked() {
    let mut g = game2();
    let t = put(&mut g, 0, "Trynn, Champion of Freedom");
    let mut h = g.clone();
    advance(&mut h, |h| h.active == 1);
    assert!(tokens(&h, 0, "Human Soldier").is_empty(), "no attack");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(t));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(tokens(&g, 0, "Human Soldier").is_empty(), "at the end step");
    advance(&mut g, |g| g.active == 1);
    let s = tokens(&g, 0, "Human Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
    assert_eq!(g.def_of(s[0]).colors, [true, false, false, false, false]);
    assert_eq!(g.def_of(s[0]).subtypes, ["Human", "Soldier"]);
    // An opponent's attack doesn't count on their turn, nor on your next one.
    let bear = put(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.active == 0);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(tokens(&g, 0, "Human Soldier").len(), 1);
}
