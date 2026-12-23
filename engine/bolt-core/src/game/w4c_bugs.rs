//! Push 4, lane bugs: helpers for rules fixes.
use super::*;
use crate::effect::W3cCEffect;

/// A card exiled face down (CR 406.3), kept after it has left exile: the log still can't name it.
#[derive(Clone, Copy, Debug)]
pub struct FaceDownExile {
    pub card: ObjId,
    /// Its zone-change count in exile.
    pub zcc: u32,
    /// Who was allowed to look at it. They may go on looking for as long as it stays exiled, even
    /// if what allowed it is over (CR 406.3).
    pub looker: Option<PlayerId>,
    /// Hideaway: the permanent (with its zone-change count) whose controller may look (CR 702.75a).
    pub by: Option<(ObjId, u32)>,
}

/// Lane bugs' own state.
#[derive(Clone, Debug, Default)]
pub struct W4BugsState {
    pub face_down: Vec<FaceDownExile>,
    /// Cards cast for a granted alternative cost their caster chose: the card, its zone-change count
    /// before the cast, and which cost (`ALT_WARP`, `ALT_WUBRG`).
    pub granted: Vec<(ObjId, u32, u8)>,
    /// The spell being cast whose additional costs are being chosen, and how it's cast otherwise.
    pub paying: Option<(ObjId, CastMode)>,
}

/// The alternative costs `Decision::ChooseMode` offers for a spell, by number: the card's own,
/// Tannuk's warp {2}{R}, and Leyline of Mutation's {W}{U}{B}{R}{G}.
pub(super) const ALT_OWN: u8 = 0;
pub(super) const ALT_WARP: u8 = 1;
pub(super) const ALT_WUBRG: u8 = 2;

/// The ways to pay a spell's additional costs `Decision::ChooseMode` offers, by number: only mana or
/// life (or none), with an object (picked next), kicked, and Redirect Lightning's life.
const EXTRA_NONE: u8 = 0;
const EXTRA_OBJECT: u8 = 1;
const EXTRA_KICKED: u8 = 2;
const EXTRA_LIFE: u8 = 3;
/// `StackItem::amount` in `mode_pending` while that is asked for (else see `w4bugs_alt_begin`).
const ASK_EXTRA: i32 = 10;

/// What a permanent is as it leaves the battlefield (last known information, CR 608.2h, 603.10a).
#[derive(Default)]
pub(super) struct LeftAs {
    types: Types,
    colors: [bool; 5],
    /// The subtypes something may ask about once it has left, and whether it had them.
    subtypes: Vec<(&'static str, bool)>,
}

impl LeftAs {
    /// Kept on the object that left: `subtypes` are those it's recorded with otherwise.
    pub(super) fn keep(self, o: &mut Object, mut subtypes: Vec<&'static str>) {
        for (s, had) in self.subtypes {
            subtypes.retain(|&x| x != s);
            if had {
                subtypes.push(s);
            }
        }
        (o.last_types, o.last_colors, o.last_subtypes) = (self.types, self.colors, subtypes);
    }
}

impl Game {
    /// `c` has just been exiled face down (nothing if it went elsewhere: a commander). `looker` may
    /// look at it; so may the controller of `by`, the permanent with hideaway.
    pub(super) fn w4bugs_exiled_face_down(&mut self, c: ObjId, looker: Option<PlayerId>, by: Option<ObjId>) {
        if self.obj(c).zone != Zone::Exile {
            return;
        }
        let zcc = self.obj(c).zcc;
        if !self.face_down_exiled.contains(&(c, zcc)) {
            self.face_down_exiled.push((c, zcc));
        }
        self.w4bugs.face_down.push(FaceDownExile {
            card: c,
            zcc,
            looker,
            by: by.map(|x| (x, self.obj(x).zcc)),
        });
    }

    /// Whether `viewer` may look at `c`, exiled face down (CR 406.3).
    pub(super) fn w4bugs_may_look(&self, viewer: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        let controls = |(x, z): (ObjId, u32)| {
            let x = self.obj(x);
            (x.zone, x.zcc, x.controller) == (Zone::Battlefield, z, viewer)
        };
        o.playable.is_some_and(|p| p.0 == viewer)
            || self
                .w4bugs
                .face_down
                .iter()
                .filter(|e| (e.card, e.zcc) == (c, o.zcc))
                .any(|e| e.looker == Some(viewer) || e.by.is_some_and(controls))
    }

    /// Whether `c` is a card in exile face down that `viewer` may not look at (CR 406.3).
    pub fn exile_hidden_from(&self, viewer: PlayerId, c: ObjId) -> bool {
        self.obj(c).zone == Zone::Exile && self.exiled_face_down(c) && !self.w4bugs_may_look(viewer, c)
    }

    /// The moves in `log` (every event of the game so far, oldest first) that can't be named: into
    /// or out of exile face down, of a card that hasn't been public since (it's still there, or in a
    /// hand or library). Indices into `log`, last first.
    pub fn secret_moves(&self, log: &[Event]) -> Vec<usize> {
        let known = &self.w4bugs.face_down;
        let mut out = Vec::new();
        if known.is_empty() {
            return out;
        }
        // Each move makes a new object (CR 400.7): counted back from what the card is now.
        let mut now: Vec<(ObjId, u32)> = Vec::new();
        for (i, e) in log.iter().enumerate().rev() {
            let Event::Moved { card, from, to } = *e else {
                continue;
            };
            if !known.iter().any(|k| k.card == card) {
                continue;
            }
            let at = now.iter().position(|n| n.0 == card).unwrap_or_else(|| {
                now.push((card, self.obj(card).zcc));
                now.len() - 1
            });
            let after = now[at].1;
            let before = after.saturating_sub(1);
            now[at].1 = before;
            let unseen = match self.obj(card).zone {
                Zone::Hand | Zone::Library => true,
                Zone::Exile => self.exiled_face_down(card),
                _ => false,
            };
            let was = |zone: Zone, zcc: u32| {
                zone == Zone::Exile && known.iter().any(|k| (k.card, k.zcc) == (card, zcc))
            };
            if unseen && (was(to, after) || was(from, before)) {
                out.push(i);
            }
        }
        out
    }

    /// Whether the moves on offer are `p`'s to see: the player the pending choice belongs to, and
    /// whoever makes it for them (CR 722.2; Opposition Agent).
    pub fn sees_legal_actions(&self, p: PlayerId) -> bool {
        self.pending.player() == Some(p) || self.chooser() == Some(p)
    }

    pub(super) fn w4bugs_is_blocking(&self, b: ObjId) -> bool {
        self.combat.as_ref().is_some_and(|c| c.is_blocking(b))
    }

    /// CR 510.4: the attacking and blocking creatures with first strike or double strike now, as
    /// the combat damage step begins. Any at all means a first-strike damage step comes first.
    /// A blocker stays a blocking creature when what it blocked is gone (CR 509.1g).
    pub(super) fn w4bugs_first_strikers(&self) -> Vec<ObjId> {
        let Some(combat) = &self.combat else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let blockers = combat
            .blocks
            .iter()
            .map(|&(b, _)| b)
            .filter(|&b| combat.is_blocking(b));
        for x in combat.attackers.iter().copied().chain(blockers) {
            let k = self.keywords(x);
            if (k.has(Keywords::FIRST_STRIKE) || k.has(Keywords::DOUBLE_STRIKE))
                && self.obj(x).zone == Zone::Battlefield
                && self.types_of(x).creature
                && !found.contains(&x)
            {
                found.push(x);
            }
        }
        found
    }

    /// Whether the modal card `c` in a graveyard would be cast with flashback (or what works like
    /// it: harmonize, The Great Work), `Action::CastModal` naming the mode as from hand. Not when
    /// another permission lets `p` cast it from there: that one is what the action means.
    pub(super) fn w4bugs_modal_flashback(&self, p: PlayerId, c: ObjId) -> bool {
        let (d, o) = (self.def_of(c), self.obj(c));
        o.zone == Zone::Graveyard
            && !d.modes.is_empty()
            && (d.flashback.is_some()
                || o.flashback_eot
                || o.harmonize_eot
                || self.casts_from_any_graveyard(p, c))
            && !self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0)
    }

    /// Notes what attacker `a` is attacking now (`Combat::seen_attacking`).
    pub(super) fn w4bugs_note_attacking(&mut self, a: ObjId) {
        let what = match self.lppa_attacked_by(a) {
            Some(Target::Player(q)) => Chosen::Player(q),
            Some(Target::Object(w)) => Chosen::Object(w, self.obj(w).zcc),
            None => return,
        };
        if let Some(c) = self.combat.as_mut() {
            c.seen_attacking.retain(|e| e.0 != a);
            c.seen_attacking.push((a, what));
        }
    }

    /// What `a`, no longer attacking, was attacking (CR 608.2h). `None` for a planeswalker that has
    /// left the battlefield too, or come back as a new object (CR 400.7).
    pub(super) fn w4bugs_was_attacking(&self, a: ObjId) -> Option<Target> {
        let seen = &self.combat.as_ref()?.seen_attacking;
        match seen.iter().find(|e| e.0 == a)?.1 {
            Chosen::Player(q) => (!self.has_left(q)).then_some(Target::Player(q)),
            Chosen::Object(w, zcc) => {
                (self.obj(w).zcc == zcc && self.obj(w).zone == Zone::Battlefield).then_some(Target::Object(w))
            }
        }
    }

    /// "All graveyards": every player still in the game (CR 800.4a), in turn order from the active
    /// player, who chooses first what an Aura enters attached to (CR 101.4, 303.4f). Two players:
    /// seat 0, then seat 1, as before.
    pub(super) fn w4bugs_every_player(&self) -> Vec<PlayerId> {
        if self.n_players() == 2 {
            vec![0, 1]
        } else {
            self.apnap().collect()
        }
    }

    /// "Sacrifice N creatures" with targets: the creatures picked, sacrificed as the costs are paid,
    /// after the targets are chosen (CR 601.2h, 602.2b). Without targets they already were.
    pub(super) fn w4bugs_pay_sacrifices(&mut self, p: PlayerId) {
        for c in std::mem::take(&mut self.s16.cost_extra) {
            if self.obj(c).zone == Zone::Battlefield {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
            }
        }
    }
}

impl Combat {
    /// Whether `b` is blocking `a` now: `blocks` keeps the pairs of creatures that have left combat
    /// (CR 506.4, 509.1h).
    pub(super) fn w4bugs_blocks_now(&self, b: ObjId, a: ObjId) -> bool {
        self.is_blocking(b) && self.attackers.contains(&a) && self.blocks.contains(&(b, a))
    }

    /// `x` is about to be removed from combat with its `blocks` entries: what it was blocking stays
    /// blocked (CR 509.1h).
    pub(super) fn w4bugs_removed(&mut self, x: ObjId) {
        let blocked: Vec<ObjId> = self.blocks.iter().filter(|b| b.0 == x).map(|b| b.1).collect();
        self.stay_blocked.extend(blocked);
        self.stay_blocked.retain(|&a| a != x);
    }
}

impl Game {
    /// "Equip commander" (CR 702.6c: "Equip [quality]" is an equip ability, with the same rules).
    pub(super) fn w4bugs_equips_commander(a: &Activated) -> bool {
        let equip = Effect::Subsystem(crate::effect::SubsystemEffect::AttachToYourCommander);
        a.ability.effects.contains(&equip)
    }

    /// Leaves in `cards`, the commanders ability `n` of `id` could equip, those for which `p` can pay
    /// its cost, if that depends on the target (CR 601.2f, 602.2b: Cloud, Planet's Champion).
    pub(super) fn w4bugs_affordable_commanders(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        cards: &mut Vec<ObjId>,
    ) {
        if !self.lpf_equip_cost_by_target(p) {
            return;
        }
        let a = self.activated_of(id, n);
        let base = self.s13_ability_cost(p, id, a, a.mana, true);
        cards.retain(|&c| {
            let cost = self.lpf_equip_cost(p, id, a, base, Some(c));
            self.can_pay_for(p, &cost, None, PayFor::Ability(id))
        });
    }

    /// What `id` is now, about to leave zone `from`, to be kept with `LeftAs::keep`: before anything
    /// changes, so its own static abilities and what's attached to it count. A `When` that asks for
    /// a subtype by name once the permanent has left belongs in this list.
    pub(super) fn w4bugs_leaving(&self, id: ObjId, from: Zone) -> LeftAs {
        if from != Zone::Battlefield {
            return LeftAs::default();
        }
        let mut asked = vec!["Clue", "Food"]; // counted, or asked by a hook (`sacrificed`)
        for &x in &self.battlefield {
            for t in &self.def_of(x).triggers {
                if let When::YouSacrificeSubtype(s) | When::YouSacrificeOneOrMoreSubtype(s) = t.when {
                    if !asked.contains(&s) {
                        asked.push(s);
                    }
                }
            }
        }
        LeftAs {
            types: self.types_of(id),
            colors: self.colors_of(id),
            subtypes: asked.into_iter().map(|s| (s, self.has_subtype(id, s))).collect(),
        }
    }

    /// The card types and colors `id` had as it last left the battlefield (CR 608.2h); what they are
    /// now if it hasn't left it.
    pub(super) fn w4bugs_left_as(&self, id: ObjId) -> (Types, [bool; 5]) {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield {
            return (self.types_of(id), self.colors_of(id));
        }
        (o.last_types, o.last_colors)
    }

    /// Whether `id` had subtype `s` as it last left the battlefield: `s` is one `w4bugs_leaving` asks.
    pub(super) fn w4bugs_had_subtype(&self, id: ObjId, s: &str) -> bool {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield {
            return self.has_subtype(id, s);
        }
        o.last_subtypes.contains(&s)
    }

    /// If `mode` casts the card `c` face down: the game with it face down, as it is once it's on the
    /// stack (CR 601.2a, 702.37c), to see which mana may be spent on it.
    pub(super) fn w4bugs_cast_face_down(&self, c: ObjId, mode: CastMode) -> Option<Game> {
        if !mode.alt || self.def_of(c).morph.is_none() {
            return None;
        }
        let mut h = self.clone();
        h.obj_mut(c).face_down = true;
        Some(h)
    }

    /// The land cards with morph in `p`'s hand that `p` may cast face down now (Zoetic Cavern). Face down
    /// it's a creature spell with no name, no color and mana value 0 (CR 702.37c, 708.2a), so what limits
    /// spells looks at that, not at the land card.
    pub(super) fn w4bugs_lands_face_down(&self, p: PlayerId, sorcery_timing: bool) -> Vec<Action> {
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        let mut v = Vec::new();
        for &c in &self.players[p].hand {
            let d = self.def_of(c);
            if !d.types.land || d.omen.is_some() || self.cant_cast_now(p) {
                continue; // a land with an Adventure isn't skipped where the other cards are
            }
            let Some(h) = self.w4bugs_cast_face_down(c, mode) else {
                continue;
            };
            let cast = Action::CastAlternative(c);
            let colorless_flash = |x| h.def_of(x).mana_ext.colorless_spells_flash && !h.lost_abilities(x);
            let timing = sorcery_timing
                || h.flash_all(p)
                || h.permanents(p).any(colorless_flash)
                || h.colorless_or_artifact_flash(p, c)
                || (h.lppb.g9.flash_seen && h.g9_flash(p, c));
            let locked = h.lppd_cant_cast_creatures(p)
                || h.even_locked(p)
                || h.lpx_mv_locked(p, 0)
                || h.lppb_offer_locked(p, &cast)
                || h.creature_walker_spell_locked(c)
                || (h.grpc.on && h.grpc_cast_locked(p, cast));
            if timing && !locked && self.mode_affordable(p, c, mode) {
                v.push(cast);
            }
        }
        v
    }

    /// CR 608.2b: whether `item` is stopped as it would resolve, every target it has being illegal.
    /// A slot marked `Filter::acts_without_it` isn't a target: only real targets count, and with none
    /// the ability resolves. "Another" still leaves out the source itself.
    pub(super) fn w4bugs_stopped(&self, item: &StackItem, legal: &[bool]) -> bool {
        let none = !legal.is_empty() && !legal.iter().any(|&b| b);
        let slots = &self.ability_of(item).targets;
        if !slots.iter().any(|f| f.acts_without_it) {
            return none;
        }
        let is_source = |t: Option<&Chosen>| matches!(t, Some(&Chosen::Object(x, _)) if x == item.source);
        if slots
            .iter()
            .enumerate()
            .any(|(i, f)| f.acts_without_it && f.other && is_source(item.targets.get(i)))
        {
            return none;
        }
        let mut real = legal
            .iter()
            .enumerate()
            .filter(|&(i, _)| !slots.get(i).is_some_and(|f| f.acts_without_it))
            .map(|(_, &ok)| ok)
            .peekable();
        real.peek().is_some() && !real.any(|ok| ok)
    }

    /// Whether `Action::CastModal` for the graveyard card `c` already means another way of casting
    /// it: flashback, a permission for that card, or Underworld Breach's escape.
    fn w4bugs_modal_other_way(&self, p: PlayerId, c: ObjId) -> bool {
        self.w4bugs_modal_flashback(p, c)
            || self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0)
            || (self.breach_exile_count(p) > 0 && self.breach_only(p, c))
    }

    /// Yawgmoth's Will and Kess: the modal spell `c` in `p`'s graveyard, one action for each mode as
    /// from hand (CR 601.2b).
    pub(super) fn w4bugs_modal_graveyard_actions(&self, p: PlayerId, c: ObjId, v: &mut Vec<Action>) {
        if self.w4bugs_modal_other_way(p, c) {
            return;
        }
        for (action, mode) in self.cast_modes_base(p, c, false) {
            if !v.contains(&action) && self.mode_affordable(p, c, mode) {
                v.push(action);
            }
        }
    }

    /// The modal spell `c` is being cast: from the graveyard with Kess's permission, that is her one
    /// for the turn, and the spell is exiled afterwards. Yawgmoth's Will is used first if both could be.
    pub(super) fn w4bugs_note_kess_modal(&mut self, p: PlayerId, c: ObjId) {
        if self.obj(c).zone != Zone::Graveyard
            || self.def_of(c).modes.is_empty()
            || !(self.def_of(c).types.instant || self.def_of(c).types.sorcery)
            || self.lppa.kess_turn[p] == self.turn
            || p != self.active
            || self.yawgmoth_now(p)
            || self.w4bugs_modal_other_way(p, c)
        {
            return;
        }
        let kess = self
            .permanents(p)
            .any(|x| self.def_of(x).lp_pa.kess && !self.lost_abilities(x));
        if kess {
            self.lppa.kess_turn[p] = self.turn;
            self.lppa.kess_cast.push(c);
        }
    }

    /// "Its controller": of `id` as the object it was at zone-change count `zcc`, so whoever last
    /// controlled it if it has left since (CR 608.2h), not its owner.
    pub(super) fn w4bugs_controller_of(&self, id: ObjId, zcc: u32) -> PlayerId {
        let o = self.obj(id);
        match o.last_controller {
            Some((z, p)) if z == zcc && o.zcc != zcc => p,
            _ => o.controller,
        }
    }

    /// `f` for a permanent chosen for a cost: that isn't targeting it (CR 115.10), so shroud
    /// (CR 702.18a) doesn't matter.
    pub(super) fn w4bugs_not_targeting(f: Filter) -> Filter {
        Filter {
            triggering: true,
            ..f
        }
    }

    /// CR 702.103b: a bestowed permanent is an Aura, not a creature, so it doesn't have `sub` if
    /// that's a creature type.
    pub(super) fn w4bugs_bestow_hides(&self, x: ObjId, sub: &str) -> bool {
        self.obj(x).bestowed && !NONCREATURE_SUBTYPES.contains(&sub)
    }

    /// CR 506.4: an attacking or blocking permanent is removed from combat if it "stops being a
    /// creature". What it blocked stays blocked (CR 509.1h).
    pub(super) fn w4bugs_leave_combat(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let gone: Vec<ObjId> = c
            .attackers
            .iter()
            .copied()
            .chain(c.blocks.iter().map(|b| b.0).filter(|&b| c.is_blocking(b)))
            .filter(|&x| self.obj(x).zone == Zone::Battlefield && !self.types_of(x).creature)
            .collect();
        let Some(c) = self.combat.as_mut().filter(|_| !gone.is_empty()) else {
            return;
        };
        for x in gone {
            c.attackers.retain(|&a| a != x);
            c.w4bugs_removed(x);
            c.blocks.retain(|b| b.0 != x && b.1 != x);
        }
    }

    /// Whether the nonmodal card `c` in a graveyard would be cast with flashback (or The Great Work)
    /// and has an additional cost, which is paid as well (CR 118.8, 702.34a). Harmonize is left out:
    /// its action already names the creature it taps.
    pub(super) fn w4bugs_flashback_pays(&self, p: PlayerId, c: ObjId) -> bool {
        let (d, o) = (self.def_of(c), self.obj(c));
        o.zone == Zone::Graveyard
            && d.modes.is_empty()
            && d.extra_cost.is_some()
            && d.cost.x == 0
            && !d.zones.sacrifice_any_number_for_copies
            && !(d.harmonize || o.harmonize_eot)
            && (d.flashback.is_some() || o.flashback_eot || self.casts_from_any_graveyard(p, c))
            && !self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0)
    }

    /// The ways to cast `c` with flashback that pay its additional cost: those from hand.
    pub(super) fn w4bugs_flashback_costs(&self, p: PlayerId, c: ObjId) -> Option<Vec<(Action, CastMode)>> {
        if !self.w4bugs_flashback_pays(p, c) {
            return None;
        }
        let with_flashback = |(a, m): (Action, CastMode)| {
            let a = match a {
                Action::Cast(_) => Action::CastFlashback(c),
                Action::CastWith(..) => a,
                _ => return None,
            };
            let flashback = true;
            Some((a, CastMode { flashback, ..m }))
        };
        let ways = self.cast_modes_base(p, c, false);
        Some(ways.into_iter().filter_map(with_flashback).collect())
    }

    /// The damage `source` has dealt to player `q` since event `from`: after doubling and
    /// prevention, whatever it did to their life total (CR 120.3, 120.4).
    pub(super) fn w4bugs_damage_dealt(&self, from: usize, source: ObjId, q: PlayerId) -> i32 {
        let dealt = |e: &Event| match *e {
            Event::Damage {
                source: s,
                target: Target::Player(p),
                amount,
            } if s == source && p == q => amount.max(0),
            _ => 0,
        };
        self.events[from..].iter().map(dealt).sum()
    }

    /// The player `a` attacks or, once it has left combat, attacked this combat (CR 508.5); if it
    /// never did, this combat's defending player.
    pub(super) fn w4bugs_attacked_by(&self, a: ObjId) -> PlayerId {
        let c = self.combat.as_ref();
        c.and_then(|c| c.attacked.iter().find(|e| e.0 == a))
            .map_or_else(|| self.defender(), |e| e.1)
    }

    /// More than two players: the triggers from `before` on, of what's attached to the attacker `c`,
    /// that make "that player" sacrifice (annihilator) are about the player `c` attacks, even if it's
    /// gone as they resolve (CR 508.5).
    pub(super) fn w4bugs_note_defender(&mut self, before: usize, c: ObjId) {
        if self.n_players() == 2 {
            return;
        }
        let q = self.defending_player(c);
        for i in before..self.triggered.len() {
            let about_defender = self.ability_of(&self.triggered[i]).effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::SacrificePermanents {
                        who: Who::OpponentThatPlayer,
                        ..
                    }
                )
            });
            if about_defender {
                self.triggered[i].about = Some(q);
            }
        }
    }

    /// Puts `c` onto the battlefield under `p`'s control tapped and attacking. CR 508.4: "its
    /// controller chooses which defending player, planeswalker a defending player controls, or battle
    /// a defending player protects it's attacking as it enters" (lane W3F's question), if there's a
    /// choice. Combat-lite: it attacks the one defending player, as every attacker.
    pub(super) fn w4bugs_enter_attacking(&mut self, c: ObjId, p: PlayerId) {
        let lite = self.n_players() > 2 && !self.multi_combat;
        if self.combat.is_none() || self.active != p || lite {
            return self.put_onto_battlefield_attacking(c, p);
        }
        let (players, cards) = self.w3cf_attackable(p);
        if players.len() + cards.len() > 1 {
            let src = self.resolving.as_ref().map_or(c, |r| r.item.source);
            let kind = w3c_f::W3cFPickKind::AttackWhat;
            return self.w3cf_ask(w3c_f::W3cFPick {
                cards,
                players,
                no: false,
                rest: vec![c],
                ..w3c_f::W3cFPick::new(kind, src, p)
            });
        }
        match players.first() {
            Some(&q) => self.w3cf_enter_attacking(p, c, q, None),
            None => self.put_onto_battlefield_attacking(c, p),
        }
    }

    /// Whether `x` has subtype `sub`, asked while working out static abilities. A land type as it is
    /// now (Urborg, Blood Moon, Dryad of the Ilysian Grove; CR 305.6, 305.7, 613.1d): only statics
    /// that give that land type are read for it, so statics don't read each other in a loop. Anything
    /// else as printed or gained (lane bugs9 adds changelings).
    pub(super) fn w4bugs_static_subtype(&self, x: ObjId, sub: &str) -> bool {
        if LAND_TYPES.contains(&sub) || NONBASIC_LAND_TYPES.contains(&sub) {
            return self.has_subtype(x, sub);
        }
        self.has_base_subtype(x, sub) && !self.w4bugs_bestow_hides(x, sub)
    }

    // ---- Tannuk's warp and Leyline of Mutation beside another alternative cost (CR 118.9a, 601.2b) ----

    /// Whether `c` is being cast, or is on the stack having been cast, for the granted cost `way`.
    pub(super) fn w4bugs_granted_as(&self, c: ObjId, way: u8) -> bool {
        self.w4bugs_granted(c) == Some(way)
    }

    /// The granted cost chosen for `c`: from hand only while the cast is being made, then on the stack.
    fn w4bugs_granted(&self, c: ObjId) -> Option<u8> {
        let e = self.w4bugs.granted.iter().find(|e| e.0 == c)?;
        let o = self.obj(c);
        let now = match o.zone {
            Zone::Hand => o.zcc == e.1 && !matches!(self.pending, Pending::Priority(_)),
            Zone::Stack => o.zcc == e.1 + 1,
            _ => false,
        };
        now.then_some(e.2)
    }

    /// The granted cost of `c`, which has an alternative cost of its own too. It's cast with `alt`
    /// off then: that says its own was paid (evoke, overload, ...).
    pub(super) fn w4bugs_granted_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        // Redirect Lightning: `alt` says that its additional cost is paid with life.
        let own = mode.alt && self.def_of(c).gr_pc.life_or_generic.is_none();
        if own || mode.flashback || self.w4bugs.granted.is_empty() {
            return None;
        }
        self.w4bugs_granted(c).map(Game::w4bugs_alt_mana)
    }

    fn w4bugs_alt_mana(way: u8) -> ManaCost {
        let cost = if way == ALT_WARP {
            "{2}{R}"
        } else {
            "{W}{U}{B}{R}{G}"
        };
        ManaCost::parse(cost).expect("a granted cost")
    }

    /// Whether the permanent `c` just became was cast for Tannuk's warp, chosen over its own cost.
    pub(super) fn w4bugs_cast_for_warp(&self, c: ObjId) -> bool {
        let o = self.obj(c);
        let cast = |e: &(ObjId, u32, u8)| *e == (c, o.zcc.wrapping_sub(2), ALT_WARP);
        o.zone == Zone::Battlefield && self.w4bugs.granted.iter().any(cast)
    }

    /// The costs Tannuk and Leyline of Mutation grant `c` in `p`'s hand.
    fn w4bugs_grants(&self, p: PlayerId, c: ObjId) -> Vec<u8> {
        let d = self.def_of(c);
        let has = |f: fn(&crate::card::LpPbExt) -> bool| {
            self.permanents(p)
                .any(|x| f(&self.def_of(x).lp_pb) && !self.lost_abilities(x))
        };
        let mut v = Vec::new();
        if d.types.land || self.obj(c).zone != Zone::Hand || self.lpns.miracle_casts.contains(&c) {
            return v;
        }
        if (d.types.artifact || (d.types.creature && d.colors[3])) && has(|e| e.g5_warp_grant) {
            v.push(ALT_WARP);
        }
        // Fist of Suns' cost is the same one, offered as the card's own.
        if has(|e| e.g5_alt_wubrg) && !self.lppa_fist_alt(p, c) {
            v.push(ALT_WUBRG);
        }
        v
    }

    /// Its own alternative cost, as `cast_modes_base` offers it.
    fn w4bugs_own_alt(&self, p: PlayerId, c: ObjId) -> Option<CastMode> {
        let ways = self.cast_modes_base(p, c, false);
        let own = |(a, m): (Action, CastMode)| matches!(a, Action::CastAlternative(_)).then_some(m);
        ways.into_iter().find_map(own)
    }

    /// The modes of `c` that can be chosen with a granted cost (X is 0, CR 107.3b); none for a card
    /// that isn't modal.
    pub(super) fn w4bugs_alt_modes(&self, p: PlayerId, c: ObjId) -> Vec<u8> {
        let d = self.def_of(c);
        if d.cost.x > 0 {
            return (0..d.modes.len())
                .filter(|&m| self.lppa_mode_ok(p, d, m))
                .filter(|&m| self.trigger_can_target(&Game::casting(c, p), &d.modes[m]))
                .map(|m| m as u8)
                .collect();
        }
        let mode = |(a, _): (Action, CastMode)| match a {
            Action::CastModal(_, m) if (m as usize) < d.modes.len() => Some(m),
            _ => None,
        };
        let ways = self.cast_modes_base(p, c, false);
        let mut v: Vec<u8> = ways.iter().copied().filter_map(mode).collect();
        // Pyrrhic Strike: its last mode, both, by blighting a creature.
        let last = (d.modes.len() as u8).wrapping_sub(1);
        if d.mana_ext.blight_chooses_last_mode && ways.iter().any(|w| w.1.extra.is_some()) {
            v.push(last);
        }
        v
    }

    /// The alternative costs `p` could cast `c` for now, if one of them is granted (else none).
    fn w4bugs_alt_ways(&self, p: PlayerId, c: ObjId) -> Vec<u8> {
        let grants = self.w4bugs_grants(p, c);
        if grants.is_empty() {
            return Vec::new();
        }
        let own = self.w4bugs_own_alt(p, c);
        let castable = |g: &Game, m: CastMode| g.mode_can_target(p, c, m) && g.mode_affordable(p, c, m);
        let mut v = Vec::new();
        if own.is_some_and(|m| castable(self, m)) {
            v.push(ALT_OWN);
        }
        let extras = self.w4bugs_has_extras(p, c);
        let mode = CastMode {
            alt: own.is_none() && !extras,
            ..CastMode::default()
        };
        for way in grants {
            let mut g = self.clone();
            g.w4bugs_grant(p, c, way);
            if extras && g.def_of(c).modes.is_empty() {
                if !g.w4bugs_extra_ways(p, c, mode).is_empty() {
                    v.push(way);
                }
                continue;
            }
            if castable(&g, mode) && (g.def_of(c).modes.is_empty() || !g.w4bugs_alt_modes(p, c).is_empty()) {
                v.push(way);
            }
        }
        v
    }

    /// `c` is being cast for the granted cost `way`.
    fn w4bugs_grant(&mut self, p: PlayerId, c: ObjId, way: u8) {
        let zcc = self.obj(c).zcc;
        self.w4bugs.granted.retain(|e| e.0 != c);
        self.w4bugs.granted.push((c, zcc, way));
        self.pending = Pending::Decide(p); // casting it, no longer holding priority
    }

    /// Whether `Action::CastAlternative(c)` needs one of these questions, or pays a granted cost
    /// although the card has its own.
    pub(super) fn w4bugs_alt_begins(&self, p: PlayerId, c: ObjId) -> bool {
        if !self.lppb.g5.alt_seen {
            return false;
        }
        let ways = self.w4bugs_alt_ways(p, c);
        let granted = ways.first().is_some_and(|&w| w != ALT_OWN);
        ways.len() > 1
            || (granted
                && (!self.def_of(c).modes.is_empty()
                    || self.w4bugs_own_alt(p, c).is_some()
                    || self.w4bugs_has_extras(p, c)))
    }

    /// CR 601.2b: the alternative cost is announced, then `w4bugs_alt_settle`. The item in
    /// `mode_pending` is the spell being cast; its `amount` is 0 while the cost is asked for, else
    /// the granted cost chosen.
    pub(super) fn w4bugs_alt_begin(&mut self, p: PlayerId, c: ObjId) {
        match self.w4bugs_alt_ways(p, c)[..] {
            [way] => self.w4bugs_alt_settle(p, c, way),
            _ => self.w4bugs_alt_ask(p, c, 0),
        }
    }

    fn w4bugs_alt_ask(&mut self, p: PlayerId, c: ObjId, amount: i32) {
        let item = StackItem {
            amount,
            ..Game::casting(c, p)
        };
        self.mode_pending = Some((item, p));
        self.ask(p, Decision::ChooseMode);
    }

    /// `Decision::ChooseMode`'s answers for a spell being cast.
    pub(super) fn w4bugs_alt_answers(&self, item: &StackItem) -> Vec<Action> {
        let (p, c) = (item.controller, item.source);
        let v = if item.amount == 0 {
            self.w4bugs_alt_ways(p, c)
        } else if item.amount == ASK_EXTRA {
            self.w4bugs_extra_kinds(p)
        } else {
            self.w4bugs_alt_modes(p, c)
        };
        v.into_iter().map(Action::Mode).collect()
    }

    pub(super) fn w4bugs_alt_answered(&mut self, item: StackItem, m: u8) {
        let (p, c) = (item.controller, item.source);
        if item.amount == 0 {
            self.w4bugs_alt_settle(p, c, m);
        } else if item.amount == ASK_EXTRA {
            self.w4bugs_extra_chosen(p, m);
        } else {
            self.w4bugs_alt_cast(p, c, Some(m));
        }
    }

    /// The alternative cost `way` was chosen: next the mode, if there's a choice, then the cast.
    fn w4bugs_alt_settle(&mut self, p: PlayerId, c: ObjId, way: u8) {
        if way == ALT_OWN {
            self.w4bugs.granted.retain(|e| e.0 != c);
            if self.lpec_alt_asks(p, c) {
                return self.lpec_alt_begin(p, c);
            }
            self.g5_note_alt_cast(p, c);
            let own = CastMode {
                alt: true,
                ..CastMode::default()
            };
            return self.cast(p, c, own);
        }
        self.w4bugs_grant(p, c, way);
        match self.w4bugs_alt_modes(p, c)[..] {
            [] => self.w4bugs_alt_cast(p, c, None),
            [m] => self.w4bugs_alt_cast(p, c, Some(m)),
            _ => self.w4bugs_alt_ask(p, c, way as i32),
        }
    }

    /// Casts `c` for the granted cost chosen, in `mode`.
    fn w4bugs_alt_cast(&mut self, p: PlayerId, c: ObjId, mode: Option<u8>) {
        if self.w4bugs_has_extras(p, c) {
            let mode = CastMode {
                mode,
                ..CastMode::default()
            };
            return self.w4bugs_cast_with_extras(p, c, mode);
        }
        let alt = self.w4bugs_own_alt(p, c).is_none();
        self.g5_note_alt_cast(p, c);
        let mode = CastMode {
            alt,
            mode,
            ..CastMode::default()
        };
        self.cast(p, c, mode);
    }

    // ---- created attacking (CR 508.4) ----

    /// Whether `item`'s text says whom its token attacks ("attacking that player").
    pub(super) fn w4bugs_names_attacked(&self, item: &StackItem) -> bool {
        let named = self.def_of(item.source).mp_pa.attack_a_player_trigger;
        item.about.is_some() || matches!(item.kind, StackKind::Trigger(n) if named == Some(n))
    }

    /// `id` has just been created or put onto the battlefield attacking, by a text that doesn't say
    /// what it attacks: "its controller chooses which defending player, planeswalker a defending
    /// player controls, or battle a defending player protects it's attacking" (CR 508.4), right after
    /// this effect, if there's a choice. Combat-lite: the one defending player, as every attacker.
    pub(super) fn w4bugs_attacks_what(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let lite = self.n_players() > 2 && !self.multi_combat;
        let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id));
        if lite || !attacking || p != self.active {
            return;
        }
        let (players, cards) = self.w3cf_attackable(p);
        if players.len() + cards.len() < 2 {
            return;
        }
        if let Some(r) = self.resolving.as_mut() {
            let choose = W3cCEffect::ChooseAttacked(id);
            r.remaining.push_front(Effect::LaneW3cC(choose));
        }
    }

    /// `W3cCEffect::ChooseAttacked`: an opponent, or a planeswalker or battle too if there is one
    /// (lane W3F's question).
    pub(super) fn w4bugs_choose_attacked(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let lite = self.n_players() > 2 && !self.multi_combat;
        let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id));
        let (players, cards) = self.w3cf_attackable(p);
        if lite || !attacking || cards.is_empty() {
            return self.mppd_choose_attacked(id);
        }
        let src = self.resolving.as_ref().map_or(id, |r| r.item.source);
        let kind = w3c_f::W3cFPickKind::AttackWhat;
        self.w3cf_ask(w3c_f::W3cFPick {
            cards,
            players,
            no: false,
            rest: vec![id],
            ..w3c_f::W3cFPick::new(kind, src, p)
        });
    }

    /// Delina may roll again for `target`, once it's chosen what the token just created attacks.
    /// Whether there is such a choice: else she's asked at once.
    pub(super) fn w4bugs_delina_later(&mut self, target: ObjId) -> bool {
        let Some(r) = self.resolving.as_mut() else {
            return false;
        };
        let choice = |e: &&Effect| matches!(e, Effect::LaneW3cC(W3cCEffect::ChooseAttacked(_)));
        let choices = r.remaining.iter().take_while(choice).count();
        if choices > 0 {
            r.remaining.insert(choices, Effect::DelinaMayRollAgain(target));
        }
        choices > 0
    }

    // ---- additional costs, chosen as a spell is cast some other way (CR 118.8, 118.9d, 601.2b) ----

    /// Whether `c` has an additional cost, or may have one, that is chosen as it's cast.
    pub(super) fn w4bugs_has_extras(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.extra_cost.is_some()
            || d.mana_ext.pay_x_life
            || d.gr_pc.x_is_discard_count
            || d.gr_pc.life_or_generic.is_some()
            || d.behold != Behold::No
            || (d.kicker.is_some() && !d.lp_pc.fuse)
            || d.buyback_sacrifice.is_some()
            || self.offspring_cost(p, c).is_some()
            || d.mana_ext.multikicker.is_some() // replicate and squad too
            || d.zones.conspire
            || !self.w4bugs_given_casualty(p, c).is_empty()
    }

    /// The creatures `p` could sacrifice for the casualty Silverquill gives the nonmodal spell `c`.
    fn w4bugs_given_casualty(&self, p: PlayerId, c: ObjId) -> Vec<ObjId> {
        let d = self.def_of(c);
        let pitch = d.gr_pc.pitch_blue > 0 || d.gr_pc.pitch_mv_is_x;
        if !self.grpc.on || !d.modes.is_empty() || pitch || d.zones.conspire {
            return Vec::new();
        }
        let ways = self.grpc7_casualty_modes(p, c);
        ways.into_iter().filter_map(|(_, m)| m.extra).collect()
    }

    /// The ways to pay for `c`'s additional costs, cast as `base` otherwise: those it has when it's
    /// cast from hand for its mana cost, as long as `p` can pay for them and for `base` together.
    pub(super) fn w4bugs_extra_ways(&self, p: PlayerId, c: ObjId, base: CastMode) -> Vec<CastMode> {
        let d = self.def_of(c);
        let mut v = Vec::new();
        if matches!(d.extra_cost, Some(ExtraCost::LpPaSacrificeArtifactX)) {
            // Reshape: its X is chosen apart from the artifact.
            let artifact = |&x: &ObjId| self.types_of(x).artifact && !self.cant_be_sacrificed(x);
            let with = |x| CastMode {
                extra: Some(x),
                ..base
            };
            v.extend(self.permanents(p).filter(artifact).map(with));
        } else {
            // Pyrrhic Strike's last mode is chosen by blighting, the others by not blighting.
            let blights = d.mana_ext.blight_chooses_last_mode;
            let last = base.mode.is_some_and(|m| m as usize + 1 == d.modes.len());
            if d.extra_cost.is_none() || (blights && !last) {
                v.push(base);
            }
            let ways = self.cast_modes_base(p, c, false);
            for (a, way) in self.s16_with_conspire(p, c, ways) {
                let costs = match a {
                    Action::Cast(_) => d.extra_cost.is_some() && way.mode == base.mode,
                    Action::CastWith(..) => {
                        let named = d.extra_cost.is_some() || d.zones.conspire;
                        named && !way.alt && way.mode == base.mode
                    }
                    Action::CastKicked(_) => !d.lp_pc.fuse,
                    Action::CastAlternative(_) => d.gr_pc.life_or_generic.is_some(),
                    _ => false,
                };
                if costs {
                    v.push(CastMode {
                        extra: way.extra,
                        kicked: way.kicked,
                        alt: base.alt || way.alt,
                        ..base
                    });
                }
            }
        }
        for x in self.w4bugs_given_casualty(p, c) {
            let extra = Some(x);
            v.push(CastMode { extra, ..base });
        }
        v.retain(|&m| self.mode_can_target(p, c, m) && self.mode_affordable(p, c, m));
        v
    }

    /// Casts `c` as `base`, once `p` has chosen how to pay its additional costs, if there's a choice.
    pub(super) fn w4bugs_cast_with_extras(&mut self, p: PlayerId, c: ObjId, base: CastMode) {
        self.w4bugs.paying = Some((c, base));
        match self.w4bugs_extra_kinds(p)[..] {
            [kind] => self.w4bugs_extra_chosen(p, kind),
            _ => self.w4bugs_alt_ask(p, c, ASK_EXTRA),
        }
    }

    fn w4bugs_extra_kind(way: &CastMode) -> u8 {
        if way.extra.is_some() {
            EXTRA_OBJECT
        } else if way.kicked {
            EXTRA_KICKED
        } else if way.alt {
            EXTRA_LIFE
        } else {
            EXTRA_NONE
        }
    }

    /// The kinds of way there are to pay for the spell in `W4BugsState::paying`.
    fn w4bugs_extra_kinds(&self, p: PlayerId) -> Vec<u8> {
        let Some((c, base)) = self.w4bugs.paying else {
            return Vec::new();
        };
        let ways = self.w4bugs_extra_ways(p, c, base);
        let mut v: Vec<u8> = ways.iter().map(Game::w4bugs_extra_kind).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The kind of way was chosen: next the object or the cards to discard, then the cast.
    fn w4bugs_extra_chosen(&mut self, p: PlayerId, kind: u8) {
        let Some((c, base)) = self.w4bugs.paying else {
            return;
        };
        let mut ways = self.w4bugs_extra_ways(p, c, base);
        ways.retain(|w| Game::w4bugs_extra_kind(w) == kind);
        if let Some(ExtraCost::DiscardCards(need)) = self.def_of(c).extra_cost {
            self.w4bugs.paying = None;
            let d = Decision::DiscardCardsForCost {
                card: c,
                chosen: Vec::new(),
                need,
                kicked: kind == EXTRA_KICKED,
            };
            return self.ask(p, d);
        }
        if let [way] = ways[..] {
            self.w4bugs.paying = None;
            return self.w4bugs_extra_settled(p, c, way);
        }
        let cards = ways.iter().filter_map(|w| w.extra).collect();
        let to_hand = false;
        self.ask(p, Decision::PickOneOf { cards, to_hand });
    }

    /// The object `x` was picked for the additional cost.
    pub(super) fn w4bugs_extra_picked(&mut self, p: PlayerId, x: ObjId) {
        let Some((c, base)) = self.w4bugs.paying.take() else {
            return;
        };
        let ways = self.w4bugs_extra_ways(p, c, base);
        if let Some(&way) = ways.iter().find(|w| w.extra == Some(x)) {
            self.w4bugs_extra_settled(p, c, way);
        }
    }

    // ---- "attacking that player or a planeswalker they control" (Adeline) ----

    /// For each opponent, `p` creates a `def` token tapped and attacking that player or a planeswalker
    /// they control: `p`'s choice, asked in turn order right after this effect. Combat-lite: the
    /// one defending player, as every attacker.
    pub(super) fn w4bugs_attackers_for_each(&mut self, p: PlayerId, def: usize) {
        let mut made = Vec::new();
        for q in self.opponents(p).collect::<Vec<_>>() {
            self.create_token(p, def);
            for id in self.last_created.clone() {
                self.mppa_put_attacking(id, q);
                made.push((id, q));
            }
        }
        if self.n_players() > 2 && !self.multi_combat {
            return;
        }
        for (id, q) in made.into_iter().rev() {
            let choice = !self.w4bugs_walkers_of(p, q).is_empty();
            if let (true, Some(r)) = (choice, self.resolving.as_mut()) {
                let choose = W3cCEffect::ChooseAttackedOf(id, q);
                r.remaining.push_front(Effect::LaneW3cC(choose));
            }
        }
    }

    /// The planeswalkers `q` controls that `p`'s creatures could attack.
    fn w4bugs_walkers_of(&self, p: PlayerId, q: PlayerId) -> Vec<ObjId> {
        let mut v = self.w3cf_attackable(p).1;
        v.retain(|&w| self.types_of(w).planeswalker && self.obj(w).controller == q);
        v
    }

    /// `W3cCEffect::ChooseAttackedOf`: `q` or one of their planeswalkers (lane W3F's question).
    pub(super) fn w4bugs_choose_attacked_of(&mut self, id: ObjId, q: PlayerId) {
        let p = self.obj(id).controller;
        let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id));
        let cards = self.w4bugs_walkers_of(p, q);
        if !attacking || cards.is_empty() || self.has_left(q) {
            return;
        }
        let src = self.resolving.as_ref().map_or(id, |r| r.item.source);
        let kind = w3c_f::W3cFPickKind::AttackWhat;
        self.w3cf_ask(w3c_f::W3cFPick {
            cards,
            players: vec![q],
            no: false,
            rest: vec![id],
            ..w3c_f::W3cFPick::new(kind, src, p)
        });
    }

    /// How `c` is cast is chosen but for a number or more objects: asks for those, then casts it.
    fn w4bugs_extra_settled(&mut self, p: PlayerId, c: ObjId, way: CastMode) {
        let d = self.def_of(c);
        if let Some(x) = way.extra {
            if d.zones.sacrifice_any_number_for_copies {
                return self.lpw_sacrifice_more(p, c, vec![x]); // Plumb the Forbidden (game/lp_w.rs)
            }
            if d.zones.conspire {
                let d = Decision::PayWithObjects {
                    source: c,
                    cost: s16::ObjectsCost::Conspire,
                    chosen: vec![x],
                    need: 2,
                };
                return self.ask(p, d); // the second creature (game/s16.rs)
            }
        }
        let (card, mode) = (c, way);
        if self.asks_kick_count(c) {
            // Comet Storm: its {X} is 0 (CR 107.3b), but it can be kicked.
            self.kick_counts.retain(|e| e.0 != c);
            let max = self.max_kicks(p, c, way);
            if max > 0 {
                return self.ask(p, Decision::ChooseKickCount { card, mode, max });
            }
        }
        let d = self.def_of(c);
        let max = if d.mana_ext.pay_x_life {
            self.players[p].life.clamp(0, 30) as u8 // "pay X life" (CR 119.4)
        } else if d.gr_pc.x_is_discard_count {
            let others = self.players[p].hand.iter().filter(|&&x| x != c).count();
            others.min(12) as u8 // "discard X cards"
        } else if d.mana_ext.multikicker.is_some() && d.cost.x == 0 {
            self.max_kicks(p, c, way) // multikicker, replicate, squad: how many times
        } else {
            return self.cast(p, c, way);
        };
        self.ask(p, Decision::ChooseCastX { card, mode, max });
    }
}
