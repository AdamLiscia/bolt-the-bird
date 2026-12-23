//! Push 4 core, lane foretell: foretell and plot as special actions, and cards on face-down exile
//! (engine/bolt-core/src/game/w4c_foretell.rs). Helpers copied from tests/w4_c_trek2.rs and
//! tests/w4_c_bugs.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// The lane's question being asked.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let library = &mut g.players[p].library;
    library.retain(|&x| x != id);
    library.push(id);
    id
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tap_lands(g: &mut Game, p: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, p, land) {
            g.objects[id.0 as usize].tapped = true;
        }
    }
}

fn attach(g: &mut Game, equipment: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[equipment.0 as usize].attached_to = Some((to, zcc));
}

/// To the active player's attack declaration.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The seats `c` may attack now.
fn may_attack(g: &Game, c: ObjId) -> Vec<usize> {
    let mut v: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

/// A game with its whole event log, kept as the Python binding keeps it.
struct Logged {
    g: Game,
    log: Vec<Event>,
}

impl Logged {
    fn new(n: usize) -> Logged {
        Logged {
            g: game_n(n),
            log: Vec::new(),
        }
    }

    fn act(&mut self, a: Action) {
        self.log.extend(act(&mut self.g, a));
    }

    /// Resolves everything on the stack, answering with the first of `want` that is legal.
    fn run(&mut self, want: &[Action]) {
        let mut guard = 0;
        while !self.g.items.is_empty()
            || !self.g.triggered.is_empty()
            || !matches!(self.g.pending, Pending::Priority(_))
        {
            guard += 1;
            assert!(guard < 500, "stuck at {:?} {:?}", self.g.pending, self.g.decision);
            let l = self.g.legal_actions();
            let a = match self.g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0]),
            };
            self.act(a);
        }
    }

    /// Passes (no attacks or blocks) until `done`.
    fn advance(&mut self, done: impl Fn(&Game) -> bool) {
        let mut guard = 0;
        while !done(&self.g) {
            guard += 1;
            assert!(guard < 2000, "stuck at {:?}", self.g.pending);
            let a = match self.g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&self.g),
            };
            self.act(a);
        }
    }

    /// `c`'s moves, and whether the log names it there (what `events()` in bolt-py asks for).
    fn moves(&self, c: ObjId) -> Vec<(Zone, Zone, bool)> {
        let secret = self.g.secret_moves(&self.log);
        let hidden = self.g.obj(c).zone == Zone::Exile && self.g.exiled_face_down(c);
        let mut v = Vec::new();
        for (i, e) in self.log.iter().enumerate() {
            if let Event::Moved { card, from, to } = *e {
                if card == c {
                    v.push((from, to, !hidden && !secret.contains(&i)));
                }
            }
        }
        v
    }

    /// Only `lookers` may look at `c`, in exile face down: in their own view, and in the search's
    /// copy of the game, where everyone else's holds a guess in its place.
    fn only_seen_by(&self, c: ObjId, lookers: &[usize]) {
        let g = &self.g;
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(g.exiled_face_down(c));
        for p in 0..g.n_players() {
            let looks = lookers.contains(&p);
            assert_eq!(g.exile_hidden_from(p, c), !looks, "seat {p}'s view");
            assert_eq!(g.hidden_face_down(p).iter().any(|e| e.0 == c), !looks);
            let guessed = (0..30).any(|seed| {
                let mut h = g.clone();
                h.determinize(p, seed);
                h.obj(c).def != g.obj(c).def
            });
            assert_eq!(guessed, !looks, "seat {p}'s search");
        }
        assert!(g.exile_hidden_from(usize::MAX, c), "a spectator's view");
    }
}

/// Taps all of `p`'s lands but one of each of `keep`.
fn leave(g: &mut Game, p: usize, keep: &[&str]) {
    tap_lands(g, p);
    for land in keep {
        let mut all = named(g, p, land).into_iter();
        let id = all.find(|&x| g.obj(x).tapped).expect("a tapped land");
        g.objects[id.0 as usize].tapped = false;
    }
}

/// `p`'s untapped lands.
fn untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Seat 0's next turn after turn 3, at its first main phase.
fn next_turn(g: &mut Game) {
    let seats = g.n_players() as u32;
    turn_of(g, 3 + seats, 0);
}

// ---- foretell is a special action ----

/// CR 702.143b: "Exiling a card using its foretell ability is a special action, which doesn't use the
/// stack." It's done at once: nobody can respond, the player keeps priority, and from that moment on
/// only they know the card (CR 702.143a), the bots' search included.
#[test]
fn foretelling_gives_no_response_window_and_shows_nobody_the_card() {
    for seats in [2, 4] {
        let mut t = Logged::new(seats);
        // Another card it could be, for the search's guess.
        top(&mut t.g, 0, "Saw It Coming");
        let c = hand(&mut t.g, 0, "Behold the Multiverse");
        for p in 0..seats {
            hand(&mut t.g, p, "Lightning Bolt"); // something to respond with
        }
        let lands = untapped(&t.g, 0);
        t.act(Action::Activate(c, 0));
        assert!(
            t.g.items.is_empty() && t.g.triggered.is_empty(),
            "{seats} seats: no stack"
        );
        assert_eq!(
            t.g.pending,
            Pending::Priority(0),
            "{seats} seats: still their priority"
        );
        assert_eq!(untapped(&t.g, 0), lands - 2, "{{2}}");
        t.only_seen_by(c, &[0]);
        assert_eq!(t.moves(c), [(Zone::Hand, Zone::Exile, false)]);
        assert!(!can(&t.g, Action::Cast(c)), "not this turn");
        next_turn(&mut t.g);
        leave(&mut t.g, 0, &["Island", "Plains"]);
        assert!(can(&t.g, Action::Cast(c)), "{{1}}{{U}} on a later turn");
    }
}

/// CR 116.2h: "any time they have priority during their turn": with a spell on the stack too, but not
/// on another player's turn.
#[test]
fn foretelling_is_for_your_own_turn_whenever_you_have_priority() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let c = hand(&mut g, 0, "Behold the Multiverse");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bear));
        assert_eq!(g.items.len(), 1);
        act(&mut g, Action::Activate(c, 0));
        assert_eq!(
            g.items.len(),
            1,
            "{seats} seats: the Bears wait, nothing on top of them"
        );
        assert_eq!(g.pending, Pending::Priority(0));
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
        let mine = hand(&mut g, 0, "Saw It Coming");
        assert!(can(&g, Action::Activate(mine, 0)));
        turn_of(&mut g, 4, 1);
        act(&mut g, Action::PassPriority);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.active, 1);
        assert!(
            !can(&g, Action::Activate(mine, 0)),
            "{seats} seats: not your turn"
        );
    }
}

/// It isn't an activated ability (CR 116.2h): Rings of Brighthearth doesn't see it, nor does Runic
/// Armasaur ("an ability of a creature or land"), and Zirda ("abilities you activate") doesn't make it
/// cheaper. "Whenever you foretell a card" still triggers (CR 702.143c).
#[test]
fn foretelling_isnt_activating_an_ability() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Rings of Brighthearth");
        put(&mut g, 0, "Zirda, the Dawnwaker");
        put(&mut g, 1, "Runic Armasaur");
        let c = hand(&mut g, 0, "Behold the Multiverse");
        let sage = hand(&mut g, 0, "Sage of the Beyond"); // a creature card
        for card in [c, sage] {
            let lands = untapped(&g, 0);
            act(&mut g, Action::Activate(card, 0));
            assert!(g.items.is_empty() && g.triggered.is_empty(), "{seats} seats");
            assert_eq!(g.pending, Pending::Priority(0), "{seats} seats");
            assert_eq!(untapped(&g, 0), lands - 2, "{seats} seats: {{2}}, not less");
        }
        let devourer = put(&mut g, 0, "Dream Devourer");
        let power = g.power(devourer);
        let c = hand(&mut g, 0, "Saw It Coming");
        act(&mut g, Action::Activate(c, 0));
        assert_eq!(g.items.len(), 1, "{seats} seats: the Devourer's trigger alone");
        settle(&mut g);
        assert_eq!(g.power(devourer), power + 2, "{seats} seats");
    }
}

/// Zirda's "{1}, {T}: Target creature can't block this turn", at `t`: on the stack, seat 0 to act.
fn zirda_ability(g: &mut Game, zirda: ObjId, t: ObjId) {
    act(g, Action::Activate(zirda, 0));
    while g.pending != Pending::Priority(0) {
        let want = Action::Target(obj(t));
        let a = if can(g, want) { want } else { first(g) };
        act(g, a);
    }
}

/// Elrond ("Whenever you activate an ability of a creature, draw a card. This ability triggers only
/// once each turn."): foretelling a creature card neither triggers him nor uses up the turn's trigger.
#[test]
fn foretelling_a_creature_card_doesnt_trigger_elrond() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Elrond, Moon-Reader");
        let zirda = put(&mut g, 0, "Zirda, the Dawnwaker");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let sage = hand(&mut g, 0, "Sage of the Beyond");
        let before = hands(&g)[0];
        act(&mut g, Action::Activate(sage, 0));
        assert!(g.items.is_empty() && g.triggered.is_empty(), "{seats} seats");
        assert_eq!(hands(&g)[0], before - 1, "{seats} seats: no card drawn");
        zirda_ability(&mut g, zirda, bear);
        settle(&mut g);
        assert_eq!(
            hands(&g)[0],
            before,
            "{seats} seats: a creature's ability draws one"
        );
    }
}

/// "Spend this mana only to activate abilities." (Redshift) and "Spend this mana only to cast creature
/// spells or activate abilities of creature sources." (Gwenna): neither pays for a special action
/// (CR 116.2h, 116.2k).
#[test]
fn mana_for_abilities_alone_doesnt_pay_for_foretelling_or_plotting() {
    for seats in [2, 4] {
        // Redshift: four blue mana, for {2} and for {3}{U}.
        let mut g = game_n(seats);
        let redshift = put(&mut g, 0, "Redshift, Rocketeer Chief");
        g.objects[redshift.0 as usize].counters = 2; // 4/5
        let zirda = put(&mut g, 0, "Zirda, the Dawnwaker");
        let foretell = Action::Activate(hand(&mut g, 0, "Behold the Multiverse"), 0);
        let plot = Action::Activate(hand(&mut g, 0, "Lock and Load"), 0);
        assert!(can(&g, foretell) && can(&g, plot), "{seats} seats: with lands");
        tap_lands(&mut g, 0);
        act(&mut g, Action::Activate(redshift, 1));
        assert!(can(&g, Action::Activate(zirda, 0)), "{seats} seats: an ability");
        assert!(!can(&g, foretell), "{seats} seats: foretell");
        assert!(!can(&g, plot), "{seats} seats: plot");
        // One land more pays for neither, two pay for the foretelling, and Redshift's mana stays.
        leave(&mut g, 0, &["Swamp"]);
        assert!(!can(&g, foretell), "{seats} seats: one land");
        leave(&mut g, 0, &["Swamp", "Forest"]);
        act(&mut g, foretell);
        assert_eq!(untapped(&g, 0), 0, "{seats} seats: both lands");
        assert!(
            can(&g, Action::Activate(zirda, 0)),
            "{seats} seats: Redshift's mana is still there"
        );

        // Gwenna, untapped: two mana, and creature cards to foretell and plot.
        let mut g = game_n(seats);
        put(&mut g, 0, "Gwenna, Eyes of Gaea");
        let zirda = put(&mut g, 0, "Zirda, the Dawnwaker");
        let foretell = Action::Activate(hand(&mut g, 0, "Sage of the Beyond"), 0);
        let plot = Action::Activate(hand(&mut g, 0, "Outcaster Trailblazer"), 0); // {2}{G}
        let bears = hand(&mut g, 0, "Grizzly Bears");
        assert!(can(&g, foretell) && can(&g, plot), "{seats} seats: with lands");
        leave(&mut g, 0, &["Forest"]);
        assert!(
            can(&g, Action::Activate(zirda, 0)),
            "{seats} seats: a creature's ability"
        );
        assert!(can(&g, Action::Cast(bears)), "{seats} seats: a creature spell");
        assert!(!can(&g, foretell), "{seats} seats: foretell");
        assert!(!can(&g, plot), "{seats} seats: plot");
    }
}

// ---- plot is a special action ----

/// Plays on until `p` has priority in `step` of turn `turn`, seat `q`'s, with an empty stack.
fn priority_in(g: &mut Game, turn: u32, q: usize, step: Step, p: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.active, g.step) == (turn, q, step)
            && g.items.is_empty()
            && g.pending == Pending::Priority(p)
    });
}

/// CR 116.2k: "A player who has a card with plot in their hand may exile that card. This is a special
/// action. A player can take this action any time they have priority during their own turn while the
/// stack is empty. See rule 702.170, “Plot.”"
/// CR 702.170b: "Exiling a card using its plot ability is a special action, which doesn’t use the
/// stack."
#[test]
fn plotting_gives_no_response_window() {
    for seats in [2, 4] {
        for name in ["Railway Brawler", "Outcaster Trailblazer", "Lock and Load"] {
            let mut g = game_n(seats);
            put(&mut g, 0, "Rings of Brighthearth");
            put(&mut g, 1, "Runic Armasaur");
            for p in 0..seats {
                hand(&mut g, p, "Lightning Bolt"); // something to respond with
            }
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::Activate(c, 0));
            assert_eq!(zone(&g, c), Zone::Exile, "{name}, {seats} seats");
            assert!(g.items.is_empty() && g.triggered.is_empty(), "{name}: no stack");
            assert_eq!(g.pending, Pending::Priority(0), "{name}: still their priority");
            for p in 0..seats {
                assert!(!g.exile_hidden_from(p, c), "{name}: plotted face up");
            }
            assert!(!can(&g, Action::Cast(c)), "{name}: not this turn");
            next_turn(&mut g);
            tap_lands(&mut g, 0);
            assert!(can(&g, Action::Cast(c)), "{name}: free on a later turn");
        }
    }
}

/// CR 702.170a: "Any time you have priority during your main phase while the stack is empty, you may
/// exile this card from your hand and pay [cost]. It becomes a plotted card."
#[test]
fn plotting_is_for_your_own_main_phase_with_an_empty_stack() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let c = hand(&mut g, 0, "Outcaster Trailblazer");
        let plot = Action::Activate(c, 0);
        assert!(can(&g, plot), "{seats} seats: main phase");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!((g.items.len(), g.pending), (1, Pending::Priority(0)));
        assert!(!can(&g, plot), "{seats} seats: a spell on the stack");
        settle(&mut g);
        assert!(can(&g, plot), "{seats} seats: the stack is empty again");
        priority_in(&mut g, 3, 0, Step::BeginCombat, 0);
        assert!(!can(&g, plot), "{seats} seats: combat");
        priority_in(&mut g, 3, 0, Step::Main2, 0);
        assert!(can(&g, plot), "{seats} seats: the second main phase");
        priority_in(&mut g, 3, 0, Step::End, 0);
        assert!(!can(&g, plot), "{seats} seats: the end step");
        priority_in(&mut g, 4, 1, Step::Main1, 0);
        assert!(!can(&g, plot), "{seats} seats: another player's main phase");
        priority_in(&mut g, 3 + seats as u32, 0, Step::Upkeep, 0);
        assert!(!can(&g, plot), "{seats} seats: the upkeep");
    }
}
