//! Push 4, lane bugs17: the extra tokens of "those tokens plus ..." (Chatterfang, Peregrin Took,
//! Quina, Stridehangar Automaton, Xorn) and of Academy Manufactor.
//!
//! "The additional Squirrel tokens won't have any abilities the other tokens were created with.
//! Anything else specified in the effect creating the token (such as tapped, attacking, "That token
//! gains haste," or "Exile that token at end of combat") applies to both the original tokens and the
//! Squirrels." (Chatterfang, 2021-06-18; the others have the same ruling.)
//!
//! Each extra token is linked to one of the tokens it came with. As a token with extras is created, a
//! [`Mark`] notes how it is; once its effect is done (before the next one of the same spell or ability,
//! or before a player gets priority), whatever the effect did to it is done to its extras as well
//! ([`Game::w4b17_mirror`]). A later "They gain haste" or "Sacrifice them ..." of the same ability uses
//! [`Game::w4b17_created`]. What's part of a token (its characteristics, "except it has haste") isn't
//! passed on: [`Game::w4b17_created_with`].
use super::w4c_bugs12::CopiesMade;
use super::*;
use crate::effect::{W3cCEffect, W4cBugs17Effect};

/// What an effect can say about the tokens it creates, as it is for one of them now.
#[derive(Clone, Copy, Debug)]
struct Said {
    tapped: bool,
    granted: Keywords,
    keyword_counters: Keywords,
    sacrifice_at_end: bool,
    exile_at_end: bool,
    sacrifice_end_combat: bool,
    exile_end_combat: bool,
    /// How many until-end-of-turn effects and goads there are on it.
    until_eot: usize,
    goads: usize,
}

/// A token that extra tokens came with, while the effect that created it goes on.
#[derive(Clone, Debug)]
struct Mark {
    token: ObjId,
    zcc: u32,
    /// How it was as it was created.
    was: Said,
    extras: Vec<ObjId>,
    /// +1/+1 counters the effect put on it, and whether it entered with them.
    counters: Vec<(i32, bool)>,
}

/// Which extra of "one or more tokens" (one for all the tokens created at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Once {
    Tokens,
    Treasures,
    Artifacts,
}

/// Lane bugs17's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs17State {
    marks: Vec<Mark>,
    /// (token, extra token) created on turn `links_turn`.
    links: Vec<(ObjId, ObjId)>,
    links_turn: u32,
    /// While one effect creates its tokens: the extras for "one or more tokens" already made for it.
    event: Option<Vec<(PlayerId, Once)>>,
    /// Plain tokens created instead of copies, while the effect goes on.
    plain: Vec<ObjId>,
}

impl Game {
    pub(super) fn w4b17_effect(&mut self, e: W4cBugs17Effect) {
        match e {
            W4cBugs17Effect::CreatedWithUntilEndOfTurn(keywords) => {
                for id in self.last_created.clone() {
                    if self.obj(id).zone == Zone::Battlefield {
                        let zcc = self.obj(id).zcc;
                        self.until_eot.push(Modifier {
                            obj: id,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords,
                            dies: None,
                        });
                    }
                }
            }
            W4cBugs17Effect::CreatedGain(k) => {
                for id in self.w4b17_created() {
                    let o = self.obj_mut(id);
                    o.granted = o.granted.with(k);
                }
            }
        }
    }

    /// One effect starts (or stops) creating tokens: "one or more tokens" is all it creates.
    pub(super) fn w4b17_event(&mut self, open: bool) {
        self.w4b17.event = open.then(Vec::new);
    }

    /// Whether an effect is creating tokens as one event now.
    pub(super) fn w4b17_in_event(&self) -> bool {
        self.w4b17.event.is_some()
    }

    /// The effect going on creates tokens once more, after those so far ("investigate twice").
    pub(super) fn w4b17_next_event(&mut self) {
        if let Some(done) = &mut self.w4b17.event {
            done.clear();
        }
    }

    /// Whether `k` still applies for `p` to the tokens being created now; from here on it has.
    fn w4b17_once(&mut self, p: PlayerId, k: Once) -> bool {
        match &mut self.w4b17.event {
            Some(done) if done.contains(&(p, k)) => false,
            Some(done) => {
                done.push((p, k));
                true
            }
            None => true,
        }
    }

    fn w4b17_said(&self, x: ObjId) -> Said {
        let o = self.obj(x);
        Said {
            tapped: o.tapped,
            granted: o.granted,
            keyword_counters: o.keyword_counters,
            sacrifice_at_end: o.sacrifice_at_end,
            exile_at_end: o.exile_at_end,
            sacrifice_end_combat: o.sacrifice_end_combat,
            exile_end_combat: o.exile_end_combat,
            until_eot: self.until_eot.on(x).count(),
            goads: self.goaded.iter().filter(|g| g.0 == x).count(),
        }
    }

    /// Token `x` was just created, and extra tokens come with it.
    pub(super) fn w4b17_mark(&mut self, x: ObjId) {
        let mark = Mark {
            token: x,
            zcc: self.obj(x).zcc,
            was: self.w4b17_said(x),
            extras: Vec::new(),
            counters: Vec::new(),
        };
        self.w4b17.marks.push(mark);
    }

    /// What the effect did to token `x` so far is part of the token ("except it has haste"), so its
    /// extras don't get it.
    pub(super) fn w4b17_created_with(&mut self, x: ObjId) {
        let was = self.w4b17_said(x);
        if let Some(m) = self.w4b17.marks.iter_mut().find(|m| m.token == x) {
            m.was = was;
        }
    }

    /// The effect that created `x` puts `n` +1/+1 counters on it, or has it enter with them.
    pub(super) fn w4b17_counters(&mut self, x: ObjId, n: i32, entering: bool) {
        self.put_plus_counters(x, n, entering);
        if let Some(m) = self.w4b17.marks.iter_mut().find(|m| m.token == x) {
            m.counters.push((n, entering));
        }
    }

    /// The tokens just created with their extras: "they", "those tokens".
    pub(super) fn w4b17_created(&self) -> Vec<ObjId> {
        let mut all = self.last_created.clone();
        if self.w4b17.links_turn == self.turn {
            let extras = self
                .w4b17
                .links
                .iter()
                .filter(|l| self.last_created.contains(&l.0));
            all.extend(extras.map(|l| l.1));
        }
        all
    }

    /// Creates `n` tokens `def` for `p` that come with `token`.
    fn w4b17_extra_tokens(&mut self, p: PlayerId, token: ObjId, def: usize, n: i32) {
        let extras = self.w4b12_extra_tokens(p, def, n);
        if self.w4b17.links_turn != self.turn {
            self.w4b17.links.clear();
            self.w4b17.links_turn = self.turn;
        }
        self.w4b17.links.extend(extras.iter().map(|&x| (token, x)));
        if let Some(m) = self.w4b17.marks.iter_mut().find(|m| m.token == token) {
            m.extras.extend(extras);
        }
    }

    /// `create_token`'s hook: the extras of the tokens it just created (`last_created`) for `p`.
    pub(super) fn w4b17_token_extras(&mut self, p: PlayerId, def: usize) {
        if self.token_replacing || self.last_created.is_empty() {
            return;
        }
        let mut batch = self.w4b12_batch(p, None);
        if !batch.any() {
            return;
        }
        let types = self.defs[def].types;
        for x in self.last_created.clone() {
            self.w4b17_mark(x);
            batch.made.push((x, def, types.creature, types.artifact));
        }
        self.w4b17_extras(&batch);
    }

    /// Academy Manufactor: the plain Clue, Food or Treasure `p` creates instead of a token that has one
    /// of those types besides others (a copy of Goldhound); `d` is what it would be. (The other two of
    /// "one of each" are among its extras.)
    fn w4b17_plain_kind(&self, p: PlayerId, d: &CardDef) -> Option<usize> {
        let kind = ["Clue", "Food", "Treasure"]
            .iter()
            .position(|k| d.subtypes.iter().any(|s| s == k))?;
        let applies = |x: &ObjId| !self.lost_abilities(*x);
        let mut sources = self.permanents(p).filter(applies);
        let kinds = sources.find_map(|x| self.def_of(x).clue_food_treasure)?;
        Some(kinds[kind])
    }

    /// `create_token`'s hook: what `p` creates instead of `def`.
    pub(super) fn w4b17_token_instead(&self, p: PlayerId, def: usize) -> usize {
        if self.token_replacing {
            return def;
        }
        self.w4b17_plain_kind(p, &self.defs[def]).unwrap_or(def)
    }

    /// `move_to`'s hook: the token copy `id` is about to be created. If it would be a Clue, Food or
    /// Treasure, Academy Manufactor's plain one is created instead of the copy.
    pub(super) fn w4b17_copy_instead(&mut self, id: ObjId) {
        let o = self.obj(id);
        if o.zone != Zone::Hand || !self.is_token(id) || self.token_replacing || self.lpjn.not_created {
            return;
        }
        let Some(def) = self.w4b17_plain_kind(o.controller, self.def_of(id)) else {
            return;
        };
        if o.def == def && o.w3cc.form == 0 {
            return;
        }
        let o = self.obj_mut(id);
        o.def = def;
        o.w3cc.form = 0;
        o.transformed = false;
        self.w4b17.plain.push(id);
        self.w4b17_as_plain(id);
    }

    /// No exception of the copy that `id` would have been ("except it's 1/1", "it's also a Zombie")
    /// goes for the plain token created instead.
    fn w4b17_as_plain(&mut self, id: ObjId) {
        let o = self.obj_mut(id);
        o.copy_base_pt = None;
        o.extra_subtypes.clear();
        o.subtype_override = None;
        o.eternalized = false;
        o.also_artifact = false;
        o.copy_enchantment_only = false;
        o.type_changes.clear();
    }

    /// Creates the extra tokens that come with `c.made`.
    pub(super) fn w4b17_extras(&mut self, c: &CopiesMade) {
        let p = c.p;
        // Academy Manufactor: "instead create one of each"; each further one applies to all three
        // ("If you control two Academy Manufactors ... three times that many", 2021-06-18).
        if let Some(kinds) = c.kinds {
            let each = 3i32.pow(c.manufactors.clamp(1, 8) - 1);
            for &(x, def, ..) in c.made.iter().filter(|m| kinds.contains(&m.1)) {
                for t in kinds {
                    self.w4b17_extra_tokens(p, x, t, each - i32::from(t == def));
                }
            }
        }
        // As many as the tokens, which a doubler already multiplied (CR 616.1: in either order, one
        // token and a doubler make two of each). One for creature tokens only (Ojer Taq) multiplies a
        // creature that comes with a noncreature.
        for &t in &c.each {
            let more = self.creature_token_tripling(p, self.defs[t].types.creature);
            for &(x, _, creature, _) in &c.made {
                self.w4b17_extra_tokens(p, x, t, if creature { 1 } else { more });
            }
        }
        // One for all the tokens created at once.
        let Some(&(first, ..)) = c.made.first() else {
            return;
        };
        if !c.once.is_empty() && self.w4b17_once(p, Once::Tokens) {
            for &t in &c.once {
                self.w4b17_one_extra(p, first, t);
            }
        }
        let treasure = c.made.iter().find(|m| c.once_if_made.contains(&m.1));
        if let Some(&(x, def, ..)) = treasure {
            if self.w4b17_once(p, Once::Treasures) {
                for &t in c.once_if_made.iter().filter(|&&t| t == def) {
                    self.w4b17_one_extra(p, x, t);
                }
            }
        }
        let artifact = c
            .made
            .iter()
            .find(|m| m.3)
            .filter(|_| !c.once_if_artifact.is_empty());
        if let Some(&(x, ..)) = artifact {
            if self.w4b17_once(p, Once::Artifacts) {
                for &t in &c.once_if_artifact {
                    self.w4b17_one_extra(p, x, t);
                }
            }
        }
    }

    /// "Plus an additional ... token", itself multiplied by `p`'s doublers.
    fn w4b17_one_extra(&mut self, p: PlayerId, token: ObjId, t: usize) {
        let creature = self.defs[t].types.creature;
        let n = self.token_doubling(p) * self.creature_token_tripling(p, creature);
        self.w4b17_extra_tokens(p, token, t, n);
    }

    /// The effects that created the marked tokens are done: what they did to each token goes for the
    /// tokens that came with it, too.
    pub(super) fn w4b17_mirror(&mut self) {
        for x in std::mem::take(&mut self.w4b17.plain) {
            self.w4b17_as_plain(x);
            // Put onto the battlefield attacking, but it isn't a creature (CR 508.4).
            let creature = self.types_of(x).creature;
            if let Some(c) = self.combat.as_mut().filter(|_| !creature) {
                c.attackers.retain(|&a| a != x);
                c.attacked.retain(|a| a.0 != x);
                c.at_planeswalker.retain(|a| a.0 != x);
            }
        }
        for m in std::mem::take(&mut self.w4b17.marks) {
            let (token, was) = (m.token, m.was);
            let o = self.obj(token);
            if m.extras.is_empty() || o.zone != Zone::Battlefield || o.zcc != m.zcc {
                continue;
            }
            let now = self.w4b17_said(token);
            let gained = now.granted.without(was.granted);
            let counters = now.keyword_counters.without(was.keyword_counters);
            let until_eot: Vec<Modifier> = self.until_eot.on(token).skip(was.until_eot).copied().collect();
            let goads: Vec<_> = self.goaded.iter().filter(|g| g.0 == token).copied().collect();
            for x in m.extras {
                if self.obj(x).zone != Zone::Battlefield {
                    continue;
                }
                let zcc = self.obj(x).zcc;
                let o = self.obj_mut(x);
                o.tapped |= now.tapped && !was.tapped;
                o.granted = o.granted.with(gained);
                o.sacrifice_at_end |= now.sacrifice_at_end && !was.sacrifice_at_end;
                o.exile_at_end |= now.exile_at_end && !was.exile_at_end;
                o.sacrifice_end_combat |= now.sacrifice_end_combat && !was.sacrifice_end_combat;
                o.exile_end_combat |= now.exile_end_combat && !was.exile_end_combat;
                for &e in &until_eot {
                    self.until_eot.push(Modifier { obj: x, zcc, ..e });
                }
                for &(_, _, until, by) in goads.iter().skip(was.goads) {
                    self.goaded.push((x, zcc, until, by));
                }
                if counters != Keywords::NONE {
                    let o = self.obj_mut(x);
                    o.keyword_counters = o.keyword_counters.with(counters);
                    let p = o.controller;
                    self.counters_placed(p, 1);
                    self.counter_put_on(x);
                }
                for &(n, entering) in &m.counters {
                    self.put_plus_counters(x, n, entering);
                }
                self.w4b17_attack_with(token, x);
                self.w4b17_delayed_with((token, m.zcc), (x, zcc));
            }
        }
    }

    /// Extra token `x` is attacking if `token`, created attacking, is: the same player, planeswalker or
    /// battle, or else its controller chooses for each of them (CR 508.4).
    fn w4b17_attack_with(&mut self, token: ObjId, x: ObjId) {
        if !self.types_of(x).creature || self.obj(x).controller != self.active {
            return;
        }
        let multi = self.multi_combat_now();
        let Some(c) = self.combat.as_mut() else { return };
        if !c.attackers.contains(&token) || c.attackers.contains(&x) {
            return;
        }
        c.attackers.push(x);
        let player = c.attacked.iter().find(|a| a.0 == token).map(|a| a.1);
        c.attacked.extend(player.map(|q| (x, q)));
        let walker = c.at_planeswalker.iter().find(|a| a.0 == token).map(|a| a.1);
        c.at_planeswalker.extend(walker.map(|w| (x, w)));
        if multi && player.is_none() {
            let asks = |id| Effect::LaneW3cC(W3cCEffect::ChooseAttacked(id));
            if let Some(r) = self.resolving.as_mut() {
                if r.remaining.contains(&asks(token)) {
                    r.remaining.push_front(asks(x));
                }
            }
        }
    }

    /// Delayed "sacrifice those tokens" lists: encore's, whose tokens also attack their player if able,
    /// and Firion's.
    fn w4b17_delayed_with(&mut self, token: (ObjId, u32), x: (ObjId, u32)) {
        let encored = self.w3cf.encored.iter().find(|e| (e.token, e.zcc) == token);
        if let Some(e) = encored.copied() {
            self.w3cf.encored.push(w3c_f::Encored {
                token: x.0,
                zcc: x.1,
                ..e
            });
        }
        if self.lpf.firion_tokens.contains(&token) {
            self.lpf.firion_tokens.push(x);
        }
    }
}
