//! Push 4, core lane copy6: Vesuvan Shapeshifter and Infinite Reflection.
//!
//! **Vesuvan Shapeshifter** ("as this creature enters or is turned face up, you may choose another
//! creature ... until this creature is turned face down, it becomes a copy").
//! - Entering is lane C's [`crate::card::W3cEnter`] with `W3cEnterExtra::UntilTurnedFaceDown`. The same
//!   `enter` says what it may copy, and with which exception, as it's turned face up
//!   ([`W4cCopy6Ext::copies_as_turned_up`]).
//! - Turning it face up in any way ends in `Game::turned_face_up`. There the rest waits (its own and
//!   everything else's "turned face up" triggers) until [`W4cCopy6Why::TurnedUp`] is answered: before the
//!   next effect of a resolving spell or ability, or before anyone gets priority. Then the triggers and
//!   "as this is turned face up" counters are the copied creature's.
//! - The copy is a layer of lane C's that ends as the permanent is turned face down.
//! - [`W4cCopy6Effect::TurnSourceFaceDown`] turns a permanent face down. Everyone knows which card that is
//!   ([`Game::hidden_face_down`] leaves it out). Only a morph cost turns it up again: it isn't
//!   manifested (CR 701.40b).
//!
//! **Infinite Reflection.**
//! - [`W4cCopy6Effect::OthersBecomeEnchanted`] copies the creature the Aura entered attached to, wherever
//!   the Aura is by then. The state keeps which one it was, not the trigger: a stack entry that names a
//!   face-down creature would pin its identity in `Game::determinize`.
//! - "Nontoken creatures you control enter as a copy of enchanted creature" is applied in `move_to`,
//!   once the destination is settled and before anything reads what enters. Two or more of these on
//!   creatures with different copiable values: the player chooses which effect is applied last (CR
//!   616.1). A spell's controller is asked before it enters. A creature that enters in another way
//!   waits, as it does for Jinnie Fay's question: nothing triggers until [`W4cCopy6Why::EntersAs`] is
//!   answered.
//! - A permanent can be such a copy under its face-down status. Then its own card (`printed_def`) is what's
//!   hidden, a morph cost is the copied card's, and a manifested creature card is turned up for its own
//!   mana cost.
//!
//! Every hook does nothing unless a card with this lane's pieces is in the game ([`W4cCopy6State::on`]).

use super::w3c_c::Ends;
use super::w4c_copy4::W4cCopy4Why;
use super::*;
use crate::effect::W4cCopy6Effect;

#[derive(Clone, Debug, Default)]
pub struct W4cCopy6State {
    /// A card in the game uses this lane's pieces: until then every hook does nothing.
    pub on: bool,
    /// Permanents just turned face up whose copy question is still open.
    turning: Vec<Turning>,
    /// This permanent's question is answered: `turned_face_up` goes on.
    finishing: Option<ObjId>,
    /// Permanents turned face down here: (object, zone-change count).
    turned_down: Vec<(ObjId, u32)>,
    /// Permanents that were manifested: (object, zone-change count).
    manifested: Vec<(ObjId, u32)>,
    /// What each Aura with [`W4cCopy6Effect::OthersBecomeEnchanted`] entered attached to.
    attached: Vec<Attached>,
    /// The creature spell about to enter, and the creature its controller chose.
    choice: Option<(ObjId, ObjId)>,
    /// What is entering as a copy right now. With more than one entry the choice is still open.
    entering: Option<(ObjId, Vec<Copied>)>,
    /// Creatures that entered in another way than as a spell and wait for that choice.
    held: Vec<Held>,
    /// Who gets priority after a question asked outside a resolution.
    then: Option<PlayerId>,
}

#[derive(Clone, Copy, Debug)]
struct Turning {
    id: ObjId,
    zcc: u32,
    /// Who turned it face up, once lane facedown's hook has said so.
    by: Option<PlayerId>,
    asked: bool,
}

#[derive(Clone, Copy, Debug)]
struct Attached {
    aura: ObjId,
    zcc: u32,
    to: (ObjId, u32),
    /// Whether that creature was face down as a player last got priority.
    face_down: bool,
}

/// A creature to copy, and its copiable values: a definition and a form (`W3cObj::form`).
type Copied = (ObjId, usize, u32);

#[derive(Clone, Debug)]
struct Held {
    id: ObjId,
    zcc: u32,
    from: Zone,
    last_controller: PlayerId,
    copies: Vec<Copied>,
    asked: bool,
}

/// What this lane asks, in a [`W4cCopy4Why::Copy6`].
#[derive(Clone, Debug, PartialEq)]
pub enum W4cCopy6Why {
    /// "As this creature is turned face up, you may choose another creature": `Pick` it, or `No`.
    TurnedUp { card: ObjId },
    /// `card` enters as a copy of one of these enchanted creatures: `Pick` the one whose copy effect is
    /// applied last.
    EntersAs { card: ObjId, creatures: Vec<ObjId> },
}

fn ask_why(why: W4cCopy6Why) -> Decision {
    Decision::W4cCopy4Ask(Box::new(W4cCopy4Why::Copy6(why)))
}

impl Game {
    pub(super) fn w4copy6_note_def(&mut self, def: usize) {
        self.w4copy6.on |= self.defs[def].gr_pc.w4c_copy6 != crate::card::W4cCopy6Ext::default();
    }

    fn w4copy6_here(&self, id: ObjId, zcc: u32) -> bool {
        self.obj(id).zcc == zcc && self.obj(id).zone == Zone::Battlefield
    }

    // ------------------------------------------------------------------------------- questions

    /// Before `p` gets priority: notes what new Auras are attached to, then asks what's open. True if
    /// it asked.
    pub(super) fn w4copy6_before_priority(&mut self, p: PlayerId) -> bool {
        self.w4copy6_note_attached();
        self.w4copy6.then = Some(p);
        self.w4copy6_ask_next()
    }

    /// Asks the next open question. True if it did.
    pub(super) fn w4copy6_ask_next(&mut self) -> bool {
        if self.decision.is_some() || self.is_over() {
            return false;
        }
        while let Some(&t) = self.w4copy6.turning.first() {
            let you = self.obj(t.id).controller;
            // Asked already: whoever was to answer has left the game.
            if t.asked || !self.w4copy6_here(t.id, t.zcc) || self.has_left(you) {
                self.w4copy6.turning.remove(0);
                self.w4copy6_turned_up(t, None);
                continue;
            }
            self.w4copy6.turning[0].asked = true;
            self.ask(you, ask_why(W4cCopy6Why::TurnedUp { card: t.id }));
            return true;
        }
        while let Some(h) = self.w4copy6.held.first() {
            let (card, zcc, asked) = (h.id, h.zcc, h.asked);
            let creatures: Vec<ObjId> = h.copies.iter().map(|c| c.0).collect();
            let you = self.obj(card).controller;
            if asked || !self.w4copy6_here(card, zcc) || self.has_left(you) {
                let h = self.w4copy6.held.remove(0);
                self.w4copy6_let_enter(h, 0);
                continue;
            }
            self.w4copy6.held[0].asked = true;
            self.ask(you, ask_why(W4cCopy6Why::EntersAs { card, creatures }));
            return true;
        }
        false
    }

    pub(super) fn w4copy6_answers(&self, why: &W4cCopy6Why) -> Vec<Action> {
        match why {
            W4cCopy6Why::TurnedUp { card } => self.w3cc_enter_actions(*card), // game/w3c_c.rs
            W4cCopy6Why::EntersAs { creatures, .. } => creatures.iter().copied().map(Action::Pick).collect(),
        }
    }

    pub(super) fn w4copy6_decided(&mut self, why: W4cCopy6Why, a: Action) {
        let of = match a {
            Action::Pick(of) => Some(of),
            _ => None,
        };
        match why {
            W4cCopy6Why::TurnedUp { card } => {
                if let Some(n) = self.w4copy6.turning.iter().position(|t| t.id == card) {
                    let t = self.w4copy6.turning.remove(n);
                    self.w4copy6_turned_up(t, of);
                }
            }
            W4cCopy6Why::EntersAs { card, .. } => {
                if let Some(n) = self.w4copy6.held.iter().position(|h| h.id == card) {
                    let h = self.w4copy6.held.remove(n);
                    let chosen = h.copies.iter().position(|c| Some(c.0) == of);
                    self.w4copy6_let_enter(h, chosen.unwrap_or(0));
                } else {
                    self.w4copy6.choice = of.map(|of| (card, of)); // a spell, which now enters
                }
            }
        }
        if self.decision.is_some() {
            return;
        }
        if self.resolving.is_some() {
            self.continue_resolving();
        } else {
            let then = self.w4copy6.then.take().unwrap_or(self.active);
            self.give_priority(then);
        }
    }

    // --------------------------------------------------------------------------- turned face up

    /// `turned_face_up`'s hook: true if `id`'s controller first chooses what it becomes a copy of.
    pub(super) fn w4copy6_turning_up(&mut self, id: ObjId) -> bool {
        self.w4copy6.turned_down.retain(|e| e.0 != id);
        self.w4copy6.manifested.retain(|e| e.0 != id);
        if self.w4copy6.finishing == Some(id)
            || self.obj(id).zone != Zone::Battlefield
            || !self.def_of(id).gr_pc.w4c_copy6.copies_as_turned_up
            || self.lost_abilities(id)
            || self.w3cc_enter_options(id).is_empty()
        {
            return false;
        }
        let zcc = self.obj(id).zcc;
        self.w4copy6.turning.push(Turning {
            id,
            zcc,
            by: None,
            asked: false,
        });
        true
    }

    /// `w4cfd_turned_up`'s hook: true if what it does about `id` waits for the answer too.
    pub(super) fn w4copy6_turned_up_by(&mut self, id: ObjId, by: PlayerId) -> bool {
        let Some(t) = self.w4copy6.turning.iter_mut().find(|t| t.id == id) else {
            return false;
        };
        t.by = Some(by);
        true
    }

    /// The answer about a permanent turned face up: it becomes a copy of `of`, if any, and what waited
    /// for that happens. A copied creature that says the same doesn't ask again: whatever it could become
    /// could have been chosen at once.
    fn w4copy6_turned_up(&mut self, t: Turning, of: Option<ObjId>) {
        if !self.w4copy6_here(t.id, t.zcc) {
            return;
        }
        if let Some(of) = of {
            let rider = self.def_of(t.id).gr_pc.w3c_c.enter.map(|e| e.rider);
            let (def, form) = self.w3cc_copy_of(of, false, true, rider, None);
            // What a copied face-down creature is stays hidden, here too.
            let def = if self.obj(of).face_down {
                self.obj(t.id).def
            } else {
                def
            };
            self.w3cc_apply(t.id, def, form, Some(Ends::TurnedFaceDown));
            if self.w4cfd.on {
                self.w4cfd_turning_up(t.id, false); // its "as this is turned face up" counters
            }
        }
        self.w4copy6.finishing = Some(t.id);
        self.turned_face_up(t.id);
        if let (true, Some(by)) = (self.w4cfd.on, t.by) {
            self.w4cfd_turned_up(t.id, by);
        }
        self.w4copy6.finishing = None;
    }

    // ------------------------------------------------------------------------- turned face down

    /// Turns `id` face down: a 2/2 creature with nothing else (CR 708.2a). Double-faced permanents can't
    /// be (CR 712).
    fn w4copy6_turn_face_down(&mut self, id: ObjId) {
        let o = self.obj(id);
        let (zcc, card) = (o.zcc, o.printed_def.unwrap_or(o.def));
        if o.zone != Zone::Battlefield || o.face_down || self.defs[card].back.is_some() {
            return;
        }
        self.obj_mut(id).face_down = true;
        self.w4copy6.manifested.retain(|e| e.0 != id);
        self.w4copy6.turned_down.retain(|e| e.0 != id);
        self.w4copy6.turned_down.push((id, zcc));
        self.w3cc_turned_face_down(id);
        self.resync_static_source(id);
    }

    /// `id` was turned face down here, so everyone knows which card it is.
    pub(super) fn w4copy6_known(&self, id: ObjId) -> bool {
        self.obj(id).face_down && self.w4copy6.turned_down.contains(&(id, self.obj(id).zcc))
    }

    /// A disguise card's ward {2} is only for one cast face down (CR 702.168a).
    pub(super) fn w4copy6_disguise_ward(&self, id: ObjId, ward: Option<ManaCost>) -> Option<ManaCost> {
        ward.filter(|_| !self.w4copy6_known(id))
    }

    /// A face-down permanent the engine's own rules for turning it up don't fit: turned face down
    /// here, or a copy under its face-down status.
    pub(super) fn w4copy6_odd(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.face_down
            && o.zone == Zone::Battlefield
            && !self.lppa.forests.contains(&id)
            && (o.printed_def.is_some() || self.w4copy6_known(id))
    }

    /// `manifest`'s hook.
    pub(super) fn w4copy6_note_manifest(&mut self, card: ObjId) {
        let zcc = self.obj(card).zcc;
        if self.w4copy6_here(card, zcc) {
            self.w4copy6.manifested.retain(|e| e.0 != card);
            self.w4copy6.manifested.push((card, zcc));
        }
    }

    /// Whether the face-down `id` is a manifested permanent. A card without a morph ability that wasn't
    /// turned face down here can't be anything else.
    fn w4copy6_manifested(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        !self.w4copy6_known(id)
            && (self.w4copy6.manifested.contains(&(id, o.zcc))
                || self.defs[o.printed_def.unwrap_or(o.def)].morph.is_none())
    }

    /// What turns the manifested creature card `id` face up: that card's own mana cost (CR 701.40b).
    /// An X in it is 0: it does nothing for the permanent.
    fn w4copy6_mana_cost(&self, id: ObjId) -> Option<ManaCost> {
        let o = self.obj(id);
        let card = &self.defs[o.printed_def.unwrap_or(o.def)];
        let fits = self.w4copy6_manifested(id)
            && card.types.creature
            && !card.types.land
            && !card.zones.no_mana_cost;
        fits.then(|| card.cost.with_x(0))
    }

    /// `legal_actions`' ways to turn up such a permanent: `Activate(id, 0)` for the morph cost it would
    /// have face up (CR 702.37e), `ActivateX { n: 0, x: 0 }` for the manifested card's mana cost.
    pub(super) fn w4copy6_turn_up_options(&self, p: PlayerId, v: &mut Vec<Action>) {
        for id in self.permanents(p).filter(|&x| self.w4copy6_odd(x)) {
            v.retain(|a| match *a {
                Action::Activate(x, 0) | Action::ActivateX { id: x, n: 0, .. } => x != id,
                _ => true,
            });
            let up = if self.obj(id).w3cc.form > 0 {
                self.w3cc_def(id)
            } else {
                &self.defs[self.obj(id).def]
            };
            let pays = |c: &ManaCost| self.can_pay_for(p, c, None, PayFor::Ability(id));
            if up.morph.is_some_and(|c| c.x == 0 && pays(&c)) {
                v.push(Action::Activate(id, 0));
            }
            if self.w4copy6_mana_cost(id).is_some_and(|c| pays(&c)) {
                v.push(Action::ActivateX {
                    id,
                    n: 0,
                    victim: None,
                    x: 0,
                });
            }
        }
    }

    /// The special action: pay the manifested card's mana cost and turn it face up.
    pub(super) fn w4copy6_turn_up_for_mana(&mut self, p: PlayerId, id: ObjId) {
        if let Some(cost) = self.w4copy6_mana_cost(id) {
            self.pay_mana_for(p, &cost, None, PayFor::Ability(id));
            self.obj_mut(id).face_down = false;
            self.resync_static_source(id);
            if self.w4cfd.on {
                self.w4cfd_turning_up(id, false);
            }
            self.turned_face_up(id);
            if self.w4cfd.on {
                self.w4cfd_turned_up(id, p);
            }
        }
        self.passes = 0;
        self.give_priority(p);
    }

    /// An instant or sorcery card stays face down (CR 701.40c), whatever it's a copy of.
    pub(super) fn w4copy6_stays_down(&self, id: ObjId) -> bool {
        let card = self.obj(id).printed_def;
        self.obj(id).face_down && card.is_some_and(|d| !self.defs[d].types.is_permanent())
    }

    /// `determinize`'s hook for a face-down permanent that's a copy: what it copies is known, its own
    /// card isn't. True if `slot` is one.
    pub(super) fn w4copy6_redeal(
        &mut self,
        viewer: PlayerId,
        slot: ObjId,
        pinned: &[ObjId],
        shown: &[(PlayerId, Zone)],
        rng: &mut Rng,
    ) -> bool {
        let o = self.obj(slot);
        let (Zone::Battlefield, Some(own)) = (o.zone, o.printed_def) else {
            return false;
        };
        let owner = o.owner;
        let fits = if self.w4copy6_manifested(slot) {
            FaceDownSlot::Any
        } else {
            FaceDownSlot::Morph
        };
        let p = &self.players[owner];
        let hand: &[ObjId] = if owner == viewer { &[] } else { &p.hand };
        let cands: Vec<ObjId> = hand
            .iter()
            .chain(&p.library)
            .copied()
            .filter(|c| !pinned.contains(c) && !shown.contains(&(owner, self.obj(*c).zone)))
            .filter(|&c| fits.admits(&self.defs[self.obj(c).def]))
            .collect();
        // The last number: it's the card it is.
        if let Some(&other) = cands.get(rng.below(cands.len() + 1)) {
            let card = self.obj(other).def;
            self.obj_mut(slot).printed_def = Some(card);
            self.obj_mut(other).def = own;
        }
        true
    }

    // -------------------------------------------------------------------- entering as a copy

    /// Whether the noncreature `id` would be a creature on the battlefield under `p`'s control (CR 614.12):
    /// Bello, or its own ability. A scratch copy, only while something asks.
    fn w4copy6_creature_there(&self, id: ObjId, p: PlayerId) -> bool {
        if !self.types_of(id).is_permanent() {
            return false;
        }
        let mut g = self.clone();
        let o = g.obj_mut(id);
        (o.zone, o.controller) = (Zone::Battlefield, p);
        o.zcc += 1;
        g.battlefield.push(id);
        if !g.def_of(id).statics.is_empty() {
            g.static_sources.push(id);
        }
        g.types_of(id).creature
    }

    /// The enchanted creatures `id` enters as a copy of under `p`'s control, one for each such Aura.
    pub(super) fn w4copy6_enters_as(&self, id: ObjId, p: PlayerId) -> Vec<ObjId> {
        let o = self.obj(id);
        // CR 707.10f: a copy of a permanent spell enters as a token.
        let ours = |&a: &ObjId| self.def_of(a).gr_pc.w4c_copy6.creatures_enter_as_enchanted;
        if self.is_token(id) || o.card_copy || !self.permanents(p).any(|a| ours(&a)) {
            return Vec::new();
        }
        if !self.types_of(id).creature && !self.w4copy6_creature_there(id, p) {
            return Vec::new();
        }
        if o.zone == Zone::Stack && self.lppa.impending_cast.contains(&id) {
            return Vec::new(); // it enters with time counters and isn't a creature (CR 702.176a)
        }
        if let (false, Some((colors, n))) = (o.face_down, self.def_of(id).creature_unless_devotion) {
            let c = self.def_of(id).cost;
            let mono = (0..5).filter(|&i| colors[i]).map(|i| c.colored[i] + c.twobrid[i]);
            let pairs = mana::PAIRS.iter().zip(c.hybrid);
            let hybrid = pairs
                .filter(|(&(a, b), _)| colors[a] || colors[b])
                .map(|(_, n)| n);
            let own: u32 = mono.chain(hybrid).map(u32::from).sum();
            if self.devotion(p, colors) + own < u32::from(n) {
                return Vec::new(); // a god that enters as no creature
            }
        }
        self.permanents(p)
            .filter(ours)
            .filter(|&a| !self.lost_abilities(a))
            .filter_map(|a| self.obj(a).attached_to)
            .filter(|&(x, z)| x != id && self.w4copy6_here(x, z) && self.types_of(x).creature)
            .map(|(x, _)| x)
            .collect()
    }

    /// The different copies among those: with one, their order doesn't matter.
    fn w4copy6_copies(&mut self, id: ObjId, of: &[ObjId]) -> Vec<Copied> {
        let mut out: Vec<Copied> = Vec::new();
        for &x in of {
            let (def, form) = self.w3cc_copy_of(x, false, true, None, None);
            // What a copied face-down creature is stays hidden, here too.
            let def = if self.obj(x).face_down {
                self.obj(id).def
            } else {
                def
            };
            if !out.iter().any(|c| (c.1, c.2) == (def, form)) {
                out.push((x, def, form));
            }
        }
        out
    }

    /// The resolving spell is about to enter as one of several copies: asks which (true if it did). The
    /// tail of `continue_resolving` runs once that's answered.
    pub(super) fn w4copy6_asks_as_cast(&mut self) -> bool {
        let Some(r) = self.resolving.as_ref() else {
            return false;
        };
        let (card, p) = (r.item.source, r.item.controller);
        let enters = r.acts && r.item.kind == StackKind::Spell && r.item.mode != Some(OMEN_MODE);
        let impending = r.item.alt && self.def_of(card).lp_pa.impending > 0;
        if !enters
            || impending
            || self.obj(card).zone != Zone::Stack
            || self.w4copy6.choice.is_some_and(|c| c.0 == card)
            || self.has_left(p)
        {
            return false;
        }
        let of = self.w4copy6_enters_as(card, p);
        if of.len() < 2 {
            return false;
        }
        let creatures: Vec<ObjId> = self.w4copy6_copies(card, &of).iter().map(|c| c.0).collect();
        if creatures.len() < 2 {
            return false;
        }
        self.ask(p, ask_why(W4cCopy6Why::EntersAs { card, creatures }));
        true
    }

    /// `move_to`'s hook: `id` is entering under `p`'s control.
    pub(super) fn w4copy6_entering(&mut self, id: ObjId, p: PlayerId) {
        let of = self.w4copy6_enters_as(id, p);
        if of.is_empty() {
            return;
        }
        let mut copies = self.w4copy6_copies(id, &of);
        if let Some((_, chosen)) = self.w4copy6.choice.take_if(|c| c.0 == id) {
            if let Some(&c) = copies.iter().find(|c| c.0 == chosen) {
                copies = vec![c];
            }
        }
        self.w4copy6_show(id, copies[0]);
        self.w4copy6.entering = Some((id, copies));
    }

    /// `id` is that copy as it enters.
    fn w4copy6_show(&mut self, id: ObjId, (_, def, form): Copied) {
        self.w3cc.on = true;
        self.note_def_gates(def);
        self.lpdk_note_entering(def);
        self.lppd_note_entering(def);
        self.note_target_tax(def);
        let o = self.obj_mut(id);
        o.printed_def = Some(o.printed_def.unwrap_or(o.def));
        o.def = def;
        o.w3cc.form = form;
        o.w3cc.mine = true;
        // What was paid for the spell was for its own abilities; those it has now are linked to costs
        // nobody paid (CR 607.2i, 702.33e).
        o.offspring_paid = false;
        o.kicked = false;
        self.w3cf.squad.retain(|e| e.0 != id);
        self.evoked.retain(|e| e.0 != id);
        if self.obj(id).zone == Zone::Battlefield {
            self.lppa_watch_enter(id);
            self.resync_static_source(id);
        }
    }

    /// `zone_triggers`' hook, as `id` enters: true if everything about that waits for the choice.
    pub(super) fn w4copy6_entered(&mut self, id: ObjId, from: Zone, last_controller: PlayerId) -> bool {
        let Some((_, copies)) = self.w4copy6.entering.take_if(|e| e.0 == id) else {
            return false;
        };
        if copies.len() > 1 {
            let zcc = self.obj(id).zcc;
            self.w4copy6.held.push(Held {
                id,
                zcc,
                from,
                last_controller,
                copies,
                asked: false,
            });
            return true;
        }
        self.w4copy6_copied_choice(id);
        false
    }

    /// The copied creature may itself enter as a copy (a Clone that isn't one): that's asked next (CR
    /// 616.1f), before anyone gets priority.
    fn w4copy6_copied_choice(&mut self, id: ObjId) {
        if self.def_of(id).gr_pc.w3c_c.enter.is_some() {
            let zcc = self.obj(id).zcc;
            self.w3cc.entering.push((id, zcc)); // game/w3c_c.rs
        }
    }

    /// The choice for a creature that waited: it entered as that copy, and now everything sees it.
    fn w4copy6_let_enter(&mut self, h: Held, chosen: usize) {
        if !self.w4copy6_here(h.id, h.zcc) {
            return;
        }
        self.w4copy6_show(h.id, h.copies[chosen]);
        self.w4copy6_copied_choice(h.id);
        self.zone_triggers(h.id, h.from, Zone::Battlefield, h.last_controller);
    }

    /// What a spell's alternative cost still does when it entered as a copy: the delayed parts of dash,
    /// blitz and warp come from the spell (CR 702.109a, 702.152a, 702.185a). True if so: the copied card's
    /// alternative costs weren't paid.
    pub(super) fn w4copy6_alternative_cost(&mut self, id: ObjId, alt: bool) -> bool {
        let o = self.obj(id);
        let (true, Zone::Battlefield, Some(own)) = (alt && o.w3cc.mine, o.zone, o.printed_def) else {
            return false;
        };
        let zcc = o.zcc;
        let card = &self.defs[own];
        let (dash, blitz) = (card.mana_ext.dash, card.blitz.is_some());
        let warp = card.warp.is_some() || self.lppb.g5.warp_casts.contains(&id);
        self.lppb.g5.warp_casts.retain(|&x| x != id);
        if dash {
            self.return_to_hand_at_end.push((id, zcc));
        }
        let o = self.obj_mut(id);
        o.sacrifice_at_end |= blitz;
        o.warped |= warp;
        true
    }

    // ---------------------------------------------------------------- "when this Aura enters"

    /// Remembers what each Aura that just entered is attached to. Its trigger goes away if that's no
    /// creature ("when this Aura enters attached to a creature").
    fn w4copy6_note_attached(&mut self) {
        const COPY: Effect = Effect::LaneW4cCopy6(W4cCopy6Effect::OthersBecomeEnchanted);
        for n in 0..self.w4copy6.attached.len() {
            let (x, z) = self.w4copy6.attached[n].to;
            if self.w4copy6_here(x, z) {
                self.w4copy6.attached[n].face_down = self.obj(x).face_down;
            }
        }
        for t in std::mem::take(&mut self.triggered) {
            let ours = matches!(t.kind, StackKind::Trigger(_)) && self.ability_of(&t).effects.contains(&COPY);
            if !ours {
                self.triggered.push(t);
                continue;
            }
            let (aura, zcc) = (t.source, t.source_zcc.unwrap_or(self.obj(t.source).zcc));
            if !self
                .w4copy6
                .attached
                .iter()
                .any(|e| (e.aura, e.zcc) == (aura, zcc))
            {
                let to = self.obj(aura).attached_to;
                let to = to.filter(|&(x, z)| self.w4copy6_here(x, z) && self.types_of(x).creature);
                let Some(to) = to else { continue };
                let face_down = self.obj(to.0).face_down;
                self.w4copy6.attached.push(Attached {
                    aura,
                    zcc,
                    to,
                    face_down,
                });
            }
            self.triggered.push(t);
        }
    }

    /// "Each other nontoken creature you control becomes a copy of that creature", as it is now or as
    /// it last was on the battlefield (CR 608.2h).
    fn w4copy6_others_become(&mut self, p: PlayerId, that: Attached) {
        let (x, z) = that.to;
        let here = self.w4copy6_here(x, z);
        let hidden = if here {
            self.obj(x).face_down
        } else {
            that.face_down
        };
        let o = self.obj(x);
        let (def, form) = if hidden {
            (None, self.w3cc_face_down_form())
        } else if here || o.zone != Zone::Battlefield {
            let (def, form) = self.w3cc_copy_of(x, !here, true, None, None);
            (Some(def), form)
        } else {
            // It left and is back as a new object, which may be a copy of something else.
            let card = o.printed_def.unwrap_or(o.def);
            let (def, form) = self.w3cc_last_values(x, z).unwrap_or((card, 0));
            (Some(def), form)
        };
        let others: Vec<ObjId> = self
            .creatures(p)
            .filter(|&c| !self.is_token(c) && !(here && c == x))
            .collect();
        for c in others {
            let def = def.unwrap_or(self.obj(c).def);
            self.w3cc_apply(c, def, form, None);
        }
    }

    pub(super) fn w4copy6_effect(&mut self, item: &StackItem, e: W4cCopy6Effect) {
        match e {
            W4cCopy6Effect::TurnSourceFaceDown => {
                if self.still_same_source(item) {
                    self.w4copy6_turn_face_down(item.source);
                }
            }
            W4cCopy6Effect::OthersBecomeEnchanted => {
                let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                let key = (item.source, zcc);
                let that = self
                    .w4copy6
                    .attached
                    .iter()
                    .find(|e| (e.aura, e.zcc) == key)
                    .copied();
                if let Some(that) = that {
                    self.w4copy6_others_become(item.controller, that);
                }
            }
        }
    }
}
