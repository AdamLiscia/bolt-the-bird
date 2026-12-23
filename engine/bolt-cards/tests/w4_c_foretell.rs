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

// ---- the four cards ----

#[test]
fn every_lane_w4_c_foretell_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FORETELL_SCRIPTED {
        supported(name);
    }
}

/// `name` in seat 0's hand, or foretold and seat 0's next turn begun.
fn ready(g: &mut Game, name: &str, foretold: bool) -> ObjId {
    let c = hand(g, 0, name);
    if foretold {
        act(g, Action::Activate(c, 0));
        assert_eq!(zone(g, c), Zone::Exile);
        next_turn(g);
    }
    c
}

/// "If this spell was cast from exile": only then is damage to you prevented.
#[test]
fn ultimate_magic_holy_shields_you_only_from_exile() {
    for seats in [2, 4] {
        for foretold in [false, true] {
            let at = format!("{seats} seats, foretold {foretold}");
            let mut g = game_n(seats);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, 1, "Grizzly Bears");
            let holy = ready(&mut g, "Ultimate Magic: Holy", foretold);
            leave(&mut g, 0, &["Plains", "Plains", "Plains"]);
            cast_with(&mut g, holy, first);
            assert_eq!(untapped(&g, 0), 0, "{at}: {{2}}{{W}}");
            assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE), "{at}");
            assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE), "{at}");
            let land = named(&g, 0, "Island")[0];
            assert!(g.keywords(land).has(Keywords::INDESTRUCTIBLE), "{at}: permanents");
            let before = life(&g);
            for p in [0, 1] {
                untap_basics(&mut g);
                let bolt = hand(&mut g, 0, "Lightning Bolt");
                cast_with(&mut g, bolt, pick(vec![Target::Player(p)]));
            }
            let lost = [before[0] - life(&g)[0], before[1] - life(&g)[1]];
            assert_eq!(lost, [if foretold { 0 } else { 3 }, 3], "{at}");
        }
    }
}

/// From exile, one artifact or land of each opponent's, chosen by its controller; not from hand.
#[test]
fn ultimate_magic_meteor_destroys_one_permanent_of_each_opponent_only_from_exile() {
    for seats in [2, 4] {
        for foretold in [false, true] {
            let at = format!("{seats} seats, foretold {foretold}");
            let mut g = game_n(seats);
            let bears: Vec<ObjId> = (0..seats).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
            let rings: Vec<ObjId> = (0..seats).map(|p| put(&mut g, p, "Sol Ring")).collect();
            let meteor = ready(&mut g, "Ultimate Magic: Meteor", foretold);
            untap_basics(&mut g);
            let lands: Vec<usize> = (0..seats).map(|p| named(&g, p, "Forest").len()).collect();
            let mut offered = Vec::new();
            cast_with(&mut g, meteor, |g| {
                let l = g.legal_actions();
                let cards: Vec<ObjId> = l
                    .iter()
                    .filter_map(|a| if let Action::Pick(c) = a { Some(*c) } else { None })
                    .collect();
                if cards.is_empty() {
                    return l[0];
                }
                assert_eq!(g.pending, Pending::Decide(0), "seat 0 chooses");
                let q = g.obj(cards[0]).controller;
                assert!(cards.iter().all(|&c| g.obj(c).controller == q));
                assert!(cards.contains(&named(g, q, "Forest")[0]), "lands too");
                offered.push(q);
                // Seat 1 loses a land, the others their Sol Ring.
                Action::Pick(if q == 1 {
                    named(g, q, "Forest")[0]
                } else {
                    rings[q]
                })
            });
            assert!(
                bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard),
                "{at}: 7 damage each"
            );
            let asked: Vec<usize> = if foretold { (1..seats).collect() } else { vec![] };
            assert_eq!(offered, asked, "{at}");
            for q in 0..seats {
                let forests = named(&g, q, "Forest").len();
                assert_eq!(
                    lands[q] - forests,
                    usize::from(foretold && q == 1),
                    "{at}: seat {q}"
                );
                let gone = zone(&g, rings[q]) == Zone::Graveyard;
                assert_eq!(gone, foretold && q > 1, "{at}: seat {q}'s Sol Ring");
            }
        }
    }
}

/// The card is exiled face down (CR 406.3): only the Thief's controller may look at it, and cast it
/// with mana of any type; the other two go to the graveyard, not the bottom.
#[test]
fn thief_of_sanity_steals_one_of_three_and_shows_nobody() {
    for seats in [2, 4] {
        let q = seats - 1;
        let mut t = Logged::new(seats);
        let thief = put(&mut t.g, 0, "Thief of Sanity");
        let deep = top(&mut t.g, q, "Sol Ring");
        let three: Vec<ObjId> = ["Forest", "Grizzly Bears", "Lightning Bolt"]
            .iter()
            .map(|n| top(&mut t.g, q, n))
            .collect();
        let bolt = three[2];
        let mut offered: Vec<ObjId> = Vec::new();
        t.advance(|g| matches!(g.pending, Pending::DeclareAttackers(0)));
        let hit = if t.g.multi_combat {
            Action::AttackPlayer(thief, q)
        } else {
            Action::Attack(thief)
        };
        t.act(hit);
        t.act(Action::FinishAttacks);
        while t.g.step != Step::Main2 {
            let l = t.g.legal_actions();
            let a = match t.g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => {
                    offered.extend(three.iter().filter(|&&c| l.contains(&Action::Pick(c))));
                    assert!(!l.contains(&Action::Pick(deep)), "the top three only");
                    Action::Pick(bolt)
                }
            };
            t.act(a);
        }
        assert_eq!(offered, three, "{seats} seats");
        t.only_seen_by(bolt, &[0]);
        assert_eq!(t.moves(bolt), [(Zone::Library, Zone::Exile, false)]);
        assert_eq!(
            (zone(&t.g, three[0]), zone(&t.g, three[1])),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(
            *t.g.players[q].library.last().unwrap(),
            deep,
            "nothing else moved"
        );
        // On a later turn, and with white mana.
        next_turn(&mut t.g);
        leave(&mut t.g, 0, &["Plains"]);
        let before = life(&t.g)[q];
        cast_with(&mut t.g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!(life(&t.g)[q], before - 3, "{seats} seats");
        assert_eq!(t.g.obj(bolt).owner, q);
        assert_eq!(zone(&t.g, bolt), Zone::Graveyard);
    }
}

/// "You may cast that card": a land can't be played.
#[test]
fn a_land_thief_of_sanity_exiled_stays_there() {
    for seats in [2, 4] {
        let q = seats - 1;
        let mut g = game_n(seats);
        let thief = put(&mut g, 0, "Thief of Sanity");
        let land = top(&mut g, q, "Forest");
        combat(&mut g, &[(thief, q)], |g| {
            let a = Action::Pick(land);
            if can(g, a) {
                a
            } else {
                first(g)
            }
        });
        assert_eq!(zone(&g, land), Zone::Exile);
        assert!(g.exile_hidden_from(q, land), "from its owner too");
        assert!(!can(&g, Action::PlayLand(land)) && !can(&g, Action::Cast(land)));
    }
}

/// CR 702.143d: "That card’s owner may look at that card as long as it remains in exile and it may be
/// cast for any foretell cost it has after the turn it became a foretold card has ended".
#[test]
fn the_foretold_soldier_comes_back_for_its_foretell_cost() {
    for seats in [2, 4] {
        let q = seats - 1;
        let mut t = Logged::new(seats);
        top(&mut t.g, 0, "Behold the Multiverse"); // for the search's guess
        let soldier = put(&mut t.g, 0, "The Foretold Soldier");
        let before = life(&t.g)[q];
        combat(&mut t.g, &[(soldier, q)], first);
        assert_eq!(life(&t.g)[q], before - 6, "{seats} seats");
        t.only_seen_by(soldier, &[0]);
        assert!(!can(&t.g, Action::Cast(soldier)), "not this turn");
        next_turn(&mut t.g);
        assert!(t.g.exile_hidden_from(q, soldier));
        leave(&mut t.g, 0, &["Forest"]);
        assert!(!can(&t.g, Action::Cast(soldier)), "{seats} seats: {{1}}{{G}}");
        leave(&mut t.g, 0, &["Forest", "Plains"]);
        cast_with(&mut t.g, soldier, first);
        assert_eq!(zone(&t.g, soldier), Zone::Battlefield, "{seats} seats");
    }
}

/// CR 400.7: dead by the time its trigger resolves, it's another object, and stays in the graveyard.
#[test]
fn the_foretold_soldier_that_died_isnt_foretold() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let q = seats - 1;
        let soldier = put(&mut g, 0, "The Foretold Soldier"); // 6/6
        let blocker = put(&mut g, q, "Colossal Dreadmaw"); // 6/6
        attack(&mut g, &[(soldier, q)], first);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            act(&mut g, Action::PassPriority);
        }
        let block = Action::Block {
            blocker,
            attacker: soldier,
        };
        act(&mut g, block);
        act(&mut g, Action::FinishBlocks);
        drive(&mut g, Step::Main2, first);
        assert_eq!(
            (zone(&g, soldier), zone(&g, blocker)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

/// "Must be blocked if able", and "can't be blocked by more than one creature".
#[test]
fn the_foretold_soldier_must_be_blocked_by_exactly_one() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let q = seats - 1;
        let soldier = put(&mut g, 0, "The Foretold Soldier");
        let bears = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears")];
        attack(&mut g, &[(soldier, q)], first);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            act(&mut g, Action::PassPriority);
        }
        let block = |blocker| Action::Block {
            blocker,
            attacker: soldier,
        };
        assert!(!can(&g, Action::FinishBlocks), "{seats} seats: one must block");
        assert!(can(&g, block(bears[0])) && can(&g, block(bears[1])));
        act(&mut g, block(bears[0]));
        assert!(!can(&g, block(bears[1])), "{seats} seats: no second blocker");
        assert!(can(&g, Action::FinishBlocks));
        act(&mut g, Action::FinishBlocks);
        drive(&mut g, Step::Main2, first);
        assert_eq!(zone(&g, bears[0]), Zone::Graveyard);
        assert_eq!(zone(&g, soldier), Zone::Exile, "it dealt damage to a creature");
        assert!(g.exiled_face_down(soldier), "{seats} seats");
    }
}

/// Games without these cards stay as they were: no other card uses this lane's effects, and an
/// ordinary ability still uses the stack and is still seen by what watches for it.
#[test]
fn games_without_these_cards_stay_the_same() {
    let set = set("CMD").unwrap();
    let mut seen = 0;
    for d in set.defs.iter() {
        let mine = bolt_cards::scripts::W4_C_FORETELL_SCRIPTED.contains(&d.name.as_str());
        let text = format!("{d:?}");
        let uses = text.contains("LaneW4cForetell") || text.contains("rest_to_graveyard: true");
        assert_eq!(uses, mine, "{}", d.name);
        seen += usize::from(!mine);
    }
    assert!(seen > 1000, "{seen}");
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Rings of Brighthearth");
        let zirda = put(&mut g, 0, "Zirda, the Dawnwaker");
        let bear = put(&mut g, 1, "Grizzly Bears");
        zirda_ability(&mut g, zirda, bear);
        assert_eq!(
            g.items.len(),
            2,
            "{seats} seats: the ability and the Rings' trigger"
        );
    }
}
