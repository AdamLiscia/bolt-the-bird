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

/// No other player may look "even if another player takes control of it". They can use the ability to
/// play one, and see the cards only while they may play them.
#[test]
fn lobelias_new_controller_may_play_but_not_look() {
    let mut t = four();
    let (l, [c, ..]) = lobelia(&mut t);
    steal(&mut t.g, l, 2);
    let ring = put(&mut t.g, 2, "Sol Ring");
    turn_of(&mut t.g, 5, 2);
    t.only_seen_by(c, &[0]);
    act(&mut t.g, Action::ActivateWith(l, 0, ring));
    settle(&mut t.g);
    assert!(playable(&t.g, c));
    turn_of(&mut t.g, 6, 3);
    t.only_seen_by(c, &[0]);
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

/// Seat 0's Buggy, crewed by a new creature, attacks seat 1.
fn ride(t: &mut Logged, b: ObjId, want: &[Action]) {
    let bears = put(&mut t.g, 0, "Grizzly Bears");
    t.act(Action::ActivateWith(b, 0, bears));
    t.run(&[]);
    tap_lands(&mut t.g, 0);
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

/// A land can't be cast.
#[test]
fn the_buggy_never_offers_a_hidden_land() {
    let mut t = four();
    let (b, c, _) = buggy(&mut t, "Forest");
    ride(&mut t, b, &[]);
    assert_eq!((zone(&t.g, c), zone(&t.g, b)), (Zone::Exile, Zone::Battlefield));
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

// ---- Without these cards ----

const CARDS: &[&str] = &[
    "Intet, the Dreamer",
    "Lobelia, Defender of Bag End",
    "Smuggler's Buggy",
    "Progenitor's Icon",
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
