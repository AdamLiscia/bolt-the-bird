//! Cards push 4, engine lane gaps6. Scripts in src/scripts/w4_c_gaps6.rs, the engine piece in bolt-core
//! game/w4c_gaps6.rs. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W4_C_GAPS6_SCRIPTED;
use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Outcome, Pending, Step, Target, Zone,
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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Passes until `done` (no attacks or blocks), answering targets and decisions with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// This turn's second main phase, everything before it resolved.
fn second_main(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    until(
        g,
        |g| {
            assert_eq!(g.turn, turn);
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

/// `x` is attached to `to`.
fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    g.objects[x.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 casts an instant at `x`; what it leaves on the stack stays there.
fn at_instant(g: &mut Game, name: &str, x: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, at_object(x));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Player `p` holds exactly `k` cards.
fn hold(g: &mut Game, p: usize, k: usize) {
    g.players[p].hand.truncate(k);
    while g.players[p].hand.len() < k {
        hand(g, p, "Forest");
    }
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

struct Log(Vec<String>);

impl Log {
    fn act(&mut self, g: &mut Game, a: Action) {
        let offered = format!("{:?} {:?} {:?}", g.pending, g.decision, g.legal_actions());
        let events = g.apply(a).unwrap_or_else(|e| panic!("{e}"));
        self.0.push(format!("{offered} | {a:?} {events:?} {:?}", life(g)));
    }

    /// Until `done`, answering with `f`; `None`: pass, attack and block with nothing, or the first.
    fn until(
        &mut self,
        g: &mut Game,
        done: impl Fn(&Game) -> bool,
        mut f: impl FnMut(&Game) -> Option<Action>,
    ) {
        while !done(g) {
            assert!(self.0.len() < 3000, "stuck at {:?}", g.pending);
            let a = f(g).unwrap_or_else(|| match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(g),
            });
            self.act(g, a);
        }
    }

    fn cast(&mut self, g: &mut Game, card: ObjId, target: Option<ObjId>) {
        self.act(g, Action::Cast(card));
        self.until(g, quiet, |g| target.map(at_object).filter(|&a| can(g, a)));
    }
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Plays `play` with an older card in exile and again with one of this lane's, at 2 and 4 seats: the
/// logs must be equal.
fn unchanged(play: impl Fn(&mut Game, &mut Log)) {
    for n in [2, 4] {
        let logs = ["Diregraf Ghoul", "Rayami, First of the Fallen"].map(|beside| {
            let mut g = multi(n);
            g.add_card(n - 1, cid(beside), Zone::Exile);
            assert_eq!(g.w4cg6.on, beside != "Diregraf Ghoul");
            let mut log = Log(Vec::new());
            play(&mut g, &mut log);
            log.0
        });
        assert!(!logs[0].is_empty());
        for (a, b) in logs[0].iter().zip(&logs[1]) {
            assert_eq!(a, b, "{n} seats");
        }
        assert_eq!(logs[0].len(), logs[1].len());
    }
}

/// The active player untaps and casts it, at `x` if it asks, and everything resolves (`No` where that's
/// an answer).
fn cast_name(g: &mut Game, name: &str, x: Option<ObjId>) -> ObjId {
    let p = g.active;
    untap(g, p);
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    drive(g, quiet, |g| {
        let at = x.map(at_object).filter(|&a| can(g, a));
        at.unwrap_or_else(|| no_or_first(g))
    });
    c
}

/// Plays on to `done`, answering what isn't priority or combat with `f`; casts nothing for free.
fn drive(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) | Pending::FreeCast(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn window(g: &Game) -> bool {
    matches!(g.pending, Pending::FreeCast(_))
}

/// Who is asked which effect replaces the draw first.
fn draw_two_asked(g: &Game) -> Option<usize> {
    match g.decision {
        Some(Decision::LpPbAsk {
            player,
            why: LpPbWhy::W4cGaps6DrawTwoFirst,
            ..
        }) => Some(player),
        _ => None,
    }
}

/// Who is asked whose effect exiled the card, and the answers.
fn whose_exile(g: &Game) -> Option<(usize, Vec<Action>)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            player,
            why: LpPbWhy::W4cReplacePick(bolt_core::W4cReplaceAsk::WhoseExile),
            ..
        }) => Some((player, g.legal_actions())),
        _ => None,
    }
}

fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_lane_w4_c_gaps6_card_is_supported() {
    for name in W4_C_GAPS6_SCRIPTED {
        supported(name);
    }
}

/// Dying creatures, tokens and their copies, draws and spells: nothing changes without this lane's
/// permanents on the battlefield, though its gate is on.
#[test]
fn older_deaths_draws_and_tokens_are_unchanged() {
    unchanged(|g, log| {
        put(g, 0, "Anointed Procession");
        let bears = put(g, 0, "Grizzly Bears");
        let theirs = put(g, 1, "Serra Angel");
        put(g, 1, "Notion Thief");
        for (name, at) in [
            ("Divination", None),
            ("Krenko's Command", None),
            ("Rite of Replication", Some(bears)),
            ("Murder", Some(theirs)),
            ("Day of Judgment", None),
        ] {
            untap(g, 0);
            let c = hand(g, 0, name);
            log.cast(g, c, at);
        }
        let turn = g.turn;
        log.until(g, |g| g.turn == turn + 2 && quiet(g), |_| None);
    });
}

// ---- Rod of Absorption ----

#[test]
fn rod_of_absorption_keeps_every_players_spells_and_casts_them_up_to_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rod = put(&mut g, 0, "Rod of Absorption");
        let bears = cast_name(&mut g, "Grizzly Bears", None);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "an instant or sorcery");
        let command = cast_name(&mut g, "Krenko's Command", None); // 2
        assert_eq!(zone(&g, command), Zone::Exile);
        turn_of(&mut g, 4, 1);
        let theirs = cast_name(&mut g, "Divination", None); // 3, an opponent's
        assert_eq!(zone(&g, theirs), Zone::Exile);
        turn_of(&mut g, 3 + n as u32, 0);
        let shock = hand(&mut g, 0, "Shock"); // 1
        act(&mut g, Action::Cast(shock));
        drive(&mut g, quiet, want(vec![at_player(1)]));
        assert_eq!(zone(&g, shock), Zone::Exile);
        untap(&mut g, 0);
        let all = [command, theirs, shock];
        let x = |x| Action::ActivateX {
            id: rod,
            n: 0,
            victim: None,
            x,
        };
        // X is 4: the mana values in total.
        let mut h = g.clone();
        act(&mut h, x(4));
        assert_eq!(zone(&h, rod), Zone::Graveyard, "sacrificed as a cost");
        drive(&mut h, window, first);
        assert!(all.iter().all(|&c| can(&h, Action::Cast(c))), "each fits");
        let before = cards(&h, 0);
        act(&mut h, Action::Cast(theirs)); // 3 of 4
        drive(&mut h, window, first);
        assert!(!can(&h, Action::Cast(command)), "3 + 2 is over 4");
        assert!(can(&h, Action::Cast(shock)), "3 + 1 isn't");
        act(&mut h, Action::Cast(shock));
        drive(&mut h, quiet, want(vec![at_player(1)]));
        assert_eq!(cards(&h, 0), before + 2, "its caster draws");
        assert_eq!(h.players[1].life, 40 - 2 - 2);
        assert_eq!(zone(&h, command), Zone::Exile);
        assert_eq!(zone(&h, theirs), Zone::Graveyard, "the Rod is gone");
        // X is 0: nothing here fits; and nothing has to be cast.
        let mut h = g.clone();
        act(&mut h, x(0));
        drive(&mut h, quiet, first);
        assert!(all.iter().all(|&c| zone(&h, c) == Zone::Exile));
    }
}

#[test]
fn rod_of_absorption_leaves_a_countered_spell_alone() {
    let mut g = game2();
    put(&mut g, 0, "Rod of Absorption");
    let c = hand(&mut g, 0, "Divination");
    let no = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Cast(no));
    drive(&mut g, quiet, want(vec![at_object(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard, "it didn't resolve");
    assert_eq!(zone(&g, no), Zone::Exile);
}

// ---- Thought Reflection ----

#[test]
fn thought_reflection_doubles_every_draw_of_its_controller() {
    for n in [2, 4] {
        let mut g = multi(n);
        let one = put(&mut g, 0, "Thought Reflection");
        let had = cards(&g, 0);
        cast_name(&mut g, "Divination", None);
        assert_eq!(cards(&g, 0), had + 4);
        put(&mut g, 0, "Thought Reflection");
        cast_name(&mut g, "Divination", None);
        assert_eq!(cards(&g, 0), had + 12, "two of them: four for each");
        hold(&mut g, 0, 0);
        turn_of(&mut g, 4, 1);
        let theirs = cards(&g, 1);
        cast_name(&mut g, "Divination", None);
        assert_eq!(cards(&g, 1), theirs + 2, "only its controller's draws");
        assert_eq!(cards(&g, 0), 0);
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(cards(&g, 0), 4, "the draw step's too");
        assert_eq!(zone(&g, one), Zone::Battlefield);
    }
}

#[test]
fn thought_reflection_or_notion_thief_first_is_the_drawing_players_choice() {
    for n in [2, 4] {
        for two_first in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Thought Reflection");
            put(&mut g, n - 1, "Notion Thief");
            let (mine, theirs) = (cards(&g, 0), cards(&g, n - 1));
            let c = hand(&mut g, 0, "Opt"); // scry 1, draw a card
            act(&mut g, Action::Cast(c));
            let mut asked = 0;
            drive(&mut g, quiet, |g| {
                if draw_two_asked(g).is_none() {
                    return first(g);
                }
                asked += 1;
                assert_eq!(draw_two_asked(g), Some(0));
                assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                if two_first {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1, "its two draws aren't doubled again (CR 614.5)");
            assert_eq!(cards(&g, 0), mine);
            assert_eq!(cards(&g, n - 1), theirs + if two_first { 2 } else { 1 });
            // The draw step's first draw isn't the Thief's; the second of the two is.
            let theirs = cards(&g, n - 1);
            hold(&mut g, 0, 0);
            turn_of(&mut g, 3 + n as u32, 0);
            assert_eq!(cards(&g, 0), 1);
            // With its own turn's draw, and down to seven at that turn's end.
            assert_eq!(cards(&g, n - 1), (theirs + 1).min(7) + 1);
        }
    }
}

#[test]
fn thought_reflection_and_words_of_war() {
    for two_first in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Thought Reflection");
        let words = put(&mut g, 0, "Words of War");
        act(&mut g, Action::Activate(words, 0));
        drive(&mut g, quiet, want(vec![at_player(1)]));
        let had = cards(&g, 0);
        let c = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(c));
        let answer = if two_first { Action::Yes } else { Action::No };
        drive(&mut g, quiet, |g| match draw_two_asked(g) {
            Some(_) => answer,
            None => first(g),
        });
        assert_eq!(g.players[1].life, 38, "once either way");
        assert_eq!(cards(&g, 0), had + usize::from(two_first));
    }
}

/// Each of the two draws faces Abundance, and none is doubled again.
#[test]
fn thought_reflection_and_abundance_end() {
    let mut g = game2();
    put(&mut g, 0, "Thought Reflection");
    put(&mut g, 0, "Abundance");
    let had = cards(&g, 0);
    let c = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(c));
    drive(&mut g, quiet, want(vec![Action::Mode(0)]));
    assert_eq!(cards(&g, 0), had + 2);
    // Abundance for the whole draw: a card found, not drawn.
    let c = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(c));
    drive(&mut g, quiet, want(vec![Action::Mode(1)]));
    assert_eq!(cards(&g, 0), had + 3);
    // And the next draw is doubled as ever.
    let c = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(c));
    drive(&mut g, quiet, want(vec![Action::Mode(0)]));
    assert_eq!(cards(&g, 0), had + 5);
}

// ---- Valentin, Dean of the Vein // Lisette, Dean of the Root ----

#[test]
fn valentin_exiles_opponents_creatures_and_may_pay_for_a_pest() {
    for n in [2, 4] {
        for pay in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Valentin, Dean of the Vein");
            let theirs = put(&mut g, n - 1, "Grizzly Bears");
            let mine = put(&mut g, 0, "Grizzly Bears");
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            act(&mut g, at_object(theirs));
            while zone(&g, murder) == Zone::Stack {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(zone(&g, theirs), Zone::Exile);
            assert_eq!(g.items.len(), 1, "\"When you do\" uses the stack (CR 603.12)");
            let answer = if pay { Action::Yes } else { Action::No };
            drive(&mut g, quiet, want(vec![answer]));
            let pests = tokens(&g, 0, "Pest");
            assert_eq!(pests.len(), usize::from(pay));
            cast_name(&mut g, "Murder", Some(mine));
            assert_eq!(zone(&g, mine), Zone::Graveyard, "an opponent's");
            if let Some(&pest) = pests.first() {
                let had = g.players[0].life;
                untap(&mut g, 0);
                cast_name(&mut g, "Murder", Some(pest));
                assert_eq!(g.players[0].life, had + 1);
            }
            assert!(tokens(&g, n - 1, "Pest").is_empty());
        }
    }
}

#[test]
fn valentin_ignores_tokens_and_sees_what_dies_with_him() {
    let mut g = game2();
    put(&mut g, 0, "Valentin, Dean of the Vein");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Day of Judgment");
    act(&mut g, Action::Cast(c));
    drive(&mut g, quiet, yes_or_first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
    assert_eq!(tokens(&g, 0, "Pest").len(), 2, "once for each");
    let mut g = game2();
    put(&mut g, 0, "Valentin, Dean of the Vein");
    turn_of(&mut g, 4, 1);
    cast_name(&mut g, "Krenko's Command", None);
    turn_of(&mut g, 5, 0);
    let goblin = tokens(&g, 1, "Goblin")[0];
    cast_name(&mut g, "Murder", Some(goblin));
    assert!(g.items.is_empty() && tokens(&g, 0, "Pest").is_empty(), "a token");
}

#[test]
fn valentin_or_rest_in_peace_is_the_creatures_controllers_choice() {
    for his in [true, false] {
        let mut g = multi(4);
        let valentin = put(&mut g, 0, "Valentin, Dean of the Vein");
        put(&mut g, 1, "Rest in Peace");
        let bears = put(&mut g, 2, "Grizzly Bears");
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, at_object(bears));
        drive(&mut g, |g| whose_exile(g).is_some(), first);
        assert_eq!(
            whose_exile(&g),
            Some((2, vec![Action::Pick(valentin), Action::No]))
        );
        act(&mut g, if his { Action::Pick(valentin) } else { Action::No });
        drive(&mut g, quiet, yes_or_first);
        assert_eq!(tokens(&g, 0, "Pest").len(), usize::from(his));
    }
}

#[test]
fn lisette_is_cast_as_the_back_face_and_pays_to_grow_the_team() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Valentin, Dean of the Vein");
        assert!(can(&g, Action::Cast(c)));
        act(&mut g, Action::CastModal(c, 1));
        settle(&mut g);
        assert_eq!(
            (g.def_of(c).name.as_str(), pt(&g, c)),
            ("Lisette, Dean of the Root", (4, 4))
        );
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        for (pay, grown) in [(Action::No, 0), (Action::Yes, 1)] {
            untap(&mut g, 0);
            let gnomes = put(&mut g, 0, "Bottle Gnomes");
            act(&mut g, Action::Activate(gnomes, 0));
            drive(&mut g, quiet, want(vec![pay]));
            assert_eq!((counters(&g, c), counters(&g, bears)), (grown, grown));
            assert_eq!(kw(&g, bears, Keywords::TRAMPLE), grown == 1);
            assert_eq!(
                (counters(&g, theirs), kw(&g, theirs, Keywords::TRAMPLE)),
                (0, false)
            );
        }
        turn_of(&mut g, 4, 1);
        assert!(!kw(&g, bears, Keywords::TRAMPLE) && counters(&g, bears) == 1);
    }
}

// ---- Rayami, First of the Fallen ----

#[test]
fn rayami_exiles_the_dead_with_blood_and_has_their_keywords() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rayami = put(&mut g, 0, "Rayami, First of the Fallen");
        let theirs = put(&mut g, n - 1, "Serra Angel"); // flying, vigilance
        let mine = put(&mut g, 0, "Typhoid Rats"); // deathtouch
        assert!(!kw(&g, rayami, Keywords::FLYING));
        cast_name(&mut g, "Murder", Some(theirs));
        assert_eq!(zone(&g, theirs), Zone::Exile);
        assert!(kw(&g, rayami, Keywords::FLYING) && kw(&g, rayami, Keywords::VIGILANCE));
        assert!(!kw(&g, rayami, Keywords::DEATHTOUCH));
        cast_name(&mut g, "Murder", Some(mine));
        assert_eq!(zone(&g, mine), Zone::Exile, "her controller's too");
        assert!(kw(&g, rayami, Keywords::DEATHTOUCH));
        // Exiled another way: no blood counter.
        let akroma = put(&mut g, n - 1, "Akroma, Angel of Wrath");
        cast_name(&mut g, "Swords to Plowshares", Some(akroma));
        assert_eq!(zone(&g, akroma), Zone::Exile);
        assert!(!kw(&g, rayami, Keywords::HASTE));
        // Without her abilities she has none of it.
        let other = put(&mut g, 0, "Grizzly Bears");
        assert!(!kw(&g, other, Keywords::FLYING));
    }
}

#[test]
fn rayami_has_protection_from_what_the_exiled_card_has_it() {
    let mut g = game2();
    let rayami = put(&mut g, 0, "Rayami, First of the Fallen");
    let akroma = put(&mut g, 1, "Akroma, Angel of Wrath");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    assert!(can(&g, at_object(rayami)));
    act(&mut g, at_player(1));
    settle(&mut g);
    cast_name(&mut g, "Wrath of God", None);
    assert_eq!(
        (zone(&g, akroma), zone(&g, rayami)),
        (Zone::Exile, Zone::Exile),
        "herself too"
    );
    // A second Rayami sees the counters the first one put.
    untap(&mut g, 0);
    let second = put(&mut g, 0, "Rayami, First of the Fallen");
    assert!(kw(&g, second, Keywords::TRAMPLE) && kw(&g, second, Keywords::FIRST_STRIKE));
    assert_eq!(g.protection(second), [false, false, true, true, false]);
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    assert!(!can(&g, at_object(second)), "protection from red");
    act(&mut g, at_player(1));
    settle(&mut g);
    let c = hand(&mut g, 0, "Swords to Plowshares");
    act(&mut g, Action::Cast(c));
    assert!(can(&g, at_object(second)), "not from white");
}

#[test]
fn rayami_leaves_dead_tokens_alone() {
    let mut g = multi(4);
    put(&mut g, 0, "Rayami, First of the Fallen");
    cast_name(&mut g, "Krenko's Command", None);
    let goblin = tokens(&g, 0, "Goblin")[0];
    cast_name(&mut g, "Murder", Some(goblin));
    assert!(g.w4cg6.blood.is_empty());
    assert_ne!(zone(&g, goblin), Zone::Exile);
}

// ---- Cosmic Intervention ----

#[test]
fn cosmic_intervention_brings_your_permanents_back_at_the_end_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let gnomes = put(&mut g, 0, "Bottle Gnomes");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        cast_name(&mut g, "Krenko's Command", None);
        let goblins = tokens(&g, 0, "Goblin");
        cast_name(&mut g, "Cosmic Intervention", None);
        act(&mut g, Action::Activate(gnomes, 0));
        settle(&mut g);
        assert_eq!(zone(&g, gnomes), Zone::Exile, "sacrificed as a cost");
        untap(&mut g, 0);
        cast_name(&mut g, "Day of Judgment", None);
        assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Exile, Zone::Graveyard));
        at(&mut g, 3, Step::End);
        settle(&mut g);
        assert_eq!(
            (zone(&g, mine), zone(&g, gnomes)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
        assert!(tokens(&g, 0, "Goblin").is_empty());
        assert!(goblins.iter().all(|&t| zone(&g, t) != Zone::Battlefield));
        // This turn only.
        turn_of(&mut g, 4, 1);
        cast_name(&mut g, "Murder", Some(mine));
        assert_eq!(zone(&g, mine), Zone::Graveyard);
    }
}

#[test]
fn cosmic_intervention_or_valentin_is_your_choice() {
    for back in [true, false] {
        let mut g = game2();
        let valentin = put(&mut g, 1, "Valentin, Dean of the Vein");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let cosmic = cast_name(&mut g, "Cosmic Intervention", None);
        untap(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, at_object(bears));
        drive(&mut g, |g| whose_exile(g).is_some(), first);
        let (p, l) = whose_exile(&g).expect("asked");
        assert_eq!((p, l.len()), (0, 2));
        act(&mut g, Action::Pick(if back { cosmic } else { valentin }));
        drive(&mut g, quiet, yes_or_first);
        assert_eq!(tokens(&g, 1, "Pest").len(), usize::from(!back));
        at(&mut g, 3, Step::End);
        settle(&mut g);
        assert_eq!(zone(&g, bears) == Zone::Battlefield, back);
    }
}

#[test]
fn cosmic_intervention_is_foretold_and_cast_for_less() {
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Cosmic Intervention");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert!(!can(&g, Action::Cast(c)), "not the turn it was foretold");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!((tapped, zone(&g, c)), (2, Zone::Graveyard));
}

// ---- Crafty Cutpurse ----

/// Seat 1's turn; seat 0 flashes in a Cutpurse in its main phase, and seat 1 has priority again.
fn cutpurse(g: &mut Game) {
    turn_of(g, 4, 1);
    let c = hand(g, 0, "Crafty Cutpurse");
    while g.pending != Pending::Priority(0) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(c));
    settle(g);
    assert_eq!((g.step, g.pending), (Step::Main1, Pending::Priority(1)));
}

#[test]
fn crafty_cutpurse_takes_the_tokens_opponents_create_this_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Anointed Procession"); // it isn't seat 1 who creates them
        let bears = put(&mut g, 1, "Grizzly Bears");
        cutpurse(&mut g);
        cast_name(&mut g, "Krenko's Command", None);
        let mine = tokens(&g, 0, "Goblin");
        assert_eq!((mine.len(), tokens(&g, 1, "Goblin").len()), (2, 0));
        assert!(mine.iter().all(|&t| g.obj(t).owner == 0), "CR 111.2");
        // A token copy too.
        cast_name(&mut g, "Rite of Replication", Some(bears));
        assert_eq!(
            (
                tokens(&g, 0, "Grizzly Bears").len(),
                tokens(&g, 1, "Grizzly Bears").len()
            ),
            (1, 0)
        );
        assert!(g.players[0]
            .hand
            .iter()
            .chain(&g.players[1].hand)
            .all(|&c| !g.is_token(c)));
        // The next turn they're their creator's again.
        turn_of(&mut g, 4 + n as u32, 1);
        cast_name(&mut g, "Krenko's Command", None);
        assert_eq!(
            (tokens(&g, 0, "Goblin").len(), tokens(&g, 1, "Goblin").len()),
            (2, 4)
        );
    }
}

#[test]
fn crafty_cutpurses_controller_doubles_and_keeps_their_own() {
    let mut g = multi(4);
    put(&mut g, 0, "Anointed Procession");
    let c = hand(&mut g, 0, "Crafty Cutpurse");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    cast_name(&mut g, "Krenko's Command", None);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 4, "her controller's own tokens");
    let mut g = multi(4);
    put(&mut g, 0, "Anointed Procession");
    cutpurse(&mut g);
    cast_name(&mut g, "Krenko's Command", None);
    assert_eq!(
        tokens(&g, 0, "Goblin").len(),
        4,
        "created under a doubler (CR 616.1b, 616.1f)"
    );
}
