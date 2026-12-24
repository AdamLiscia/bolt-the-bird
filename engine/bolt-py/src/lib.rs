//! Python bindings: `bolt_engine.Game` plays a game of Magic with FDN cards.
//!
//! ```python
//! import bolt_engine as be
//! deck = [be.index_of("Savannah Lions")] * 23 + [be.index_of("Plains")] * 17
//! g = be.Game(deck, deck, seed=1)
//! while not g.is_over():
//!     actions = g.legal_actions()          # [(kind, a, b, c), ...]; -1 means unused
//!     g.step(0)                            # apply actions[0]
//! print(g.result())                        # "p0", "p1" or "draw"
//! ```
//!
//! Cards are numbered by their index in `card_names()` (FDN in model order, then tokens).
//! `observation(player)` shows what that player can see: their own hand, not the opponent's.

use bolt_core::{Action, Game as Core, ObjId, Outcome, Pending};
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

/// An action as `(kind, a, b, c)`, with -1 for unused slots. Object ids and card numbers are
/// plain integers.
pub type Encoded = (&'static str, i64, i64, i64);

fn id(o: ObjId) -> i64 {
    o.0 as i64
}

/// Encodes an action for Python (and for anything else that wants flat tuples).
pub fn encode(a: &Action) -> Encoded {
    use Action::*;
    match *a {
        Keep => ("Keep", -1, -1, -1),
        Mulligan => ("Mulligan", -1, -1, -1),
        Bottom(c) => ("Bottom", id(c), -1, -1),
        PassPriority => ("PassPriority", -1, -1, -1),
        PlayLand(c) => ("PlayLand", id(c), -1, -1),
        Cast(c) => ("Cast", id(c), -1, -1),
        Activate(c, n) => ("Activate", id(c), n as i64, -1),
        ActivateWith(c, n, v) => ("ActivateWith", id(c), n as i64, id(v)),
        CastKicked(c) => ("CastKicked", id(c), -1, -1),
        CastWith(c, x) => ("CastWith", id(c), id(x), -1),
        CastFlashback(c) => ("CastFlashback", id(c), -1, -1),
        CastModal(c, m) => ("CastModal", id(c), m as i64, -1),
        CastAlternative(c) => ("CastAlternative", id(c), -1, -1),
        CastX(c, x) => ("CastX", id(c), x as i64, -1),
        AttackPlaneswalker(c, w) => ("AttackPlaneswalker", id(c), id(w), -1),
        Loyalty(c, n) => ("Loyalty", id(c), n as i64, -1),
        ActivateX { id: c, n, victim, x } => (
            "ActivateX",
            id(c),
            n as i64 * 256 + x as i64,
            victim.map_or(-1, id),
        ),
        Target(bolt_core::Target::Player(p)) => ("TargetPlayer", p as i64, -1, -1),
        Target(bolt_core::Target::Object(c)) => ("Target", id(c), -1, -1),
        Yes => ("Yes", -1, -1, -1),
        No => ("No", -1, -1, -1),
        Pick(c) => ("Pick", id(c), -1, -1),
        Mode(m) => ("Mode", m as i64, -1, -1),
        Attack(c) => ("Attack", id(c), -1, -1),
        FinishAttacks => ("FinishAttacks", -1, -1, -1),
        Block { blocker, attacker } => ("Block", id(blocker), id(attacker), -1),
        ResetBlocks => ("ResetBlocks", -1, -1, -1),
        FinishBlocks => ("FinishBlocks", -1, -1, -1),
        Discard(c) => ("Discard", id(c), -1, -1),
        Amount(n) => ("Amount", n as i64, -1, -1),
        CastFromGraveyard(c) => ("CastFromGraveyard", id(c), -1, -1),
        CastFromGraveyardAs(c, t) => ("CastFromGraveyardAs", id(c), t as i64, -1),
        TapForMana(c, color) => ("TapForMana", id(c), color as i64, -1),
        CastHarmonize(c, cr) => ("CastHarmonize", id(c), id(cr), -1),
        CastOmen(c) => ("CastOmen", id(c), -1, -1),
        ChoosePlayer(p) => ("ChoosePlayer", p as i64, -1, -1),
        AttackPlayer(c, p) => ("AttackPlayer", id(c), p as i64, -1),
    }
}

/// The objects an action names, in the slots `encode` puts them in (a, b, c); `None` where that
/// slot is a number or unused.
pub fn objects(a: &Action) -> [Option<ObjId>; 3] {
    use Action::*;
    match *a {
        Bottom(c)
        | PlayLand(c)
        | Cast(c)
        | Activate(c, _)
        | CastKicked(c)
        | CastFlashback(c)
        | CastModal(c, _)
        | CastAlternative(c)
        | CastX(c, _)
        | Loyalty(c, _)
        | Pick(c)
        | Attack(c)
        | AttackPlayer(c, _)
        | Discard(c)
        | CastFromGraveyard(c)
        | CastFromGraveyardAs(c, _)
        | TapForMana(c, _)
        | CastOmen(c) => [Some(c), None, None],
        Target(bolt_core::Target::Object(c)) => [Some(c), None, None],
        ActivateWith(c, _, v) => [Some(c), None, Some(v)],
        CastWith(c, x) | CastHarmonize(c, x) => [Some(c), Some(x), None],
        AttackPlaneswalker(c, w) => [Some(c), Some(w), None],
        ActivateX { id: c, victim, .. } => [Some(c), None, victim],
        Block { blocker, attacker } => [Some(blocker), Some(attacker), None],
        _ => [None, None, None],
    }
}

/// A mana cost in Scryfall notation, e.g. `{2}{W}`.
fn cost_text(c: &bolt_core::ManaCost) -> String {
    let mut out = String::new();
    if c.x > 0 {
        out.push_str(&"{X}".repeat(c.x as usize));
    }
    if c.generic > 0 || (c.colored.iter().all(|&n| n == 0) && c.hybrid.iter().all(|&n| n == 0)) {
        out.push_str(&format!("{{{}}}", c.generic));
    }
    for (i, sym) in ["W", "U", "B", "R", "G"].iter().enumerate() {
        out.push_str(&format!("{{{sym}}}").repeat(c.colored[i] as usize));
    }
    for (i, sym) in ["W", "U", "B", "R", "G"].iter().enumerate() {
        out.push_str(&format!("{{2/{sym}}}").repeat(c.twobrid[i] as usize));
    }
    out
}

/// What the pending choice is and who makes it.
pub fn pending(p: &Pending) -> (&'static str, i64) {
    use Pending::*;
    match *p {
        Mulligan(q) => ("Mulligan", q as i64),
        Bottom(q, _) => ("Bottom", q as i64),
        Priority(q) => ("Priority", q as i64),
        DeclareAttackers(q) => ("DeclareAttackers", q as i64),
        DeclareBlockers(q) => ("DeclareBlockers", q as i64),
        Discard(q) => ("Discard", q as i64),
        ChooseTarget(q) => ("ChooseTarget", q as i64),
        Decide(q) => ("Decide", q as i64),
        Divide(q) => ("Divide", q as i64),
        RemoveCounters(q) => ("RemoveCounters", q as i64),
        FreeCast(q) => ("FreeCast", q as i64),
        GameOver => ("GameOver", -1),
    }
}

/// A game in progress.
#[pyclass(module = "bolt_engine")]
#[derive(Clone)]
pub struct Game {
    g: Core,
    legal: Vec<Action>,
    /// Every event so far, collected from each move's `apply` (the core hands them back and forgets
    /// them). Capped so a runaway game can't grow it without bound.
    log: Vec<bolt_core::Event>,
    /// A search copy: `step` keeps no log (`determinized`, `clone(keep_log=False)`).
    no_log: bool,
    /// Lane LS: the loop-shortcut tracker (CR 732), `None` unless `enable_loops` switched it on.
    /// Off, `step` is exactly what it was. Search copies never carry it.
    loops: Option<Box<bolt_core::loops::Loops>>,
}

const MAX_LOG: usize = 200_000;

/// A batch size from Python: an int, "max_safe" or "until_dead".
fn loop_count(n: &Bound<'_, PyAny>) -> PyResult<bolt_core::loops::Count> {
    use bolt_core::loops::Count;
    if let Ok(k) = n.extract::<i64>() {
        if !(1..=bolt_core::loops::MAX_ITERATIONS as i64).contains(&k) {
            return Err(PyValueError::new_err(format!(
                "n must be 1-{}",
                bolt_core::loops::MAX_ITERATIONS
            )));
        }
        return Ok(Count::N(k as u32));
    }
    match n.extract::<String>()?.as_str() {
        "max_safe" => Ok(Count::MaxSafe),
        "until_dead" => Ok(Count::UntilDead),
        other => Err(PyValueError::new_err(format!(
            "n must be an int, max_safe or until_dead, not {other}"
        ))),
    }
}

impl Game {
    fn search_copy(&self) -> Self {
        Game {
            g: self.g.clone(),
            legal: self.legal.clone(),
            log: Vec::new(),
            no_log: true,
            loops: None,
        }
    }

    /// `p` as a seat of this game, or a ValueError.
    fn seat(&self, p: usize) -> PyResult<usize> {
        let n = self.g.n_players();
        if p >= n {
            return Err(PyValueError::new_err(format!(
                "player must be a seat, 0 to {}",
                n - 1
            )));
        }
        Ok(p)
    }

    /// A copy for a pilot to think on: the loop tracker (lane LS) stays with the real game, so a copy
    /// never runs a loop batch or reports a loop.
    fn copy_without_loops(&self) -> Self {
        let mut c = Clone::clone(self);
        c.loops = None;
        c
    }

    /// Adds a move's events to the log (unless a search copy, or the log is full).
    fn keep(&mut self, ev: Vec<bolt_core::Event>) {
        if !self.no_log && self.log.len() < MAX_LOG {
            self.log.extend(ev);
        }
    }

    fn loops_for(
        loops: &mut Option<Box<bolt_core::loops::Loops>>,
        seat: usize,
    ) -> PyResult<&mut bolt_core::loops::Loops> {
        match loops.as_deref_mut() {
            Some(t) if t.offers_to(seat) => Ok(t),
            _ => Err(PyValueError::new_err("loops are off for this seat")),
        }
    }

    /// Runs the started batch; its committed iterations' events go to the log.
    fn run_batch(&mut self) -> String {
        let mut ev = Vec::new();
        let r = self.loops.as_mut().expect("loops on").run(&mut self.g, &mut ev);
        self.keep(ev);
        self.refresh();
        r.json()
    }

    fn refresh(&mut self) {
        self.legal = if self.g.is_over() {
            Vec::new()
        } else {
            self.g.legal_actions()
        };
    }
}

#[pymethods]
impl Game {
    /// A 1v1 Commander game (CR 903) on `set`'s cards: each deck is the cards besides its commanders
    /// (one or two each); 40 life by default; the owner chooses whether a commander that would go to
    /// a graveyard or exile goes to the command zone (`auto_command_zone` seats always move it).
    #[staticmethod]
    #[pyo3(signature = (deck_a, deck_b, commanders_a, commanders_b, seed, first = 0, set = "CMD",
                        starting_life = 40, auto_command_zone = (false, false)))]
    #[allow(clippy::too_many_arguments)]
    fn commander(
        deck_a: Vec<usize>,
        deck_b: Vec<usize>,
        commanders_a: Vec<usize>,
        commanders_b: Vec<usize>,
        seed: u64,
        first: usize,
        set: &str,
        starting_life: i32,
        auto_command_zone: (bool, bool),
    ) -> PyResult<Self> {
        let cs = card_set(set)?;
        let mask = &cs.supported;
        for &c in deck_a
            .iter()
            .chain(&deck_b)
            .chain(&commanders_a)
            .chain(&commanders_b)
        {
            if c >= mask.len() || !mask[c] {
                return Err(PyValueError::new_err(format!(
                    "card {c} is not a supported {set} card"
                )));
            }
        }
        if first > 1 || !(1..=2).contains(&commanders_a.len()) || !(1..=2).contains(&commanders_b.len()) {
            return Err(PyValueError::new_err(
                "first must be 0 or 1; one or two commanders a seat",
            ));
        }
        let options = bolt_core::CommanderOptions {
            starting_life,
            auto_command_zone: {
                let mut a = [false; bolt_core::game::MAX_SEATS];
                (a[0], a[1]) = auto_command_zone;
                a
            },
        };
        let mut core = Core::new_commander_with(
            cs.defs.clone(),
            [&deck_a, &deck_b],
            [&commanders_a, &commanders_b],
            options,
            seed,
            first,
        );
        core.commander_choice = true; // CR 903.9a: the owner chooses
        let mut g = Game {
            g: core,
            legal: Vec::new(),
            log: Vec::new(),
            no_log: false,
            loops: None,
        };
        g.refresh();
        Ok(g)
    }

    /// A Commander game for 2 to 6 seats (multiplayer): `decks[i]` and `commanders[i]` (one or two)
    /// are seat i's, in turn order. Otherwise as `commander`; with two seats it is exactly
    /// `commander`'s game. `auto_command_zone` is one flag a seat (None: all off).
    /// `multi_combat` (more than two seats): each attacker chooses the player it attacks
    /// (`AttackPlayer`) and each defending player blocks in turn; off, the combat-lite fallback
    /// (one opponent attacked per combat).
    #[staticmethod]
    #[pyo3(signature = (decks, commanders, seed, first = 0, set = "CMD", starting_life = None,
                        auto_command_zone = None, multi_combat = false))]
    #[allow(clippy::too_many_arguments)]
    fn commander_seats(
        decks: Vec<Vec<usize>>,
        commanders: Vec<Vec<usize>>,
        seed: u64,
        first: usize,
        set: &str,
        starting_life: Option<i32>,
        auto_command_zone: Option<Vec<bool>>,
        multi_combat: bool,
    ) -> PyResult<Self> {
        let n = decks.len();
        let max = bolt_core::game::MAX_SEATS;
        if !(2..=max).contains(&n) || commanders.len() != n {
            return Err(PyValueError::new_err(format!(
                "2 to {max} decks, and one commander list a deck"
            )));
        }
        if first >= n || commanders.iter().any(|c| !(1..=2).contains(&c.len())) {
            return Err(PyValueError::new_err(
                "first must be a seat; one or two commanders a seat",
            ));
        }
        let cs = card_set(set)?;
        let mask = &cs.supported;
        for &c in decks.iter().chain(&commanders).flatten() {
            if c >= mask.len() || !mask[c] {
                return Err(PyValueError::new_err(format!(
                    "card {c} is not a supported {set} card"
                )));
            }
        }
        let mut auto = [false; bolt_core::game::MAX_SEATS];
        if let Some(flags) = auto_command_zone {
            if flags.len() != n {
                return Err(PyValueError::new_err("auto_command_zone: one flag a seat"));
            }
            auto[..n].copy_from_slice(&flags);
        }
        let options = bolt_core::CommanderOptions {
            starting_life: starting_life.unwrap_or(40),
            auto_command_zone: auto,
        };
        let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
        let commanders: Vec<&[usize]> = commanders.iter().map(|c| c.as_slice()).collect();
        let mut core = Core::new_commander_seats(cs.defs.clone(), &decks, &commanders, options, seed, first);
        core.commander_choice = true; // CR 903.9a: the owner chooses
        core.multi_combat = multi_combat;
        let mut g = Game {
            g: core,
            legal: Vec::new(),
            log: Vec::new(),
            no_log: false,
            loops: None,
        };
        g.refresh();
        Ok(g)
    }

    /// Whether combat is per attacker (see `commander_seats`).
    #[getter]
    fn multi_combat(&self) -> bool {
        self.g.multi_combat
    }

    /// How many players the game seats (2 to 6).
    #[getter]
    fn n_players(&self) -> usize {
        self.g.n_players()
    }

    /// Each seat's place, in seat order: 1 = won (or shared a draw), 2.. in order of leaving;
    /// None while that player is still in a game that goes on. Players who left together share a
    /// place. Only meaningful with more than two seats; a two-player game gives [1, 2], [2, 1] or
    /// [1, 1] once it's over (the loser of a concession or loss second).
    fn placements(&self) -> Vec<Option<u8>> {
        let n = self.g.n_players();
        if n == 2 {
            return match self.g.result {
                Some(Outcome::Winner(w)) => (0..2).map(|p| Some(if p == w { 1 } else { 2 })).collect(),
                Some(Outcome::Draw) => vec![Some(1), Some(1)],
                None => vec![None, None],
            };
        }
        self.g
            .placements()
            .into_iter()
            .map(|k| (k > 0).then_some(k))
            .collect()
    }

    /// Seat `player` concedes (CR 104.3a): in a two-player game the other player wins; with more
    /// seats they leave the game and it goes on. Does nothing once the game is over or the seat has
    /// left. Returns whether the game is over.
    fn concede(&mut self, player: usize) -> PyResult<bool> {
        self.seat(player)?;
        self.g.concede(player);
        let ev = self.g.take_events();
        if !self.no_log && self.log.len() < MAX_LOG {
            self.log.extend(ev);
        }
        self.refresh();
        Ok(self.g.is_over())
    }

    /// A new game between two decks of card numbers, shuffled by `seed`; `first` plays first.
    #[new]
    #[pyo3(signature = (deck_a, deck_b, seed, first = 0, set = "FDN"))]
    fn new(deck_a: Vec<usize>, deck_b: Vec<usize>, seed: u64, first: usize, set: &str) -> PyResult<Self> {
        let cs = card_set(set)?;
        let defs = cs.defs.clone();
        let mask = &cs.supported;
        for &c in deck_a.iter().chain(&deck_b) {
            if c >= mask.len() || !mask[c] {
                return Err(PyValueError::new_err(format!(
                    "card {c} is not a supported {set} card"
                )));
            }
        }
        if first > 1 {
            return Err(PyValueError::new_err("first must be 0 or 1"));
        }
        let mut g = Game {
            g: Core::new(defs, [&deck_a, &deck_b], seed, first),
            legal: Vec::new(),
            log: Vec::new(),
            no_log: false,
            loops: None,
        };
        g.refresh();
        Ok(g)
    }

    /// The legal actions now, as `(kind, a, b, c)` tuples. `step(i)` applies the i-th.
    fn legal_actions(&self) -> Vec<Encoded> {
        self.legal.iter().map(encode).collect()
    }

    /// Applies `legal_actions()[i]`. Returns whether the game is over.
    fn step(&mut self, i: usize) -> PyResult<bool> {
        let a = *self
            .legal
            .get(i)
            .ok_or_else(|| PyIndexError::new_err(format!("{i} is not a legal action index")))?;
        if let Some(t) = self.loops.as_mut() {
            // A loop batch waiting on this seat's priority window (CR 732.2): a pass accepts it and
            // the batch goes on; anything else ends it before the move is made.
            if t.waiting_on().is_some() && t.waiting_on() == self.g.chooser() {
                let mut ev = Vec::new();
                if a == Action::PassPriority {
                    t.window_pass(&mut self.g, &mut ev);
                    self.keep(ev);
                    self.refresh();
                    return Ok(self.g.is_over());
                }
                t.opponent_acted(&self.g, &mut ev);
                if !self.no_log && self.log.len() < MAX_LOG {
                    self.log.extend(ev);
                }
            }
            t.before(&self.g, a);
        }
        let ev = self
            .g
            .apply(a)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        if let Some(t) = self.loops.as_mut() {
            t.after(&self.g, &ev);
        }
        self.keep(ev);
        self.refresh();
        Ok(self.g.is_over())
    }

    // ---- Lane LS: loop shortcuts (CR 732) and "activate N times". All off until enable_loops. ----

    /// Switch loop shortcuts on: `offer_seats` (people) are offered loops and "activate N times";
    /// `watch_seats` (Bolt) only have their loops detected and reported (`loop_found`).
    fn enable_loops(&mut self, offer_seats: Vec<usize>, watch_seats: Vec<usize>) -> PyResult<()> {
        for &s in offer_seats.iter().chain(&watch_seats) {
            self.seat(s)?;
        }
        self.loops = Some(Box::new(bolt_core::loops::Loops::new(&offer_seats, &watch_seats)));
        Ok(())
    }

    #[getter]
    fn loops_enabled(&self) -> bool {
        self.loops.is_some()
    }

    /// The loops `seat` can repeat from here, as a JSON list (lane LS api_shape.md, `loops.offers`).
    /// HOOK(bolt-loops): a Bolt seat's offers, for when Bolt learns to take shortcuts.
    fn loop_offers(&self, seat: usize) -> String {
        let Some(t) = self.loops.as_ref() else {
            return "[]".into();
        };
        let v: Vec<String> = t.offers(&self.g, seat).iter().map(|l| l.json()).collect();
        format!("[{}]", v.join(","))
    }

    /// The indices into `legal_actions()` that "activate N times" accepts for `seat` now.
    fn loop_activatable(&self, seat: usize) -> Vec<usize> {
        match self.loops.as_ref() {
            Some(t) if t.offers_to(seat) => t.activatable(&self.g, seat, &self.legal),
            _ => Vec::new(),
        }
    }

    /// Repeat loop `loop_id` (the number in "L3") `n` times: an int, "max_safe" or "until_dead".
    /// Returns the result as JSON (`status` "waiting" while an opponent's window is open).
    fn loop_repeat(&mut self, seat: usize, loop_id: u32, n: &Bound<'_, PyAny>) -> PyResult<String> {
        let count = loop_count(n)?;
        let t = Self::loops_for(&mut self.loops, seat)?;
        t.start_repeat(&self.g, seat, loop_id, count)
            .map_err(PyValueError::new_err)?;
        Ok(self.run_batch())
    }

    /// Activate `legal_actions()[index]` `n` times (an int or "max_safe"), letting it resolve each time.
    fn loop_activate(&mut self, seat: usize, index: usize, n: &Bound<'_, PyAny>) -> PyResult<String> {
        let count = loop_count(n)?;
        let a = *self
            .legal
            .get(index)
            .ok_or_else(|| PyIndexError::new_err(format!("{index} is not a legal action index")))?;
        let t = Self::loops_for(&mut self.loops, seat)?;
        t.start_activate(&self.g, seat, a, count)
            .map_err(PyValueError::new_err)?;
        Ok(self.run_batch())
    }

    /// "Show me a loop": `op` start, done or cancel. Returns JSON: `{"ok": true}` (start, cancel),
    /// `{"ok": true, "offer": {...}}` (done) or `{"ok": false, "stopped": {"reason", "text"}}`.
    fn loop_record(&mut self, seat: usize, op: &str) -> PyResult<String> {
        let g = &self.g;
        let t = self.loops.as_deref_mut().filter(|t| t.offers_to(seat));
        let t = t.ok_or_else(|| PyValueError::new_err("loops are off for this seat"))?;
        let refused = |r: &str, why: &str| {
            format!(
                "{{\"ok\":false,\"stopped\":{{\"reason\":\"{r}\",\"text\":{}}}}}",
                bolt_core::loops::js(why)
            )
        };
        Ok(match op {
            "start" => match t.record_start(g, seat) {
                Ok(()) => "{\"ok\":true}".into(),
                Err(why) => refused("not_at_anchor", &why),
            },
            "cancel" => {
                t.record_cancel(seat);
                "{\"ok\":true}".into()
            }
            "done" => match t.record_done(g, seat) {
                Ok(i) => format!("{{\"ok\":true,\"offer\":{}}}", t.loops[i].json()),
                Err((r, why)) => refused(r, &why),
            },
            _ => return Err(PyValueError::new_err("op must be start, done or cancel")),
        })
    }

    /// How many moves `seat` has recorded so far, or None when it isn't recording.
    fn loop_recording(&self, seat: usize) -> Option<usize> {
        self.loops.as_ref()?.recording(seat)
    }

    /// The batch in progress as JSON (`{seat, loop_id, asked, done, waiting_on, delta_text}`), or None.
    fn loop_batch(&self) -> Option<String> {
        self.loops.as_ref()?.batch_json()
    }

    /// `seat`'s last batch result as JSON, or None.
    fn loop_last_result(&self, seat: usize) -> Option<String> {
        Some(self.loops.as_ref()?.last_result.get(&seat)?.json())
    }

    /// Loop-found events from index `since` on, as `(seat, json)` (once per seat and cycle of cards).
    #[pyo3(signature = (since = 0))]
    fn loop_found(&self, since: usize) -> Vec<(usize, String)> {
        match self.loops.as_ref() {
            Some(t) => t
                .found
                .iter()
                .skip(since)
                .map(|f| (f.seat, f.json.clone()))
                .collect(),
            None => Vec::new(),
        }
    }

    /// The index in `legal_actions()` the rules-based baseline player would choose.
    fn baseline(&self) -> PyResult<usize> {
        if self.legal.is_empty() {
            return Err(PyValueError::new_err("the game is over"));
        }
        let a = bolt_core::baseline::choose(&self.g, &self.legal);
        Ok(self
            .legal
            .iter()
            .position(|&x| x == a)
            .expect("the baseline picks a legal action"))
    }

    /// The index of the move the smart (rollout) player would make here: `candidates` moves, each
    /// played out `rollouts` times in guessed worlds, searched with `seed`. With the seed the
    /// engine's own smart games use (game seed × 1,000,003 + move number) it plays the same game.
    /// `ms` caps the search's time: past it, the best move scored so far (or the baseline's). The
    /// search runs with Python's lock released, so other threads keep going while it thinks.
    #[pyo3(signature = (rollouts = 1, candidates = 2, seed = 0, ms = None))]
    fn smart(
        &self,
        py: Python<'_>,
        rollouts: u32,
        candidates: usize,
        seed: u64,
        ms: Option<u64>,
    ) -> PyResult<usize> {
        if self.legal.is_empty() {
            return Err(PyValueError::new_err("the game is over"));
        }
        let cfg = bolt_core::rollout::Config {
            rollouts,
            max_candidates: candidates,
            time_limit: ms.map(std::time::Duration::from_millis),
            ..Default::default()
        };
        let a = py.detach(|| bolt_core::rollout::choose(&self.g, &self.legal, &cfg, seed));
        Ok(self
            .legal
            .iter()
            .position(|&x| x == a)
            .expect("the smart player picks a legal move"))
    }

    /// Player `player`'s poison counters (CR 122.1f), for the service's view only: deliberately not
    /// in `observation()`, so the play network's inputs don't change (lane T, 2026-12-01).
    fn poison(&self, player: usize) -> PyResult<i32> {
        self.seat(player)?;
        Ok(self.g.players[player].poison)
    }

    /// Player `player`'s emblems (CR 114), for the service's view only (not in `observation()`):
    /// (the card number of what made it, the kind of emblem), in the order they were made.
    fn emblems(&self, player: usize) -> PyResult<Vec<(i64, String)>> {
        self.seat(player)?;
        let g = &self.g;
        let card = |c: ObjId| {
            let o = g.obj(c);
            o.printed_def.unwrap_or(o.def) as i64
        };
        let mut v: Vec<(i64, String)> = g
            .emblems
            .iter()
            .filter(|e| e.0 == player)
            .map(|&(_, kind, src)| (card(src), format!("{kind:?}")))
            .collect();
        let tamiyo = g
            .lppa
            .cast_from_hand_free_emblems
            .iter()
            .filter(|e| e.0 == player);
        v.extend(tamiyo.map(|&(_, src)| (card(src), "CastFromHandFree".to_string())));
        Ok(v)
    }

    /// Who must act now (a seat), or None when the game is over.
    fn to_act(&self) -> Option<i64> {
        let (_, p) = pending(&self.g.pending);
        (p >= 0).then_some(p)
    }

    /// While "DeclareBlockers" is pending: the defending seat whose creatures block. It's the seat
    /// to act, except under Odric, Master Tactician, whose controller declares for them.
    fn blocking_seat(&self) -> Option<i64> {
        match self.g.pending {
            Pending::DeclareBlockers(p) => Some(self.g.block_side(p) as i64),
            _ => None,
        }
    }

    /// Who answers now: `to_act()`, except during a turn another player controls (CR 722.2,
    /// Cruel Entertainment), when it's the controller. `to_act()` stays the seat the choice belongs
    /// to (its observation is the one to decide from); route the question to `chooser()`.
    fn chooser(&self) -> Option<i64> {
        self.g.chooser().map(|p| p as i64)
    }

    /// The player controlling `player`'s turn right now (CR 722), or None.
    fn controlled_by(&self, player: usize) -> PyResult<Option<i64>> {
        self.seat(player)?;
        Ok(match self.g.lppc.turn_controlled {
            Some((c, k)) if c == player => Some(k as i64),
            _ => None,
        })
    }

    /// The kind of choice pending, e.g. "Priority" or "DeclareBlockers".
    fn pending(&self) -> &'static str {
        pending(&self.g.pending).0
    }

    fn is_over(&self) -> bool {
        self.g.is_over()
    }

    /// "p0", "p1" (… "p5" with more seats), "draw", or None while the game goes on.
    fn result(&self) -> Option<&'static str> {
        self.g.result.map(|o| match o {
            Outcome::Winner(w) => ["p0", "p1", "p2", "p3", "p4", "p5"][w],
            Outcome::Draw => "draw",
        })
    }

    /// Whether a cast or activation whose mana turns out to be unpayable is rolled back (on by
    /// default) instead of raising. Each guarded cast or activation copies the game once.
    #[getter]
    fn get_cast_guard(&self) -> bool {
        self.g.cast_guard
    }

    #[setter]
    fn set_cast_guard(&mut self, on: bool) {
        self.g.cast_guard = on;
    }

    /// Why the engine ended the game itself (a loop cap tripped; the result is a draw), or None.
    #[getter]
    fn end_reason(&self) -> Option<&'static str> {
        self.g.end_reason
    }

    #[getter]
    fn turn(&self) -> u32 {
        self.g.turn
    }

    /// Whether priority stops nobody would act at are skipped (the default).
    #[getter]
    fn get_auto_pass(&self) -> bool {
        self.g.auto_pass
    }

    #[setter]
    fn set_auto_pass(&mut self, on: bool) {
        self.g.auto_pass = on;
        self.refresh();
    }

    /// The smart auto-payer: floating mana first, then keep the colors the hand still needs.
    #[getter]
    fn get_smart_pay(&self) -> bool {
        self.g.smart_pay
    }

    #[setter]
    fn set_smart_pay(&mut self, on: bool) {
        self.g.smart_pay = on;
    }

    /// Whether player `p` taps their own mana (TapForMana moves at priority).
    fn manual_mana(&self, p: usize) -> bool {
        self.g.manual_mana[p.min(self.g.n_players() - 1)]
    }

    fn set_manual_mana(&mut self, p: usize, on: bool) {
        let p = p.min(self.g.n_players() - 1);
        self.g.manual_mana[p] = on;
        self.refresh();
    }

    /// An independent copy, for search. `keep_log=False` leaves the event log behind (up to
    /// 200,000 events late in a game) and keeps none from then on.
    #[pyo3(signature = (keep_log = true))]
    fn clone(&self, keep_log: bool) -> Self {
        if keep_log {
            return self.copy_without_loops();
        }
        self.search_copy()
    }

    /// A copy for search in which what `viewer` can't see is a guess drawn with `seed`
    /// (`Game::determinize`): the opponent's hand, both libraries and the face-down cards `viewer`
    /// can't look at are redealt, and the game's random numbers reseeded. Like the smart player's
    /// imagined games it keeps no event log and takes no cast snapshots (a panic in it is the
    /// caller's to catch). Mana payment stays as it is, so `viewer`'s legal actions, and their
    /// indices, are the same as in this game.
    fn determinized(&self, viewer: usize, seed: u64) -> PyResult<Self> {
        self.seat(viewer)?;
        let mut c = self.search_copy();
        c.g.cast_guard = false;
        c.g.determinize(viewer, seed);
        c.refresh();
        Ok(c)
    }

    fn __copy__(&self) -> Self {
        self.copy_without_loops()
    }

    /// What `player` can see: everything public, plus their own hand.
    /// The game's events from index `since` on, as dicts: `kind` plus its fields. Objects are
    /// given as `id` (stable within the game) and `card` (the card number); zones by name.
    #[pyo3(signature = (since = 0))]
    fn events<'py>(&self, py: Python<'py>, since: usize) -> PyResult<Vec<Bound<'py, PyDict>>> {
        use bolt_core::Event::*;
        let g = &self.g;
        let zone = |z: &bolt_core::Zone| format!("{z:?}");
        let mut out = Vec::new();
        for e in self.log.iter().skip(since) {
            let d = PyDict::new(py);
            let obj = |d: &Bound<'py, PyDict>, key: &str, oid: bolt_core::ObjId| -> PyResult<()> {
                d.set_item(key, id(oid))?;
                let o = g.obj(oid);
                let card_key = if key == "id" {
                    "card".to_string()
                } else {
                    format!("{key}_card")
                };
                // A card now face down on the battlefield isn't named in the log (CR 708.5), nor
                // one face down in exile (CR 406.3).
                let hidden = o.face_down
                    && matches!(
                        o.zone,
                        bolt_core::Zone::Battlefield | bolt_core::Zone::Stack | bolt_core::Zone::Exile
                    );
                d.set_item(card_key, if hidden { -2 } else { o.def as i64 })?;
                if key == "id" {
                    d.set_item("owner", o.owner as i64)?;
                }
                Ok(())
            };
            match e {
                TurnBegan { turn, active } => {
                    d.set_item("kind", "TurnBegan")?;
                    d.set_item("turn", *turn)?;
                    d.set_item("player", *active as i64)?;
                }
                Drew { player, card } => {
                    d.set_item("kind", "Drew")?;
                    d.set_item("player", *player as i64)?;
                    obj(&d, "id", *card)?;
                }
                Moved { card, from, to } => {
                    d.set_item("kind", "Moved")?;
                    obj(&d, "id", *card)?;
                    d.set_item("from", zone(from))?;
                    d.set_item("to", zone(to))?;
                }
                Cast { card } => {
                    d.set_item("kind", "Cast")?;
                    obj(&d, "id", *card)?;
                }
                Resolved { card } => {
                    d.set_item("kind", "Resolved")?;
                    obj(&d, "id", *card)?;
                }
                Fizzled { source } => {
                    d.set_item("kind", "Fizzled")?;
                    obj(&d, "id", *source)?;
                }
                Triggered { source } => {
                    d.set_item("kind", "Triggered")?;
                    obj(&d, "id", *source)?;
                }
                Damage {
                    source,
                    target,
                    amount,
                } => {
                    d.set_item("kind", "Damage")?;
                    obj(&d, "id", *source)?;
                    match target {
                        bolt_core::Target::Player(p) => d.set_item("target_player", *p as i64)?,
                        bolt_core::Target::Object(t) => obj(&d, "target", *t)?,
                    }
                    d.set_item("amount", *amount)?;
                }
                LifeGained { player, amount } => {
                    d.set_item("kind", "LifeGained")?;
                    d.set_item("player", *player as i64)?;
                    d.set_item("amount", *amount)?;
                }
                LifeLost { player, amount } => {
                    d.set_item("kind", "LifeLost")?;
                    d.set_item("player", *player as i64)?;
                    d.set_item("amount", *amount)?;
                }
                PoisonGained {
                    player,
                    amount,
                    source,
                } => {
                    d.set_item("kind", "PoisonGained")?;
                    d.set_item("player", *player as i64)?;
                    d.set_item("amount", *amount)?;
                    if let Some(src) = source {
                        obj(&d, "id", *src)?;
                    }
                }
                Lost { player } => {
                    d.set_item("kind", "Lost")?;
                    d.set_item("player", *player as i64)?;
                }
                // Lane MD: one voter's secret choice, revealed with the rest (`id`/`card`: the
                // source). The choice is one of `choice` (a word), `chosen_player` (a seat),
                // `number`, or `target`/`target_card` (an object).
                SecretChoiceRevealed {
                    source,
                    player,
                    choice,
                } => {
                    use bolt_core::SecretChoice as C;
                    d.set_item("kind", "SecretChoiceRevealed")?;
                    obj(&d, "id", *source)?;
                    d.set_item("player", *player as i64)?;
                    match choice {
                        C::Word(w) => d.set_item("choice", *w)?,
                        C::Player(q) => d.set_item("chosen_player", *q as i64)?,
                        C::Number(n) => d.set_item("number", *n as i64)?,
                        C::Object(o) => obj(&d, "target", *o)?,
                    }
                }
            }
            out.push(d);
        }
        Ok(out)
    }

    fn observation<'py>(&self, py: Python<'py>, player: usize) -> PyResult<Bound<'py, PyDict>> {
        self.seat(player)?;
        let g = &self.g;
        // A face-down permanent's card is hidden from the other player (CR 708.5): -2.
        let seen = |c: ObjId| -> i64 {
            let o = g.obj(c);
            // A card face down in exile is hidden from both players (CR 406.3; Necropotence).
            if o.face_down
                && ((matches!(o.zone, bolt_core::Zone::Battlefield | bolt_core::Zone::Stack)
                    && o.controller != player)
                    || o.zone == bolt_core::Zone::Exile)
            {
                -2
            } else {
                o.def as i64
            }
        };
        let card = |c: ObjId| (id(c), seen(c));
        let d = PyDict::new(py);
        d.set_item("turn", g.turn)?;
        d.set_item("step", format!("{:?}", g.step))?;
        d.set_item("active", g.active)?;
        let (kind, who) = pending(&g.pending);
        d.set_item("pending", (kind, who))?;
        // London mulligan: how many cards are still to go on the bottom.
        match g.pending {
            Pending::Bottom(_, n) => d.set_item("bottom_left", n)?,
            _ => d.set_item("bottom_left", py.None())?,
        }
        // The spell or ability whose targets are being chosen (or damage divided): it isn't on the
        // stack yet (the stack holds entries once their targets are set), but the player choosing
        // targets needs to know what for (2026-11-23: without it the trained player aimed Giant
        // Growth at the opponent's creatures). Public: a spell being cast is on the stack.
        match (&g.pending, &g.choosing) {
            (Pending::ChooseTarget(_) | Pending::Divide(_), Some(c)) => {
                let e = PyDict::new(py);
                e.set_item("id", id(c.item.source))?;
                e.set_item("card", seen(c.item.source))?;
                e.set_item("controller", c.item.controller as i64)?;
                e.set_item("spell", c.cast)?;
                e.set_item("targets_chosen", c.item.targets.len())?;
                d.set_item("choosing", e)?;
            }
            _ => d.set_item("choosing", py.None())?,
        }
        // A secret choice in progress (lane MD, game/mp_md.rs): the spell or ability asking, who
        // has chosen and who is still to choose, never what. Every seat sees the same; the network
        // doesn't read it. The key is absent otherwise, so every other observation (and the 1v1
        // gate's hash of it) is unchanged.
        if let Some(v) = &g.mpmd.vote {
            let e = PyDict::new(py);
            e.set_item("source", card(v.source))?;
            e.set_item("kind", "secret")?;
            e.set_item("voted", v.voted())?;
            e.set_item("waiting", v.waiting())?;
            d.set_item("vote", e)?;
        }
        // What a "Decide" is about, for a UI: its kind (May, Surveil, Tuck, ChooseColor, MayPay, ...),
        // the spell or ability asking (`source`), and the cards, amounts or costs it involves. Cards
        // the decider is looking at (surveil, a tucked card, a look-and-pick) are only in the
        // decider's own view. Mode(i) for ChooseColor is a WUBRG index.
        match (&g.pending, &g.decision) {
            (Pending::Decide(q), Some(dec)) => {
                use bolt_core::Decision as D;
                let e = PyDict::new(py);
                let mine = *q == player;
                let dbg = format!("{dec:?}");
                // A commander-zone question about a card in a hand or library (a drawn or tutored commander,
                // CR 903.9b) would tell the other seats what was drawn: they see only that a player is
                // choosing. Graveyard and exile are public, as before.
                let hidden_commander = !mine
                    && matches!(dec, D::CommanderToCommandZone { card }
                        if matches!(g.obj(*card).zone, bolt_core::Zone::Hand | bolt_core::Zone::Library));
                let kind = if hidden_commander {
                    "Choosing"
                } else {
                    dbg.split([' ', '{', '(']).next().unwrap_or("")
                };
                e.set_item("kind", kind)?;
                if let Some(r) = &g.resolving {
                    e.set_item("source", (id(r.item.source), seen(r.item.source)))?;
                }
                let objs = |v: &[ObjId]| -> Vec<(i64, i64)> { v.iter().map(|&c| (id(c), seen(c))).collect() };
                let one = |c: ObjId| -> (i64, i64) { (id(c), seen(c)) };
                match dec {
                    D::ChooseColor { card } => e.set_item("card", one(*card))?,
                    // Multiplayer: which player (AttackTarget, Opponent or Player); answered with
                    // ChoosePlayer(seat).
                    D::ChooseOpponent { purpose } | D::ChoosePlayer { purpose } => {
                        e.set_item("purpose", format!("{purpose:?}"))?
                    }
                    // Myriad: the player this copy would attack (seat, 0-based).
                    D::MyriadCopy { to, .. } => e.set_item("player", *to)?,
                    // Portal Mage (lane PA): the attacker whose attack may be reselected.
                    D::LpPaReselectAttack { attacker } => e.set_item("card", one(*attacker))?,
                    // The options come from the chooser's own cards, hidden ones included
                    // (`creature_types_known_to`), so only the chooser sees them.
                    D::ChooseCreatureType { card, options } => {
                        e.set_item("card", one(*card))?;
                        if mine {
                            e.set_item("options", options.clone())?;
                        }
                    }
                    // Pact of the Serpent (lane V): the creature types it may name (the chooser's own
                    // cards, hidden ones included): the chooser alone.
                    D::LpVPactCreatureType { options, .. } if mine => {
                        e.set_item("options", options.clone())?
                    }
                    D::Surveil { cards } | D::Scry { cards, .. } if mine => {
                        e.set_item("cards", objs(cards))?
                    }
                    D::ScryOrder { kept, .. } if mine => e.set_item("cards", objs(kept))?,
                    D::Tuck { card } if mine => e.set_item("card", one(*card))?,
                    D::LookPick { cards, .. } if mine => e.set_item("cards", objs(cards))?,
                    D::GenesisPick { cards, x } => {
                        e.set_item("cards", objs(cards))?;
                        e.set_item("x", *x)?;
                    }
                    // Looked-at piles (Curator of Destinies, Riddles in the Dark): the cards still to place and
                    // the face-down pile are the owner's alone; the face-up pile is public. Revealed piles
                    // (Steam Augury): everyone sees everything.
                    D::SplitPiles {
                        rest,
                        a,
                        b,
                        owner,
                        face_down,
                    } => {
                        let sees = !*face_down || *owner == player;
                        if let Some(&c) = rest.first().filter(|_| sees) {
                            e.set_item("card", one(c))?;
                        }
                        e.set_item("a", objs(a))?;
                        if sees {
                            e.set_item("b", objs(b))?;
                        } else {
                            e.set_item("b_count", b.len())?;
                        }
                        e.set_item("face_down", *face_down)?;
                    }
                    D::ChoosePile {
                        a,
                        b,
                        owner,
                        face_down,
                    } => {
                        e.set_item("a", objs(a))?;
                        if !*face_down || *owner == player {
                            e.set_item("b", objs(b))?;
                        } else {
                            e.set_item("b_count", b.len())?;
                        }
                        e.set_item("face_down", *face_down)?;
                    }
                    D::CreaturePiles { rest, a, b } => {
                        if let Some(&c) = rest.first() {
                            e.set_item("card", one(c))?;
                        }
                        e.set_item("a", objs(a))?;
                        e.set_item("b", objs(b))?;
                    }
                    D::SacrificePile { a, b, .. } => {
                        e.set_item("a", objs(a))?;
                        e.set_item("b", objs(b))?;
                    }
                    D::ParadigmCast { card, .. } => e.set_item("card", one(*card))?,
                    D::MayPay { cost } => e.set_item("cost", cost_text(cost))?,
                    // Springheart Nantuko: the cost, and the creature a token would copy.
                    D::MayPayCopyAttachedElseToken { cost, creature, .. } => {
                        e.set_item("cost", cost_text(cost))?;
                        e.set_item("card", one(*creature))?;
                    }
                    D::PayOrLoseGame { cost } => e.set_item("cost", cost_text(cost))?,
                    D::PayXDrawX { max } => e.set_item("max", *max)?,
                    D::PayXDamage { max, .. } => e.set_item("max", *max)?,
                    D::PayToStop { cost } => e.set_item("cost", cost_text(cost))?,
                    D::PayUpkeep { cost, source } => {
                        e.set_item("cost", cost_text(cost))?;
                        e.set_item("card", one(*source))?;
                    }
                    // The Unagi's ward—waterbend: the artifacts and creatures tapped to help pay it.
                    D::PayWithObjects {
                        cost: bolt_core::game::s16::ObjectsCost::GrPcWaterbend,
                        ..
                    } => e.set_item("waterbend", true)?,
                    D::PayWard { cost, against } | D::PayOrCountered { cost, against } => {
                        e.set_item("cost", cost_text(cost))?;
                        e.set_item("card", one(*against))?;
                    }
                    D::PayWardLife { life, against } => {
                        e.set_item("life", *life)?;
                        e.set_item("card", one(*against))?;
                    }
                    D::PayWardDiscard { against } => e.set_item("card", one(*against))?,
                    D::EnterAsCopy { card } => e.set_item("card", one(*card))?,
                    // Lane EC: K'rrik's {B} or Phyrexian pips paid with life; `options` the counts.
                    D::LpEcPipsAsLife {
                        card,
                        phyrexian,
                        options,
                    } => {
                        e.set_item("card", one(*card))?;
                        e.set_item("phyrexian", *phyrexian)?;
                        let counts: Vec<u32> = options.iter().map(|&k| k as u32).collect();
                        e.set_item("options", counts)?;
                    }
                    D::ChooseDelve { card, max, .. } => {
                        e.set_item("card", one(*card))?;
                        e.set_item("max", *max)?;
                    }
                    D::ChooseCastX { card, max, .. } => {
                        e.set_item("card", one(*card))?;
                        e.set_item("max", *max)?;
                    }
                    D::LoseOrDiscard { n, .. } => e.set_item("life", *n)?,
                    D::Endure { n, .. } => e.set_item("x", *n)?,
                    D::Discard { left, optional, .. } => {
                        e.set_item("left", *left)?;
                        e.set_item("optional", *optional)?;
                    }
                    D::SacrificeAnother { source } => e.set_item("card", one(*source))?,
                    D::CommanderToCommandZone { card } if !hidden_commander => {
                        e.set_item("card", one(*card))?
                    }
                    D::AssignAsThoughUnblocked { card, .. } => e.set_item("card", one(*card))?,
                    D::ShockLand { card } => {
                        e.set_item("card", one(*card))?;
                        let life = g.def_of(*card).zones.shock_life; // 0: the usual 2
                        e.set_item("life", if life > 0 { life } else { 2 })?;
                    }
                    D::DiscardLandOrGraveyard { card } => e.set_item("card", one(*card))?,
                    D::RemoveCountersForCast {
                        card,
                        options,
                        chosen,
                        need,
                    } => {
                        e.set_item("card", one(*card))?;
                        let opts: Vec<((i64, i64), u8)> = options.iter().map(|&(c, k)| (one(c), k)).collect();
                        e.set_item("options", opts)?;
                        e.set_item("left", *need as usize - chosen.len())?;
                    }
                    D::ManaOfOneColor { n, .. } => e.set_item("n", *n)?,
                    D::UpkeepAddManaOrSacrifice { source, n, .. } => {
                        e.set_item("card", one(*source))?;
                        e.set_item("n", *n)?;
                    }
                    D::SacrificeCreaturesForCost { chosen, need, .. } => {
                        e.set_item("left", *need as usize - chosen.len())?;
                    }
                    D::SacrificeCreatures { left } => e.set_item("left", *left)?,
                    D::GrowSacrificeArtifactsForCost { chosen, x, .. } => {
                        e.set_item("left", *x as usize - chosen.len())?;
                    }
                    D::Search { what, .. } => e.set_item("what", format!("{what:?}"))?,
                    D::PutPicksOntoBattlefield { cards, left, .. } => {
                        e.set_item("cards", objs(cards))?;
                        e.set_item("left", *left)?;
                    }
                    // Deflecting Swat: the spell or ability whose target may change, and that target.
                    D::ChooseNewTarget { item, slot } => {
                        if let Some(it) = g.items.get(*item) {
                            e.set_item("card", one(it.source))?;
                            e.set_item("slot", *slot)?;
                            match it.targets.get(*slot as usize) {
                                Some(bolt_core::Chosen::Object(x, _)) => e.set_item("current", one(*x))?,
                                Some(bolt_core::Chosen::Player(q)) => {
                                    e.set_item("current_player", *q as i64)?
                                }
                                None => {}
                            }
                        }
                    }
                    // Venture: the dungeons or rooms each Mode(i) moves into.
                    D::ChooseDungeon { .. } => {
                        let names = [
                            "Lost Mine of Phandelver",
                            "Dungeon of the Mad Mage",
                            "Tomb of Annihilation",
                        ];
                        e.set_item("options", names.to_vec())?;
                    }
                    D::ChooseRoom { dungeon, from, .. } => {
                        let rooms = bolt_core::rooms(*dungeon);
                        let next: Vec<&str> = rooms[*from as usize]
                            .next
                            .iter()
                            .map(|&r| rooms[r as usize].name)
                            .collect();
                        e.set_item("options", next)?;
                    }
                    // Lonis: the revealed cards are public.
                    D::PutFromOpponentsTop { cards, .. } => e.set_item("cards", objs(cards))?,
                    // Sylvan Library: the drawn card in question (in the decider's hand).
                    D::SylvanPayOrTop { card, .. } if mine => e.set_item("card", one(*card))?,
                    // Riot: the creature that entered (public).
                    D::Riot { card } => e.set_item("card", one(*card))?,
                    // Comet Storm: the spell being kicked, and the most kicks the mana allows.
                    D::ChooseKickCount { card, max, .. } => {
                        e.set_item("card", one(*card))?;
                        e.set_item("max", *max)?;
                    }
                    D::Fabricate { n, .. } => e.set_item("x", *n)?,
                    D::LetDrawOrMill { x, .. } => e.set_item("x", *x)?,
                    // Jinnie Fay: how many tokens the event would create (public).
                    D::LpJnTokensInstead { tokens, .. } => e.set_item("n", tokens.len())?,
                    // Lane PB: what the choice is for, and the player it's about (public).
                    D::LpPbAsk { player, why, .. } => {
                        e.set_item("why", format!("{why:?}"))?;
                        e.set_item("player", *player)?;
                        // Pool-grow r5: what a `G5Pick` is for, Patriarch's Bidding's types and
                        // the card Aetherspouts asks about (all public).
                        if let (bolt_core::game::LpPbWhy::G5Pick, Some(k)) = (why, g.lppb.g5.pick.as_ref()) {
                            use bolt_core::game::grow5::G5PickKind;
                            e.set_item("g5", format!("{:?}", k.kind))?;
                            if k.kind == G5PickKind::ChooseType {
                                e.set_item("options", k.options.clone())?;
                            }
                            if k.kind == G5PickKind::TopOrBottom {
                                let next = k
                                    .cards
                                    .iter()
                                    .find(|c| !k.chosen.contains(c) && !k.bottom.contains(c));
                                if let Some(&c) = next {
                                    e.set_item("card", one(c))?;
                                }
                            }
                        }
                        // Pool-grow r13: what a `G13Pick` is for, Kindred Dominance's types, Pair
                        // o' Dice Lost's total and Plague of Vermin's life paid so far (all public).
                        if let (bolt_core::game::LpPbWhy::G13Pick, Some(k)) = (why, g.lppb.g13.pick.as_ref())
                        {
                            use bolt_core::game::grow13::G13PickKind;
                            e.set_item("g13", format!("{:?}", k.kind))?;
                            match k.kind {
                                G13PickKind::ChooseType => e.set_item("options", k.options.clone())?,
                                G13PickKind::GraveyardToHand if k.budget > 0 => e.set_item("x", k.budget)?,
                                G13PickKind::PayLife => e.set_item(
                                    "paid",
                                    k.paid[..(g.n_players as usize).min(k.paid.len())].to_vec(),
                                )?,
                                _ => {}
                            }
                        }
                    }
                    // Scuttlemutt (lane PD): the creature, and the color (WUBRG index) asked now.
                    D::LpPdColorsOfChoice { target, next, .. } => {
                        e.set_item("card", one(*target))?;
                        e.set_item("x", *next)?;
                    }
                    // Verdant Mastery (lane PD): the revealed lands left to place (public), the
                    // stage (0 an opponent's card, 1 which opponent, 2 yours) and the card given.
                    D::LpPdVerdantPlace {
                        cards, card, stage, ..
                    } => {
                        e.set_item("cards", objs(cards))?;
                        e.set_item("stage", *stage)?;
                        if let Some(c) = card {
                            e.set_item("card", one(*c))?;
                        }
                    }
                    // Notion Thief (lane MA): the player whose draw is being replaced (public).
                    D::MaNotionThief { player, .. } => e.set_item("player", *player)?,
                    // Myriad (lane MA): the player the copy attacks unless a planeswalker is picked.
                    D::MaMyriadAttack { player, .. } => e.set_item("player", *player)?,
                    _ => {}
                }
                // Push 4 core, lane P3 (game/w4c_p3.rs), for a view only: the cards revealed for an open
                // choice, what was chosen or answered so far, the kind being chosen and for which seat.
                // Public cards only; the network doesn't read it. The key is absent otherwise.
                if let Some(s) = g.w4cp3_shown() {
                    let c = PyDict::new(py);
                    c.set_item("revealed", objs(&s.cards))?;
                    let chosen: Vec<(usize, (i64, i64))> =
                        s.choices.iter().map(|&(q, x)| (q, one(x))).collect();
                    c.set_item("chosen", chosen)?;
                    c.set_item("answers", s.answers)?;
                    c.set_item("kind", s.kind)?;
                    c.set_item("seat", s.seat)?;
                    e.set_item("revealed_choice", c)?;
                }
                d.set_item("decision", e)?;
            }
            _ => d.set_item("decision", py.None())?,
        }
        d.set_item("result", self.result())?;
        let players = PyList::empty(py);
        for (p, pl) in g.players.iter().enumerate().take(g.n_players()) {
            let e = PyDict::new(py);
            e.set_item("life", pl.life)?;
            e.set_item("library", pl.library.len())?;
            e.set_item("hand_size", pl.hand.len())?;
            let hand: Option<Vec<(i64, i64)>> =
                (p == player).then(|| pl.hand.iter().map(|&c| card(c)).collect());
            e.set_item("hand", hand)?;
            let grave: Vec<(i64, i64)> = pl.graveyard.iter().map(|&c| card(c)).collect();
            e.set_item("graveyard", grave)?;
            e.set_item("lands_played", pl.lands_played)?;
            e.set_item("pool", pl.pool.len())?;
            // Floating mana by color (W U B R G C); "any" counts mana that can be any of several colors.
            let pc = PyDict::new(py);
            let mut counts = [0usize; 7];
            for m in &pl.pool {
                let n = m.colors.iter().filter(|&&b| b).count();
                let k = if n == 1 {
                    m.colors.iter().position(|&b| b).unwrap()
                } else if n == 0 {
                    5
                } else {
                    6
                };
                counts[k] += 1;
            }
            for (k, name) in ["W", "U", "B", "R", "G", "C", "any"].iter().enumerate() {
                pc.set_item(name, counts[k])?;
            }
            e.set_item("pool_colors", pc)?;
            // Commander: this player's command zone, (id, card, tax), and the combat damage they've
            // taken from each commander object, (commander id, card, its owner, damage).
            let command: Vec<(i64, i64, u32)> = g
                .command
                .iter()
                .filter(|&&c| g.obj(c).owner == p)
                .map(|&c| (id(c), g.obj(c).def as i64, 2 * g.obj(c).command_zone_casts as u32))
                .collect();
            e.set_item("command", command)?;
            let taken: Vec<(i64, i64, usize, i32)> = g
                .commander_damage_from
                .iter()
                .filter(|&&(_, q, _)| q == p)
                .map(|&(c, _, n)| (id(c), g.obj(c).def as i64, g.obj(c).owner, n))
                .collect();
            e.set_item("commander_damage", taken)?;
            // The tax on each of this player's commanders wherever it is (the command-zone tuple only
            // shows it there): (commander id, tax), 2 per earlier cast from the command zone.
            let tax: Vec<(i64, u32)> = g
                .commanders
                .iter()
                .chain(&g.partners)
                .flatten()
                .filter(|&&c| g.obj(c).owner == p)
                .map(|&c| (id(c), 2 * g.obj(c).command_zone_casts as u32))
                .collect();
            e.set_item("commander_tax", tax)?;
            // More than two seats: whether this player has left the game (CR 800.4a), and their
            // place once they have (None while in). Absent in two-player games.
            if g.n_players() > 2 {
                e.set_item("left", g.has_left(p))?;
                let k = g.placements[p];
                e.set_item("placement", if k > 0 { Some(k) } else { None })?;
                // Poison counters (CR 104.3d), every seat. Absent in two-player games.
                e.set_item("poison", g.players[p].poison)?;
            }
            players.append(e)?;
        }
        d.set_item("players", players)?;
        let commanders: Vec<(i64, usize)> = g
            .commanders
            .iter()
            .chain(&g.partners)
            .flatten()
            .map(|&c| (id(c), g.obj(c).owner))
            .collect();
        d.set_item("commanders", commanders)?;
        // Each player's starting life total (20, or 40 in Commander): the network scales life by it.
        d.set_item("starting_life", g.starting_life)?;
        // The monarch (CR 724): a seat, or None.
        d.set_item("monarch", g.monarch.map(|(p, _)| p))?;
        // More than two seats: who has the initiative (CR 725), a seat or None. Absent in two-player
        // games.
        if g.n_players() > 2 {
            d.set_item("initiative", g.initiative.map(|(p, _)| p))?;
        }
        let field = PyList::empty(py);
        for &c in &g.battlefield {
            let o = g.obj(c);
            let e = PyDict::new(py);
            e.set_item("id", id(c))?;
            e.set_item("card", seen(c))?;
            e.set_item("controller", o.controller)?;
            e.set_item("owner", o.owner)?;
            e.set_item("tapped", o.tapped)?;
            let t = g.types_of(c);
            e.set_item("creature", t.creature)?;
            e.set_item("land", t.land)?;
            if t.creature {
                e.set_item("power", g.power(c))?;
                e.set_item("toughness", g.toughness(c))?;
            }
            e.set_item("damage", o.damage)?;
            e.set_item("counters", o.counters)?;
            e.set_item("loyalty", o.loyalty)?;
            // A battle (CR 310): its defense counters and its protector (None if not a battle).
            e.set_item("battle", t.battle)?;
            e.set_item("defense", if t.battle { o.defense } else { 0 })?;
            e.set_item("protector", g.battle_protector(c))?;
            e.set_item("attached_to", o.attached_to.map(|(a, _)| id(a)))?;
            e.set_item("entered_turn", o.since_turn)?;
            // A transformed double-faced permanent shows its back face (`card` stays the card).
            e.set_item("transformed", o.transformed)?;
            // Face down (manifest dread): a 2/2 with no name; `card` is -2 for the other player.
            e.set_item("face_down", o.face_down)?;
            field.append(e)?;
        }
        d.set_item("battlefield", field)?;
        let exile: Vec<(i64, i64)> = g.exile.iter().map(|&c| card(c)).collect();
        d.set_item("exile", exile)?;
        let stack: Vec<(i64, i64, usize)> = g
            .items
            .iter()
            .map(|i| (id(i.source), seen(i.source), i.controller))
            .collect();
        d.set_item("stack", stack)?;
        d.set_item("legal_actions", self.legal_actions())?;
        // The card behind each object a move names (-1 where the slot isn't an object), so a move
        // that names a card the player can't otherwise see (a library search) still says which.
        let legal_cards: Vec<(i64, i64, i64)> = self
            .legal
            .iter()
            .map(|a| {
                let o = objects(a).map(|c| c.map_or(-1, seen));
                (o[0], o[1], o[2])
            })
            .collect();
        d.set_item("legal_cards", legal_cards)?;
        match &g.combat {
            Some(c) => {
                let e = PyDict::new(py);
                e.set_item(
                    "attackers",
                    c.attackers.iter().map(|&a| id(a)).collect::<Vec<_>>(),
                )?;
                let blocks: Vec<(i64, i64)> = c.blocks.iter().map(|&(b, a)| (id(b), id(a))).collect();
                e.set_item("blocks", blocks)?;
                if g.n_players() > 2 {
                    // More than two seats: the player attacked this combat (combat-lite; under
                    // multi_combat the next seat, see "attacked"), and each attacker's own
                    // defending player (attacker id, seat), empty under combat-lite. Absent in
                    // two-player games.
                    e.set_item("defender", g.defender())?;
                    let attacked: Vec<(i64, usize)> = c.attacked.iter().map(|&(a, q)| (id(a), q)).collect();
                    e.set_item("attacked", attacked)?;
                }
                d.set_item("combat", e)?;
            }
            None => d.set_item("combat", py.None())?,
        }
        Ok(d)
    }

    fn __repr__(&self) -> String {
        format!(
            "Game(turn={}, step={:?}, life={:?}, pending={})",
            self.g.turn,
            self.g.step,
            [self.g.players[0].life, self.g.players[1].life],
            pending(&self.g.pending).0
        )
    }
}

/// A played game stops here as "timeout": some boards can never end (two Herald of Eternal Dawn,
/// "you can't lose the game"), and real games end long before (see docs/engine/QUESTIONS.md).
const MAX_TURNS: u32 = 200;

/// Plays a whole game with the rules-based baseline on both sides, in Rust. Returns the result
/// ("p0", "p1", "draw", or "timeout" past 200 turns) and the number of turns.
#[pyfunction]
#[pyo3(signature = (deck_a, deck_b, seed, first = 0))]
fn play_baseline(
    deck_a: Vec<usize>,
    deck_b: Vec<usize>,
    seed: u64,
    first: usize,
) -> PyResult<(&'static str, u32)> {
    let mut g = Game::new(deck_a, deck_b, seed, first, "FDN")?;
    for _ in 0..100_000 {
        if g.g.is_over() {
            return Ok((g.result().expect("over"), g.g.turn));
        }
        if g.g.turn > MAX_TURNS {
            return Ok(("timeout", g.g.turn));
        }
        let a = bolt_core::baseline::choose(&g.g, &g.legal);
        g.g.apply(a).map_err(|e| PyValueError::new_err(e.to_string()))?;
        g.refresh();
    }
    Err(PyValueError::new_err(format!(
        "seed {seed}: no result after 100,000 actions"
    )))
}

fn check_decks(a: &[usize], b: &[usize], first: usize) -> PyResult<()> {
    let mask = bolt_cards::supported_mask();
    for &c in a.iter().chain(b) {
        if c >= mask.len() || !mask[c] {
            return Err(PyValueError::new_err(format!(
                "card {c} is not a supported FDN card"
            )));
        }
    }
    if first > 1 {
        return Err(PyValueError::new_err("first must be 0 or 1"));
    }
    Ok(())
}

/// Plays many whole games in Rust, on up to `threads` threads, with Python's lock released.
///
/// `jobs` is a list of `(deck_a, deck_b, seed, first)`; deck_a is player 0. `pilot` is
/// "baseline" (the rules-based player) or "smart" (plays each of `candidates` moves out
/// `rollouts` times before choosing). Returns `(result, turns)` per job, in order, with result
/// "p0", "p1", "draw", "timeout", or "error" if the engine panicked.
#[pyfunction]
#[pyo3(signature = (jobs, pilot = "smart", rollouts = 1, candidates = 2, threads = 8))]
fn play_games(
    py: Python<'_>,
    jobs: Vec<(Vec<usize>, Vec<usize>, u64, usize)>,
    pilot: &str,
    rollouts: u32,
    candidates: usize,
    threads: usize,
) -> PyResult<Vec<(&'static str, u32)>> {
    let pilot = match pilot {
        "baseline" => bolt_cards::play::Pilot::Baseline,
        "smart" => bolt_cards::play::Pilot::Smart(bolt_core::rollout::Config {
            rollouts,
            max_candidates: candidates,
            ..Default::default()
        }),
        p => {
            return Err(PyValueError::new_err(format!(
                "unknown pilot {p:?}: baseline or smart"
            )))
        }
    };
    let mut js = Vec::with_capacity(jobs.len());
    for (a, b, seed, first) in jobs {
        check_decks(&a, &b, first)?;
        js.push(bolt_cards::play::Job { a, b, seed, first });
    }
    let out = py.detach(|| bolt_cards::play::play_many(&js, &pilot, threads));
    Ok(out.into_iter().map(|r| (r.result, r.turns)).collect())
}

fn card_set(set: &str) -> PyResult<&'static bolt_cards::CardSet> {
    bolt_cards::set(&set.to_uppercase()).ok_or_else(|| PyValueError::new_err(format!("unknown set {set:?}")))
}

/// Every card name, by card number: the set's cards in model order, then tokens.
#[pyfunction]
#[pyo3(signature = (set = "FDN"))]
fn card_names(set: &str) -> PyResult<Vec<String>> {
    Ok(card_set(set)?.defs.iter().map(|d| d.name.clone()).collect())
}

/// One token: `(card_id, name, power, toughness, colors as "WUBRG" letters, types)`.
type TokenInfo = (usize, String, i32, i32, String, Vec<String>);

/// The set's tokens.
#[pyfunction]
#[pyo3(signature = (set = "FDN"))]
fn token_info(set: &str) -> PyResult<Vec<TokenInfo>> {
    let cs = card_set(set)?;
    Ok(cs
        .defs
        .iter()
        .enumerate()
        .filter(|&(i, _)| cs.is_token(i))
        .map(|(i, d)| {
            let colors: String = "WUBRG"
                .chars()
                .zip(d.colors.iter())
                .filter(|(_, &on)| on)
                .map(|(c, _)| c)
                .collect();
            let t = &d.types;
            let types: Vec<String> = [
                (t.artifact, "Artifact"),
                (t.enchantment, "Enchantment"),
                (t.creature, "Creature"),
                (t.land, "Land"),
            ]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, n)| n.to_string())
            .collect();
            (i, d.name.clone(), d.power, d.toughness, colors, types)
        })
        .collect())
}

/// The card number of an FDN card, by exact name.
#[pyfunction]
fn index_of(name: &str) -> PyResult<usize> {
    bolt_cards::index_of(name).ok_or_else(|| PyValueError::new_err(format!("no FDN card named {name:?}")))
}

/// Names of the FDN cards the engine supports (all 286).
#[pyfunction]
fn supported() -> Vec<&'static str> {
    bolt_cards::supported()
}

/// The problems with a Commander deck in `set` (empty if it's legal): commanders, size, singleton,
/// color identity. `deck` is the cards besides the commanders.
#[pyfunction]
#[pyo3(signature = (commanders, deck, set = "CMD"))]
fn commander_deck_problems(commanders: Vec<usize>, deck: Vec<usize>, set: &str) -> PyResult<Vec<String>> {
    Ok(bolt_cards::commander_deck_problems_for(
        card_set(set)?,
        &commanders,
        &deck,
    ))
}

/// Whether each card number of `set` (tokens excluded) is fully scripted.
#[pyfunction]
#[pyo3(signature = (set = "FDN"))]
fn supported_mask(set: &str) -> PyResult<Vec<bool>> {
    Ok(card_set(set)?.supported.clone())
}

/// One card's scripted abilities, read-only (for the encoder's frozen effect tags,
/// `scripts/build_effect_tags.py`): `(name, supported, effects, targets, debug)`. `effects` and
/// `targets` are the Debug strings of every effect and target filter of its abilities (spell, modes,
/// kicked and overload spells, the Omen half, triggers, activated and loyalty abilities, modal
/// abilities' modes); `debug` is the whole CardDef's Debug string (its static fields).
type CardEffects = (String, bool, Vec<String>, Vec<String>, String);

fn collect_ability(a: &bolt_core::Ability, effects: &mut Vec<String>, targets: &mut Vec<String>) {
    effects.extend(a.effects.iter().map(|e| format!("{e:?}")));
    targets.extend(a.targets.iter().map(|f| format!("{f:?}")));
    for m in &a.modes {
        collect_ability(m, effects, targets);
    }
}

/// Every card's scripted abilities (see [`CardEffects`]), by card number: cards, then tokens.
#[pyfunction]
#[pyo3(signature = (set = "FDN"))]
fn card_effects(set: &str) -> PyResult<Vec<CardEffects>> {
    let cs = card_set(set)?;
    Ok(cs
        .defs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (mut effects, mut targets) = (Vec::new(), Vec::new());
            let mut abilities: Vec<&bolt_core::Ability> = Vec::new();
            abilities.extend(d.spell.iter());
            abilities.extend(d.modes.iter());
            abilities.extend(d.kicked_spell.iter());
            abilities.extend(d.overload_spell.iter());
            abilities.extend(d.omen.iter().map(|o| &o.spell));
            abilities.extend(d.triggers.iter().map(|t| &t.ability));
            abilities.extend(d.activated.iter().map(|a| &a.ability));
            abilities.extend(d.loyalty_abilities.iter().map(|(_, a)| a));
            abilities.extend(d.your_planeswalkers_have_loyalty.iter().map(|(_, a)| a));
            for a in abilities {
                collect_ability(a, &mut effects, &mut targets);
            }
            let supported = cs.is_token(i) || cs.supported.get(i).copied().unwrap_or(true);
            (d.name.clone(), supported, effects, targets, format!("{d:?}"))
        })
        .collect())
}

#[pymodule]
fn bolt_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Game>()?;
    m.add_function(wrap_pyfunction!(card_names, m)?)?;
    m.add_function(wrap_pyfunction!(token_info, m)?)?;
    m.add_function(wrap_pyfunction!(commander_deck_problems, m)?)?;
    m.add_function(wrap_pyfunction!(supported_mask, m)?)?;
    m.add_function(wrap_pyfunction!(card_effects, m)?)?;
    m.add_function(wrap_pyfunction!(play_baseline, m)?)?;
    m.add_function(wrap_pyfunction!(play_games, m)?)?;
    m.add_function(wrap_pyfunction!(index_of, m)?)?;
    m.add_function(wrap_pyfunction!(supported, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
