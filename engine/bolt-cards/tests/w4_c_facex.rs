//! Push 4 core, lane facex: cards exiled face down that are played later, and spells cast as though
//! they had flash (engine/bolt-core/src/game/w4c_facex.rs). Helpers copied from
//! tests/w4_c_foretell.rs. The quoted rulings are Scryfall's.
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
#[derive(Clone)]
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

/// A four-seat game with its log; each attacker chooses whom to attack.
fn four() -> Logged {
    let mut t = Logged::new(4);
    t.g.multi_combat = true;
    t
}

impl Logged {
    /// `c` attacks seat `q`; everything is passed until `done`, answering with the first of `want`
    /// that is legal.
    fn attack_until(&mut self, c: ObjId, q: usize, want: &[Action], done: impl Fn(&Game) -> bool) {
        self.advance(|g| matches!(g.pending, Pending::DeclareAttackers(_)));
        self.act(Action::AttackPlayer(c, q));
        self.act(Action::FinishAttacks);
        let mut guard = 0;
        while !done(&self.g) {
            guard += 1;
            assert!(guard < 500, "stuck at {:?} {:?}", self.g.pending, self.g.decision);
            let l = self.g.legal_actions();
            let a = match self.g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0]),
            };
            self.act(a);
        }
    }

    /// `c` attacks seat `q`, unblocked, on to the second main phase.
    fn strike(&mut self, c: ObjId, q: usize, want: &[Action]) {
        self.attack_until(c, q, want, |g| {
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        });
    }

    /// Casts `c` and resolves it and what triggers.
    fn cast(&mut self, c: ObjId, want: &[Action]) {
        self.act(Action::Cast(c));
        self.run(want);
    }

    /// Whether the question of `c` being picked is asked in secret: only the player asked sees the
    /// choices, and the log is told to keep them.
    fn asked_in_secret(&self, p: usize) -> bool {
        self.g.pending == Pending::Decide(p)
            && self.g.mpmd.vote.is_some()
            && (0..4).all(|q| self.g.sees_legal_actions(q) == (q == p))
    }
}

/// `q` has this permanent now.
fn steal(g: &mut Game, c: ObjId, q: usize) {
    g.objects[c.0 as usize].controller = q;
    g.objects[c.0 as usize].since_turn = 0;
}

/// Passes until seat `p` has priority with nothing on the stack.
fn priority_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `c` could be cast or played now, by whoever is to act.
fn playable(g: &Game, c: ObjId) -> bool {
    can(g, Action::Cast(c)) || can(g, Action::PlayLand(c))
}

/// Every way to cast `c` now.
fn casts(g: &Game, c: ObjId) -> Vec<Action> {
    let id = format!("({c:?}");
    let ours = |a: &Action| {
        let text = format!("{a:?}");
        text.starts_with("Cast") && text.contains(&id)
    };
    g.legal_actions().into_iter().filter(ours).collect()
}

const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty";
const BOGGART: &str = "Boggart Trawler // Boggart Bog";
const KNIGHT: &str = "Rimrock Knight // Boulder Rush";

// ---- Intet, the Dreamer ----

/// "You may look at that card for as long as it remains exiled. You may play that card without paying
/// its mana cost for as long as Intet remains on the battlefield."
#[test]
fn intet_hides_a_card_only_you_see_and_you_play_it_free() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Rampaging Baloths");
    t.strike(intet, 1, &[Action::Yes]);
    assert_eq!(life(&t.g), [40, 34, 40, 40]);
    t.only_seen_by(c, &[0]);
    assert_eq!(t.moves(c), [(Zone::Library, Zone::Exile, false)]);
    // On nobody else's turn, and not by anyone else.
    for q in 1..4 {
        turn_of(&mut t.g, 3 + q as u32, q);
        assert!(!playable(&t.g, c), "seat {q}");
        t.only_seen_by(c, &[0]);
    }
    next_turn(&mut t.g);
    tap_lands(&mut t.g, 0);
    t.cast(c, &[]);
    assert_eq!((zone(&t.g, c), o(&t.g, c).controller), (Zone::Battlefield, 0));
}

/// A land is played the same way, as your land play for the turn (CR 305.2).
#[test]
fn intet_plays_a_hidden_land_as_your_land_play() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Forest");
    let other = hand(&mut t.g, 0, "Forest");
    t.strike(intet, 2, &[Action::Yes]);
    t.only_seen_by(c, &[0]);
    let mut used = t.g.clone();
    act(&mut used, Action::PlayLand(other));
    assert!(!playable(&used, c), "one land each turn");
    t.act(Action::PlayLand(c));
    assert_eq!(zone(&t.g, c), Zone::Battlefield);
    assert!(!can(&t.g, Action::PlayLand(other)));
}

/// "After Intet leaves the battlefield, if a card exiled this way is still exiled, you may still look at
/// it. You won't be able to play it, though." Nor does a new Intet bring that back.
#[test]
fn intet_leaving_ends_the_play_but_not_the_look() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Rampaging Baloths");
    t.strike(intet, 1, &[Action::Yes]);
    assert!(playable(&t.g, c));
    zap(&mut t.g, "Murder", intet, first);
    assert_eq!(zone(&t.g, intet), Zone::Graveyard);
    assert!(!playable(&t.g, c));
    t.only_seen_by(c, &[0]);
    put(&mut t.g, 0, "Intet, the Dreamer");
    next_turn(&mut t.g);
    assert!(!playable(&t.g, c));
    t.only_seen_by(c, &[0]);
}

/// Intet gone before the ability resolves: the card is exiled and seen, and never playable.
#[test]
fn intet_killed_in_response_still_hides_the_card() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Rampaging Baloths");
    t.attack_until(intet, 1, &[], |g| !g.items.is_empty());
    let murder = hand(&mut t.g, 0, "Murder");
    t.act(Action::Cast(murder));
    t.act(Action::Target(obj(intet)));
    t.run(&[Action::Yes]);
    assert_eq!((zone(&t.g, intet), zone(&t.g, c)), (Zone::Graveyard, Zone::Exile));
    t.only_seen_by(c, &[0]);
    t.advance(|g| g.step == Step::Main2);
    assert!(!playable(&t.g, c));
}

/// The permission is the player's who was given it, while Intet remains, whoever controls it.
#[test]
fn intet_stolen_leaves_the_card_with_the_first_player() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Rampaging Baloths");
    t.strike(intet, 1, &[Action::Yes]);
    steal(&mut t.g, intet, 2);
    turn_of(&mut t.g, 5, 2);
    assert!(!playable(&t.g, c));
    t.only_seen_by(c, &[0]);
    next_turn(&mut t.g);
    assert!(playable(&t.g, c));
}

/// "Effects with 'for as long as' durations that track that permanent end when that permanent phases out"
/// (CR 702.26f): then, and after it phases in.
#[test]
fn intet_phasing_out_ends_the_play_but_not_the_look() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Rampaging Baloths");
    t.strike(intet, 1, &[Action::Yes]);
    assert!(playable(&t.g, c));
    zap(&mut t.g, "Slip Out the Back", intet, first);
    assert!(t.g.phased_out_now(intet));
    assert!(!playable(&t.g, c));
    t.only_seen_by(c, &[0]);
    next_turn(&mut t.g);
    assert!(!t.g.phased_out_now(intet));
    assert!(!playable(&t.g, c));
    t.only_seen_by(c, &[0]);
}

/// Cast without paying its mana cost, a spell can't be cast for another alternative cost as well (CR
/// 118.9a): Solitude isn't evoked by exiling a white card.
#[test]
fn a_free_card_is_not_cast_by_exiling_another() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Solitude");
    let mine = hand(&mut t.g, 0, "Solitude");
    let white = hand(&mut t.g, 0, "Swords to Plowshares");
    t.strike(intet, 1, &[Action::Yes]);
    assert!(casts(&t.g, mine).contains(&Action::CastWith(mine, white)));
    assert_eq!(casts(&t.g, c), [Action::Cast(c)]);

    let mut t = four();
    let (b, c, _) = buggy(&mut t, "Solitude");
    hand(&mut t.g, 0, "Swords to Plowshares");
    crew(&mut t, b);
    t.attack_until(b, 1, &[], |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(casts(&t.g, c), [Action::Cast(c)]);
}

#[test]
fn intet_unpaid_does_nothing() {
    let mut t = four();
    let intet = put(&mut t.g, 0, "Intet, the Dreamer");
    let c = top(&mut t.g, 0, "Rampaging Baloths");
    t.strike(intet, 1, &[Action::No]);
    assert_eq!(zone(&t.g, c), Zone::Library);
}

// ---- Lobelia, Defender of Bag End ----

/// Lobelia cast by seat 0 (ready to use her ability) over these cards on the opponents' libraries.
fn lobelia(t: &mut Logged) -> (ObjId, [ObjId; 3]) {
    let cards = [
        top(&mut t.g, 1, "Rampaging Baloths"),
        top(&mut t.g, 2, "Forest"),
        top(&mut t.g, 3, "Divination"),
    ];
    let l = hand(&mut t.g, 0, "Lobelia, Defender of Bag End");
    t.cast(l, &[]);
    t.g.objects[l.0 as usize].since_turn = 0;
    (l, cards)
}

/// "You may look at these face-down exiled cards any time you wish. No other player may": not even
/// their owners. A land needs a land play, as usual.
#[test]
fn lobelia_hides_each_opponents_top_card_and_plays_one_free() {
    let mut t = four();
    let (l, cards) = lobelia(&mut t);
    for c in cards {
        t.only_seen_by(c, &[0]);
        assert_eq!(t.moves(c), [(Zone::Library, Zone::Exile, false)]);
        assert!(!playable(&t.g, c), "not before the ability");
    }
    let ring = put(&mut t.g, 0, "Sol Ring");
    tap_lands(&mut t.g, 0);
    t.act(Action::ActivateWith(l, 0, ring));
    t.run(&[]);
    assert_eq!(zone(&t.g, ring), Zone::Graveyard);
    assert!(cards.iter().all(|&c| playable(&t.g, c)), "the land too");
    t.act(Action::PlayLand(cards[1]));
    let land = o(&t.g, cards[1]);
    assert_eq!(
        (land.zone, land.controller, land.owner),
        (Zone::Battlefield, 0, 2)
    );
    assert!(!playable(&t.g, cards[0]) && !playable(&t.g, cards[2]), "one card");
    t.only_seen_by(cards[0], &[0]);
}

/// "Until end of turn": a card not played needs the ability again.
#[test]
fn lobelias_permission_ends_with_the_turn() {
    let mut t = four();
    let (l, [c, ..]) = lobelia(&mut t);
    let rings = [put(&mut t.g, 0, "Sol Ring"), put(&mut t.g, 0, "Sol Ring")];
    t.act(Action::ActivateWith(l, 0, rings[0]));
    t.run(&[]);
    assert!(playable(&t.g, c));
    next_turn(&mut t.g);
    tap_lands(&mut t.g, 0);
    assert!(!playable(&t.g, c));
    t.only_seen_by(c, &[0]);
    t.act(Action::ActivateWith(l, 0, rings[1]));
    t.run(&[]);
    t.cast(c, &[]);
    assert_eq!((zone(&t.g, c), o(&t.g, c).controller), (Zone::Battlefield, 0));
}

/// "No other player may look at the face-down cards you exiled with Lobelia, even if another player takes
/// control of it." They may play one all the same, so it's chosen at random (CR 406.4): that card is the
/// only one they come to see.
#[test]
fn lobelias_new_controller_may_play_but_not_look() {
    let mut t = four();
    let (l, cards) = lobelia(&mut t);
    steal(&mut t.g, l, 2);
    let ring = put(&mut t.g, 2, "Sol Ring");
    turn_of(&mut t.g, 5, 2);
    for c in cards {
        t.only_seen_by(c, &[0]);
    }
    // Which one it is changes with the game's random numbers (each search's copy has its own).
    let mut chosen = Vec::new();
    for seed in 0..60 {
        let mut h = t.g.clone();
        h.determinize(2, seed);
        act(&mut h, Action::ActivateWith(l, 0, ring));
        settle(&mut h);
        let may: Vec<ObjId> = cards
            .into_iter()
            .filter(|&c| o(&h, c).playable.is_some())
            .collect();
        assert_eq!(may.len(), 1);
        if !chosen.contains(&may[0]) {
            chosen.push(may[0]);
        }
    }
    assert_eq!(chosen.len(), 3);

    t.act(Action::ActivateWith(l, 0, ring));
    t.run(&[]);
    let open: Vec<ObjId> = cards.into_iter().filter(|&c| playable(&t.g, c)).collect();
    assert_eq!(open.len(), 1);
    for c in cards {
        let lookers: &[usize] = if c == open[0] { &[0, 2] } else { &[0] };
        t.only_seen_by(c, lookers);
        assert_eq!(t.moves(c), [(Zone::Library, Zone::Exile, false)]);
        if c != open[0] {
            assert!(casts(&t.g, c).is_empty() && !can(&t.g, Action::PlayLand(c)));
        }
    }
    turn_of(&mut t.g, 6, 3);
    for c in cards {
        t.only_seen_by(c, &[0]);
        assert!(!playable(&t.g, c));
    }
}

/// "You can't play cards exiled by the original Lobelia ... with the second ability of the new Lobelia."
#[test]
fn a_new_lobelia_does_not_play_the_old_ones_cards() {
    let mut t = four();
    let (l, [old, ..]) = lobelia(&mut t);
    zap(&mut t.g, "Murder", l, first);
    next_turn(&mut t.g);
    let (l, [new, ..]) = lobelia(&mut t);
    let ring = put(&mut t.g, 0, "Sol Ring");
    t.act(Action::ActivateWith(l, 0, ring));
    t.run(&[]);
    assert!(playable(&t.g, new) && !playable(&t.g, old));
    t.only_seen_by(old, &[0]);
}

#[test]
fn lobelia_drains_each_opponent() {
    let mut t = four();
    let (l, _) = lobelia(&mut t);
    let ring = put(&mut t.g, 0, "Sol Ring");
    t.act(Action::ActivateWith(l, 1, ring));
    t.run(&[]);
    assert_eq!(life(&t.g), [42, 38, 38, 38]);
}

// ---- Smuggler's Buggy ----

/// The Buggy cast by seat 0, hiding `hide` from among it and three others.
fn buggy(t: &mut Logged, hide: &str) -> (ObjId, ObjId, [ObjId; 3]) {
    let c = top(&mut t.g, 0, hide);
    let rest = ["Llanowar Elves", "Divination", "Murder"].map(|name| top(&mut t.g, 0, name));
    let b = hand(&mut t.g, 0, "Smuggler's Buggy");
    t.act(Action::Cast(b));
    while !matches!(t.g.pending, Pending::Decide(_)) {
        t.act(Action::PassPriority);
    }
    assert!(t.asked_in_secret(0));
    assert_eq!(t.g.legal_actions().len(), 4);
    t.act(Action::Pick(c));
    t.run(&[]);
    assert!(t.g.mpmd.vote.is_none());
    t.g.objects[b.0 as usize].since_turn = 0;
    (b, c, rest)
}

/// Seat 0's Buggy is crewed by a new creature, and seat 0 has no mana.
fn crew(t: &mut Logged, b: ObjId) {
    let bears = put(&mut t.g, 0, "Grizzly Bears");
    t.act(Action::ActivateWith(b, 0, bears));
    t.run(&[]);
    tap_lands(&mut t.g, 0);
}

/// Seat 0's Buggy, crewed by a new creature, attacks seat 1.
fn ride(t: &mut Logged, b: ObjId, want: &[Action]) {
    crew(t, b);
    t.strike(b, 1, want);
    assert_eq!(t.g.players[1].life, 35);
}

/// Hideaway 4 (CR 702.75a), then "you may cast the exiled card without paying its mana cost. If you
/// do, return this Vehicle to its owner's hand."
#[test]
fn the_buggy_hides_a_card_casts_it_and_goes_home() {
    let mut t = four();
    let (b, c, rest) = buggy(&mut t, "Rampaging Baloths");
    t.only_seen_by(c, &[0]);
    assert_eq!(t.moves(c), [(Zone::Library, Zone::Exile, false)]);
    assert!(
        rest.iter().all(|x| t.g.players[0].library[..3].contains(x)),
        "on the bottom"
    );
    assert!(!playable(&t.g, c));
    ride(&mut t, b, &[Action::Cast(c)]);
    assert_eq!((zone(&t.g, c), zone(&t.g, b)), (Zone::Battlefield, Zone::Hand));
}

/// Declined, it stays, and so does the card; the next hit offers it again.
#[test]
fn the_buggy_stays_if_the_card_is_not_cast() {
    let mut t = four();
    let (b, c, _) = buggy(&mut t, "Rampaging Baloths");
    ride(&mut t, b, &[Action::PassPriority]);
    assert_eq!((zone(&t.g, c), zone(&t.g, b)), (Zone::Exile, Zone::Battlefield));
    t.only_seen_by(c, &[0]);
    assert!(!playable(&t.g, c), "only as the ability resolves");
}

/// A land can't be cast: no window opens for it, and it stays hidden. The spell half of a
/// land (Midgar's Reactor Raid) can.
#[test]
fn the_buggy_never_offers_a_hidden_land() {
    let mut t = four();
    let (b, c, _) = buggy(&mut t, "Forest");
    crew(&mut t, b);
    let asked = std::cell::Cell::new(false);
    t.attack_until(b, 1, &[], |g| {
        asked.set(asked.get() || matches!(g.pending, Pending::FreeCast(_)));
        g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert!(!asked.get());
    assert_eq!(t.g.players[1].life, 35);
    assert_eq!((zone(&t.g, c), zone(&t.g, b)), (Zone::Exile, Zone::Battlefield));
    t.only_seen_by(c, &[0]);

    let mut t = four();
    put(&mut t.g, 1, "Grizzly Bears");
    let (b, c, _) = buggy(&mut t, "Midgar, City of Mako // Reactor Raid");
    crew(&mut t, b);
    t.attack_until(b, 1, &[], |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(casts(&t.g, c), [Action::CastOmen(c)]);
    assert!(!can(&t.g, Action::PlayLand(c)));
}

/// "If that ability performs any actions on 'the' card, it performs that action on each exiled card" (CR
/// 607.3): with Panharmonicon two cards are hidden, and either or both may be cast.
#[test]
fn the_buggy_casts_each_card_it_hides() {
    let mut t = four();
    put(&mut t.g, 0, "Panharmonicon");
    let mut hidden = Vec::new();
    for name in ["Divination", "Rampaging Baloths"] {
        hidden.push(top(&mut t.g, 0, name));
        for other in ["Llanowar Elves", "Forest", "Murder"] {
            top(&mut t.g, 0, other);
        }
    }
    let (sorcery, beast) = (hidden[0], hidden[1]);
    let b = hand(&mut t.g, 0, "Smuggler's Buggy");
    t.cast(b, &[Action::Pick(beast), Action::Pick(sorcery)]);
    t.g.objects[b.0 as usize].since_turn = 0;
    for c in [sorcery, beast] {
        t.only_seen_by(c, &[0]);
    }
    let mut one = t.clone();
    ride(&mut one, b, &[Action::Cast(beast), Action::PassPriority]);
    assert_eq!(
        [beast, sorcery, b].map(|c| zone(&one.g, c)),
        [Zone::Battlefield, Zone::Exile, Zone::Hand]
    );
    one.only_seen_by(sorcery, &[0]);
    ride(&mut t, b, &[Action::Cast(beast), Action::Cast(sorcery)]);
    assert_eq!(
        [beast, sorcery, b].map(|c| zone(&t.g, c)),
        [Zone::Battlefield, Zone::Graveyard, Zone::Hand]
    );
}

/// "Any player who has controlled a permanent with a hideaway ability since a card was exiled with it may
/// look at that card": each new controller from then on, the old ones too, even after it's gone.
#[test]
fn each_controller_of_the_buggy_may_go_on_looking() {
    let mut t = four();
    let (b, c, _) = buggy(&mut t, "Rampaging Baloths");
    steal(&mut t.g, b, 2);
    turn_of(&mut t.g, 5, 2);
    t.only_seen_by(c, &[0, 2]);
    steal(&mut t.g, b, 3);
    turn_of(&mut t.g, 6, 3);
    t.only_seen_by(c, &[0, 2, 3]);
    next_turn(&mut t.g);
    t.g.objects[b.0 as usize].tapped = false;
    let naturalize = hand(&mut t.g, 0, "Naturalize");
    act(&mut t.g, Action::Cast(naturalize));
    act(&mut t.g, Action::Target(obj(b)));
    settle(&mut t.g);
    assert_eq!(zone(&t.g, b), Zone::Graveyard);
    t.only_seen_by(c, &[0, 2, 3]);
}

// ---- Progenitor's Icon ----

fn icon(g: &mut Game) -> ObjId {
    let c = put(g, 0, "Progenitor's Icon");
    g.objects[c.0 as usize].chosen_type = Some("Bear".into());
    c
}

/// "The next spell of the chosen type you cast this turn can be cast as though it had flash."
#[test]
fn the_icon_gives_the_next_spell_of_the_type_flash() {
    let mut g = multi(4);
    let icon = icon(&mut g);
    let bears = [hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Grizzly Bears")];
    let elves = hand(&mut g, 0, "Llanowar Elves");
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    assert!(!playable(&g, bears[0]));
    activate(&mut g, icon, 0, first);
    priority_to(&mut g, 0);
    assert_eq!((g.turn, g.active), (4, 1));
    assert!(playable(&g, bears[0]) && !playable(&g, elves));
    act(&mut g, Action::Cast(bears[0]));
    settle(&mut g);
    priority_to(&mut g, 0);
    assert_eq!(zone(&g, bears[0]), Zone::Battlefield);
    assert!(!playable(&g, bears[1]), "only the next one");
}

/// The next spell is the next one cast, whenever that is; another type's doesn't count; and it's for
/// this turn, for you.
#[test]
fn the_icon_waits_for_that_type_this_turn_only() {
    let mut g = multi(4);
    let icon = icon(&mut g);
    let bears = [hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Grizzly Bears")];
    let elves = hand(&mut g, 0, "Llanowar Elves");
    activate(&mut g, icon, 0, first);
    let mut unused = g.clone();
    turn_of(&mut unused, 4, 1);
    priority_to(&mut unused, 0);
    assert!(!playable(&unused, bears[0]), "this turn");
    cast_with(&mut g, elves, first);
    let mut other = g.clone();
    let theirs = hand(&mut other, 1, "Grizzly Bears");
    drive(&mut other, Step::End, first);
    assert!(playable(&other, bears[0]), "the Elf wasn't it");
    priority_to(&mut other, 1);
    assert!(!playable(&other, theirs));
    cast_with(&mut g, bears[0], first);
    drive(&mut g, Step::End, first);
    assert!(
        !playable(&g, bears[1]),
        "used up by a Bear cast in the main phase"
    );
}

/// The Adventure half of a Knight card isn't a Knight spell: the next Knight still has flash.
#[test]
fn an_adventure_is_not_the_icons_next_spell() {
    let mut g = multi(4);
    let icon = icon(&mut g);
    g.objects[icon.0 as usize].chosen_type = Some("Knight".into());
    let bears = put(&mut g, 0, "Grizzly Bears");
    let knights = [hand(&mut g, 0, KNIGHT), hand(&mut g, 0, KNIGHT)];
    activate(&mut g, icon, 0, first);
    act(&mut g, Action::CastOmen(knights[0]));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(zone(&g, knights[0]), Zone::Exile);
    drive(&mut g, Step::End, first);
    assert!(can(&g, Action::Cast(knights[1])));
}

/// "Only its characteristics as modified by the bestow ability are evaluated to determine if it can be
/// cast" (CR 702.103d): bestowed, Nighthowler is an Aura and no creature spell, so it has no flash.
#[test]
fn flash_for_a_creature_spell_is_not_for_bestow() {
    for with_icon in [false, true] {
        let mut g = multi(4);
        put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Nighthowler");
        if with_icon {
            let icon = icon(&mut g);
            g.objects[icon.0 as usize].chosen_type = Some("Horror".into());
            activate(&mut g, icon, 0, first);
        } else {
            vivien(&mut g);
        }
        assert!(can(&g, Action::Cast(c)) && can(&g, Action::CastAlternative(c)));
        drive(&mut g, Step::End, first);
        assert_eq!(casts(&g, c), [Action::Cast(c)], "icon: {with_icon}");
    }
}

/// "If Progenitor's Icon is somehow on the battlefield without a chosen type, its last ability won't do
/// anything."
#[test]
fn an_icon_without_a_type_does_nothing() {
    let mut g = multi(4);
    let icon = put(&mut g, 0, "Progenitor's Icon");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    activate(&mut g, icon, 0, first);
    drive(&mut g, Step::End, first);
    assert!(!playable(&g, bears));
}

// ---- Kheru Mind-Eater ----

/// "That player exiles a card from their hand face down": their choice, made in secret, and only
/// Kheru's controller may look at it. "You must pay the costs to cast the exiled cards."
#[test]
fn kheru_takes_a_card_the_player_chooses_and_only_you_see_it() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    let c = hand(&mut t.g, 1, "Rampaging Baloths");
    hand(&mut t.g, 1, "Divination");
    t.attack_until(kheru, 1, &[], |g| matches!(g.pending, Pending::Decide(_)));
    assert!(t.asked_in_secret(1));
    assert_eq!(t.g.legal_actions().len(), 2);
    t.act(Action::Pick(c));
    assert!(t.g.mpmd.vote.is_none());
    t.advance(|g| g.step == Step::Main2 && g.pending == Pending::Priority(0));
    t.only_seen_by(c, &[0]);
    assert_eq!(t.moves(c), [(Zone::Hand, Zone::Exile, false)]);
    let mut poor = t.g.clone();
    tap_lands(&mut poor, 0);
    assert!(!playable(&poor, c), "it costs mana");
    t.cast(c, &[]);
    let o = o(&t.g, c);
    assert_eq!((o.zone, o.controller, o.owner), (Zone::Battlefield, 0, 1));
}

/// "You may play land cards exiled with Kheru Mind-Eater only if you have an available land play this
/// turn." The only card in a hand is no choice.
#[test]
fn kheru_plays_lands_with_a_land_play() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    let c = hand(&mut t.g, 2, "Forest");
    let mine = hand(&mut t.g, 0, "Forest");
    t.strike(kheru, 2, &[]);
    t.only_seen_by(c, &[0]);
    let mut used = t.g.clone();
    act(&mut used, Action::PlayLand(mine));
    assert!(!playable(&used, c));
    t.act(Action::PlayLand(c));
    assert_eq!((zone(&t.g, c), o(&t.g, c).controller), (Zone::Battlefield, 0));
}

/// A modal double-faced card's land back too: whoever plays a land controls it (CR 110.2a, 305.1).
#[test]
fn kheru_plays_the_land_on_the_back_under_your_control() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    let c = hand(&mut t.g, 1, BOGGART);
    t.strike(kheru, 1, &[]);
    t.only_seen_by(c, &[0]);
    t.act(Action::PlayLand(c));
    t.run(&[]);
    let land = o(&t.g, c);
    assert_eq!(
        (land.zone, land.controller, land.owner),
        (Zone::Battlefield, 0, 1)
    );
    assert!(t.g.types_of(c).land && !t.g.types_of(c).creature);
}

/// The other half or face of a card is among what may be cast, for its own cost.
#[test]
fn kheru_offers_other_halves_and_faces() {
    for (name, other) in [("Bonecrusher Giant // Stomp", None), (BIRGI, Some(1))] {
        let mut t = four();
        let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
        let c = hand(&mut t.g, 1, name);
        t.strike(kheru, 1, &[]);
        let other = other.map_or(Action::CastOmen(c), |n| Action::CastModal(c, n));
        assert!(can(&t.g, Action::Cast(c)) && can(&t.g, other), "{name}");
        tap_lands(&mut t.g, 0);
        assert!(casts(&t.g, c).is_empty(), "{name}: it costs mana");
    }
}

/// CR 800.4a: the player asked in secret leaves, and nothing waits for them any more.
#[test]
fn a_player_who_concedes_leaves_no_secret_choice_open() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    hand(&mut t.g, 1, "Rampaging Baloths");
    hand(&mut t.g, 1, "Divination");
    t.attack_until(kheru, 1, &[], |g| matches!(g.pending, Pending::Decide(_)));
    assert!(t.asked_in_secret(1));
    t.g.concede(1);
    assert!(t.g.mpmd.vote.is_none());
    turn_of(&mut t.g, 4, 2);

    let mut t = four();
    let v = vivien(&mut t.g);
    t.act(Action::Loyalty(v, 1));
    while !matches!(t.g.pending, Pending::Decide(_)) {
        t.act(Action::PassPriority);
    }
    assert!(t.asked_in_secret(0));
    t.g.concede(0);
    assert!(t.g.mpmd.vote.is_none());
}

/// "If one has an alternative cost, you may cast it for that cost instead."
#[test]
fn kheru_allows_alternative_costs() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    let c = hand(&mut t.g, 1, "Mulldrifter");
    t.strike(kheru, 1, &[]);
    assert!(can(&t.g, Action::Cast(c)) && can(&t.g, Action::CastAlternative(c)));
}

/// "If another player gains control of Kheru Mind-Eater, that player can see all of the exiled cards and
/// may play them. Once a player looks at a face-down exiled card, that player may look at that card any
/// time later in the game." "If Kheru Mind-Eater leaves the battlefield, the exiled cards are lost
/// forever."
#[test]
fn kherus_new_controller_sees_and_plays_the_cards_until_it_is_gone() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    let c = hand(&mut t.g, 1, "Rampaging Baloths");
    t.strike(kheru, 1, &[]);
    steal(&mut t.g, kheru, 2);
    turn_of(&mut t.g, 5, 2);
    t.only_seen_by(c, &[0, 2]);
    assert!(playable(&t.g, c));
    next_turn(&mut t.g);
    assert!(!playable(&t.g, c), "not the old controller");
    t.only_seen_by(c, &[0, 2]);
    zap(&mut t.g, "Murder", kheru, first);
    put(&mut t.g, 2, "Kheru Mind-Eater");
    turn_of(&mut t.g, 9, 2);
    assert!(!playable(&t.g, c), "lost forever");
    t.only_seen_by(c, &[0, 2]);
}

#[test]
fn kheru_finds_nothing_in_an_empty_hand() {
    let mut t = four();
    let kheru = put(&mut t.g, 0, "Kheru Mind-Eater");
    let exile = t.g.exile.len();
    t.strike(kheru, 3, &[]);
    assert_eq!(t.g.players[3].life, 39);
    assert_eq!(t.g.exile.len(), exile);
}

// ---- Vivien, Champion of the Wilds ----

fn vivien(g: &mut Game) -> ObjId {
    let v = put(g, 0, "Vivien, Champion of the Wilds");
    g.objects[v.0 as usize].loyalty = 4;
    v
}

/// Seat 0's Vivien exiles `pick` from among it and two others; those two.
fn vivien_exiles(t: &mut Logged, v: ObjId, pick: &str) -> (ObjId, [ObjId; 2]) {
    let c = top(&mut t.g, 0, pick);
    let rest = ["Divination", "Murder"].map(|name| top(&mut t.g, 0, name));
    t.act(Action::Loyalty(v, 1));
    while !matches!(t.g.pending, Pending::Decide(_)) {
        t.act(Action::PassPriority);
    }
    assert!(t.asked_in_secret(0));
    assert_eq!(t.g.legal_actions().len(), 3);
    t.run(&[Action::Pick(c)]);
    (c, rest)
}

/// The exiled creature card is only its controller's to see and cast, for its cost, at creature
/// timing: "if Vivien leaves the battlefield, you can't cast the creature spell as though it had flash".
#[test]
fn vivien_exiles_a_creature_you_may_cast_with_flash_while_she_is_there() {
    let mut t = four();
    let v = vivien(&mut t.g);
    let (c, rest) = vivien_exiles(&mut t, v, "Rampaging Baloths");
    assert_eq!(o(&t.g, v).loyalty, 2);
    t.only_seen_by(c, &[0]);
    assert_eq!(t.moves(c), [(Zone::Library, Zone::Exile, false)]);
    assert!(
        rest.iter().all(|x| t.g.players[0].library[..2].contains(x)),
        "on the bottom"
    );
    assert!(playable(&t.g, c));
    let (bears, sorcery) = (
        hand(&mut t.g, 0, "Grizzly Bears"),
        hand(&mut t.g, 0, "Divination"),
    );
    turn_of(&mut t.g, 4, 1);
    let theirs = hand(&mut t.g, 2, "Grizzly Bears");
    priority_to(&mut t.g, 2);
    assert!(!playable(&t.g, theirs), "only you");
    priority_to(&mut t.g, 0);
    assert!(playable(&t.g, c) && playable(&t.g, bears) && !playable(&t.g, sorcery));
    let mut gone = t.g.clone();
    gone.objects[v.0 as usize].loyalty = 0;
    turn_of(&mut gone, 5, 2);
    assert_eq!(zone(&gone, v), Zone::Graveyard);
    priority_to(&mut gone, 0);
    assert!(!playable(&gone, c) && !playable(&gone, bears));
    next_turn(&mut gone);
    assert!(playable(&gone, c), "still castable at sorcery speed");
    let mut poor = t.g.clone();
    tap_lands(&mut poor, 0);
    assert!(!playable(&poor, c));
    act(&mut t.g, Action::Cast(c));
    settle(&mut t.g);
    assert_eq!((zone(&t.g, c), o(&t.g, c).controller), (Zone::Battlefield, 0));
}

/// "You must exile one of the three cards, even if none of them are creature cards. You may look at the
/// exiled card at any time, even if it's not a creature card."
#[test]
fn vivien_exiles_other_cards_you_may_only_look_at() {
    for name in ["Forest", "Elvish Visionary", "Shock"] {
        let mut t = four();
        let v = vivien(&mut t.g);
        let (c, _) = vivien_exiles(&mut t, v, name);
        t.only_seen_by(c, &[0]);
        assert_eq!(playable(&t.g, c), name == "Elvish Visionary", "{name}");
        steal(&mut t.g, v, 2);
        turn_of(&mut t.g, 5, 2);
        t.only_seen_by(c, &[0]);
        assert!(!playable(&t.g, c));
    }
}

/// Only as a creature spell: not its Adventure.
#[test]
fn viviens_giant_does_not_go_on_an_adventure() {
    let mut t = four();
    let v = vivien(&mut t.g);
    let (c, _) = vivien_exiles(&mut t, v, "Bonecrusher Giant // Stomp");
    assert_eq!(casts(&t.g, c), [Action::Cast(c)]);
}

/// Nobody else learns whether the card is a creature (CR 406.3): in an opponent's search it's castable
/// if the card guessed is one, whatever it really is.
#[test]
fn a_search_does_not_learn_what_vivien_exiled() {
    for name in ["Rampaging Baloths", "Shock", "Forest"] {
        let mut t = four();
        let v = vivien(&mut t.g);
        for _ in 0..30 {
            top(&mut t.g, 0, "Grizzly Bears");
            top(&mut t.g, 0, "Divination");
        }
        let (c, _) = vivien_exiles(&mut t, v, name);
        for viewer in 1..4 {
            let (mut creatures, mut others) = (0, 0);
            for seed in 0..60 {
                let mut h = t.g.clone();
                h.determinize(viewer, seed);
                let creature = h.def_of(c).types.creature;
                *(if creature { &mut creatures } else { &mut others }) += 1;
                assert_eq!(playable(&h, c), creature, "{name} as {}", h.def_of(c).name);
            }
            assert!(creatures > 0 && others > 0, "{name}: {creatures}, {others}");
        }
    }
}

/// "+1: Until your next turn, up to one target creature gains reach and vigilance."
#[test]
fn viviens_plus_lasts_until_your_next_turn() {
    let mut g = multi(4);
    let v = vivien(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let has = |g: &Game| {
        let k = g.keywords(bears);
        assert_eq!(k.has(Keywords::REACH), k.has(Keywords::VIGILANCE));
        k.has(Keywords::REACH)
    };
    let mut none = g.clone();
    act(&mut none, Action::Loyalty(v, 0));
    run(&mut none, no_or_first);
    assert!(!has(&none));
    assert_eq!(o(&none, v).loyalty, 5);
    act(&mut g, Action::Loyalty(v, 0));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    for q in 1..4 {
        assert!(has(&g));
        turn_of(&mut g, 3 + q as u32, q);
    }
    assert!(has(&g));
    next_turn(&mut g);
    assert!(!has(&g));
}

// ---- Ethereal Valkyrie ----

/// Seat 0's Valkyrie attacks seat 1 and `name` is exiled from hand.
fn valkyrie(t: &mut Logged, name: &str) -> (ObjId, ObjId) {
    let v = put(&mut t.g, 0, "Ethereal Valkyrie");
    let c = hand(&mut t.g, 0, name);
    t.attack_until(v, 1, &[], |g| matches!(g.pending, Pending::Decide(_)));
    assert!(t.asked_in_secret(0));
    assert_eq!(t.g.legal_actions().len(), 2, "that card or the one just drawn");
    t.act(Action::Pick(c));
    t.advance(|g| g.step == Step::Main2 && g.pending == Pending::Priority(0));
    assert_eq!(t.g.players[0].hand.len(), 1);
    (v, c)
}

/// "Because the card in exile becomes foretold, you can look at it in exile"; "on a later turn, you may
/// cast it for its foretell cost, even if this creature has left the battlefield". Only generic mana is
/// reduced: {4}{G}{G} becomes {2}{G}{G}.
#[test]
fn the_valkyrie_foretells_a_card_for_two_less() {
    let mut t = four();
    let (v, c) = valkyrie(&mut t, "Rampaging Baloths");
    t.only_seen_by(c, &[0]);
    assert_eq!(t.moves(c), [(Zone::Hand, Zone::Exile, false)]);
    assert!(!playable(&t.g, c), "a later turn");
    zap(&mut t.g, "Murder", v, first);
    turn_of(&mut t.g, 4, 1);
    priority_to(&mut t.g, 0);
    assert!(!playable(&t.g, c), "a creature spell, at its usual timing");
    t.only_seen_by(c, &[0]);
    next_turn(&mut t.g);
    leave(&mut t.g, 0, &["Forest", "Forest", "Plains"]);
    assert!(!playable(&t.g, c));
    leave(&mut t.g, 0, &["Forest", "Island", "Plains", "Plains"]);
    assert!(!playable(&t.g, c), "both {{G}} stay");
    leave(&mut t.g, 0, &["Forest", "Forest", "Plains", "Plains"]);
    act(&mut t.g, Action::Cast(c));
    settle(&mut t.g);
    assert_eq!(zone(&t.g, c), Zone::Battlefield);
    assert_eq!(untapped(&t.g, 0), 0);
}

/// "If you foretell an instant card, you can cast it as soon as the next player's turn." It triggers as
/// it enters too.
#[test]
fn the_entering_valkyrie_foretells_an_instant() {
    let mut t = four();
    let c = hand(&mut t.g, 0, "Murder");
    let v = hand(&mut t.g, 0, "Ethereal Valkyrie");
    t.cast(v, &[Action::Pick(c)]);
    t.only_seen_by(c, &[0]);
    assert!(!playable(&t.g, c));
    turn_of(&mut t.g, 4, 1);
    priority_to(&mut t.g, 0);
    leave(&mut t.g, 0, &["Swamp", "Swamp"]);
    assert!(playable(&t.g, c), "{{1}}{{B}}{{B}} less {{2}}");
    leave(&mut t.g, 0, &["Swamp", "Plains"]);
    assert!(!playable(&t.g, c));
}

/// A land becomes foretold too: seen by you alone, never played. "You can't choose to cast it for any
/// other alternative costs": no evoke.
#[test]
fn the_valkyries_card_is_not_played_or_cast_another_way() {
    let mut t = four();
    let (_, land) = valkyrie(&mut t, "Forest");
    t.only_seen_by(land, &[0]);
    next_turn(&mut t.g);
    assert!(!playable(&t.g, land));
    t.only_seen_by(land, &[0]);
    let mut t = four();
    let (_, c) = valkyrie(&mut t, "Mulldrifter");
    next_turn(&mut t.g);
    assert_eq!(casts(&t.g, c), [Action::Cast(c)]);
    // Nor by exiling a white card (Solitude); an additional cost is still paid (Village Rites).
    let mut t = four();
    let (_, c) = valkyrie(&mut t, "Solitude");
    let mine = hand(&mut t.g, 0, "Solitude");
    let white = hand(&mut t.g, 0, "Swords to Plowshares");
    turn_of(&mut t.g, 4, 1);
    priority_to(&mut t.g, 0);
    assert!(casts(&t.g, mine).contains(&Action::CastWith(mine, white)));
    assert_eq!(casts(&t.g, c), [Action::Cast(c)]);
    let mut t = four();
    let (v, c) = valkyrie(&mut t, "Village Rites");
    turn_of(&mut t.g, 4, 1);
    priority_to(&mut t.g, 0);
    assert_eq!(casts(&t.g, c), [Action::CastWith(c, v)]);
}

/// "If you foretell a modal double-faced card, the foretell cost will be based on the mana cost of the
/// face you cast from exile." "... whose front face is a nonland face but whose back face is a land face,
/// you can't play that card as a land."
#[test]
fn a_foretold_double_faced_card_costs_its_face_less_two() {
    let mut t = four();
    let (_, c) = valkyrie(&mut t, BIRGI); // {2}{R} and {4}{R}
    assert!(casts(&t.g, c).is_empty(), "a later turn");
    next_turn(&mut t.g);
    leave(&mut t.g, 0, &["Mountain"]);
    assert_eq!(casts(&t.g, c), [Action::Cast(c)]);
    leave(&mut t.g, 0, &["Mountain", "Plains", "Plains"]);
    assert!(can(&t.g, Action::CastModal(c, 1)));
    act(&mut t.g, Action::CastModal(c, 1));
    settle(&mut t.g);
    assert_eq!(zone(&t.g, c), Zone::Battlefield);
    assert!(t.g.types_of(c).artifact && !t.g.types_of(c).creature);
    assert_eq!(untapped(&t.g, 0), 0);

    let mut t = four();
    let (_, c) = valkyrie(&mut t, BOGGART);
    next_turn(&mut t.g);
    assert!(can(&t.g, Action::Cast(c)) && !can(&t.g, Action::PlayLand(c)));
}

/// A split card: {2} less for the half that's cast. Fire {1}{R}, Ice {1}{U}.
#[test]
fn a_foretold_split_card_costs_its_half_less_two() {
    let mut t = four();
    let (v, c) = valkyrie(&mut t, "Fire // Ice");
    assert!(casts(&t.g, c).is_empty(), "a later turn");
    turn_of(&mut t.g, 4, 1);
    priority_to(&mut t.g, 0);
    leave(&mut t.g, 0, &["Plains"]);
    assert!(casts(&t.g, c).is_empty());
    leave(&mut t.g, 0, &["Mountain"]);
    assert!(!casts(&t.g, c).is_empty() && !can(&t.g, Action::CastOmen(c)));
    leave(&mut t.g, 0, &["Island"]);
    assert_eq!(casts(&t.g, c), [Action::CastOmen(c)]);
    act(&mut t.g, Action::CastOmen(c));
    act(&mut t.g, Action::Target(obj(v)));
    settle(&mut t.g);
    assert_eq!((zone(&t.g, c), untapped(&t.g, 0)), (Zone::Graveyard, 0));
}

/// An Adventure too: {2} less than its own cost, once. Realm-Cloaked Giant {5}{W}{W}, Cast Off {3}{W}{W}.
#[test]
fn a_foretold_adventure_costs_its_own_cost_less_two() {
    let mut t = four();
    let (_, c) = valkyrie(&mut t, "Realm-Cloaked Giant // Cast Off");
    assert!(casts(&t.g, c).is_empty(), "a later turn");
    next_turn(&mut t.g);
    leave(&mut t.g, 0, &["Plains", "Plains"]);
    assert!(casts(&t.g, c).is_empty());
    leave(&mut t.g, 0, &["Plains", "Plains", "Island", "Island", "Island"]);
    assert!(can(&t.g, Action::Cast(c)));
    leave(&mut t.g, 0, &["Plains", "Plains", "Island"]);
    assert_eq!(casts(&t.g, c), [Action::CastOmen(c)]);
    act(&mut t.g, Action::CastOmen(c));
    settle(&mut t.g);
    assert_eq!((zone(&t.g, c), untapped(&t.g, 0)), (Zone::Exile, 0));
    assert!(!t.g.exiled_face_down(c), "on an adventure");
}

/// "If the card you exile has foretell, it will have two foretell costs, the one printed on it and the
/// one given to it by Ethereal Valkyrie. You may cast that card for either."
#[test]
fn a_card_with_foretell_has_two_foretell_costs() {
    let mut t = four();
    let (_, c) = valkyrie(&mut t, "Saw It Coming"); // {1}{U}{U}, foretell {1}{U}
    turn_of(&mut t.g, 4, 1);
    let spell = hand(&mut t.g, 1, "Divination");
    act(&mut t.g, Action::Cast(spell));
    while t.g.pending != Pending::Priority(0) {
        act(&mut t.g, Action::PassPriority);
    }
    leave(&mut t.g, 0, &["Island", "Plains"]);
    assert!(can(&t.g, Action::Cast(c)) && !can(&t.g, Action::CastAlternative(c)));
    leave(&mut t.g, 0, &["Island", "Island"]);
    assert!(can(&t.g, Action::Cast(c)) && can(&t.g, Action::CastAlternative(c)));
    act(&mut t.g, Action::CastAlternative(c));
    act(&mut t.g, Action::Target(obj(spell)));
    let hand = t.g.players[1].hand.len();
    settle(&mut t.g);
    assert_eq!(
        (zone(&t.g, c), zone(&t.g, spell)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(t.g.players[1].hand.len(), hand, "countered");
    assert_eq!(untapped(&t.g, 0), 0);
}

// ---- Yuna's Decision ----

/// "Putting a land card onto the battlefield with the first mode of Yuna's Decision doesn't count as
/// playing a land. You can put a land card onto the battlefield this way even if you've already played a
/// land for the turn."
#[test]
fn yunas_pilgrimage_puts_a_creature_and_a_land_onto_the_battlefield() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let played = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(played));
    let creature = hand(&mut g, 0, "Rampaging Baloths");
    let land = hand(&mut g, 0, "Forest");
    let yuna = hand(&mut g, 0, "Yuna's Decision");
    act(&mut g, Action::CastModal(yuna, 0));
    let want = [bears, creature, land].map(Action::Pick);
    let answer = |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(Action::No)
    };
    let mut neither = g.clone();
    run(&mut g, answer);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(
        (zone(&g, creature), zone(&g, land)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(g.players[0].hand.len(), 1, "the card drawn");
    run(&mut neither, |g| {
        let a = Action::Pick(bears);
        if can(g, a) {
            a
        } else {
            Action::No
        }
    });
    assert_eq!(
        (zone(&neither, creature), zone(&neither, land)),
        (Zone::Hand, Zone::Hand)
    );
    assert_eq!(neither.players[0].hand.len(), 3);
}

/// In an opponent's search the hand is another one: its creatures and lands are offered, and nothing else
/// is put onto the battlefield.
#[test]
fn yunas_pilgrimage_follows_the_hand_a_search_deals() {
    let mut g = multi(4);
    for _ in 0..30 {
        top(&mut g, 0, "Divination");
        top(&mut g, 0, "Llanowar Elves");
    }
    let bears = put(&mut g, 0, "Grizzly Bears");
    let creature = hand(&mut g, 0, "Rampaging Baloths");
    let land = hand(&mut g, 0, "Forest");
    let yuna = hand(&mut g, 0, "Yuna's Decision");
    act(&mut g, Action::CastModal(yuna, 0));
    let mut guard = 0;
    while !can(&g, Action::Pick(creature)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ if can(&g, Action::Pick(bears)) => Action::Pick(bears),
            _ => first(&g),
        };
        act(&mut g, a);
    }
    let options = |g: &Game, fits: fn(&Game, ObjId) -> bool| {
        let hand = g.players[0].hand.iter().copied();
        let picks = hand.filter(|&c| fits(g, c)).map(Action::Pick);
        picks.chain([Action::No]).collect::<Vec<_>>()
    };
    for seed in 0..40 {
        let mut h = g.clone();
        h.determinize(1, seed);
        let creatures = options(&h, |g, c| g.def_of(c).types.creature);
        assert_eq!(h.legal_actions(), creatures);
    }
    act(&mut g, Action::Pick(creature));
    let mut changed = 0;
    for seed in 0..40 {
        let mut h = g.clone();
        h.determinize(1, seed);
        assert_eq!(h.legal_actions(), options(&h, |g, c| g.def_of(c).types.land));
        let fits = h.def_of(creature).types.creature;
        changed += usize::from(!fits);
        run(&mut h, |_| Action::No);
        let to = if fits { Zone::Battlefield } else { Zone::Hand };
        assert_eq!(zone(&h, creature), to);
    }
    assert!(changed > 0);
    act(&mut g, Action::Pick(land));
    settle(&mut g);
    assert_eq!(
        (zone(&g, creature), zone(&g, land)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

/// "Sacrifice a creature. If you do, ..."
#[test]
fn yunas_pilgrimage_needs_a_creature_to_sacrifice() {
    let mut g = multi(4);
    let creature = hand(&mut g, 0, "Rampaging Baloths");
    let yuna = hand(&mut g, 0, "Yuna's Decision");
    act(&mut g, Action::CastModal(yuna, 0));
    settle(&mut g);
    assert_eq!(zone(&g, creature), Zone::Hand);
    assert_eq!(g.players[0].hand.len(), 1);
}

/// "Return one or two target permanent cards from your graveyard to your hand."
#[test]
fn yunas_other_way_returns_permanent_cards() {
    let mut g = multi(4);
    let cards = ["Grizzly Bears", "Sol Ring", "Forest"].map(|name| graveyard(&mut g, 0, name));
    let spell = graveyard(&mut g, 0, "Divination");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    let yuna = hand(&mut g, 0, "Yuna's Decision");
    act(&mut g, Action::CastModal(yuna, 1));
    let offered = object_targets(&g);
    assert!(cards.iter().all(|c| offered.contains(c)));
    assert!(!offered.contains(&spell) && !offered.contains(&theirs));
    assert!(!can(&g, Action::No), "at least one");
    act(&mut g, Action::Target(obj(cards[2])));
    let mut one = g.clone();
    act(&mut one, Action::No);
    settle(&mut one);
    assert_eq!(
        cards.map(|c| zone(&one, c)),
        [Zone::Graveyard, Zone::Graveyard, Zone::Hand]
    );
    act(&mut g, Action::Target(obj(cards[1])));
    settle(&mut g);
    assert_eq!(
        cards.map(|c| zone(&g, c)),
        [Zone::Graveyard, Zone::Hand, Zone::Hand]
    );
}

// ---- Parked ----

// Shared Fate: [needs:choice][needs:multiplayer] every draw replaced by exiling the top card of an opponent's library that the drawing player chooses; draws made outside the draw queue (game/t9.rs) can't stop to ask which opponent (or which Shared Fate)

// ---- Without these cards ----

const CARDS: &[&str] = &[
    "Intet, the Dreamer",
    "Lobelia, Defender of Bag End",
    "Smuggler's Buggy",
    "Progenitor's Icon",
    "Kheru Mind-Eater",
    "Vivien, Champion of the Wilds",
    "Ethereal Valkyrie",
    "Yuna's Decision",
];

/// Only this lane's cards use its effects or its flag, and a game without them never turns it on.
#[test]
fn games_without_these_cards_stay_the_same() {
    for name in CARDS {
        supported(name);
    }
    let pool = set("CMD").unwrap();
    for d in pool.defs.iter() {
        let text = format!("{d:?}");
        let ours = text.contains("LaneW4cFacex(") || text.contains("W4cFacexExt { creature_flash: true");
        assert_eq!(ours, CARDS.contains(&d.name.as_str()), "{}", d.name);
    }
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    let lions = put(&mut g, 0, "Grizzly Bears");
    combat(&mut g, &[(lions, 1)], first);
    next_turn(&mut g);
    assert!(!g.w4fx.on);
}
