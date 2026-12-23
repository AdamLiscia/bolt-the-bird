//! Lane LS: loop shortcuts (CR 732) and "activate N times".
//!
//! Nothing here runs unless a caller builds a [`Loops`] tracker and feeds it the game's moves
//! ([`Loops::before`] / [`Loops::after`] around each `Game::apply`). The tracker is kept outside
//! [`Game`] (bolt-py holds it as `Option<Box<Loops>>`), so a game without one is byte-identical to
//! the engine before this lane: same legal actions, same random draws, same records.
//!
//! **Detection.** At each of a tracked seat's *anchors* (its own priority, with an empty stack and
//! nothing waiting) the tracker takes a [`Signature`]: every card outside the libraries, keyed by
//! card identity, zone, owner, controller, tapped / face-down / attached-to and a few "used this
//! turn" flags, as a sorted multiset (never by `ObjId`, which a bounced and recast card changes).
//! Growing quantities are left out of it and measured instead ([`Quant`]): life, poison, energy,
//! mana pools, power, toughness and counters, tokens on the battlefield, library sizes, opponents'
//! graveyards, spells and commander casts. A loop is a return to an earlier anchor's signature
//! reached through that seat's own moves alone, with a non-zero change in the measured quantities.
//! The trail resets on: a different turn or step, any random draw (the engine's RNG moving), a card
//! drawn, any library change other than its top cards going to a graveyard (searches, reveals,
//! cards put into a library), and any move by another seat other than passing priority.
//!
//! **Replay.** A batch replays the recorded moves through `Game::apply`, matching each recorded
//! move to a legal action now by its canonical form (the same kind and numbers, the same card
//! identities in the same zones). Each iteration starts from a snapshot of the game; an iteration
//! that can't be matched, or that would cost the seat the game (life, poison, an empty library,
//! the per-turn resolution cap), is rolled back to the snapshot and the batch stops there.
//!
//! **Opponents (CR 732.2).** The first time each opponent gets priority in a batch the batch waits
//! ([`BatchStatus::Waiting`]): that is a real priority window, answered by the opponent's normal
//! pilot or person. Passing accepts the shortcut ([`Loops::window_pass`]) and the batch goes on
//! with opponents passing; any other move ends it ([`Loops::opponent_acted`]).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use crate::game::{Action, Event, Game, ObjId, Pending, PlayerId, Zone, RESOLUTIONS_PER_TURN};

/// The most iterations one batch runs ("max safe" and "until dead" included).
pub const MAX_ITERATIONS: u32 = 1000;
/// A batch stops after this long (a loop that grows the mana pool slows every later step).
pub const BATCH_TIME: Duration = Duration::from_secs(20);
/// Moves kept on a seat's trail since its last reset; past it the trail starts over.
const MAX_TRAIL: usize = 4000;
/// Anchors kept on a seat's trail.
const MAX_ANCHORS: usize = 96;

// ------------------------------------------------------------------------------------- identity

/// A card as the loop sees it: identity, never `ObjId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonObj {
    pub def: usize,
    pub zone: u8,
    pub owner: u8,
    pub controller: u8,
    pub tapped: bool,
    pub token: bool,
    pub face_down: bool,
}

fn canon(g: &Game, id: ObjId) -> CanonObj {
    let o = g.obj(id);
    CanonObj {
        def: o.def,
        zone: o.zone as u8,
        owner: o.owner as u8,
        controller: o.controller as u8,
        tapped: o.tapped,
        token: g.def_of(id).token || o.copy_token,
        face_down: o.face_down,
    }
}

/// One card in a [`Signature`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct SigObj {
    c: CanonObj,
    attached: Option<usize>,
    /// Bits: summoning sick, used once, activated this turn, loyalty used this turn, transformed,
    /// filter used this turn.
    flags: u8,
}

/// The state with growing quantities left out, as a sorted multiset of [`SigObj`] plus a few
/// numbers. Two equal signatures are the same position for a loop.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signature {
    scalars: Vec<i64>,
    objs: Vec<SigObj>,
}

/// Whether `seat` is at a loop anchor: its own priority, the stack empty and nothing waiting.
pub fn at_anchor(g: &Game, seat: PlayerId) -> bool {
    !g.is_over()
        && g.pending == Pending::Priority(seat)
        && g.chooser() == Some(seat)
        && g.items.is_empty()
        && g.triggered.is_empty()
        && g.decision.is_none()
        && g.choosing.is_none()
        && g.resolving.is_none()
        && g.mode_pending.is_none()
}

/// `seat`'s signature of the game now.
pub fn signature(g: &Game, seat: PlayerId) -> Signature {
    let n = g.n_players();
    let mut scalars = vec![
        g.turn as i64,
        g.step as u8 as i64,
        g.active as i64,
        g.combat.is_some() as i64,
    ];
    for q in 0..n {
        scalars.push(g.players[q].lands_played as i64);
        scalars.push(g.has_left(q) as i64);
    }
    if g.w3cn.on {
        // Speed changes what "Max speed —" cards do (game/w3c_n.rs).
        scalars.extend((0..n).map(|q| g.speed(q) as i64));
    }
    let mut objs = Vec::new();
    let mut push = |id: ObjId| {
        let o = g.obj(id);
        let c = canon(g, id);
        if c.token && o.zone == Zone::Battlefield {
            return; // tokens are counted, not matched (a growing quantity)
        }
        let bits = [
            o.since_turn == g.turn,
            o.used_once,
            o.activated_turn == Some(g.turn),
            o.loyalty_turn == g.turn,
            o.transformed,
            o.filter_used_turn == g.turn,
        ];
        let flags = bits
            .iter()
            .enumerate()
            .fold(0u8, |f, (i, &b)| f | ((b as u8) << i));
        let attached = o.attached_to.map(|(h, _)| g.obj(h).def);
        objs.push(SigObj { c, attached, flags });
    };
    for &id in g
        .battlefield
        .iter()
        .chain(&g.exile)
        .chain(&g.command)
        .chain(&g.stack)
    {
        push(id);
    }
    for q in 0..n {
        for &id in &g.players[q].hand {
            push(id);
        }
    }
    // Your own graveyard is part of the position; opponents' graveyards grow (mill) and are counted.
    for &id in &g.players[seat].graveyard {
        push(id);
    }
    objs.sort_unstable();
    Signature { scalars, objs }
}

// ------------------------------------------------------------------------------------ quantities

/// The growing quantities a signature leaves out, measured. Also used for deltas (after − before).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quant {
    pub life: Vec<i64>,
    pub poison: Vec<i64>,
    pub energy: Vec<i64>,
    /// Floating mana per seat: W U B R G C, and mana of a choice of colors.
    pub pool: Vec<[i64; 7]>,
    /// Mana kept apart from the pool, spendable only on some things (Food Chain's, Dragon mana).
    pub restricted: Vec<i64>,
    pub library: Vec<i64>,
    pub graveyard: Vec<i64>,
    pub spells_cast: Vec<i64>,
    pub commander_casts: Vec<i64>,
    /// Per (card name, controller) on the battlefield, tokens left out: power, toughness, +1/+1
    /// counters, loyalty.
    pub perms: BTreeMap<(String, usize), [i64; 4]>,
    /// Tokens on the battlefield per (name, controller).
    pub tokens: BTreeMap<(String, usize), i64>,
}

pub fn measure(g: &Game) -> Quant {
    let n = g.n_players();
    let mut q = Quant::default();
    for p in 0..n {
        let pl = &g.players[p];
        q.life.push(pl.life as i64);
        q.poison.push(pl.poison as i64);
        q.energy.push(pl.energy as i64);
        let mut pool = [0i64; 7];
        for m in &pl.pool {
            let k = m.colors.iter().filter(|&&b| b).count();
            let i = match k {
                0 => 5,
                1 => m.colors.iter().position(|&b| b).unwrap(),
                _ => 6,
            };
            pool[i] += 1;
        }
        q.pool.push(pool);
        let now = |turn: u32, step: crate::game::Step| turn == g.turn && step == g.step;
        let mut r = 0i64;
        let (n, turn, step) = g.creature_spell_mana[p];
        if now(turn, step) {
            r += n as i64;
        }
        let (by_color, turn, step) = g.creature_color_mana[p];
        if now(turn, step) {
            r += by_color.iter().map(|&x| x as i64).sum::<i64>();
        }
        r += g
            .rmana
            .pool
            .iter()
            .filter(|e| e.0 == p && now(e.4, e.5))
            .map(|e| e.3 as i64)
            .sum::<i64>();
        q.restricted.push(r);
        q.library.push(pl.library.len() as i64);
        q.graveyard.push(pl.graveyard.len() as i64);
        q.spells_cast.push(g.spells_cast[p] as i64);
        q.commander_casts.push(g.commander_casts[p] as i64);
    }
    for &id in &g.battlefield {
        let o = g.obj(id);
        let name = if o.face_down {
            "a face-down creature".to_string()
        } else {
            g.def_of(id).name.clone()
        };
        if g.def_of(id).token || o.copy_token {
            *q.tokens.entry((name, o.controller)).or_default() += 1;
            continue;
        }
        let e = q.perms.entry((name, o.controller)).or_default();
        if g.types_of(id).creature {
            e[0] += g.power(id) as i64;
            e[1] += g.toughness(id) as i64;
        }
        e[2] += o.counters as i64;
        e[3] += o.loyalty as i64;
    }
    q
}

fn sub_vec(a: &[i64], b: &[i64]) -> Vec<i64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}

impl Quant {
    /// `self − before`.
    pub fn minus(&self, before: &Quant) -> Quant {
        let mut perms = BTreeMap::new();
        for k in self.perms.keys().chain(before.perms.keys()) {
            let a = self.perms.get(k).copied().unwrap_or_default();
            let b = before.perms.get(k).copied().unwrap_or_default();
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
            if d != [0; 4] {
                perms.insert(k.clone(), d);
            }
        }
        let mut tokens = BTreeMap::new();
        for k in self.tokens.keys().chain(before.tokens.keys()) {
            let d = self.tokens.get(k).copied().unwrap_or(0) - before.tokens.get(k).copied().unwrap_or(0);
            if d != 0 {
                tokens.insert(k.clone(), d);
            }
        }
        Quant {
            life: sub_vec(&self.life, &before.life),
            poison: sub_vec(&self.poison, &before.poison),
            energy: sub_vec(&self.energy, &before.energy),
            pool: self
                .pool
                .iter()
                .zip(&before.pool)
                .map(|(a, b)| std::array::from_fn(|i| a[i] - b[i]))
                .collect(),
            restricted: sub_vec(&self.restricted, &before.restricted),
            library: sub_vec(&self.library, &before.library),
            graveyard: sub_vec(&self.graveyard, &before.graveyard),
            spells_cast: sub_vec(&self.spells_cast, &before.spells_cast),
            commander_casts: sub_vec(&self.commander_casts, &before.commander_casts),
            perms,
            tokens,
        }
    }

    /// Whether every quantity is zero (a delta that changes nothing).
    pub fn is_zero(&self) -> bool {
        let z = |v: &[i64]| v.iter().all(|&x| x == 0);
        z(&self.life)
            && z(&self.poison)
            && z(&self.energy)
            && self.pool.iter().all(|p| p.iter().all(|&x| x == 0))
            && z(&self.restricted)
            && z(&self.library)
            && z(&self.graveyard)
            && self.perms.is_empty()
            && self.tokens.is_empty()
        // spells and commander casts alone don't make a loop worth offering
    }

    /// Mana in `seat`'s pool (all colors).
    pub fn mana(&self, seat: PlayerId) -> i64 {
        self.pool.get(seat).map_or(0, |p| p.iter().sum())
    }

    /// No quantity of `seat`'s shrinks: life, mana, energy, library, power, toughness, counters,
    /// tokens; and no poison gained. Such a loop can repeat without running out of anything.
    pub fn unbounded_for(&self, seat: PlayerId) -> bool {
        self.life.get(seat).is_none_or(|&x| x >= 0)
            && self.poison.get(seat).is_none_or(|&x| x <= 0)
            && self.energy.get(seat).is_none_or(|&x| x >= 0)
            && self.pool.get(seat).is_none_or(|p| p.iter().all(|&x| x >= 0))
            && self.library.get(seat).is_none_or(|&x| x >= 0)
            && self.restricted.get(seat).is_none_or(|&x| x >= 0)
            && self
                .perms
                .iter()
                .all(|((_, c), d)| *c != seat || d.iter().all(|&x| x >= 0))
            && self.tokens.iter().all(|((_, c), d)| *c != seat || *d >= 0)
    }

    /// Whether repeating it moves some opponent of `seat` toward losing (life or poison).
    pub fn hurts_opponent(&self, seat: PlayerId) -> bool {
        self.life.iter().enumerate().any(|(q, &x)| q != seat && x < 0)
            || self.poison.iter().enumerate().any(|(q, &x)| q != seat && x > 0)
    }

    /// A short English summary, from `seat`'s point of view, e.g. "+7 power on Viridian Joiner,
    /// +5 mana (G), opponent −2 life".
    pub fn text(&self, seat: PlayerId) -> String {
        let mut parts: Vec<String> = Vec::new();
        let who = |q: usize| {
            if q == seat {
                "you".to_string()
            } else if self.life.len() == 2 {
                "opponent".to_string()
            } else {
                format!("seat {q}")
            }
        };
        let signed = |x: i64| {
            if x >= 0 {
                format!("+{x}")
            } else {
                format!("\u{2212}{}", -x)
            }
        };
        if let Some(p) = self.pool.get(seat) {
            let total: i64 = p.iter().sum();
            if p.iter().any(|&x| x != 0) {
                let cols: Vec<&str> = ["W", "U", "B", "R", "G", "C", "any"]
                    .iter()
                    .zip(p)
                    .filter(|(_, &x)| x != 0)
                    .map(|(c, _)| *c)
                    .collect();
                parts.push(format!("{} mana ({})", signed(total), cols.join("")));
            }
        }
        if let Some(&r) = self.restricted.get(seat) {
            if r != 0 {
                parts.push(format!("{} restricted mana", signed(r)));
            }
        }
        for ((name, c), d) in &self.perms {
            let on = if *c == seat {
                name.clone()
            } else {
                format!("{name} ({})", who(*c))
            };
            if d[0] != 0 {
                parts.push(format!("{} power on {on}", signed(d[0])));
            }
            if d[1] != 0 && d[1] != d[0] {
                parts.push(format!("{} toughness on {on}", signed(d[1])));
            }
            if d[2] != 0 {
                parts.push(format!("{} +1/+1 counters on {on}", signed(d[2])));
            }
            if d[3] != 0 {
                parts.push(format!("{} loyalty on {on}", signed(d[3])));
            }
        }
        for ((name, c), d) in &self.tokens {
            let s = if d.abs() == 1 { "" } else { "s" };
            let mine = if *c == seat {
                String::new()
            } else {
                format!(" for {}", who(*c))
            };
            parts.push(format!("{} {name} token{s}{mine}", signed(*d)));
        }
        for (q, &x) in self.life.iter().enumerate() {
            if x != 0 {
                parts.push(format!("{} {} life", who(q), signed(x)));
            }
        }
        for (q, &x) in self.poison.iter().enumerate() {
            if x != 0 {
                parts.push(format!("{} {} poison", who(q), signed(x)));
            }
        }
        for (q, &x) in self.energy.iter().enumerate() {
            if x != 0 {
                parts.push(format!("{} {} energy", who(q), signed(x)));
            }
        }
        for (q, &x) in self.library.iter().enumerate() {
            if x != 0 {
                parts.push(format!("{} {} cards in library", who(q), signed(x)));
            }
        }
        if parts.is_empty() {
            "no change".into()
        } else {
            parts.join(", ")
        }
    }

    /// The delta as JSON (only non-zero entries; seats as strings). See the lane LS api_shape.md.
    pub fn json(&self) -> String {
        let mut o = String::from("{");
        let mut first = true;
        let mut field = |o: &mut String, k: &str, v: String| {
            if !first {
                o.push(',');
            }
            first = false;
            let _ = write!(o, "\"{k}\":{v}");
        };
        let seats = |v: &[i64]| {
            let items: Vec<String> = v
                .iter()
                .enumerate()
                .filter(|(_, &x)| x != 0)
                .map(|(q, x)| format!("\"{q}\":{x}"))
                .collect();
            format!("{{{}}}", items.join(","))
        };
        for (k, v) in [
            ("life", &self.life),
            ("poison", &self.poison),
            ("energy", &self.energy),
            ("library", &self.library),
            ("restricted_mana", &self.restricted),
            ("graveyard", &self.graveyard),
            ("spells_cast", &self.spells_cast),
            ("commander_casts", &self.commander_casts),
        ] {
            field(&mut o, k, seats(v));
        }
        let mut mana = Vec::new();
        for (q, p) in self.pool.iter().enumerate() {
            if p.iter().any(|&x| x != 0) {
                let cols: Vec<String> = ["W", "U", "B", "R", "G", "C", "any"]
                    .iter()
                    .zip(p)
                    .filter(|(_, &x)| x != 0)
                    .map(|(c, x)| format!("\"{c}\":{x}"))
                    .collect();
                mana.push(format!(
                    "\"{q}\":{{{},\"total\":{}}}",
                    cols.join(","),
                    p.iter().sum::<i64>()
                ));
            }
        }
        field(&mut o, "mana", format!("{{{}}}", mana.join(",")));
        let rows = |idx: usize| {
            let v: Vec<String> = self
                .perms
                .iter()
                .filter(|(_, d)| d[idx] != 0)
                .map(|((n, c), d)| format!("{{\"card\":{},\"controller\":{c},\"amount\":{}}}", js(n), d[idx]))
                .collect();
            format!("[{}]", v.join(","))
        };
        let (pw, tg, ct, ly) = (rows(0), rows(1), rows(2), rows(3));
        field(&mut o, "power", pw);
        field(&mut o, "toughness", tg);
        field(&mut o, "counters", ct);
        field(&mut o, "loyalty", ly);
        let toks: Vec<String> = self
            .tokens
            .iter()
            .map(|((n, c), d)| format!("{{\"card\":{},\"controller\":{c},\"amount\":{d}}}", js(n)))
            .collect();
        field(&mut o, "tokens", format!("[{}]", toks.join(",")));
        o.push('}');
        o
    }
}

/// A JSON string literal.
pub fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// --------------------------------------------------------------------------------------- moves

/// An action with every object replaced by `ObjId(0)`, and the objects it named, in order.
pub fn split(a: Action) -> (Action, [Option<ObjId>; 3]) {
    use Action::*;
    let z = ObjId(0);
    let one = |c| [Some(c), None, None];
    match a {
        Bottom(c) => (Bottom(z), one(c)),
        PlayLand(c) => (PlayLand(z), one(c)),
        Cast(c) => (Cast(z), one(c)),
        Activate(c, n) => (Activate(z, n), one(c)),
        ActivateWith(c, n, v) => (ActivateWith(z, n, z), [Some(c), Some(v), None]),
        CastKicked(c) => (CastKicked(z), one(c)),
        CastWith(c, x) => (CastWith(z, z), [Some(c), Some(x), None]),
        CastFlashback(c) => (CastFlashback(z), one(c)),
        CastModal(c, m) => (CastModal(z, m), one(c)),
        CastAlternative(c) => (CastAlternative(z), one(c)),
        CastX(c, x) => (CastX(z, x), one(c)),
        AttackPlaneswalker(c, w) => (AttackPlaneswalker(z, z), [Some(c), Some(w), None]),
        Loyalty(c, n) => (Loyalty(z, n), one(c)),
        ActivateX { id, n, victim, x } => (
            ActivateX {
                id: z,
                n,
                victim: victim.map(|_| z),
                x,
            },
            [Some(id), victim, None],
        ),
        Target(crate::game::Target::Object(c)) => (Target(crate::game::Target::Object(z)), one(c)),
        Pick(c) => (Pick(z), one(c)),
        Attack(c) => (Attack(z), one(c)),
        Block { blocker, attacker } => (
            Block {
                blocker: z,
                attacker: z,
            },
            [Some(blocker), Some(attacker), None],
        ),
        Discard(c) => (Discard(z), one(c)),
        CastFromGraveyard(c) => (CastFromGraveyard(z), one(c)),
        CastFromGraveyardAs(c, t) => (CastFromGraveyardAs(z, t), one(c)),
        TapForMana(c, col) => (TapForMana(z, col), one(c)),
        CastHarmonize(c, x) => (CastHarmonize(z, z), [Some(c), Some(x), None]),
        CastOmen(c) => (CastOmen(z), one(c)),
        AttackPlayer(c, p) => (AttackPlayer(z, p), one(c)),
        other => (other, [None, None, None]),
    }
}

/// One recorded move of a loop: who made it, its shape, the canonical cards it named, and the
/// cards of the cycle it showed (its own and those that triggered or were cast as it resolved).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecStep {
    pub chooser: PlayerId,
    pub shape: Action,
    pub objs: [Option<CanonObj>; 3],
    pub cards: Vec<String>,
}

impl RecStep {
    fn is_pass(&self) -> bool {
        self.shape == Action::PassPriority
    }
}

fn rec_step(g: &Game, chooser: PlayerId, a: Action) -> RecStep {
    let (shape, ids) = split(a);
    let mut cards = Vec::new();
    for id in ids.iter().flatten() {
        cycle_card(g, *id, &mut cards);
    }
    RecStep {
        chooser,
        shape,
        objs: ids.map(|o| o.map(|id| canon(g, id))),
        cards,
    }
}

/// Adds `id`'s name to the cycle's cards (basic lands and face-down cards left out).
fn cycle_card(g: &Game, id: ObjId, out: &mut Vec<String>) {
    let d = g.def_of(id);
    if g.obj(id).face_down || (d.types.basic && d.types.land) {
        return;
    }
    if !out.contains(&d.name) {
        out.push(d.name.clone());
    }
}

/// The legal action now that matches `step` (the first, if several identical cards would).
pub fn find_match(g: &Game, legal: &[Action], step: &RecStep) -> Option<Action> {
    legal.iter().copied().find(|&a| {
        let (shape, ids) = split(a);
        shape == step.shape && ids.map(|o| o.map(|id| canon(g, id))) == step.objs
    })
}

fn describe(g: &Game, step: &RecStep) -> String {
    let card = step.objs[0].map(|c| g.defs[c.def].name.clone());
    let kind = format!("{:?}", step.shape);
    let kind = kind.split(['(', ' ', '{']).next().unwrap_or("").to_string();
    match card {
        Some(n) => format!("{kind} {n}"),
        None => kind,
    }
}

// ------------------------------------------------------------------------------------- tracker

/// How a loop came to be known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Detected,
    Recorded,
    Activation,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Detected => "detected",
            Source::Recorded => "recorded",
            Source::Activation => "activation",
        }
    }
}

/// A loop a seat can repeat from the position `sig`.
#[derive(Clone, Debug)]
pub struct Loop {
    pub id: u32,
    pub seat: PlayerId,
    pub sig: Signature,
    pub steps: Vec<RecStep>,
    pub delta: Quant,
    /// The cycle's cards in the order they first showed up.
    pub cards: Vec<String>,
    pub source: Source,
    pub turn: u32,
}

impl Loop {
    /// The cycle's distinct card names, sorted and `|`-joined: the stable part of the loop key
    /// (the service appends `#` and the seat's deck key).
    pub fn key_names(&self) -> String {
        let mut v = self.cards.clone();
        v.sort();
        v.dedup();
        v.join("|")
    }

    pub fn unbounded(&self) -> bool {
        self.delta.unbounded_for(self.seat)
    }

    /// The repeat choices offered for it.
    pub fn choices_json(&self) -> String {
        let dead = if self.delta.hurts_opponent(self.seat) {
            ",\"until_dead\""
        } else {
            ""
        };
        format!("[1,2,3,5,10,20,50,\"max_safe\"{dead}]")
    }

    pub fn json(&self) -> String {
        let cards: Vec<String> = self.cards.iter().map(|c| js(c)).collect();
        format!(
            "{{\"loop_id\":\"L{}\",\"seat\":{},\"key_names\":{},\"source\":\"{}\",\"cards\":[{}],\"steps\":{},\"delta\":{},\"delta_text\":{},\"unbounded\":{},\"choices\":{},\"custom\":true,\"turn\":{}}}",
            self.id,
            self.seat,
            js(&self.key_names()),
            self.source.name(),
            cards.join(","),
            self.steps.len(),
            self.delta.json(),
            js(&self.delta.text(self.seat)),
            self.unbounded(),
            self.choices_json(),
            self.turn
        )
    }
}

#[derive(Clone, Debug)]
struct Anchor {
    sig: Signature,
    quant: Quant,
    at: usize,
}

#[derive(Clone, Debug)]
struct Recording {
    start: Option<Anchor>,
    steps: Vec<RecStep>,
    broken: Option<String>,
}

#[derive(Clone, Debug)]
struct Trail {
    seat: PlayerId,
    offers: bool,
    anchors: Vec<Anchor>,
    steps: Vec<RecStep>,
    recording: Option<Recording>,
}

/// What a move looked like before it was applied (see [`Loops::before`]).
#[derive(Clone, Debug)]
struct Pre {
    chooser: Option<PlayerId>,
    action: Action,
    rng: u64,
    turn: u32,
    step: crate::game::Step,
    libraries: Vec<Vec<ObjId>>,
    rec: Option<RecStep>,
    /// The move chose among cards in a library (a search, or looking at the top cards).
    library_pick: bool,
}

/// A loop found by detection or a successful record (emitted once per seat and key).
#[derive(Clone, Debug)]
pub struct Found {
    pub seat: PlayerId,
    pub loop_id: u32,
    pub json: String,
}

/// How many iterations a batch is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    N(u32),
    MaxSafe,
    UntilDead,
}

impl Count {
    pub fn json(self) -> String {
        match self {
            Count::N(n) => n.to_string(),
            Count::MaxSafe => "\"max_safe\"".into(),
            Count::UntilDead => "\"until_dead\"".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchStatus {
    Done,
    Stopped,
    /// Waiting on an opponent's priority window (CR 732.2).
    Waiting,
}

/// A batch's outcome so far.
#[derive(Clone, Debug)]
pub struct BatchResult {
    pub seat: PlayerId,
    pub loop_id: Option<u32>,
    pub asked: Count,
    pub done: u32,
    pub status: BatchStatus,
    pub reason: Option<&'static str>,
    pub text: String,
    pub delta: Option<Quant>,
    pub total: Quant,
    pub waiting_on: Option<PlayerId>,
    pub offer_again: bool,
}

impl BatchResult {
    pub fn json(&self) -> String {
        let status = match self.status {
            BatchStatus::Done => "done",
            BatchStatus::Stopped => "stopped",
            BatchStatus::Waiting => "waiting",
        };
        let stopped = match self.reason {
            Some(r) => format!("{{\"reason\":\"{r}\",\"text\":{}}}", js(&self.text)),
            None => "null".into(),
        };
        let delta = self.delta.as_ref().map_or("null".into(), |d| d.json());
        let delta_text = self
            .delta
            .as_ref()
            .map_or("null".into(), |d| js(&d.text(self.seat)));
        format!(
            "{{\"ok\":{},\"seat\":{},\"loop_id\":{},\"asked\":{},\"done\":{},\"status\":\"{status}\",\"stopped\":{stopped},\"delta\":{delta},\"delta_text\":{delta_text},\"total\":{},\"total_text\":{},\"waiting_on\":{},\"offer_again\":{}}}",
            self.reason.is_none() || self.done > 0,
            self.seat,
            self.loop_id.map_or("null".into(), |i| format!("\"L{i}\"")),
            self.asked.json(),
            self.done,
            self.total.json(),
            js(&self.total.text(self.seat)),
            self.waiting_on.map_or("null".into(), |q| q.to_string()),
            self.offer_again
        )
    }
}

/// A batch in progress.
#[derive(Clone, Debug)]
pub struct Batch {
    seat: PlayerId,
    /// The loop it repeats (`None` for "activate N" until its first iteration is recorded).
    loop_idx: Option<usize>,
    /// "Activate N": the activation, as a step; the first iteration records the rest.
    activation: Option<RecStep>,
    asked: Count,
    done: u32,
    pos: usize,
    steps: Vec<RecStep>,
    snapshot: Option<Box<Game>>,
    iter_events: Vec<Event>,
    windows: Vec<PlayerId>,
    waiting_on: Option<PlayerId>,
    start: Quant,
    iter_start: Quant,
    delta: Option<Quant>,
}

/// The loop tracker: per-seat trails, the loops found, and the batch in progress.
#[derive(Clone, Debug, Default)]
pub struct Loops {
    trails: Vec<Trail>,
    pub loops: Vec<Loop>,
    pub found: Vec<Found>,
    found_keys: Vec<(PlayerId, String)>,
    pre: Option<Pre>,
    pub batch: Option<Batch>,
    pub last_result: BTreeMap<PlayerId, BatchResult>,
    /// A batch's iteration and time limits ([`MAX_ITERATIONS`], [`BATCH_TIME`] unless changed).
    pub max_iterations: u32,
    pub time_limit: Duration,
}

impl Loops {
    /// A tracker offering loops to `offer_seats` and only detecting them (loop-found events, no
    /// offers used) for `watch_seats`.
    pub fn new(offer_seats: &[PlayerId], watch_seats: &[PlayerId]) -> Loops {
        let mut trails = Vec::new();
        for &s in offer_seats {
            trails.push(Trail {
                seat: s,
                offers: true,
                anchors: vec![],
                steps: vec![],
                recording: None,
            });
        }
        for &s in watch_seats {
            if !offer_seats.contains(&s) {
                trails.push(Trail {
                    seat: s,
                    offers: false,
                    anchors: vec![],
                    steps: vec![],
                    recording: None,
                });
            }
        }
        Loops {
            trails,
            max_iterations: MAX_ITERATIONS,
            time_limit: BATCH_TIME,
            ..Default::default()
        }
    }

    pub fn tracks(&self, seat: PlayerId) -> bool {
        self.trails.iter().any(|t| t.seat == seat)
    }

    pub fn offers_to(&self, seat: PlayerId) -> bool {
        self.trails.iter().any(|t| t.seat == seat && t.offers)
    }

    fn trail(&mut self, seat: PlayerId) -> Option<&mut Trail> {
        self.trails.iter_mut().find(|t| t.seat == seat)
    }

    /// Call before `g.apply(a)` for every move made outside a batch.
    pub fn before(&mut self, g: &Game, a: Action) {
        if self.trails.is_empty() {
            return;
        }
        let chooser = g.chooser();
        let rec = chooser.map(|c| rec_step(g, c, a));
        let library_pick = matches!(a, Action::Pick(c) if g.obj(c).zone == Zone::Library);
        self.pre = Some(Pre {
            library_pick,
            chooser,
            action: a,
            rng: g.rng_state(),
            turn: g.turn,
            step: g.step,
            libraries: (0..g.n_players()).map(|q| g.players[q].library.clone()).collect(),
            rec,
        });
    }

    /// Why the move just applied breaks every seat's trail, if it does (CR 732: no hidden
    /// information, no randomness).
    fn hidden_or_random(pre: &Pre, g: &Game, events: &[Event]) -> Option<String> {
        if g.is_over() {
            return Some("the game ended".into());
        }
        if g.rng_state() != pre.rng {
            return Some("something random happened (a shuffle, a coin or a die)".into());
        }
        if pre.library_pick {
            return Some("a card in a library was looked at (hidden information)".into());
        }
        if g.turn != pre.turn || g.step != pre.step {
            return Some("the step changed".into());
        }
        if events.iter().any(|e| matches!(e, Event::Drew { .. })) {
            return Some("a card was drawn".into());
        }
        let mut milled: Vec<ObjId> = Vec::new();
        for e in events {
            match *e {
                Event::Drew { .. } => return Some("a card was drawn".into()),
                Event::Moved {
                    card,
                    from: Zone::Library,
                    to: Zone::Graveyard,
                } => milled.push(card),
                Event::Moved {
                    from: Zone::Library, ..
                } => return Some("a card left a library (hidden information)".into()),
                Event::Moved {
                    to: Zone::Library, ..
                } => return Some("a card was put into a library".into()),
                _ => {}
            }
        }
        for (q, before) in pre.libraries.iter().enumerate() {
            let expect: Vec<ObjId> = before.iter().copied().filter(|c| !milled.contains(c)).collect();
            if g.players[q].library != expect {
                return Some("a library changed (hidden information)".into());
            }
        }
        None
    }

    /// Call after `g.apply(a)` with the events it returned.
    pub fn after(&mut self, g: &Game, events: &[Event]) {
        let Some(pre) = self.pre.take() else {
            return;
        };
        let global = Self::hidden_or_random(&pre, g, events);
        let mut extra: Vec<String> = Vec::new();
        for e in events {
            match *e {
                Event::Triggered { source } | Event::Cast { card: source } => {
                    if (source.0 as usize) < g.objects.len() {
                        cycle_card(g, source, &mut extra);
                    }
                }
                _ => {}
            }
        }
        let seats: Vec<PlayerId> = self.trails.iter().map(|t| t.seat).collect();
        for seat in seats {
            let reason = global.clone().or_else(|| match pre.chooser {
                Some(c) if c != seat && pre.action != Action::PassPriority => {
                    Some("another player made a choice".into())
                }
                None => Some("the game ended".into()),
                _ => None,
            });
            let anchor_now = at_anchor(g, seat);
            let mut found: Option<(Vec<RecStep>, Quant, Signature)> = None;
            {
                let t = self.trail(seat).unwrap();
                if let Some(r) = reason {
                    t.anchors.clear();
                    t.steps.clear();
                    if let Some(rec) = t.recording.as_mut() {
                        rec.broken.get_or_insert(r);
                    }
                } else if let Some(mut st) = pre.rec.clone() {
                    for c in &extra {
                        if !st.cards.contains(c) {
                            st.cards.push(c.clone());
                        }
                    }
                    t.steps.push(st.clone());
                    if let Some(rec) = t.recording.as_mut() {
                        rec.steps.push(st);
                    }
                    if t.steps.len() > MAX_TRAIL {
                        t.anchors.clear();
                        t.steps.clear();
                    }
                }
                if anchor_now {
                    let sig = signature(g, seat);
                    let quant = measure(g);
                    if let Some(k) = t.anchors.iter().rposition(|a| a.sig == sig) {
                        let cycle = &t.steps[t.anchors[k].at..];
                        if cycle.iter().any(|s| s.chooser == seat && !s.is_pass()) {
                            let delta = quant.minus(&t.anchors[k].quant);
                            if !delta.is_zero() {
                                found = Some((cycle.to_vec(), delta, sig.clone()));
                            }
                        }
                    }
                    let at = t.steps.len();
                    if t.anchors.last().is_none_or(|a| a.at != at) {
                        t.anchors.push(Anchor { sig, quant, at });
                        if t.anchors.len() > MAX_ANCHORS {
                            let drop = t.anchors.len() - MAX_ANCHORS;
                            t.anchors.drain(..drop);
                            let first = t.anchors[0].at;
                            t.steps.drain(..first);
                            for a in &mut t.anchors {
                                a.at -= first;
                            }
                        }
                    }
                }
            }
            if let Some((steps, delta, sig)) = found {
                self.register(g, seat, sig, steps, delta, Source::Detected);
            }
        }
    }

    /// Adds a loop (or finds the same one already known) and emits its loop-found event once per
    /// seat and key. Returns its index in `loops`.
    fn register(
        &mut self,
        g: &Game,
        seat: PlayerId,
        sig: Signature,
        steps: Vec<RecStep>,
        delta: Quant,
        source: Source,
    ) -> usize {
        if let Some(i) = self
            .loops
            .iter()
            .position(|l| l.seat == seat && l.sig == sig && l.steps == steps)
        {
            self.loops[i].delta = delta;
            return i;
        }
        let mut cards: Vec<String> = Vec::new();
        for s in &steps {
            for c in &s.cards {
                if !cards.contains(c) {
                    cards.push(c.clone());
                }
            }
        }
        let id = self.loops.len() as u32 + 1;
        let l = Loop {
            id,
            seat,
            sig,
            steps,
            delta,
            cards,
            source,
            turn: g.turn,
        };
        let key = l.key_names();
        if source != Source::Activation && !self.found_keys.contains(&(seat, key.clone())) {
            self.found_keys.push((seat, key));
            self.found.push(Found {
                seat,
                loop_id: id,
                json: l.json(),
            });
        }
        self.loops.push(l);
        self.loops.len() - 1
    }

    /// The loops `seat` can repeat from here (empty unless it's at an anchor).
    /// HOOK(bolt-loops): this is the call a Bolt seat's pilot will use once Bolt learns to take
    /// shortcuts; today only human seats are offered them.
    pub fn offers(&self, g: &Game, seat: PlayerId) -> Vec<&Loop> {
        if self.batch.is_some() || !at_anchor(g, seat) {
            return Vec::new();
        }
        let sig = signature(g, seat);
        let mut out: Vec<&Loop> = Vec::new();
        for l in self
            .loops
            .iter()
            .filter(|l| l.seat == seat && l.sig == sig && l.source != Source::Activation)
        {
            // one offer per cycle of cards; the most recent route wins
            if let Some(k) = out.iter().position(|o| o.key_names() == l.key_names()) {
                out[k] = l;
            } else {
                out.push(l);
            }
        }
        out
    }

    /// The legal actions (by index) "activate N times" accepts for `seat` now: activated abilities
    /// that don't tap or sacrifice their source and aren't once-only.
    pub fn activatable(&self, g: &Game, seat: PlayerId, legal: &[Action]) -> Vec<usize> {
        if self.batch.is_some() || !at_anchor(g, seat) {
            return Vec::new();
        }
        legal
            .iter()
            .enumerate()
            .filter_map(|(i, &a)| {
                let (id, n) = match a {
                    Action::Activate(id, n) | Action::ActivateWith(id, n, _) => (id, n),
                    Action::ActivateX { id, n, .. } => (id, n),
                    _ => return None,
                };
                let ab = g.activated_of(id, n);
                let ok = !ab.tap
                    && !ab.once
                    && !ab.exhaust
                    && !ab.sacrifice_self
                    && !ab.exile_self
                    && !ab.from_graveyard
                    && g.obj(id).zone == Zone::Battlefield;
                ok.then_some(i)
            })
            .collect()
    }

    // ------------------------------------------------------------------------------ recording

    /// "Show me a loop": start recording `seat`'s moves here.
    pub fn record_start(&mut self, g: &Game, seat: PlayerId) -> Result<(), String> {
        if !at_anchor(g, seat) {
            return Err("start a loop at your own priority with an empty stack".into());
        }
        let anchor = Anchor {
            sig: signature(g, seat),
            quant: measure(g),
            at: 0,
        };
        let t = self.trail(seat).ok_or("loops are off for this seat")?;
        t.recording = Some(Recording {
            start: Some(anchor),
            steps: Vec::new(),
            broken: None,
        });
        Ok(())
    }

    pub fn record_cancel(&mut self, seat: PlayerId) {
        if let Some(t) = self.trail(seat) {
            t.recording = None;
        }
    }

    /// Whether `seat` is recording, and how many moves so far.
    pub fn recording(&self, seat: PlayerId) -> Option<usize> {
        self.trails
            .iter()
            .find(|t| t.seat == seat)?
            .recording
            .as_ref()
            .map(|r| r.steps.len())
    }

    /// "Done": the loop if the board is back where the recording started, else why not.
    pub fn record_done(&mut self, g: &Game, seat: PlayerId) -> Result<usize, (&'static str, String)> {
        let rec = self
            .trail(seat)
            .and_then(|t| t.recording.take())
            .ok_or(("not_recording", "nothing is being recorded".to_string()))?;
        if let Some(why) = rec.broken {
            return Err(("not_a_loop", format!("not a loop shortcut: {why}")));
        }
        if !at_anchor(g, seat) {
            return Err((
                "not_at_anchor",
                "finish the loop at your own priority with an empty stack".into(),
            ));
        }
        let start = rec.start.expect("a recording has a start");
        let sig = signature(g, seat);
        if sig != start.sig {
            return Err((
                "start_mismatch",
                format!(
                    "the board isn't back where you started: {}",
                    sig_diff(g, &start.sig, &sig)
                ),
            ));
        }
        if !rec.steps.iter().any(|s| s.chooser == seat && !s.is_pass()) {
            return Err(("empty", "you didn't do anything".into()));
        }
        let delta = measure(g).minus(&start.quant);
        if delta.is_zero() {
            return Err(("no_change", "the loop changes nothing".into()));
        }
        Ok(self.register(g, seat, sig, rec.steps, delta, Source::Recorded))
    }

    // -------------------------------------------------------------------------------- batches

    /// Starts repeating loop `loop_id` (1-based, as in "L1") for `seat`; then call [`Loops::run`].
    pub fn start_repeat(
        &mut self,
        g: &Game,
        seat: PlayerId,
        loop_id: u32,
        asked: Count,
    ) -> Result<(), String> {
        if self.batch.is_some() {
            return Err("a batch is already running".into());
        }
        let idx = self
            .loops
            .iter()
            .position(|l| l.id == loop_id && l.seat == seat)
            .ok_or("no such loop for this seat")?;
        if !self.offers(g, seat).iter().any(|l| l.id == loop_id) {
            return Err("that loop can't be repeated from here".into());
        }
        if asked == Count::UntilDead && !self.loops[idx].delta.hurts_opponent(seat) {
            return Err("this loop doesn't hurt an opponent: until_dead isn't offered".into());
        }
        let q = measure(g);
        self.batch = Some(Batch {
            seat,
            loop_idx: Some(idx),
            activation: None,
            asked,
            done: 0,
            pos: 0,
            steps: self.loops[idx].steps.clone(),
            snapshot: None,
            iter_events: Vec::new(),
            windows: Vec::new(),
            waiting_on: None,
            start: q.clone(),
            iter_start: q,
            delta: Some(self.loops[idx].delta.clone()),
        });
        Ok(())
    }

    /// Starts activating `a` (one of [`Loops::activatable`]) repeatedly; then call [`Loops::run`].
    pub fn start_activate(
        &mut self,
        g: &Game,
        seat: PlayerId,
        a: Action,
        asked: Count,
    ) -> Result<(), String> {
        if self.batch.is_some() {
            return Err("a batch is already running".into());
        }
        if asked == Count::UntilDead {
            return Err("activate N takes a number or max_safe".into());
        }
        let legal = g.legal_actions();
        let i = legal.iter().position(|&x| x == a).ok_or("not a legal action")?;
        if !self.activatable(g, seat, &legal).contains(&i) {
            return Err("that action can't be repeated with activate N".into());
        }
        let q = measure(g);
        self.batch = Some(Batch {
            seat,
            loop_idx: None,
            activation: Some(rec_step(g, seat, a)),
            asked,
            done: 0,
            pos: 0,
            steps: Vec::new(),
            snapshot: None,
            iter_events: Vec::new(),
            windows: Vec::new(),
            waiting_on: None,
            start: q.clone(),
            iter_start: q,
            delta: None,
        });
        Ok(())
    }

    /// The batch in progress, as JSON: `{seat, loop_id, asked, done, waiting_on, delta_text}`.
    pub fn batch_json(&self) -> Option<String> {
        let b = self.batch.as_ref()?;
        let loop_id = b
            .loop_idx
            .map_or("null".into(), |i| format!("\"L{}\"", self.loops[i].id));
        let text = b.delta.as_ref().map_or("null".into(), |d| js(&d.text(b.seat)));
        Some(format!(
            "{{\"seat\":{},\"loop_id\":{loop_id},\"asked\":{},\"done\":{},\"waiting_on\":{},\"delta_text\":{text}}}",
            b.seat,
            b.asked.json(),
            b.done,
            b.waiting_on.map_or("null".into(), |q| q.to_string()),
        ))
    }

    /// Whether a batch is waiting on `who`'s priority window.
    pub fn waiting_on(&self) -> Option<PlayerId> {
        self.batch.as_ref().and_then(|b| b.waiting_on)
    }

    /// The waiting opponent passed: they accept the shortcut (CR 732.2). Continues the batch.
    pub fn window_pass(&mut self, g: &mut Game, log: &mut Vec<Event>) -> BatchResult {
        if let Some(b) = self.batch.as_mut() {
            b.waiting_on = None;
        }
        self.run(g, log)
    }

    /// The waiting opponent did something else: the batch ends here (the partial iteration is real
    /// and stays). Call before applying their move.
    pub fn opponent_acted(&mut self, g: &Game, log: &mut Vec<Event>) -> BatchResult {
        let mut b = self.batch.take().expect("a batch");
        log.append(&mut b.iter_events);
        let who = b.waiting_on.unwrap_or(0);
        self.finish(
            g,
            b,
            BatchStatus::Stopped,
            Some("opponent_responded"),
            format!("seat {who} responded to the loop"),
        )
    }

    fn finish(
        &mut self,
        g: &Game,
        b: Batch,
        status: BatchStatus,
        reason: Option<&'static str>,
        text: String,
    ) -> BatchResult {
        let seat = b.seat;
        let loop_id = b.loop_idx.map(|i| self.loops[i].id);
        let offer_again = b
            .loop_idx
            .is_some_and(|i| at_anchor(g, seat) && signature(g, seat) == self.loops[i].sig);
        let r = BatchResult {
            seat,
            loop_id,
            asked: b.asked,
            done: b.done,
            status,
            reason,
            text,
            delta: b.delta.clone(),
            total: measure(g).minus(&b.start),
            waiting_on: None,
            offer_again,
        };
        // Start the trails over from here (batch moves aren't on them).
        for t in &mut self.trails {
            t.anchors.clear();
            t.steps.clear();
            if let Some(rec) = t.recording.as_mut() {
                rec.broken
                    .get_or_insert("a loop batch ran during the recording".into());
            }
            if at_anchor(g, t.seat) {
                t.anchors.push(Anchor {
                    sig: signature(g, t.seat),
                    quant: measure(g),
                    at: 0,
                });
            }
        }
        self.last_result.insert(seat, r.clone());
        r
    }

    /// Runs the batch until it's done, stops, or waits on an opponent. Events of committed
    /// iterations go to `log`.
    pub fn run(&mut self, g: &mut Game, log: &mut Vec<Event>) -> BatchResult {
        g.loop_batch = true;
        let r = self.run_inner(g, log);
        g.loop_batch = false;
        r
    }

    fn rollback(g: &mut Game, b: &mut Batch) {
        if let Some(s) = b.snapshot.take() {
            *g = *s;
        }
        b.iter_events.clear();
        b.pos = 0;
    }

    fn run_inner(&mut self, g: &mut Game, log: &mut Vec<Event>) -> BatchResult {
        let t0 = Instant::now();
        loop {
            let mut b = self.batch.take().expect("a batch");
            let p = b.seat;
            // ---- start of an iteration
            if b.pos == 0 && b.snapshot.is_none() {
                let enough = match b.asked {
                    Count::N(n) => b.done >= n,
                    _ => false,
                };
                if enough {
                    return self.finish(g, b, BatchStatus::Done, None, String::new());
                }
                if b.done >= self.max_iterations {
                    let t = format!("stopped at the batch limit of {}", self.max_iterations);
                    return self.finish(g, b, BatchStatus::Stopped, Some("iteration_cap"), t);
                }
                if t0.elapsed() > self.time_limit {
                    let t = format!("stopped after {} s", self.time_limit.as_secs_f32());
                    return self.finish(g, b, BatchStatus::Stopped, Some("time_cap"), t);
                }
                if !at_anchor(g, p) {
                    let t = "you must be at your own priority with an empty stack".to_string();
                    return self.finish(g, b, BatchStatus::Stopped, Some("not_at_anchor"), t);
                }
                if let Some(i) = b.loop_idx.filter(|_| b.activation.is_none()) {
                    if signature(g, p) != self.loops[i].sig {
                        let t = "the board isn't where the loop starts any more".to_string();
                        return self.finish(g, b, BatchStatus::Stopped, Some("signature_changed"), t);
                    }
                }
                b.snapshot = Some(Box::new(g.clone()));
                b.iter_start = measure(g);
            }
            // ---- the next move
            let first_activation = b.activation.is_some() && b.loop_idx.is_none();
            let step: Option<RecStep> = if first_activation {
                if b.pos == 0 {
                    b.activation.clone()
                } else if at_anchor(g, p) {
                    None // the first activation resolved: its moves are the loop
                } else if let Pending::Priority(q) = g.pending {
                    Some(RecStep {
                        chooser: q,
                        shape: Action::PassPriority,
                        objs: [None; 3],
                        cards: vec![],
                    })
                } else {
                    Self::rollback(g, &mut b);
                    let t =
                        "this ability asks for a choice each time: record it as a loop instead".to_string();
                    return self.finish(g, b, BatchStatus::Stopped, Some("needs_choice"), t);
                }
            } else if b.pos < b.steps.len() {
                Some(b.steps[b.pos].clone())
            } else {
                None
            };
            let Some(step) = step else {
                // ---- end of an iteration
                if first_activation {
                    // Record the first activation as a loop of its own.
                    let steps = std::mem::take(&mut b.steps);
                    let delta = measure(g).minus(&b.iter_start);
                    let sig = signature(g, p);
                    let idx = self.register(g, p, sig, steps.clone(), delta.clone(), Source::Activation);
                    b.loop_idx = Some(idx);
                    b.steps = steps;
                    b.delta = Some(delta);
                }
                // Safety: would this iteration cost the seat the game? (Then undo it.)
                if let Some((reason, text)) = Self::unsafe_after(g, &b) {
                    Self::rollback(g, &mut b);
                    b.snapshot = None;
                    return self.finish(g, b, BatchStatus::Stopped, Some(reason), text);
                }
                log.append(&mut b.iter_events);
                b.snapshot = None;
                b.done += 1;
                b.pos = 0;
                if g.is_over() || Self::opponents_out(g, p) {
                    let t = "every opponent is out of the game".to_string();
                    let status = if b.asked == Count::UntilDead {
                        BatchStatus::Done
                    } else {
                        BatchStatus::Stopped
                    };
                    return self.finish(g, b, status, Some("opponents_dead"), t);
                }
                if let Some(i) = b.loop_idx.filter(|_| b.activation.is_none()) {
                    if !at_anchor(g, p) || signature(g, p) != self.loops[i].sig {
                        let t = "the board didn't come back to where the loop starts".to_string();
                        return self.finish(g, b, BatchStatus::Stopped, Some("signature_changed"), t);
                    }
                }
                self.batch = Some(b);
                continue;
            };
            // ---- apply it
            if g.is_over() {
                Self::rollback(g, &mut b);
                b.snapshot = None;
                return self.finish(
                    g,
                    b,
                    BatchStatus::Stopped,
                    Some("game_over"),
                    "the game is over".into(),
                );
            }
            let chooser = g.chooser();
            if chooser != Some(step.chooser) {
                let t = format!(
                    "expected seat {} to act, but it's {:?}'s decision",
                    step.chooser, chooser
                );
                Self::rollback(g, &mut b);
                b.snapshot = None;
                return self.finish(g, b, BatchStatus::Stopped, Some("step_unmatched"), t);
            }
            let action = if step.chooser != p {
                // An opponent's priority: their one window per batch, then they pass (CR 732.2).
                if step.shape != Action::PassPriority {
                    Self::rollback(g, &mut b);
                    b.snapshot = None;
                    let t = "the loop needs an opponent's choice".to_string();
                    return self.finish(g, b, BatchStatus::Stopped, Some("step_unmatched"), t);
                }
                if !b.windows.contains(&step.chooser) {
                    b.windows.push(step.chooser);
                    b.waiting_on = Some(step.chooser);
                    let r = BatchResult {
                        seat: p,
                        loop_id: b.loop_idx.map(|i| self.loops[i].id),
                        asked: b.asked,
                        done: b.done,
                        status: BatchStatus::Waiting,
                        reason: None,
                        text: format!("waiting for seat {} to accept or respond", step.chooser),
                        delta: b.delta.clone(),
                        total: measure(g).minus(&b.start),
                        waiting_on: Some(step.chooser),
                        offer_again: false,
                    };
                    self.batch = Some(b);
                    self.last_result.insert(p, r.clone());
                    return r;
                }
                Action::PassPriority
            } else {
                let legal = g.legal_actions();
                match find_match(g, &legal, &step) {
                    Some(a) => a,
                    None => {
                        let t = format!("couldn't repeat a step of the loop ({})", describe(g, &step));
                        Self::rollback(g, &mut b);
                        b.snapshot = None;
                        return self.finish(g, b, BatchStatus::Stopped, Some("step_unmatched"), t);
                    }
                }
            };
            match g.apply(action) {
                Ok(ev) => b.iter_events.extend(ev),
                Err(e) => {
                    let t = format!("the engine refused a step: {e}");
                    Self::rollback(g, &mut b);
                    b.snapshot = None;
                    return self.finish(g, b, BatchStatus::Stopped, Some("step_unmatched"), t);
                }
            }
            if first_activation {
                b.steps.push(step);
            }
            b.pos += 1;
            if g.is_over() {
                // Ended mid-iteration: keep it only if `p` won.
                if let Some((reason, text)) = Self::unsafe_after(g, &b) {
                    Self::rollback(g, &mut b);
                    b.snapshot = None;
                    return self.finish(g, b, BatchStatus::Stopped, Some(reason), text);
                }
                log.append(&mut b.iter_events);
                b.snapshot = None;
                b.done += 1;
                let status = if b.asked == Count::UntilDead {
                    BatchStatus::Done
                } else {
                    BatchStatus::Stopped
                };
                return self.finish(
                    g,
                    b,
                    status,
                    Some("opponents_dead"),
                    "every opponent is out of the game".into(),
                );
            }
            self.batch = Some(b);
        }
    }

    fn opponents_out(g: &Game, p: PlayerId) -> bool {
        g.n_players() > 2 && g.opponents(p).len() == 0
    }

    /// Why the game as it stands (after an iteration, or ended during one) is one the seat must not
    /// be taken into.
    fn unsafe_after(g: &Game, b: &Batch) -> Option<(&'static str, String)> {
        let p = b.seat;
        let pl = &g.players[p];
        let lost =
            pl.lost || g.has_left(p) || matches!(g.result, Some(crate::game::Outcome::Winner(w)) if w != p);
        let drawn = matches!(g.result, Some(crate::game::Outcome::Draw));
        if pl.life <= 0 && (lost || drawn || g.result.is_none()) {
            return Some((
                "unsafe_life",
                "the next iteration would take you to 0 life or less".into(),
            ));
        }
        if pl.poison >= 10 {
            return Some((
                "unsafe_poison",
                "the next iteration would give you ten poison counters".into(),
            ));
        }
        let emptied = pl.library.is_empty()
            && b.snapshot
                .as_ref()
                .is_some_and(|s| !s.players[p].library.is_empty());
        if pl.drew_from_empty || emptied {
            return Some((
                "unsafe_library",
                "the next iteration would empty your library".into(),
            ));
        }
        if drawn {
            if g.resolutions_this_turn > RESOLUTIONS_PER_TURN {
                return Some((
                    "turn_cap",
                    "the engine's per-turn resolution cap would end the game as a draw".into(),
                ));
            }
            return Some((
                "would_lose",
                "the next iteration would end the game in a draw".into(),
            ));
        }
        if lost {
            return Some(("would_lose", "the next iteration would make you lose".into()));
        }
        None
    }
}

/// A short account of how two signatures differ (for "Done" that doesn't close the loop).
fn sig_diff(g: &Game, a: &Signature, b: &Signature) -> String {
    let zone = |z: u8| match z {
        0 => "library",
        1 => "hand",
        2 => "battlefield",
        3 => "graveyard",
        4 => "stack",
        5 => "exile",
        7 => "command zone",
        _ => "elsewhere",
    };
    let mut only_a = a.objs.clone();
    let mut only_b = Vec::new();
    for o in &b.objs {
        if let Some(i) = only_a.iter().position(|x| x == o) {
            only_a.remove(i);
        } else {
            only_b.push(*o);
        }
    }
    let mut parts = Vec::new();
    for o in only_b.iter().take(3) {
        let name = &g.defs[o.c.def].name;
        let state = if o.c.tapped { " (tapped)" } else { "" };
        parts.push(format!("{name} is in the {}{state}", zone(o.c.zone)));
    }
    for o in only_a.iter().take(3) {
        let name = &g.defs[o.c.def].name;
        let state = if o.c.tapped { " tapped" } else { "" };
        parts.push(format!("{name} was{state} in the {}", zone(o.c.zone)));
    }
    if parts.is_empty() {
        if a.scalars != b.scalars {
            return "the turn, step or land drops changed".into();
        }
        return "a card's state changed (tapped, attached, or used this turn)".into();
    }
    parts.join("; ")
}
