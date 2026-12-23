//! Push 4, lane bugs6: suspected engine faults noted by the card lanes while reading. Only the tests
//! that show a live card going wrong; no fix is here, so those tests fail until the engine changes.
//! Helpers copied from w4_c_bugs.rs.
//!
//! Suspected, but no live card shows it at a3fa55aa (no test):
//! - `w3c_h.remove` with `Kinds::Any`: every live cost names a kind (+1/+1, -1/-1, indestructible).
//! - {X} in a morph cost: only Bane of the Living has one, and it has no script.
//! - `DelayedWhenSlotDiesThisTurn` doesn't say which creature died: no live user asks.
//! - `CreaturesPutIntoGraveyard` leaves out tokens: its one user, Caller of the Claw, says "nontoken".
//! - `Drawn(Opponents)` adds the players up: its one user, Fists of Flame, counts only you.
//! - `same_graveyard`: every live user is "up to two target cards from a single graveyard".
//! - `has_base_subtype` in a static's count: no live count names a type a bestow card has, or Auras.
//!   The same reading in costs does go wrong: see the bestow tests.
//! - `YouAttackWithSubtype` counts tokens and `YouScryOrSurveil` fires on both: so say all live users.
//! - `basic_only` for cards in graveyards: only Groundskeeper would need it, and it has no script.
//! - `DelayedThisTurn` with lane C's events: its one user, Theoretical Duplication, turns
//!   `w3cc.watch` on itself.
//! - `MaySacrificeNonland` offers the source: Felothar says "a nonland permanent", so she may go too,
//!   and nothing asks what was sacrificed.
//! - `W3cHCount::ManaValueOfSlot` without X: its one user, Confiscation Coup, targets a permanent,
//!   whose X is 0 (CR 202.3e).
//! - `ReflexiveWithDiscardedManaValue` for a land: The Ancient One says "a card" (it mills 0).
//! - The damaged player missing from two combat damage events: Bred for the Hunt and the live users
//!   of the other don't ask; Fynn does, and `grpc_combat_hit` fills it in.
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

// ---------------------------------------------------------------- combat helpers

/// The seat attacked: the only opponent, or seat 2 of four.
fn attacked(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat 0 attacks `attacked(n)` with `attackers`; `blocks` are (blocker, attacker). Ends with seat
/// 0's priority in the declare blockers step.
fn to_blocked(g: &mut Game, attackers: &[ObjId], blocks: &[(ObjId, ObjId)]) {
    let q = attacked(g.n_players());
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        if g.n_players() == 2 {
            act(g, Action::Attack(a));
        } else {
            act(g, Action::AttackPlayer(a, q));
        }
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::DeclareBlockers {
        act(g, Action::PassPriority);
    }
    if !blocks.is_empty() {
        assert_eq!(g.pending, Pending::DeclareBlockers(q));
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
    }
    if g.pending == Pending::DeclareBlockers(q) {
        act(g, Action::FinishBlocks);
    }
    assert_eq!((g.step, g.pending), (Step::DeclareBlockers, Pending::Priority(0)));
}

/// Everyone passes until the next step, which is returned.
fn next_step(g: &mut Game) -> Step {
    let now = g.step;
    while g.step == now {
        act(g, Action::PassPriority);
    }
    g.step
}

/// Passes until `p` has priority in this step, then casts `name` (mode `mode`) at `target`.
fn respond(g: &mut Game, p: usize, name: &str, mode: Option<u8>, target: ObjId) {
    supported(name);
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    let c = hand(g, p, name);
    match mode {
        Some(m) => act(g, Action::CastModal(c, m)),
        None => act(g, Action::Cast(c)),
    };
    run(g, pick(vec![obj(target)]));
    assert_eq!(g.step, now);
}

/// Seat 0's Urborg: "Target creature loses first strike or swampwalk until end of turn."
fn urborg(g: &mut Game, u: ObjId, target: ObjId) {
    let n = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Activate(x, n) if x == u => Some(n),
            _ => None,
        })
        .expect("Urborg's ability");
    act(g, Action::Activate(u, n));
    run(g, pick(vec![obj(target)]));
    assert!(!g.keywords(target).has(Keywords::FIRST_STRIKE));
}

fn alive(g: &Game, x: ObjId) -> bool {
    g.obj(x).zone == Zone::Battlefield
}

fn damage(g: &Game, x: ObjId) -> i32 {
    g.obj(x).damage
}

/// Passes until seat `p` has priority, in this same step.
fn priority_to(g: &mut Game, p: usize) {
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.step, now);
}

/// Combat is played out to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

fn activate(g: &mut Game, x: ObjId, n: usize, target: Option<ObjId>) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(y, m) if *y == x && *m as usize == n))
        .expect("the ability");
    act(g, a);
    run(g, pick(target.map(obj).into_iter().collect()));
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

// ---------------------------------------------------------------- a blocker leaves combat
//
// CR 509.1h: "A creature remains blocked even if all the creatures blocking it are removed from
// combat." CR 506.4: a permanent is removed from combat if its controller changes, if it phases
// out, or if an effect removes it (regeneration, CR 701.15). `Combat::is_blocked` reads the list of
// blocks, so whatever drops the pair makes the attacker unblocked.

#[test]
fn an_attacker_stays_blocked_when_its_blocker_changes_controller() {
    // Beguiler of Wills: "{T}: Gain control of target creature with power less than or equal to the
    // number of creatures you control."
    supported("Beguiler of Wills");
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let beguiler = put(&mut g, 0, "Beguiler of Wills");
        let wall = put(&mut g, attacked(n), "Aegis Turtle"); // 0/5
        to_blocked(&mut g, &[bears], &[(wall, bears)]);
        activate(&mut g, beguiler, 0, Some(wall));
        assert_eq!(g.obj(wall).controller, 0);
        finish_combat(&mut g);
        assert_eq!(damage(&g, wall), 0, "{n} seats: the Turtle left combat");
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Bears are still blocked");
    }
}

#[test]
fn a_double_striker_stays_blocked_when_kharn_changes_sides() {
    // "If damage would be dealt to Khârn the Betrayer, prevent that damage and an opponent of your
    // choice gains control of it." The first hit moves him; the second has nobody to hit.
    supported("Khârn the Betrayer");
    supported("Raging Redcap");
    for n in [2, 4] {
        let mut g = multi(n);
        let redcap = put(&mut g, 0, "Raging Redcap"); // 1/2 double strike
        let kharn = put(&mut g, attacked(n), "Khârn the Betrayer");
        to_blocked(&mut g, &[redcap], &[(kharn, redcap)]);
        finish_combat(&mut g);
        assert_ne!(g.obj(kharn).controller, attacked(n), "{n} seats: betrayed");
        assert!(alive(&g, redcap), "{n} seats: Khârn left combat before he hit");
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Redcap is still blocked");
    }
}

#[test]
fn an_attacker_stays_blocked_when_its_blocker_phases_out() {
    // March of Swirling Mist: "Up to X target creatures phase out."
    supported("March of Swirling Mist");
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let wall = put(&mut g, attacked(n), "Aegis Turtle");
        to_blocked(&mut g, &[bears], &[(wall, bears)]);
        let march = hand(&mut g, 0, "March of Swirling Mist");
        act(&mut g, Action::CastX(march, 1));
        run(&mut g, pick(vec![obj(wall)]));
        assert!(!g.battlefield.contains(&wall), "phased out");
        finish_combat(&mut g);
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Bears are still blocked");
    }
}

#[test]
fn an_attacker_stays_blocked_when_its_blocker_regenerates() {
    // Twisted Abomination: "{B}: Regenerate this creature."
    supported("Twisted Abomination");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let zombie = put(&mut g, q, "Twisted Abomination"); // 5/3
        to_blocked(&mut g, &[bears], &[(zombie, bears)]);
        priority_to(&mut g, q);
        activate(&mut g, zombie, 0, None);
        priority_to(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(zombie)]));
        assert!(alive(&g, zombie) && g.obj(zombie).tapped, "regenerated");
        finish_combat(&mut g);
        assert!(alive(&g, bears), "{n} seats: the Abomination left combat");
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Bears are still blocked");
    }
}

#[test]
fn a_stolen_attacker_is_removed_from_combat() {
    // CR 506.4: "A permanent is removed from combat ... if its controller changes". Olivia Voldaren:
    // "{3}{B}{B}: Gain control of target Vampire for as long as you control Olivia Voldaren."
    // `GainControlWhileSource` sets the controller without `lppd_give_control`.
    supported("Olivia Voldaren");
    supported("Vampire Interloper");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let vampire = put(&mut g, 0, "Vampire Interloper"); // 2/1
        let olivia = put(&mut g, q, "Olivia Voldaren");
        to_blocked(&mut g, &[vampire], &[]);
        priority_to(&mut g, q);
        activate(&mut g, olivia, 1, Some(vampire));
        assert_eq!(g.obj(vampire).controller, q);
        finish_combat(&mut g);
        assert_eq!(life(&g), vec![40; n], "{n} seats: it isn't attacking any more");
    }
}

// ---------------------------------------------------------------- two commanders

#[test]
fn command_beacon_lets_you_choose_between_two_commanders() {
    // "{T}, Sacrifice this land: Put your commander into your hand from the command zone." Ruling:
    // with two commanders there, you choose one of them.
    supported("Command Beacon");
    for n in [2, 4] {
        for want in 0..2 {
            let plains = vec![cid("Plains"); 99];
            let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
            let pair = [cid("Tana, the Bloodsower"), cid("Tymna the Weaver")];
            let other = [cid("Ms. Bumbleflower")];
            let cmd: Vec<&[usize]> = (0..n)
                .map(|p| if p == 0 { &pair[..] } else { &other[..] })
                .collect();
            let options = CommanderOptions {
                starting_life: 40,
                auto_command_zone: [false; MAX_SEATS],
            };
            let defs = set("CMD").unwrap().defs.clone();
            let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
            g.auto_pass = false;
            let beacon = put(&mut g, 0, "Command Beacon");
            g.start_turn(3, 0);
            while g.step != Step::Main1 {
                act(&mut g, Action::PassPriority);
            }
            let mine = [g.commanders[0].unwrap(), g.partners[0].unwrap()];
            activate_picking(&mut g, beacon, mine[want]);
            assert_eq!(g.obj(mine[want]).zone, Zone::Hand, "{n} seats, commander {want}");
            assert_eq!(g.obj(mine[1 - want]).zone, Zone::Command, "only the one chosen");
        }
    }
}

/// Activates `land`'s first ability and answers its question with `want`.
fn activate_picking(g: &mut Game, land: ObjId, want: ObjId) {
    act(g, Action::Activate(land, 0));
    run(g, |g| {
        let l = g.legal_actions();
        assert_eq!(g.pending, Pending::Decide(0), "the controller chooses");
        let a = Action::Pick(want);
        assert!(l.contains(&a), "{l:?}");
        a
    });
}

// ---------------------------------------------------------------- bestow and Aura costs
//
// CR 702.103b: a spell cast bestowed "becomes an Aura enchantment spell with enchant creature". The
// cost is worked out for that spell, so what makes Aura spells cheaper, or pays only for them,
// applies. `lpf_spell_discount_from`, `lpf_mana_may_pay` (both through `has_base_subtype`) and
// `subtype_spell_discount` (the printed types) see no Aura.

/// The lands seat 0 taps to cast Boon Satyr ({1}{G}{G}, bestow {3}{G}{G}) with `helper` in play.
fn satyr_cost(helper: &str, bestow: bool) -> usize {
    supported(helper);
    supported("Boon Satyr");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, helper);
    let satyr = hand(&mut g, 0, "Boon Satyr");
    let before = untapped_lands(&g, 0);
    let a = if bestow {
        Action::CastAlternative(satyr)
    } else {
        Action::Cast(satyr)
    };
    act(&mut g, a);
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(satyr).attached_to.is_some(), bestow);
    before - untapped_lands(&g, 0)
}

#[test]
fn danitha_makes_a_bestowed_spell_cheaper() {
    // "Aura and Equipment spells you cast cost {1} less to cast."
    assert_eq!(
        satyr_cost("Danitha Capashen, Paragon", false),
        3,
        "a creature spell"
    );
    assert_eq!(satyr_cost("Danitha Capashen, Paragon", true), 4, "an Aura spell");
}

#[test]
fn hero_of_iroas_and_transcendent_envoy_make_a_bestowed_spell_cheaper() {
    // "Aura spells you cast cost {1} less to cast."
    for helper in ["Hero of Iroas", "Transcendent Envoy"] {
        assert_eq!(satyr_cost(helper, false), 3, "{helper}: a creature spell");
        assert_eq!(satyr_cost(helper, true), 4, "{helper}: an Aura spell");
    }
}

#[test]
fn codsworths_mana_pays_for_a_bestowed_spell() {
    // "{T}: Add {W}{W}. Spend this mana only to cast Aura and/or Equipment spells."
    supported("Codsworth, Handy Helper");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Codsworth, Handy Helper");
    let satyr = hand(&mut g, 0, "Boon Satyr");
    for _ in 0..2 {
        put(&mut g, 0, "Forest");
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(satyr)),
        "a creature spell"
    );
    put(&mut g, 0, "Forest");
    assert!(
        g.legal_actions().contains(&Action::CastAlternative(satyr)),
        "{{G}}{{G}}{{G}} and Codsworth's {{W}}{{W}} are the bestow cost"
    );
}

// ---------------------------------------------------------------- "if you cast this spell"

#[test]
fn a_copy_of_unbreakable_formation_has_no_addendum() {
    // "Addendum - If you cast this spell during your main phase, put a +1/+1 counter on each of those
    // creatures ..." CR 707.10: a copy of a spell isn't cast.
    supported("Unbreakable Formation");
    for copier in ["Reverberate", "Twincast"] {
        supported(copier);
        for n in [2, 4] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let formation = hand(&mut g, 0, "Unbreakable Formation");
            let copy = hand(&mut g, 0, copier);
            act(&mut g, Action::Cast(formation));
            act(&mut g, Action::Cast(copy));
            run(&mut g, pick(vec![obj(formation)]));
            assert!(
                g.keywords(bears).has(Keywords::VIGILANCE),
                "the spell itself was cast"
            );
            assert_eq!(g.power(bears), 3, "{copier}, {n} seats: one counter, not two");
        }
    }
}

// ---------------------------------------------------------------- "whenever you sacrifice" looks back
//
// CR 603.10a: leaves-the-battlefield abilities look back in time, so a permanent sees itself and
// everything sacrificed at the same time leave. `sacrificed` fires `YouSacrificeNontoken` only for
// permanents still on the battlefield. (`w3ck_sacrificed`, Mayhem Devil's, adds the permanent's own,
// but not the ones sacrificed after it in the same event.)

#[test]
fn skittering_precursor_sees_itself_sacrificed() {
    // "Whenever you sacrifice a nontoken permanent, create a 0/1 colorless Eldrazi Spawn ..."
    supported("Skittering Precursor");
    supported("Village Rites");
    let mut g = game2();
    let precursor = put(&mut g, 0, "Skittering Precursor");
    let rites = hand(&mut g, 0, "Village Rites"); // sacrifice a creature: draw two cards
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| *a == Action::CastWith(rites, precursor) || *a == Action::Cast(rites))
        .expect("Village Rites");
    act(&mut g, a);
    run(&mut g, |g| {
        let l = g.legal_actions();
        let own = Action::Pick(precursor);
        if l.contains(&own) {
            own
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(precursor).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1);
}

#[test]
fn skittering_precursor_sees_what_is_sacrificed_with_it() {
    // Living Death: "Each player ... sacrifices all creatures they control": all at once.
    supported("Living Death");
    for n in [2, 4] {
        let mut g = multi(n);
        let precursor = put(&mut g, 0, "Skittering Precursor");
        let bears = [0, 1].map(|_| put(&mut g, 0, "Grizzly Bears")); // after it in battlefield order
        put(&mut g, 1, "Grizzly Bears");
        let death = hand(&mut g, 0, "Living Death");
        cast_with(&mut g, death, first);
        assert!(!alive(&g, precursor) && !alive(&g, bears[0]) && !alive(&g, bears[1]));
        let spawn = tokens(&g, 0, "Eldrazi Spawn").len();
        assert_eq!(spawn, 3, "{n} seats: itself and both Bears");
    }
}

// ---------------------------------------------------------------- "can't block this turn"
//
// CR 611.2c: the set of objects is fixed as the effect begins only if it changes characteristics or
// controllers. One that doesn't "modifies the rules of the game, so it can affect objects that
// weren't affected when that continuous effect began". Sundering Eruption: "Creatures without flying
// can't block this turn."

/// Seat 0 casts Sundering Eruption on a land of the seat to be attacked.
fn erupt(g: &mut Game) {
    let name = "Sundering Eruption // Volcanic Fissure";
    supported(name);
    let land = named(g, attacked(g.n_players()), "Forest")[0];
    let c = hand(g, 0, name);
    cast_with(g, c, pick(vec![obj(land)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
}

/// Seat 0 attacks with `attacker`; whether each of `blockers` may block it. The defending seat needs
/// some creature that can.
fn may_block(g: &mut Game, attacker: ObjId, blockers: &[ObjId]) -> Vec<bool> {
    let q = attacked(g.n_players());
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    if g.n_players() == 2 {
        act(g, Action::Attack(attacker));
    } else {
        act(g, Action::AttackPlayer(attacker, q));
    }
    act(g, Action::FinishAttacks);
    while g.pending != Pending::DeclareBlockers(q) {
        assert!(matches!(g.step, Step::DeclareAttackers | Step::DeclareBlockers));
        act(g, Action::PassPriority);
    }
    let l = g.legal_actions();
    blockers
        .iter()
        .map(|&blocker| l.contains(&Action::Block { blocker, attacker }))
        .collect()
}

#[test]
fn a_creature_that_enters_after_sundering_eruption_cant_block() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let there = put(&mut g, q, "Aegis Turtle");
        erupt(&mut g);
        let late = put(&mut g, q, "Aegis Turtle");
        let can = may_block(&mut g, bears, &[angel, there, late]);
        assert_eq!(can, [true, false, false], "{n} seats: Angel, Turtle, late Turtle");
    }
}

#[test]
fn a_creature_that_gains_flying_after_sundering_eruption_can_block() {
    // Hamato Guardian Stance: "Target creature gets +1/+3 and gains flying until end of turn."
    supported("Hamato Guardian Stance");
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let turtle = put(&mut g, q, "Aegis Turtle");
        erupt(&mut g);
        let stance = hand(&mut g, 0, "Hamato Guardian Stance");
        cast_with(&mut g, stance, pick(vec![obj(turtle)]));
        assert!(g.keywords(turtle).has(Keywords::FLYING));
        let can = may_block(&mut g, bears, &[angel, turtle]);
        assert_eq!(can, [true, true], "{n} seats: Angel, flying Turtle");
    }
}
