//! Push 4 core, lane replace: "instead" effects (replacement effects, CR 614) that the engine's
//! older ones don't cover. Statics are [`W4cReplaceExt`] (`LpPbExt::w4c_replace`), effects are
//! [`W4cReplaceEffect`]. Every hook sits behind [`W4cReplaceState::on`], set when a card using the lane
//! is added to the game, so any other game runs exactly as before.
//!
//! **Asking.** A choice between replacements belongs to the affected player, or the affected object's
//! controller (CR 616.1). It's asked only when it changes something, as `Decision::LpPbAsk` with
//! `LpPbWhy::W4cReplacePick`, and only at places where the engine can already stop:
//! - **Draws** use lane T's queue (game/t9.rs): a draw that needs a choice waits for it, before the
//!   next effect of the resolution or in the draw step. A replaced draw isn't a draw (CR 121.6).
//! - **Tokens** use Jinnie Fay's way (game/lp_jn.rs): the tokens of one effect are made and held
//!   with their enters triggers, the question is asked once for all of them, and what they turned
//!   out to be then enters. Jinnie Fay's own question still comes last.
//! - **A creature that would die** moves at once, since every competing effect exiles it; whose
//!   effect it was, and so the Zombie or whatever else comes with it, is asked before anyone has
//!   priority. An exiled creature never triggers "dies" (CR 614.6).
//! - **A player who would lose** with both Exquisite Archangel and The Golden Throne stays in the game
//!   until they've said, before anyone has priority, which one applies.
//!
//! # Known caps (the order isn't asked)
//! - Benevolent Hydra with a counter doubler or halver: `Game::plus_counter_replacements`' own order, as
//!   Hardened Scales has it (plus one, then double, then halve).
//! - A card that shuffles itself into its library instead (Darksteel Colossus) ignores
//!   "exile it instead" of this lane: the two would put it in different zones.
//! - Exquisite Archangel with The Golden Throne: whichever is left when the player is asked, if one of
//!   them dies in the same check in which they would lose.
//! - Ojer Taq triples by what the token was going to be. Stridehangar Automaton's extra Thopter for an
//!   artifact creature token comes before Divine Visitation, and is an Angel or a Thopter as chosen.
//! - A draw the engine reads at once (`T9State::no_defer`), or made outside a resolution and the draw
//!   step, isn't offered Abundance.

use super::*;
use crate::card::W4cReplaceDies;
use crate::effect::W4cReplaceEffect;

/// What a `LpPbWhy::W4cReplacePick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cReplaceAsk {
    /// You would draw a card. `Mode(0)`: draw it (or let another effect replace it). `Mode(1)`,
    /// `Mode(2)`: Abundance, for a land or a nonland card. `Mode(3)`: Eruth, exile cards to play.
    Draw,
    /// Abundance's rest: `Pick` the next card to go on the bottom, under those before it; `No`: the
    /// others in the order they were revealed.
    Bottom,
    /// Several effects would change the tokens: `Pick` the permanent whose effect applies next.
    TokenOrder,
    /// Another effect adds tokens ("those tokens plus ..."). `Yes`: that one applied first, so
    /// `source`'s changes the added tokens too. `No`: only the original ones.
    TokenScope,
    /// `Pick`: the tokens are copies of that permanent instead. `No`: they stay as they are.
    TokenCopy,
    /// Several effects would exile the card instead: `Pick` the one that did; `No`: one that isn't
    /// this lane's.
    WhoseExile,
    /// Look at two additional cards as you surveil? `Yes` or `No`.
    SurveilMore,
    /// You would lose the game: `Pick` the permanent that's exiled instead (Exquisite Archangel or
    /// The Golden Throne).
    LoseInstead,
}

/// A replacement of the tokens a player would create.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokenStep {
    /// Creature tokens are this token instead.
    Creatures(usize),
    /// All tokens are this token instead.
    All(usize),
    /// The first tokens may be copies of a creature other than the source, or of the permanent the
    /// source is attached to.
    Copies { attached: bool },
}

/// A token made and not yet shown to anything: its enters triggers wait.
#[derive(Clone, Copy, Debug)]
struct Held {
    id: ObjId,
    from: Zone,
    last: PlayerId,
    /// One that another effect added to the event.
    extra: bool,
}

#[derive(Clone, Debug)]
struct Group {
    p: PlayerId,
    tokens: Vec<Held>,
    steps: Vec<(ObjId, TokenStep)>,
    /// Whether this group's `TokenScope` is settled, or never arises.
    scoped: bool,
    /// Only added tokens are left to settle: the effect's own creature tokens already changed.
    added_only: bool,
    /// The step being applied, and the permanent picked for it to copy.
    now: Option<(ObjId, TokenStep, Option<ObjId>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Exiler {
    src: ObjId,
    controller: PlayerId,
    /// What comes with it; `None`: the exile only.
    dies: Option<W4cReplaceDies>,
    /// Lane gaps6's own (game/w4c_gaps6.rs).
    gaps6: Option<w4c_gaps6::W4cGaps6Dies>,
}

/// A card exiled by one of several effects.
#[derive(Clone, Debug)]
struct Rider {
    card: ObjId,
    zcc: u32,
    chooser: PlayerId,
    exilers: Vec<Exiler>,
    /// An effect that isn't this lane's would have exiled it too.
    other: bool,
}

#[derive(Clone, Debug)]
struct DrawAsk {
    p: PlayerId,
    left: u32,
    more: Vec<(PlayerId, u32)>,
    draw_step: bool,
    /// Abundance's revealed cards still to be put on the bottom.
    bottom: Vec<ObjId>,
}

/// What else would replace a card going to the graveyard.
#[derive(Clone, Copy, PartialEq)]
enum Other {
    None,
    /// Exiled, nothing more.
    Plain,
    /// Exiled with something that comes with it (a void counter, a link, a madness cast).
    Rider,
    /// Shuffled into its library.
    Library,
}

/// Lane replace's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cReplaceState {
    /// A card using this lane is in the game: the hooks look.
    pub on: bool,
    /// Counts events: each effect of a resolution and each state-based check is one. What happens
    /// during one happens at once.
    event: u32,
    /// The last effect was a `CreateToken`: another right after it is the same event ("create an A
    /// and a B").
    creating: bool,
    /// Each player's first token creation of the turn: (turn, event).
    first_tokens: Seats<(u32, u32)>,
    /// Whether the token last made by an effect itself was a creature.
    main_creature: bool,
    held: Vec<Held>,
    releasing: bool,
    group: Option<Group>,
    /// Tokens already changed, whose copy exceptions or size (an X/X token's) the effect may set after
    /// they entered: put right before the next effect. (token, zcc, what it is, whether it's a copy)
    clean: Vec<(ObjId, u32, usize, bool)>,
    /// Between `move_to`'s two hooks.
    moving: Vec<Rider>,
    /// Exiled, waiting for the question whose effect it was.
    riders: Vec<Rider>,
    /// Permanents with "would die" replacements that left the battlefield this event: they still
    /// apply to what leaves with them (CR 603.10, 614.12).
    left: Vec<(u32, Exiler)>,
    /// Spells to be exiled if they're countered now: (spell, zcc, what counters it).
    counter_exiles: Vec<(ObjId, u32, ObjId)>,
    draw: Option<DrawAsk>,
    /// The next draw's question was asked.
    cleared: bool,
    /// The player let another effect than Eruth's replace the next draw.
    other_first: bool,
    /// Whose queued draws Alhammarret's Archive already doubled, one entry each; and whether the draw
    /// happening now is one.
    archived: Vec<PlayerId>,
    archived_now: bool,
    /// Players who would have lost and have two different replacements to choose from.
    losing: Vec<PlayerId>,
    /// Surveil: the number so far, and the permanents still to ask about.
    surveil: Option<(u8, u8)>,
    surveil_ready: bool,
    stashed: Vec<(PlayerId, Decision)>,
    then: Option<PlayerId>,
}

impl Game {
    pub(super) fn w4r_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4r.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w4c_replace.on);
    }

    fn w4r_ask(&mut self, p: PlayerId, source: ObjId, k: W4cReplaceAsk) {
        let why = LpPbWhy::W4cReplacePick(k);
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why,
            },
        );
    }

    fn w4r_next_event(&mut self) {
        self.w4r.event += 1;
        self.w4r.left.clear();
        self.w4r.counter_exiles.clear();
        self.w4r.archived_now = false;
        self.w4r.creating = false;
        self.w4r.cleared = false;
        self.w4r.other_first = false;
    }

    /// `state_based_actions`' hook: each check is one event (CR 704.3).
    pub(super) fn w4r_sba(&mut self) {
        self.w4r_next_event();
    }

    /// `continue_resolving`'s hook, before the next effect: what the last one left to ask. Returns
    /// true if a decision is now pending.
    pub(super) fn w4r_before_effect(&mut self) -> bool {
        let creates = self
            .resolving
            .as_ref()
            .is_some_and(|r| matches!(r.remaining.front(), Some(Effect::CreateToken { .. })));
        if self.w4r.creating && creates {
            return false; // the same event goes on
        }
        if self.w4r_ask_next() || self.w4r_unstash() {
            return true;
        }
        self.w4r_next_event();
        self.w4r.creating = creates;
        false
    }

    /// `give_priority`'s hook: nobody gets priority before the open questions are answered.
    pub(super) fn w4r_before_priority(&mut self, p: PlayerId) -> bool {
        if self.decision.is_some() || self.is_over() {
            return false;
        }
        if self.w4r_ask_next() || self.w4r_unstash() {
            self.w4r.then = Some(p);
            return true;
        }
        // Still set if the player asked conceded instead: the game went on without an answer.
        self.w4r.then = None;
        self.w4r_next_event(); // what was happening is over: costs are paid outside of it
        false
    }

    /// `ask`'s hook: another decision waits until this lane's questions are answered.
    pub(super) fn w4r_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        let mine = matches!(
            d,
            Decision::LpPbAsk {
                why: LpPbWhy::W4cReplacePick(_),
                ..
            }
        );
        if mine || (self.w4r.held.is_empty() && self.w4r.riders.is_empty() && self.w4r.losing.is_empty()) {
            return false;
        }
        self.w4r.stashed.push((p, d.clone()));
        if self.w4r_ask_next() || self.decision.is_some() {
            return true;
        }
        self.w4r.stashed.pop();
        false
    }

    /// Asks the first decision that waited for this lane's questions.
    fn w4r_unstash(&mut self) -> bool {
        while self.decision.is_none() && !self.w4r.stashed.is_empty() {
            let (q, d) = self.w4r.stashed.remove(0);
            self.ask(q, d);
        }
        self.decision.is_some()
    }

    /// Settles what needs no choice and asks the first question that does.
    fn w4r_ask_next(&mut self) -> bool {
        for (id, zcc, def, copy) in std::mem::take(&mut self.w4r.clean) {
            let o = self.obj(id);
            if o.zone != Zone::Battlefield || o.zcc != zcc {
                continue;
            }
            if copy {
                self.w4r_become(id, def, None);
            } else if o.def == def {
                self.obj_mut(id).copy_base_pt = None; // the X/X was the other token's
            }
        }
        self.w4r_losing_next() || self.w4r_tokens_next() || self.w4r_riders_next()
    }

    /// The game goes on after an answer.
    fn w4r_resume(&mut self) {
        if self.decision.is_some() || self.w4r_ask_next() || self.w4r_unstash() {
            return;
        }
        if let Some(q) = self.w4r.then.take() {
            self.give_priority(q);
        } else if self.resolving.is_some() {
            self.continue_resolving();
        }
    }

    /// The permanents `p` controls whose lane piece `f` picks, abilities intact.
    fn w4r_with(&self, p: PlayerId, f: impl Fn(&crate::card::W4cReplaceExt) -> bool) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| f(&self.def_of(x).lp_pb.w4c_replace) && !self.lost_abilities(x))
            .collect()
    }

    pub(super) fn w4r_legal(&self, p: PlayerId, k: W4cReplaceAsk) -> Vec<Action> {
        let v = self.w4r_answers(p, k);
        if v.is_empty() {
            // What could be picked left with a player who conceded: the game goes on without it.
            return vec![Action::No];
        }
        v
    }

    fn w4r_answers(&self, p: PlayerId, k: W4cReplaceAsk) -> Vec<Action> {
        match k {
            W4cReplaceAsk::Draw => {
                let eruth = self.w4r_eruth(p).is_some();
                let mut v = Vec::new();
                if !eruth || self.w4r_draw_others(p) {
                    v.push(Action::Mode(0));
                }
                if self.w4r_abundance(p).is_some() {
                    v.extend([Action::Mode(1), Action::Mode(2)]);
                }
                if eruth {
                    v.push(Action::Mode(3));
                }
                v
            }
            W4cReplaceAsk::Bottom => {
                let cards = self.w4r.draw.as_ref().map_or(&[][..], |d| &d.bottom);
                let picks = cards.iter().copied().map(Action::Pick);
                std::iter::once(Action::No).chain(picks).collect()
            }
            W4cReplaceAsk::TokenOrder => {
                let Some(g) = &self.w4r.group else {
                    return Vec::new();
                };
                self.w4r_group_steps(g)
                    .into_iter()
                    .map(|s| Action::Pick(s.0))
                    .collect()
            }
            W4cReplaceAsk::TokenScope | W4cReplaceAsk::SurveilMore => vec![Action::Yes, Action::No],
            W4cReplaceAsk::TokenCopy => {
                let Some(g) = &self.w4r.group else {
                    return Vec::new();
                };
                let Some((src, TokenStep::Copies { attached }, _)) = g.now else {
                    return Vec::new();
                };
                let picks = self.w4r_copiable(src, attached, &g.tokens);
                std::iter::once(Action::No)
                    .chain(picks.into_iter().map(Action::Pick))
                    .collect()
            }
            W4cReplaceAsk::LoseInstead => {
                let both = [self.w4r_archangel(p), self.w4r_throne(p)];
                both.into_iter().flatten().map(Action::Pick).collect()
            }
            W4cReplaceAsk::WhoseExile => {
                let Some(r) = self.w4r.riders.first() else {
                    return Vec::new();
                };
                let mut v: Vec<Action> = r.exilers.iter().map(|e| Action::Pick(e.src)).collect();
                if r.other {
                    v.push(Action::No);
                }
                v
            }
        }
    }

    pub(super) fn w4r_decide(&mut self, k: W4cReplaceAsk, a: Action) {
        match k {
            W4cReplaceAsk::Draw => return self.w4r_draw_answer(a),
            W4cReplaceAsk::Bottom => return self.w4r_bottom_answer(a),
            W4cReplaceAsk::SurveilMore => self.w4r_surveil_answer(a),
            W4cReplaceAsk::WhoseExile => self.w4r_exile_answer(a),
            W4cReplaceAsk::LoseInstead => {
                if let (Action::Pick(x), false) = (a, self.w4r.losing.is_empty()) {
                    let p = self.w4r.losing.remove(0);
                    self.w4r_exiled_to_stay_in(p, x);
                }
            }
            W4cReplaceAsk::TokenOrder => {
                if let (Action::Pick(src), Some(g)) = (a, self.w4r.group.as_mut()) {
                    if let Some(i) = g.steps.iter().position(|s| s.0 == src) {
                        let (src, step) = g.steps.remove(i);
                        g.now = Some((src, step, None));
                    }
                }
            }
            W4cReplaceAsk::TokenCopy => {
                if let Some(g) = self.w4r.group.as_mut() {
                    match (a, g.now) {
                        (Action::Pick(c), Some((src, step, _))) => g.now = Some((src, step, Some(c))),
                        _ => g.now = None,
                    }
                }
            }
            W4cReplaceAsk::TokenScope => {
                if let Some(mut g) = self.w4r.group.take() {
                    g.scoped = true;
                    if let Some((_, step, copied)) = g.now.take() {
                        self.w4r_apply_step(&g, step, copied, a == Action::Yes);
                    }
                    self.w4r.group = Some(g);
                }
            }
        }
        self.w4r_resume();
    }

    // ---------------------------------------------------------------- tokens

    fn w4r_token_steps(&self, p: PlayerId) -> Vec<(ObjId, TokenStep)> {
        let first = self.w4r.first_tokens[p] == (self.turn, self.w4r.event);
        let mut v = Vec::new();
        for x in self.w4r_with(p, |e| {
            e.creature_tokens_instead.is_some()
                || e.tokens_instead.is_some()
                || e.first_tokens_copy_another_creature
                || e.first_tokens_copy_enchanted
        }) {
            if self.w4r.held.iter().any(|h| h.id == x) {
                continue; // it isn't there yet
            }
            let e = self.def_of(x).lp_pb.w4c_replace;
            v.extend(e.creature_tokens_instead.map(|t| (x, TokenStep::Creatures(t))));
            v.extend(e.tokens_instead.map(|t| (x, TokenStep::All(t))));
            if first && e.first_tokens_copy_another_creature && self.active == p {
                v.push((x, TokenStep::Copies { attached: false }));
            }
            if first && e.first_tokens_copy_enchanted {
                v.push((x, TokenStep::Copies { attached: true }));
            }
        }
        v
    }

    /// Whether the token is created as a creature: what it's told to be, before anything on the
    /// battlefield changes it.
    fn w4r_creature_token(&self, id: ObjId) -> bool {
        self.def_of(id).types.creature && !self.obj(id).copy_enchantment_only
    }

    /// `zone_triggers`' hook: `id` has just entered. Returns true if it's a token held for a question.
    pub(super) fn w4r_token_made(&mut self, id: ObjId, from: Zone, last: PlayerId) -> bool {
        if self.w4r.releasing
            || self.lpjn.not_created // Jinnie Fay's held tokens, or a spell's copy becoming a token
            || !matches!(from, Zone::Gone | Zone::Hand)
            || self.obj(id).zone != Zone::Battlefield
            || !self.is_token(id)
        {
            return false;
        }
        let p = self.obj(id).controller;
        if self.w4r.first_tokens[p].0 != self.turn {
            self.w4r.first_tokens[p] = (self.turn, self.w4r.event);
        }
        let extra = self.token_replacing;
        let creature = self.w4r_creature_token(id);
        if !extra {
            self.w4r.main_creature = creature;
        }
        let steps: Vec<TokenStep> = self
            .w4r_token_steps(p)
            .into_iter()
            .filter(|s| s.0 != id)
            .map(|s| s.1)
            .collect();
        let Some(&step) = steps.first() else { return false };
        if let (TokenStep::Creatures(def), true) = (step, steps.iter().all(|&s| s == step)) {
            if !creature {
                return false;
            }
            if !(extra && self.w4r.main_creature) {
                // It's this token in every order the effects could apply.
                self.w4r_become(id, def, None);
                let zcc = self.obj(id).zcc;
                self.w4r.clean.push((id, zcc, def, from == Zone::Hand));
                return false;
            }
        }
        self.w4r.held.push(Held {
            id,
            from,
            last,
            extra,
        });
        true
    }

    /// Jinnie Fay turns the token `id` into `def` (game/lp_jn.rs). If that makes it a creature, Divine
    /// Visitation, which didn't apply before, does now (CR 616.1f): its token.
    pub(super) fn w4r_after_jinnie(&self, id: ObjId, def: usize) -> usize {
        if self.w4r_creature_token(id) || !self.defs[def].types.creature {
            return def;
        }
        self.w4r_with(self.obj(id).controller, |e| e.creature_tokens_instead.is_some())
            .into_iter()
            .find(|&x| x != id)
            .and_then(|x| self.def_of(x).lp_pb.w4c_replace.creature_tokens_instead)
            .unwrap_or(def)
    }

    /// The card number for a copy of a face-down permanent of card `def`. Its values are a form's (CR 708.2),
    /// but the number is public: a creature token's, a plain colorless 2/2 if there is one, never the hidden
    /// card's.
    fn w4r_blank(&self, def: usize) -> usize {
        let token = |d: &CardDef| d.token && d.types.creature;
        let plain = |d: &CardDef| {
            token(d)
                && !d.types.artifact
                && (d.power, d.toughness, d.colors) == (2, 2, [false; 5])
                && d.keywords == Keywords::NONE
                && d.triggers.is_empty()
                && d.activated.is_empty()
                && d.statics.is_empty()
        };
        let place = self.defs.iter().position(plain);
        place.or_else(|| self.defs.iter().position(token)).unwrap_or(def)
    }

    /// The token `id` is created as `def` instead, or as a copy of `copied` (CR 707.2). It's the same
    /// object, so what the creating effect does to it still applies ("tapped and attacking").
    fn w4r_become(&mut self, id: ObjId, def: usize, copied: Option<ObjId>) {
        self.riot_pending.retain(|r| r.0 != id);
        self.note_def_gates(def);
        self.lpdk_note_entering(def);
        self.lppd_note_entering(def);
        self.note_target_tax(def);
        if self.defs[def].lp_b.your_permanents_are_enchantments {
            self.lpb.arcade_seen = true;
        }
        // A face-down permanent's copiable values are a 2/2's with no name (CR 708.2).
        let hidden = copied.filter(|&c| self.obj(c).face_down);
        let form = hidden.map_or(0, |c| {
            let shown = self.def_of(c).clone();
            self.w3cc_intern(shown)
        });
        let copied = copied.filter(|_| hidden.is_none());
        // CR 707.8a: a copy of a permanent with its back face up has its back face up.
        let back = copied.is_some_and(|c| self.obj(c).transformed) && !self.defs[def].modal_back;
        let (copy, base, enchantment, nonlegendary, artifact) = match copied.map(|c| self.obj(c)) {
            Some(c) => (
                c.copy_token || !self.defs[def].token,
                c.copy_base_pt,
                c.copy_enchantment_only,
                c.not_legendary,
                c.also_artifact,
            ),
            None => (hidden.is_some(), None, false, false, false),
        };
        let o = self.obj_mut(id);
        o.def = def;
        o.printed_def = None;
        o.copy_token = copy;
        o.card_copy = false;
        o.copy_base_pt = base;
        o.copy_enchantment_only = enchantment;
        o.not_legendary = nonlegendary;
        o.also_artifact = artifact;
        o.eternalized = false;
        o.extra_subtypes.clear();
        o.subtype_override = None;
        o.copy_changeling = false;
        o.upkeep_copy_token = None;
        o.shock_pending = false;
        o.land_copy_pending = false;
        // Its copy exceptions and form were the other token's (game/w3c_c.rs); a copy's own form
        // comes with `inherit_copy_grants` below.
        o.w3cc.form = form;
        o.transformed = back;
        o.lost_soulbond = false;
        o.copy_exceptions = false;
        o.sacrifice_when_targeted = None;
        self.static_sources.retain(|&x| x != id);
        self.resync_static_source(id);
        self.lppa_watch_enter(id);
        if let Some(c) = copied {
            self.inherit_copy_grants(c, id);
        }
    }

    /// What a "copies of that creature instead" effect may copy.
    fn w4r_copiable(&self, src: ObjId, attached: bool, tokens: &[Held]) -> Vec<ObjId> {
        if attached {
            return self
                .obj(src)
                .attached_to
                .filter(|&(c, z)| self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == z)
                .map(|e| e.0)
                .into_iter()
                .collect();
        }
        self.battlefield
            .iter()
            .copied()
            .filter(|&c| c != src && self.types_of(c).creature)
            .filter(|&c| !tokens.iter().chain(&self.w4r.held).any(|h| h.id == c))
            .collect()
    }

    fn w4r_changes(&self, step: TokenStep, id: ObjId) -> bool {
        match step {
            TokenStep::Creatures(t) => self.w4r_creature_token(id) && self.obj(id).def != t,
            TokenStep::All(t) => self.obj(id).def != t,
            TokenStep::Copies { .. } => true,
        }
    }

    /// The replacements that apply to the group now, one of each kind.
    fn w4r_group_steps(&self, g: &Group) -> Vec<(ObjId, TokenStep)> {
        let mut v: Vec<(ObjId, TokenStep)> = Vec::new();
        for &(src, step) in &g.steps {
            let applies = match step {
                TokenStep::Copies { attached } => !self.w4r_copiable(src, attached, &g.tokens).is_empty(),
                _ => g.tokens.iter().any(|h| self.w4r_changes(step, h.id)),
            };
            let copies = matches!(step, TokenStep::Copies { .. });
            if applies && (copies || !v.iter().any(|s| s.1 == step)) {
                v.push((src, step));
            }
        }
        v
    }

    fn w4r_apply_step(&mut self, g: &Group, step: TokenStep, copied: Option<ObjId>, extras: bool) {
        for h in &g.tokens {
            if (h.extra && !extras) || !self.w4r_changes(step, h.id) {
                continue;
            }
            match (step, copied) {
                (TokenStep::Creatures(t) | TokenStep::All(t), _) => self.w4r_become(h.id, t, None),
                (TokenStep::Copies { .. }, Some(c)) => {
                    let mut def = self.obj(c).def;
                    if self.obj(c).face_down {
                        def = self.w4r_blank(def);
                    }
                    self.w4r_become(h.id, def, Some(c));
                }
                (TokenStep::Copies { .. }, None) => {}
            }
        }
    }

    /// Works through the held tokens, one player's at a time, until a question is asked.
    fn w4r_tokens_next(&mut self) -> bool {
        loop {
            let Some(mut g) = self.w4r.group.take() else {
                let Some(first) = self.w4r.held.first() else {
                    return false;
                };
                let p = self.obj(first.id).controller;
                let steps = self.w4r_token_steps(p);
                let (tokens, rest) = std::mem::take(&mut self.w4r.held)
                    .into_iter()
                    .partition(|h| self.obj(h.id).controller == p);
                self.w4r.held = rest;
                let tokens: Vec<Held> = tokens;
                self.w4r.group = Some(Group {
                    p,
                    scoped: !tokens.iter().any(|h| h.extra),
                    added_only: self.w4r.main_creature && tokens.iter().all(|h| h.extra),
                    tokens,
                    steps,
                    now: None,
                });
                continue;
            };
            g.tokens.retain(|h| self.obj(h.id).zone == Zone::Battlefield);
            let p = g.p;
            if let Some((src, step, copied)) = g.now {
                if matches!(step, TokenStep::Copies { .. }) && copied.is_none() {
                    self.w4r.group = Some(g);
                    self.w4r_ask(p, src, W4cReplaceAsk::TokenCopy);
                    return true;
                }
                // With tokens another effect added: did that one apply before this one?
                let both = [false, true].iter().all(|&x| {
                    g.tokens
                        .iter()
                        .any(|h| h.extra == x && self.w4r_changes(step, h.id))
                });
                if !g.scoped && (both || g.added_only) {
                    self.w4r.group = Some(g);
                    self.w4r_ask(p, src, W4cReplaceAsk::TokenScope);
                    return true;
                }
                g.now = None;
                self.w4r_apply_step(&g, step, copied, true);
                self.w4r.group = Some(g);
                continue;
            }
            let steps = if self.has_left(p) {
                Vec::new()
            } else {
                self.w4r_group_steps(&g)
            };
            match steps.as_slice() {
                [] => {
                    // They enter now, as what they turned out to be.
                    self.w4r.releasing = true;
                    for h in &g.tokens {
                        if self.obj(h.id).zone == Zone::Battlefield {
                            self.zone_triggers(h.id, h.from, Zone::Battlefield, h.last);
                        }
                    }
                    self.w4r.releasing = false;
                    if self.decision.is_some() {
                        return true; // one of them asks something as it enters
                    }
                }
                &[(src, step)] => {
                    g.steps.retain(|s| s.0 != src || s.1 != step);
                    g.now = Some((src, step, None));
                    self.w4r.group = Some(g);
                }
                &[(src, _), ..] => {
                    self.w4r.group = Some(g);
                    self.w4r_ask(p, src, W4cReplaceAsk::TokenOrder);
                    return true;
                }
            }
        }
    }

    // ---------------------------------------------------------------- to the graveyard

    /// What else in the engine would replace `id` going to the graveyard, as `move_to` checks it.
    fn w4r_other(&self, id: ObjId, from: Zone, owner: PlayerId) -> Other {
        let o = self.obj(id);
        let card = !self.is_token(id);
        let theirs = |f: &dyn Fn(ObjId) -> bool| {
            card && self
                .opponents_permanents(owner)
                .any(|x| f(x) && !self.lost_abilities(x))
        };
        let dies = from == Zone::Battlefield && self.types_of(id).creature;
        let madness =
            from == Zone::Hand && self.def_of(id).mana_ext.madness.is_some() && !self.lost_abilities(id);
        let gisa = dies
            && self
                .opponents_permanents(o.controller)
                .any(|x| self.def_of(x).opponents_creatures_die_exiled && !self.lost_abilities(x));
        if madness
            || gisa
            || theirs(&|x| self.def_of(x).opponents_cards_exiled_with_void)
            || theirs(&|x| {
                self.def_of(x).exiles_opponents_cards_to_play && self.obj(x).controller != o.controller
            })
        {
            return Other::Rider;
        }
        let plain = (card && self.yawgmoth_now(owner))
            || self.lpdk_exiled_instead(id)
            || (from == Zone::Stack && self.lppa.kess_cast.contains(&id))
            || (self.lppb.lock_seen && self.lppb_exiled_instead(id, owner))
            || (self.grpc.on && self.grpc11_exiled_instead(owner))
            || (self.w3ce.on && self.w3ce_exiled_instead(id, owner)) // Abandoned Sarcophagus
            || (self.turn > 0 && self.cellar_turn[owner] == self.turn)
            || (from == Zone::Battlefield && (o.unearthed || o.corpse_counter))
            || (dies
                && (o.exile_if_dies == Some((o.zcc, self.turn))
                    || o.finality
                    || (self.def_of(id).lp_pa.exile_if_would_die && !self.lost_abilities(id))));
        if plain {
            Other::Plain
        } else if self.def_of(id).shuffle_instead_of_graveyard {
            Other::Library
        } else {
            Other::None
        }
    }

    /// `move_to`'s first hook: where `id`, headed for `to`, goes after this lane's replacements. What
    /// comes with one waits for `w4r_moved`.
    pub(super) fn w4r_headed(&mut self, id: ObjId, from: Zone, to: Zone) -> Zone {
        let (owner, controller, zcc) = (self.obj(id).owner, self.obj(id).controller, self.obj(id).zcc);
        if from == Zone::Battlefield && !self.lost_abilities(id) {
            let e = self.def_of(id).lp_pb.w4c_replace;
            if let Some(dies) = e.opponents_nontoken_creatures_exiled {
                let e = Exiler {
                    src: id,
                    controller,
                    dies: Some(dies),
                    gaps6: None,
                };
                self.w4r.left.push((self.w4r.event, e));
            }
        }
        let event = self.w4r.event;
        let gaps6 = if self.w4cg6.on {
            self.w4cg6_exilers(id, from, to, event) // Rayami, Cosmic Intervention (game/w4c_gaps6.rs)
        } else {
            Vec::new()
        };
        if to != Zone::Graveyard || self.is_token(id) {
            // A token goes too (Cosmic Intervention), for good.
            return if gaps6.is_empty() { to } else { Zone::Exile };
        }
        let mut exilers: Vec<Exiler> = Vec::new();
        let mut add = |e: Exiler| {
            if !exilers
                .iter()
                .any(|x| x.dies == e.dies && (e.dies.is_none() || x.controller == e.controller))
            {
                exilers.push(e);
            }
        };
        // "If that spell is countered this way, exile it instead ..."
        if let (Zone::Stack, Some(m)) = (
            from,
            self.w4r.counter_exiles.iter().find(|m| (m.0, m.1) == (id, zcc)),
        ) {
            add(Exiler {
                src: m.2,
                controller,
                dies: None,
                gaps6: None,
            });
        }
        let t = self.def_of(id).types;
        let dies = from == Zone::Battlefield && self.types_of(id).creature;
        for &x in &self.battlefield {
            let e = &self.def_of(x).lp_pb.w4c_replace;
            if !e.on || self.lost_abilities(x) {
                continue;
            }
            let c = self.obj(x).controller;
            if e.instants_sorceries_exiled && (t.instant || t.sorcery) {
                add(Exiler {
                    src: x,
                    controller: c,
                    dies: None,
                    gaps6: None,
                });
            }
            if let (true, Some(d)) = (dies && c != controller, e.opponents_nontoken_creatures_exiled) {
                add(Exiler {
                    src: x,
                    controller: c,
                    dies: Some(d),
                    gaps6: None,
                });
            }
        }
        for &(event, e) in &self.w4r.left {
            if dies && event == self.w4r.event && e.controller != controller && e.src != id {
                add(e);
            }
        }
        exilers.extend(gaps6.into_iter().map(|(src, controller, d)| Exiler {
            src,
            controller,
            dies: Some(W4cReplaceDies::default()),
            gaps6: Some(d),
        }));
        if exilers.is_empty() {
            return to;
        }
        let other = self.w4r_other(id, from, owner);
        if other == Other::Library {
            return to; // a different zone: a known cap (the module's header)
        }
        // An exile with nothing to it is the same as another effect's exile.
        let plain = exilers.iter().all(|e| e.dies.is_none());
        if !plain || other == Other::Rider {
            let on_stack_or_field = matches!(from, Zone::Battlefield | Zone::Stack);
            self.w4r.moving.push(Rider {
                card: id,
                zcc: 0,
                chooser: if on_stack_or_field { controller } else { owner },
                exilers,
                other: other != Other::None,
            });
        }
        if other == Other::None {
            Zone::Exile
        } else {
            to // the engine's own replacement moves it there
        }
    }

    /// `move_to`'s second hook: `id` has moved. With one effect to thank, what comes with it happens;
    /// with several, whose it was is asked before anyone has priority.
    pub(super) fn w4r_moved(&mut self, id: ObjId) {
        let Some(i) = self.w4r.moving.iter().rposition(|r| r.card == id) else {
            return;
        };
        let mut r = self.w4r.moving.remove(i);
        r.zcc = self.obj(id).zcc;
        if r.exilers.len() == 1 && !r.other {
            self.w4r_exiled_by(r.exilers[0], id);
        } else {
            self.w4r.riders.push(r);
        }
    }

    fn w4r_exiled_by(&mut self, e: Exiler, card: ObjId) {
        let Some(d) = e.dies else { return };
        if self.has_left(e.controller) {
            return;
        }
        if let Some(def) = d.token {
            let made = std::mem::take(&mut self.last_created);
            let extra = std::mem::take(&mut self.token_replacing);
            self.create_token(e.controller, def);
            self.token_replacing = extra;
            self.last_created = made; // "those tokens" of the effect going on aren't this one
        }
        if d.life > 0 {
            self.gain_life(e.controller, d.life);
        }
        if let Some(d) = e.gaps6 {
            self.w4cg6_exiled_by(d, e.src, e.controller, card);
        }
    }

    fn w4r_riders_next(&mut self) -> bool {
        while let Some(r) = self.w4r.riders.first() {
            let (chooser, src) = (r.chooser, r.exilers[0].src);
            if !self.has_left(chooser) {
                self.w4r_ask(chooser, src, W4cReplaceAsk::WhoseExile);
                return true;
            }
            self.w4r.riders.remove(0); // its cards left with its owner or controller (CR 800.4a)
        }
        false
    }

    fn w4r_exile_answer(&mut self, a: Action) {
        if self.w4r.riders.is_empty() {
            return;
        }
        let r = self.w4r.riders.remove(0);
        let Action::Pick(src) = a else {
            return; // the other effect's, as it already happened
        };
        let Some(&e) = r.exilers.iter().find(|e| e.src == src) else {
            return;
        };
        if self.obj(r.card).zcc == r.zcc {
            // Not the other effects': no void counter, no link, no madness.
            self.obj_mut(r.card).void_counter = false;
            self.exiled_with.retain(|x| (x.2, x.3) != (r.card, r.zcc));
            let madness: Vec<usize> = self
                .def_of(r.card)
                .triggers
                .iter()
                .enumerate()
                .filter(|t| t.1.when == When::MadnessExiled)
                .map(|t| t.0)
                .collect();
            self.triggered.retain(|t| {
                t.source != r.card || !matches!(t.kind, StackKind::Trigger(n) if madness.contains(&n))
            });
        }
        self.w4r_exiled_by(e, r.card);
    }

    // ---------------------------------------------------------------- draws

    fn w4r_abundance(&self, p: PlayerId) -> Option<ObjId> {
        self.w4r_with(p, |e| e.draw_land_or_nonland).first().copied()
    }

    fn w4r_eruth(&self, p: PlayerId) -> Option<ObjId> {
        self.w4r_with(p, |e| e.draw_exiles_to_play > 0).first().copied()
    }

    /// Whether Alhammarret's Archive would double `p`'s next draw.
    fn w4r_archive(&self, p: PlayerId) -> bool {
        !self.in_draw_step_draw
            && !self.draw_replacing
            && !self.w4r.archived_now
            && !self.w4r.draw.as_ref().is_some_and(|d| d.draw_step)
            && self
                .permanents(p)
                .any(|x| self.def_of(x).extra_draws_doubled && !self.lost_abilities(x))
    }

    /// Whether Notion Thief or Words of War would replace `p`'s next draw.
    fn w4r_thief_or_words(&self, p: PlayerId) -> bool {
        let draw_step = self.in_draw_step_draw || self.w4r.draw.as_ref().is_some_and(|d| d.draw_step);
        let first = draw_step
            && self.step == Step::Draw
            && self.active == p
            && self.lp_c.draw_step_first_turn != self.turn;
        self.draw_damage_shields
            .iter()
            .any(|e| e.0 == p && e.4 == self.turn)
            || !first
                && self.opponents(p).any(|q| {
                    !self.lp_c.thief_chain.contains(&q)
                        && !self.players[q].lost
                        && self.permanents(q).any(|x| {
                            self.def_of(x).mana_ext.steals_opponents_extra_draws && !self.lost_abilities(x)
                        })
                })
    }

    /// Whether another replacement than this lane's applies to `p`'s next draw.
    fn w4r_draw_others(&self, p: PlayerId) -> bool {
        self.w4r_archive(p)
            || self.w4r_thief_or_words(p)
            || self.t9_out_of_the_tombs(p)
            || !self.dredge_options(p).is_empty()
    }

    /// Whether `p`'s next draw needs this lane's question.
    pub(super) fn w4r_draw_asks(&self, p: PlayerId) -> bool {
        // A player who can't draw (Narset) has nothing to replace (CR 614.11b, 101.2).
        let barred = self.draws_this_turn[p] >= 1
            && self.opponents(p).any(|q| {
                self.permanents(q)
                    .any(|x| self.def_of(x).opponents_draw_at_most_one && !self.lost_abilities(x))
            });
        !barred
            && (self.w4r_abundance(p).is_some() || (self.w4r_eruth(p).is_some() && self.w4r_draw_others(p)))
    }

    /// `draws_with_dredge`'s hook, before each draw: asks if it needs to (returns true).
    pub(super) fn w4r_ask_draw(
        &mut self,
        p: PlayerId,
        left: u32,
        more: &[(PlayerId, u32)],
        draw_step: bool,
    ) -> bool {
        self.w4r.cleared = false;
        self.w4r.other_first = false;
        let archived = self.w4r.archived.iter().position(|&q| q == p);
        self.w4r.archived_now = !draw_step && archived.is_some();
        if let (false, Some(i)) = (draw_step, archived) {
            self.w4r.archived.remove(i);
        }
        self.w4r.draw = Some(DrawAsk {
            p,
            left,
            more: more.to_vec(),
            draw_step,
            bottom: Vec::new(),
        });
        if self.has_left(p) || !self.w4r_draw_asks(p) {
            self.w4r.draw = None;
            return false;
        }
        let src = self.w4r_abundance(p).or_else(|| self.w4r_eruth(p));
        self.w4r_ask(p, src.expect("one of them asks"), W4cReplaceAsk::Draw);
        true
    }

    fn w4r_draw_answer(&mut self, a: Action) {
        let Some(d) = self.w4r.draw.take() else { return };
        let p = d.p;
        match a {
            Action::Mode(3) => {
                if self.w3cn.on {
                    self.w3cn_take_exempt(p); // Thought Reflection's second draw (game/w3c_n.rs)
                }
                self.w4r.archived_now = false;
                self.w4r_exile_to_play(p);
            }
            Action::Mode(k @ (1 | 2)) => {
                if self.w3cn.on {
                    self.w3cn_take_exempt(p);
                }
                self.w4r.archived_now = false;
                let bottom = self.w4r_reveal_until(p, k == 1);
                if bottom.len() > 1 {
                    let src = self.w4r_abundance(p).unwrap_or(bottom[0]);
                    self.w4r.draw = Some(DrawAsk { bottom, ..d });
                    return self.w4r_ask(p, src, W4cReplaceAsk::Bottom);
                }
            }
            _ => {
                // Not these: whatever else would replace it, or the draw.
                self.w4r.cleared = true;
                self.w4r.other_first = self.w4r_eruth(p).is_some();
                let (left, more, draw_step) = (d.left, d.more.clone(), d.draw_step);
                if self.t9_out_of_the_tombs(p) {
                    if self.t9_ask_out_of_the_tombs(p, left, more, draw_step) {
                        return;
                    }
                } else if !self.dredge_options(p).is_empty() {
                    let player = p;
                    return self.ask(
                        p,
                        Decision::Dredge {
                            player,
                            left,
                            more,
                            draw_step,
                        },
                    );
                } else if !self.mpma_thief_options(p, draw_step).is_empty() {
                    let player = p;
                    return self.ask(
                        p,
                        Decision::MaNotionThief {
                            player,
                            left,
                            more,
                            draw_step,
                        },
                    );
                } else {
                    self.in_draw_step_draw = draw_step;
                    self.draw_now(p);
                    self.in_draw_step_draw = false;
                }
            }
        }
        self.after_draw_replacement(p, d.left, d.more, d.draw_step);
    }

    /// `draw_now`'s hook: Eruth, and draws that must be asked about first. Returns true if this draw
    /// is taken care of.
    pub(super) fn w4r_draw(&mut self, p: PlayerId) -> bool {
        let asked = std::mem::take(&mut self.w4r.cleared);
        let other_first = std::mem::take(&mut self.w4r.other_first);
        let can_wait = self.resolving.is_some() && self.t9.no_defer == 0;
        if !asked && can_wait && self.w4r_draw_asks(p) {
            self.w3cn_draw_waits(p, 1); // one of Thought Reflection's stays one (game/w3c_n.rs)
            self.t9.deferred.push_back(p); // Notion Thief's own draw
            return true;
        }
        let eruth = self.w4r_eruth(p).is_some();
        if eruth && !(other_first && (self.w4r_archive(p) || self.w4r_thief_or_words(p))) {
            self.w4r.archived_now = false;
            self.w4r_exile_to_play(p);
            return true;
        }
        let mine = eruth || self.w4r_abundance(p).is_some();
        if mine && can_wait && self.w4r_archive(p) && !self.w4r_thief_or_words(p) {
            // The Archive's two draws, each asked about in turn and not doubled again (CR 614.5).
            self.w3cn_draw_waits(p, 2);
            self.t9.deferred.push_front(p);
            self.t9.deferred.push_front(p);
            self.w4r.archived.extend([p, p]);
            return true;
        }
        if std::mem::take(&mut self.w4r.archived_now) && !self.draw_replacing {
            self.w4r.cleared = true;
            self.w4r.other_first = other_first;
            self.draw_replacing = true;
            self.draw_now(p);
            self.draw_replacing = false;
            return true;
        }
        false
    }

    /// Eruth: "exile the top two cards of your library instead. You may play those cards this turn."
    fn w4r_exile_to_play(&mut self, p: PlayerId) {
        let n = self
            .w4r_with(p, |e| e.draw_exiles_to_play > 0)
            .first()
            .map_or(0, |&x| self.def_of(x).lp_pb.w4c_replace.draw_exiles_to_play);
        let top: Vec<ObjId> = self.players[p]
            .library
            .iter()
            .rev()
            .take(n as usize)
            .copied()
            .collect();
        for c in top {
            self.move_to(c, Zone::Exile);
            if self.obj(c).zone == Zone::Exile {
                self.obj_mut(c).playable = Some((p, self.turn));
            }
        }
    }

    /// Abundance: the first land (or nonland) card from the top goes to `p`'s hand, the others to the
    /// bottom, for now in the order they were revealed. Returns those.
    fn w4r_reveal_until(&mut self, p: PlayerId, land: bool) -> Vec<ObjId> {
        let mut rest = Vec::new();
        let mut hit = None;
        for &c in self.players[p].library.iter().rev() {
            if self.def_of(c).types.land == land {
                hit = Some(c);
                break;
            }
            rest.push(c);
        }
        if let Some(c) = hit {
            self.move_to(c, Zone::Hand);
        }
        for &c in &rest {
            self.w4r_to_bottom(p, c);
        }
        rest
    }

    fn w4r_to_bottom(&mut self, p: PlayerId, c: ObjId) {
        let lib = &mut self.players[p].library;
        if let Some(i) = lib.iter().position(|&x| x == c) {
            lib.remove(i);
            lib.insert(0, c);
        }
    }

    fn w4r_bottom_answer(&mut self, a: Action) {
        let Some(mut d) = self.w4r.draw.take() else { return };
        if let Action::Pick(c) = a {
            self.w4r_to_bottom(d.p, c);
            d.bottom.retain(|&x| x != c);
            if d.bottom.len() > 1 {
                let (p, src) = (d.p, self.w4r_abundance(d.p).unwrap_or(c));
                self.w4r.draw = Some(d);
                return self.w4r_ask(p, src, W4cReplaceAsk::Bottom);
            }
        }
        for &c in &d.bottom {
            self.w4r_to_bottom(d.p, c);
        }
        self.after_draw_replacement(d.p, d.left, d.more, d.draw_step);
    }

    // ---------------------------------------------------------------- the rest

    /// "That many plus one" for +1/+1 counters put on creature `id`: one for each other permanent of
    /// its controller's with it (Benevolent Hydra).
    pub(super) fn w4r_another_plus(&self, id: ObjId) -> i32 {
        if !self.types_of(id).creature {
            return 0;
        }
        self.w4r_with(self.obj(id).controller, |e| e.another_creature_counters_plus_one)
            .into_iter()
            .filter(|&x| x != id)
            .count() as i32
    }

    /// `Effect::Surveil`'s hook: asks about each Enhanced Surveillance, then runs the surveil again
    /// with the number settled. Returns true if a decision is now pending.
    pub(super) fn w4r_ask_surveil(&mut self, p: PlayerId, n: u8) -> bool {
        let library = self.players[p].library.len();
        if std::mem::take(&mut self.w4r.surveil_ready) {
            return false;
        }
        let with = self.w4r_with(p, |e| e.surveil_two_more);
        if with.is_empty() || self.resolving.is_none() || library <= n as usize {
            return false; // nothing more to look at
        }
        self.w4r.surveil = Some((n, with.len().min(20) as u8));
        self.w4r_ask(p, with[0], W4cReplaceAsk::SurveilMore);
        true
    }

    fn w4r_surveil_answer(&mut self, a: Action) {
        let (Some((n, left)), Some(r)) = (self.w4r.surveil.take(), self.resolving.as_ref()) else {
            return;
        };
        let p = r.item.controller;
        let n = if a == Action::Yes { n.saturating_add(2) } else { n };
        if left > 1 && self.players[p].library.len() > n as usize {
            if let Some(&x) = self.w4r_with(p, |e| e.surveil_two_more).first() {
                self.w4r.surveil = Some((n, left - 1));
                return self.w4r_ask(p, x, W4cReplaceAsk::SurveilMore);
            }
        }
        self.w4r.surveil_ready = true;
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::Surveil { n });
        }
    }

    fn w4r_archangel(&self, p: PlayerId) -> Option<ObjId> {
        self.w4r_with(p, |e| e.lose_exiles_this_resets_life)
            .first()
            .copied()
    }

    /// The Golden Throne (`CardDef::lose_replacement`).
    fn w4r_throne(&self, p: PlayerId) -> Option<ObjId> {
        self.permanents(p)
            .find(|&x| self.def_of(x).lose_replacement && !self.lost_abilities(x))
    }

    /// `p` would lose the game: whether Exquisite Archangel replaces that. With The Golden Throne too,
    /// `p` chooses which applies (CR 616.1): they're asked before anyone has priority.
    pub(super) fn w4r_lose_instead(&mut self, p: PlayerId) -> bool {
        let Some(x) = self.w4r_archangel(p) else {
            return self.w4r.losing.contains(&p);
        };
        if self.w4r_throne(p).is_none() {
            self.w4r.losing.retain(|&q| q != p);
            self.w4r_exiled_to_stay_in(p, x);
        } else {
            self.players[p].lost = false;
            if !self.w4r.losing.contains(&p) {
                self.w4r.losing.push(p);
            }
        }
        true
    }

    /// Asks the first player with two ways not to lose; one that's alone by now just applies.
    fn w4r_losing_next(&mut self) -> bool {
        while let Some(&p) = self.w4r.losing.first() {
            if !self.has_left(p) {
                match (self.w4r_archangel(p), self.w4r_throne(p)) {
                    (Some(x), Some(_)) => {
                        self.w4r_ask(p, x, W4cReplaceAsk::LoseInstead);
                        return true;
                    }
                    (Some(x), None) | (None, Some(x)) => self.w4r_exiled_to_stay_in(p, x),
                    (None, None) => {
                        self.w4r.losing.remove(0);
                        self.lose_game_now(p);
                        continue;
                    }
                }
            }
            self.w4r.losing.retain(|&q| q != p);
        }
        false
    }

    /// "Instead exile [`x`] and your life total becomes" your starting life total (Exquisite
    /// Archangel) or 1 (The Golden Throne).
    fn w4r_exiled_to_stay_in(&mut self, p: PlayerId, x: ObjId) {
        let life = if self.def_of(x).lose_replacement {
            1
        } else {
            self.starting_life
        };
        self.move_to(x, Zone::Exile);
        self.players[p].lost = false;
        self.players[p].drew_from_empty = false;
        // A life total that becomes a number is a gain or loss of the difference (CR 119.5).
        let by = life - self.players[p].life;
        match by {
            1.. => self.gain_life(p, by),
            0 => {}
            _ => self.lose_life(p, -by),
        }
    }

    /// "Sacrifice another Vampire or Zombie": the ones with only the second subtype (Kalitas).
    pub(super) fn w4r_or_subtype(&self, p: PlayerId, id: ObjId, a: &Activated, v: &mut Vec<ObjId>) {
        let Some(or) = a.lp_v.sacrifice_or_subtype else {
            return;
        };
        let more: Vec<ObjId> = self
            .permanents(p)
            .filter(|c| !v.contains(c) && self.has_subtype(*c, or) && !self.cant_be_sacrificed(*c))
            .filter(|&c| !(a.sacrifice_another && c == id))
            .collect();
        v.extend(more);
    }

    pub(super) fn w4r_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cReplaceEffect) {
        match e {
            W4cReplaceEffect::ShuffleYourGraveyardIntoLibrary => {
                let p = item.controller;
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
            }
            W4cReplaceEffect::CounterUnlessPaysXExile(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let payer = self
                    .items
                    .iter()
                    .rev()
                    .find(|i| i.kind == StackKind::Spell && i.source == id)
                    .map(|i| i.controller);
                let (Some(payer), false) = (payer, self.uncounterable(id)) else {
                    return;
                };
                let zcc = self.obj(id).zcc;
                self.w4r.counter_exiles.push((id, zcc, item.source));
                let cost = ManaCost {
                    generic: item.x,
                    ..ManaCost::default()
                };
                self.ask(payer, Decision::PayOrCountered { cost, against: id });
            }
        }
    }
}
