//! Cards push 4, lane U12. Scripts in src/scripts/w4_u12.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// Names each of `want` that's offered, then finishes choosing targets (`No`) where that's legal.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .chain([Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// One game step: a pass, no attacks or blocks, else the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

/// Seat 0 declares `attackers` against seat 1; attack triggers are left on the stack.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Seat 0 attacks seat `q` with `attacker` in a multiplayer game (no blocks), to the second main phase.
fn attack_player(g: &mut Game, attacker: ObjId, q: usize) {
    g.multi_combat = true;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    act(g, Action::AttackPlayer(attacker, q));
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

#[test]
fn every_lane_w4_u12_card_is_supported() {
    for name in bolt_cards::scripts::W4_U12_SCRIPTED {
        supported(name);
    }
    // Parked: what each card needs from bolt-core.
    // Gideon, Ally of Zendikar: [needs:token=2/2 W Knight Ally][needs:other] a 2/2 white Knight Ally creature token, a "Creatures you control get +1/+1" emblem, and a planeswalker becoming a 5/5 Human Soldier Ally with its damage prevented — none exist
    // Diamond Pick-Axe: [needs:other] a granted "whenever this creature attacks" trigger — When::EquippedAttacks (trap) belongs to the Equipment's controller, not the creature's
    // Agatha's Soul Cauldron: [needs:copy][needs:cost] creatures with +1/+1 counters having the exiled cards' activated abilities, and any-color mana for creature abilities — only Foods get exiled cards' abilities
    // Desperate Ritual: [needs:keyword-trigger] splice onto Arcane — the engine has no splice
    // Arid Archway: [needs:branch] "if another Desert was returned this way, surveil 1" — ReturnLandYouControl doesn't remember which land went back
    // Silent Hallcreeper: [needs:copy][needs:choice] "choose one that hasn't been chosen" — no trigger remembers its chosen modes
    // Dread Presence: [needs:other] a "whenever a Swamp you control enters" trigger — SubtypeYouControlEnters fires for creatures only
    // Season of Growth: [needs:other] "whenever you cast a spell that targets a creature you control" — the nearest When fires for any player's spell, once per creature
    // Valakut Exploration: [needs:zone-cast][needs:count] landfall exile playable for as long as it remains exiled, then those cards to the graveyard for that much damage — neither exists
    // Wild Magic Surge: [needs:random][needs:other] reveal until a permanent card that shares a card type with the destroyed permanent, onto the battlefield — no such effect
    // Gingerbrute: [needs:other] "can't be blocked this turn except by creatures with haste" — no such evasion
    // Artist's Talent: [needs:other] noncombat damage plus 2 to opponents and their permanents at level 3 — only doubling, or plus 2 for red sources, exists
    // Teferi's Time Twist: [needs:counters] the exiled card returning with an additional +1/+1 counter if it's a creature — Flicker adds none
    // Simulacrum Synthesizer: [needs:other] "another artifact you control with mana value 3 or greater enters" — no artifact-enters trigger checks mana value or excludes itself
    // Kaya, Spirits' Justice: [needs:choice][needs:copy] surveil 2, an exile trigger for your creatures and graveyard cards, and tokens becoming copies of an exiled card
    // Force of Despair: [needs:other] destroy all creatures that entered this turn — no such mass destroy
    // Fíli and Kíli, Joyous: [needs:cost] {R}{R} for Dwarf, Equipment, and Saga spells only — the restricted mana uses take one subtype
    // Reyav, Master Smith: [needs:other] "a creature you control that's enchanted or equipped attacks" — only the equipped trigger exists
    // Tezzeret the Seeker: [needs:other] artifacts you control becoming 5/5 artifact creatures until end of turn — NoncreatureArtifactsBecomeCreatures skips artifact creatures
    // Stinkweed Imp: [needs:other] "whenever this creature deals combat damage to a creature, destroy that creature" — only the equipped version exists
    // Hopeful Initiate: [needs:keyword-trigger][needs:cost] training, and removing two +1/+1 counters from among creatures you control as a cost
    // Get Lost: [needs:token=map][needs:other] two Map tokens — then the destroyed permanent's last controller must get them (Who::ControllerOf gives the owner after Destroy, trap)
    // Mass Calcify: [needs:other] destroy all nonwhite creatures — no mass destroy by color
    // Proft's Eidetic Memory: [needs:count][needs:counters] X +1/+1 counters, X the cards drawn this turn minus one, and its "more than one card" condition
    // Dour Port-Mage: [needs:other] "one or more other creatures you control leave the battlefield without dying" — no such When
    // Druid Class: [needs:other] a target land becoming a creature with P/T equal to your lands for good at level 3 — no such effect
    // Elvish Mariner: [needs:count] tap up to X targets, X the cards looked at while scrying — YouScryOrSurveil carries no amount and fires for surveil too
    // Dragon's Rage Channeler: [needs:other] attacks each combat if able only while delirium is on — must_attack has no condition
    // Case of the Locked Hothouse: [needs:zone-cast] playing lands, creatures and enchantments from the top of the library only once solved — those permissions have no Case condition
    // Bag of Holding: [needs:other] returning every card exiled with it to its owner's hand — no such effect for Game::exiled_with
    // Varragoth, Bloodsky Sire: [needs:cost] boast — no activation condition for "this creature attacked this turn"
    // The Key to the Vault: [needs:count][needs:zone-cast] look at as many cards as the damage, exile a nonland one and cast it free — no such effect
    // Manabarbs: [needs:other] "whenever a player taps a land for mana" with damage — only extra-mana versions exist
    // Defiler of Dreams: [needs:cost] paying 2 life for {U} less on blue permanent spells, and its cast trigger — the engine has only the green one
    // Unable to Scream: [needs:other] an Aura adding artifact and a creature type while keeping the others — enchanted_card_types_become replaces them; and no "can't be turned face up"
    // Lagomos, Hand of Hatred: [needs:token=2/1 R Elemental with trample and haste][needs:count] a 2/1 red Elemental creature token with trample and haste, and "activate only if five or more creatures died this turn"
    // Bilbo, Fellow Conspirator: [needs:other] "a Food token and a Treasure token instead" — only Academy Manufactor's and Xorn's replacements exist
    // Inga and Esika: [needs:other][needs:count] creatures tapping for creature-spell mana, and counting the mana from creatures spent on a spell
    // Rakdos Joins Up: [needs:count][needs:other] "whenever a legendary creature you control dies" with damage equal to its power — no such When
    // Library of Leng: [needs:choice] discarding to the top of the library instead for effects — no such replacement
    // March from the Black Gate: [needs:choice] amass (the engine picks the Army)
}

/// Plays the turn out to the next one's first main phase.
fn next_main(g: &mut Game) {
    let (turn, n) = (g.turn + 1, g.n_players());
    let q = (g.active + 1) % n;
    turn_of(g, turn, q);
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn target(x: ObjId) -> Action {
    Action::Target(obj(x))
}

/// Player 0 casts Murder on `x`.
fn murder(g: &mut Game, x: ObjId, then: Vec<Action>) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, target(x));
    run(g, prefer(then));
}

#[test]
fn thran_power_suit_counts_attachments_and_wards() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let suit = put(&mut g, 0, "Thran Power Suit");
    let bone = put(&mut g, 0, "Bonesplitter");
    act(&mut g, Action::Activate(suit, 0));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (3, 3), "itself");
    act(&mut g, Action::Activate(bone, 0));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (6, 4), "+2/+2, and Bonesplitter's +2/+0");
    let m = hand(&mut g, 1, "Murder");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(m));
    let mut asked = false;
    run(&mut g, |g| {
        asked |= matches!(g.pending, Pending::Decide(1)) && can(g, Action::No);
        only(vec![obj(b)])(g)
    });
    assert!(asked, "ward is theirs to pay");
    assert_eq!((zone(&g, b), zone(&g, m)), (Zone::Battlefield, Zone::Graveyard));
}

#[test]
fn brotherhood_regalia_equips_legends_for_one() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let legend = put(&mut g, 0, "Tyvar, the Pummeler");
    let r = put(&mut g, 0, "Brotherhood Regalia");
    act(&mut g, Action::Activate(r, 0));
    assert_eq!(object_targets(&g), vec![legend], "equip legendary creature {{1}}");
    run(&mut g, only(vec![obj(legend)]));
    assert!(g.has_subtype(legend, "Assassin") && g.has_subtype(legend, "Elf"));
    assert!(g.keywords(legend).has(Keywords::UNBLOCKABLE));
    act(&mut g, Action::Activate(r, 1));
    run(&mut g, only(vec![obj(b)]));
    assert!(g.has_subtype(b, "Assassin") && g.keywords(b).has(Keywords::UNBLOCKABLE));
    assert!(!g.has_subtype(legend, "Assassin"), "it moved");
    let m = hand(&mut g, 1, "Murder");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(m));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Battlefield, "ward unpaid");
}

#[test]
fn gloin_makes_one_treasure_a_turn_and_goads_at_four_seats() {
    let mut g = multi(4);
    let gloin = put(&mut g, 0, "Glóin, Dwarf Emissary");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    for k in 0..2 {
        let r = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, r, first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "cast {k}");
    }
    let t = tokens(&g, 0, "Treasure")[0];
    act(&mut g, Action::ActivateWith(gloin, 0, t));
    run(&mut g, only(vec![obj(theirs)]));
    assert!(tokens(&g, 0, "Treasure").is_empty() && g.obj(gloin).tapped);
    assert!(g.is_goaded(theirs));
    turn_of(&mut g, 5, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    assert!(!can(&g, Action::FinishAttacks), "it must attack");
    assert!(
        !can(&g, Action::AttackPlayer(theirs, 0)),
        "a player other than you"
    );
    act(&mut g, Action::AttackPlayer(theirs, 3));
    act(&mut g, Action::FinishAttacks);
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![40, 40, 40, 38]);
    assert!(!g.is_goaded(theirs), "until your next turn");
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "a new turn");
}

#[test]
fn tyvar_jubilant_brawler_lends_haste_untaps_and_returns_a_small_creature() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let a = hand(&mut g, 0, "Royal Assassin");
    cast_with(&mut g, a, first);
    assert!(!can(&g, Action::Activate(a, 0)), "summoning sick");
    let t = hand(&mut g, 0, "Tyvar, Jubilant Brawler");
    cast_with(&mut g, t, first);
    assert!(can(&g, Action::Activate(a, 0)), "as though it had haste");
    let land = top(&mut g, 0, "Island");
    let angel = top(&mut g, 0, "Serra Angel");
    let bear = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(t, 1));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        prefer(vec![Action::Pick(bear)])(g)
    });
    assert!(offered.contains(&Action::No), "you may");
    assert!(!offered.contains(&Action::Pick(angel)), "mana value 5");
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(
        (zone(&g, angel), zone(&g, land)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    turn_of(&mut g, 5, 0);
    g.objects[theirs.0 as usize].tapped = true;
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, only(vec![obj(theirs)]));
    assert!(g.obj(a).tapped && zone(&g, theirs) == Zone::Graveyard);
    act(&mut g, Action::Loyalty(t, 0));
    run(&mut g, only(vec![obj(a)]));
    assert!(!g.obj(a).tapped);
}

#[test]
fn unwind_counters_a_noncreature_spell_and_untaps_three_lands() {
    let mut g = game2();
    let tapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
            .count()
    };
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 0, "Unwind");
    act(&mut g, Action::Cast(bear));
    assert!(!can(&g, Action::Cast(u)), "a creature spell is no target");
    settle(&mut g);
    let d = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(d));
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(u));
    act(&mut g, target(d));
    let before = tapped(&g);
    assert!(before >= 6);
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(tapped(&g), before - 3);
    assert_eq!(
        (zone(&g, d), hand_len(&g, 0)),
        (Zone::Graveyard, h - 1),
        "no draw"
    );
}

#[test]
fn ruin_crab_mills_every_opponent_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Ruin Crab");
    let l: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    let land = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let now: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    assert_eq!(now, vec![l[0], l[1] - 3, l[2] - 3, l[3] - 3]);
}

#[test]
fn ganax_makes_a_treasure_for_itself_and_other_dragons() {
    let mut g = game2();
    for (name, n) in [
        ("Ganax, Astral Hunter", 1),
        ("Shivan Dragon", 2),
        ("Grizzly Bears", 2),
    ] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), n, "{name}");
    }
    assert!(g
        .keywords(named(&g, 0, "Ganax, Astral Hunter")[0])
        .has(Keywords::FLYING));
}

#[test]
fn sejiri_shelter_protects_or_is_a_tapped_land() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sejiri Shelter // Sejiri Glacier");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mine]);
    run(&mut g, prefer(vec![target(mine), Action::Mode(3)]));
    assert_eq!(g.protection(mine), [false, false, false, true, false], "red");
    assert_eq!(g.protection(theirs), [false; 5]);
    let c = hand(&mut g, 0, "Sejiri Shelter // Sejiri Glacier");
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.types_of(c).land && g.obj(c).tapped);
    next_main(&mut g);
    assert_eq!(g.protection(mine), [false; 5], "until end of turn");
}

#[test]
fn crystal_grotto_scries_and_filters() {
    let mut g = game_with(2, 0);
    let x = top(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Crystal Grotto");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::PlayLand(c));
    let mut scried = false;
    run(&mut g, |g| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        yes_or_first(g)
    });
    assert!(scried);
    assert_eq!(g.players[0].library[0], x, "to the bottom");
    assert!(!can(&g, Action::Cast(bolt)), "{{C}} alone");
    put(&mut g, 0, "Plains");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 37]);
}

#[test]
fn touch_the_spirit_realm_exiles_until_it_leaves_and_channels() {
    let mut g = game2();
    for _ in 0..5 {
        put(&mut g, 0, "Plains");
    }
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Touch the Spirit Realm");
    cast_with(&mut g, c, only(vec![obj(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Exile);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, only(vec![obj(c)]));
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    // "Up to one".
    let c = hand(&mut g, 0, "Touch the Spirit Realm");
    cast_with(&mut g, c, only(vec![]));
    assert_eq!(
        (zone(&g, c), zone(&g, theirs)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Touch the Spirit Realm");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, only(vec![obj(ring)]));
    assert_eq!((zone(&g, c), zone(&g, ring)), (Zone::Graveyard, Zone::Exile));
    next_main(&mut g);
    assert_eq!((zone(&g, ring), g.obj(ring).controller), (Zone::Battlefield, 1));
}

#[test]
fn efficient_construction_makes_thopters_for_artifact_spells() {
    let mut g = game2();
    put(&mut g, 0, "Efficient Construction");
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Thopter").is_empty());
    let c = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!((t.len(), pt(&g, t[0])), (1, (1, 1)));
    assert!(g.types_of(t[0]).artifact && g.types_of(t[0]).creature);
    assert!(g.keywords(t[0]).has(Keywords::FLYING) && !g.colors_of(t[0]).contains(&true));
}

#[test]
fn dusk_legion_duelist_draws_once_a_turn() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dusk Legion Duelist");
    assert!(g.keywords(d).has(Keywords::VIGILANCE));
    let l = lib(&g, 0);
    for _ in 0..2 {
        let v = hand(&mut g, 0, "Gift of the Viper");
        cast_with(&mut g, v, only(vec![obj(d)]));
        assert_eq!(lib(&g, 0), l - 1);
    }
    next_main(&mut g);
    act(&mut g, Action::PassPriority);
    let v = hand(&mut g, 0, "Gift of the Viper");
    cast_with(&mut g, v, only(vec![obj(d)]));
    assert_eq!(lib(&g, 0), l - 2, "another turn");
}

#[test]
fn tyvar_the_pummeler_taps_a_friend_and_pumps_the_team() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tyvar, the Pummeler");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(t, 0, t)), "another creature");
    act(&mut g, Action::ActivateWith(t, 0, b));
    settle(&mut g);
    assert!(g.obj(b).tapped && g.obj(t).tapped);
    assert!(g.keywords(t).has(Keywords::INDESTRUCTIBLE));
    act(&mut g, Action::Activate(t, 1));
    settle(&mut g);
    assert_eq!((pt(&g, t), pt(&g, b)), ((6, 6), (5, 5)));
    next_main(&mut g);
    assert!(!g.keywords(t).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(pt(&g, b), (2, 2));
}

#[test]
fn captivating_cave_puts_two_counters_at_sorcery_speed() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Captivating Cave");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!((g.obj(b).counters, zone(&g, c)), (2, Zone::Graveyard));
    let c = put(&mut g, 0, "Captivating Cave");
    next_main(&mut g);
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Activate(c, 0)), "only as a sorcery");
}

#[test]
fn royal_assassin_destroys_a_tapped_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Royal Assassin");
    put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(a, 0)), "nothing is tapped");
    g.objects[b.0 as usize].tapped = true;
    act(&mut g, Action::Activate(a, 0));
    assert_eq!(object_targets(&g), vec![b]);
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn gift_of_the_viper_puts_three_counters_and_untaps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Gift of the Viper");
    cast_with(&mut g, c, only(vec![obj(b)]));
    assert!(!g.obj(b).tapped);
    next_main(&mut g);
    assert_eq!(pt(&g, b), (3, 3));
    assert!(g.keywords(b).has(Keywords::REACH) && g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn travelers_amulet_fetches_a_basic_to_hand() {
    let mut g = game2();
    let a = put(&mut g, 0, "Traveler's Amulet");
    let island = top(&mut g, 0, "Island");
    let opt = top(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(opt)));
        prefer(vec![Action::Pick(island)])(g)
    });
    assert_eq!((zone(&g, a), zone(&g, island)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn trail_of_crumbs_looks_at_two_when_a_food_is_sacrificed() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Trail of Crumbs");
    cast_with(&mut g, c, first);
    let food = tokens(&g, 0, "Food")[0];
    let bear = top(&mut g, 0, "Grizzly Bears");
    let opt = top(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(food, 0));
    run(&mut g, |g| {
        assert!(
            !can(g, Action::Pick(opt)) || !can(g, Action::Pick(bear)),
            "a permanent card"
        );
        prefer(vec![Action::Yes, Action::Pick(bear)])(g)
    });
    assert_eq!((life(&g)[0], zone(&g, bear)), (43, Zone::Hand));
    assert_eq!(g.players[0].library[0], opt, "the rest on the bottom");
    // Declined: nothing is looked at.
    let c = hand(&mut g, 0, "Trail of Crumbs");
    cast_with(&mut g, c, first);
    let food = tokens(&g, 0, "Food")[0];
    let bear = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(food, 0));
    run(&mut g, no_or_first);
    assert_eq!(*g.players[0].library.last().unwrap(), bear);
}

#[test]
fn mist_cloaked_herald_cant_be_blocked() {
    let mut g = game2();
    let h = put(&mut g, 0, "Mist-Cloaked Herald");
    let w = put(&mut g, 1, "Grizzly Bears");
    declare(&mut g, &[h]);
    while g.step != Step::Main2 {
        let block = Action::Block {
            blocker: w,
            attacker: h,
        };
        assert!(!can(&g, block));
        step(&mut g);
    }
    assert_eq!(life(&g), vec![40, 39]);
}

#[test]
fn artificers_assistant_scries_on_historic_spells() {
    let mut g = game2();
    let a = put(&mut g, 0, "Artificer's Assistant");
    assert!(g.keywords(a).has(Keywords::FLYING));
    for (name, historic) in [
        ("Sol Ring", true),
        ("Tyvar, the Pummeler", true),
        ("Grizzly Bears", false),
    ] {
        let c = hand(&mut g, 0, name);
        let mut scried = false;
        cast_with(&mut g, c, |g| {
            scried |= matches!(g.decision, Some(Decision::Scry { .. }));
            first(g)
        });
        assert_eq!(scried, historic, "{name}");
    }
}

#[test]
fn your_temple_is_under_attack_protects_or_deals_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Your Temple Is Under Attack");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert!(g.keywords(mine).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
    let c = hand(&mut g, 0, "Your Temple Is Under Attack");
    let l: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    act(&mut g, Action::CastModal(c, 1));
    assert!(!can(&g, Action::Target(Target::Player(0))), "target opponent");
    run(&mut g, pick(vec![Target::Player(2)]));
    let now: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    assert_eq!(now, vec![l[0] - 2, l[1], l[2] - 2, l[3]]);
}

#[test]
fn envoy_of_the_ancestors_outlasts_and_gives_modified_creatures_lifelink() {
    let mut g = game2();
    let e = put(&mut g, 0, "Envoy of the Ancestors");
    let b = put(&mut g, 0, "Grizzly Bears");
    let bone = put(&mut g, 0, "Bonesplitter");
    let link = |g: &Game, x| g.keywords(x).has(Keywords::LIFELINK);
    assert!(!link(&g, e) && !link(&g, b));
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert!(g.obj(e).tapped && g.obj(e).counters == 1);
    assert!(link(&g, e) && !link(&g, b));
    act(&mut g, Action::Activate(bone, 0));
    run(&mut g, only(vec![obj(b)]));
    assert!(link(&g, b), "equipped");
}

#[test]
fn sams_desperate_rescue_returns_a_creature_and_the_ring_tempts() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sam's Desperate Rescue");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![b]);
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Hand);
    assert_eq!(g.ring_level[0], 1);
    assert_eq!(g.ring_bearer[0].map(|r| r.0), Some(mine));
}

#[test]
fn dragon_cursed_halls_grants_a_treasure_hit_at_four_seats() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Dragon-Cursed Halls");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, only(vec![obj(b)]));
    attack_player(&mut g, b, 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    // Someone else's creature: its controller gets the Treasure. Only this turn.
    let theirs = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    while g.pending != Pending::Priority(0) {
        step(&mut g);
    }
    g.objects[h.0 as usize].tapped = false;
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, only(vec![obj(theirs)]));
    attack_player(&mut g, theirs, 2);
    assert_eq!(life(&g)[2], 36);
    assert_eq!(
        (tokens(&g, 0, "Treasure").len(), tokens(&g, 1, "Treasure").len()),
        (1, 1)
    );
    turn_of(&mut g, 7, 0);
    attack_player(&mut g, b, 2);
    assert_eq!(
        (life(&g)[2], tokens(&g, 0, "Treasure").len()),
        (34, 1),
        "it ended"
    );
}

#[test]
fn ajanis_welcome_gains_for_your_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Ajani's Welcome");
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    let c = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 40]);
    next_main(&mut g);
    let c = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 40]);
}

#[test]
fn collectors_vault_loots_and_makes_a_treasure() {
    let mut g = game2();
    let v = put(&mut g, 0, "Collector's Vault");
    let opt = hand(&mut g, 0, "Opt");
    let (h, l) = (hand_len(&g, 0), lib(&g, 0));
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, prefer(vec![Action::Discard(opt), Action::Pick(opt)]));
    assert_eq!((hand_len(&g, 0), lib(&g, 0)), (h, l - 1));
    assert_eq!((zone(&g, opt), g.obj(v).tapped), (Zone::Graveyard, true));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn invigorating_surge_adds_one_then_doubles() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for n in [2, 6] {
        let c = hand(&mut g, 0, "Invigorating Surge");
        act(&mut g, Action::Cast(c));
        assert!(!object_targets(&g).contains(&theirs));
        run(&mut g, only(vec![obj(b)]));
        assert_eq!(g.obj(b).counters, n);
    }
}

#[test]
fn young_necromancer_exiles_two_to_reanimate() {
    for pay in [true, false] {
        let mut g = game2();
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let opt = graveyard(&mut g, 0, "Opt");
        let land = graveyard(&mut g, 0, "Island");
        let c = hand(&mut g, 0, "Young Necromancer");
        let want = if pay {
            vec![Action::Pick(opt), Action::Pick(land), target(angel)]
        } else {
            vec![Action::No]
        };
        cast_with(&mut g, c, prefer(want));
        let (exiled, angels) = if pay {
            (Zone::Exile, Zone::Battlefield)
        } else {
            (Zone::Graveyard, Zone::Graveyard)
        };
        assert_eq!(
            (zone(&g, opt), zone(&g, land), zone(&g, angel)),
            (exiled, exiled, angels)
        );
    }
}

#[test]
fn leyline_of_hope_adds_life_and_pumps_seven_above_the_start() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leyline of Hope");
    assert!(g.def_of(l).leyline, "may begin the game on the battlefield");
    put(&mut g, 0, "Ajani's Welcome");
    let b = hand(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![42, 40]);
    g.players[0].life = 46;
    assert_eq!(pt(&g, b), (2, 2));
    g.players[0].life = 47;
    assert_eq!((pt(&g, b), pt(&g, theirs)), ((4, 4), (2, 2)));
}

#[test]
fn lyla_puts_a_counter_on_each_draw() {
    let mut g = game2();
    put(&mut g, 0, "Lyla, Holographic Assistant");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn inherited_envelope_tempts_and_makes_any_color() {
    let mut g = game_with(2, 0);
    let b = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let c = hand(&mut g, 0, "Inherited Envelope");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, c, first);
    assert_eq!((g.ring_level[0], g.ring_bearer[0].map(|r| r.0)), (1, Some(b)));
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert!(g.obj(c).tapped);
    assert_eq!(life(&g), vec![40, 37]);
}

#[test]
fn siege_smash_has_split_second_and_two_modes() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 0, "Grizzly Bears");
    let opt = hand(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Siege Smash");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![ring]);
    act(&mut g, target(ring));
    assert!(!can(&g, Action::Cast(opt)), "split second");
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    let c = hand(&mut g, 0, "Siege Smash");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (5, 4));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn funeral_room_drains_and_awakening_hall_returns_everything_at_four_seats() {
    let name = "Funeral Room // Awakening Hall";
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let room = hand(&mut g, 0, name);
    cast_with(&mut g, room, first);
    assert_eq!(zone(&g, angel), Zone::Graveyard, "the Hall is locked");
    murder(&mut g, b, vec![]);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1)); // the right door
    settle(&mut g);
    assert_eq!(
        (zone(&g, b), zone(&g, angel)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "your graveyard only");
    // The Hall alone drains nothing.
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let room = hand(&mut g, 0, name);
    act(&mut g, Action::CastOmen(room));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    murder(&mut g, b, vec![]);
    assert_eq!(life(&g), vec![40; 4]);
}

#[test]
fn elderfang_disciple_makes_every_opponent_discard_at_four_seats() {
    let mut g = multi(4);
    for p in 1..4 {
        hand(&mut g, p, "Opt");
    }
    let c = hand(&mut g, 0, "Elderfang Disciple");
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        now,
        vec![h[0] - 1, h[1] - 1, h[2] - 1, h[3] - 1],
        "the Disciple left yours"
    );
}

#[test]
fn murderous_redcap_shoots_persists_and_shoots_again() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Murderous Redcap");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 38]);
    murder(&mut g, c, vec![Action::Target(Target::Player(1))]);
    assert_eq!((zone(&g, c), pt(&g, c)), (Zone::Battlefield, (1, 1)));
    assert_eq!(life(&g), vec![40, 37]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard, "it had a -1/-1 counter");
}

#[test]
fn sling_gang_lieutenant_makes_goblins_and_drains_at_four_seats() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Sling-Gang Lieutenant");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Goblin");
    assert_eq!((t.len(), pt(&g, t[0])), (2, (1, 1)));
    assert_eq!(g.colors_of(t[0]), [false, false, false, true, false]);
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(c, 0, b)), "a Goblin");
    act(&mut g, Action::ActivateWith(c, 0, t[0]));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    act(&mut g, Action::ActivateWith(c, 0, c));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!((life(&g), zone(&g, c)), (vec![42, 40, 39, 39], Zone::Graveyard));
}

#[test]
fn lifecreed_duo_gains_for_other_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Lifecreed Duo");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 40], "not itself");
    assert!(g.keywords(c).has(Keywords::FLYING));
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 40]);
}

#[test]
fn elvish_harbinger_puts_an_elf_on_top_and_taps_for_any_color() {
    let mut g = game2();
    let elf = top(&mut g, 0, "Llanowar Elves");
    let bear = top(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Elvish Harbinger");
    cast_with(&mut g, c, |g| {
        assert!(!can(g, Action::Pick(bear)), "an Elf card");
        prefer(vec![Action::Yes, Action::Pick(elf)])(g)
    });
    assert_eq!(*g.players[0].library.last().unwrap(), elf);
    let mut g = game_with(2, 0);
    let h = put(&mut g, 0, "Elvish Harbinger");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert!(g.obj(h).tapped);
}

#[test]
fn mindwhisker_surveils_and_shrinks_every_opponent_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Mindwhisker");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    for _ in 0..5 {
        graveyard(&mut g, 0, "Island");
    }
    for _ in 0..7 {
        graveyard(&mut g, 2, "Island");
    }
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Surveil { .. })));
    // The five, and the turn-3 discard to hand size.
    assert_eq!(g.players[0].graveyard.len(), 6);
    assert_eq!(pt(&g, theirs[1]), (2, 2), "six cards");
    assert_eq!((g.turn, g.active, g.step), (7, 0, Step::Upkeep));
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].graveyard.len(), 7);
    for &x in &theirs {
        assert_eq!(pt(&g, x), (1, 2));
    }
    assert_eq!(pt(&g, mine), (2, 2));
}

#[test]
fn heartless_summoning_discounts_and_shrinks_your_creatures() {
    let mut g = game_with(2, 0);
    for land in ["Mountain", "Plains", "Plains"] {
        put(&mut g, 0, land);
    }
    let c = hand(&mut g, 0, "Ganax, Astral Hunter");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::Cast(c)), "five mana");
    put(&mut g, 0, "Heartless Summoning");
    cast_with(&mut g, c, first);
    assert_eq!((pt(&g, c), pt(&g, theirs)), ((2, 3), (2, 2)));
}
