//! Push 4 core, lane want7: what fourteen cards still needed. Scripts:
//! bolt-cards/src/scripts/w4_c_want7.rs. Tests: bolt-cards/tests/w4_c_want7.rs.
//!
//! - Costs whose objects the player picks (`Decision::PayWithObjects`): "remove N +1/+1 counters from
//!   among artifacts you control" (Iron Spider, Stark Upgrade), "tap X untapped artifacts you control"
//!   (Secluded Starforge).
//! - Mana: colors with a restriction on activating (Dark Fortress), a second ability whose mana is only
//!   for artifacts (Power Depot), two mana of one color for instant and sorcery spells (Resonating Lute).
//! - "The chosen type in addition to its other types" (Adaptive Automaton); hexproof for the creatures
//!   you've put +1/+1 counters on this turn (Kid Loki); base power until end of turn (PuPu UFO); "a
//!   spell that targets a creature you control" (Season of Growth); a look at the top X cards (Fomori
//!   Vault); an enters trigger's X (Mutagen Man, Living Ooze).
//!
//! Every hook is behind [`W4cWant7State::on`], set only by a card with [`W4cWant7Ext::on`], so other
//! games are untouched.

use super::s16::ObjectsCost;
use super::*;
use crate::effect::{LookRest, LookTo, Pick, RestrictedManaUse};

/// This lane's effects ([`Effect::LaneW4cWant7`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant7Effect {
    /// "Add `n` mana of any one color. Spend this mana only to cast instant and sorcery spells."
    AddOneColorForSpells(u8),
    /// "Put a +1/+1 counter on each artifact creature and/or Vehicle you control."
    CountersArtifactCreaturesAndVehicles,
    /// "Look at the top X cards of your library, where X is the number of artifacts you control. Put
    /// one of those cards into your hand and the rest on the bottom of your library in a random order."
    LookTopPerArtifact,
    /// "Until end of turn, this creature's base power becomes equal to the number of [subtype]s you
    /// control", counted as it resolves (CR 608.2h).
    BasePowerPerSubtype(&'static str),
    /// Before "create a token that's a copy of target ...": if the target is an Aura that nothing could
    /// be enchanted by, the token isn't created (CR 303.4g) and the rest of the ability does nothing.
    AuraCopyNeedsHost,
    /// After it: for each Aura among the tokens, their controller chooses what it enchants (CR 303.4f).
    AttachAuraCopies,
    /// "Put a +1/+1 counter on enchanted creature" or, `double`, "double the number of +1/+1 counters
    /// on enchanted creature" (CR 701.10e): the one it last enchanted, once the Aura is gone (CR 608.2h).
    CountersOnEnchanted { double: bool },
}

/// A card's pieces ([`crate::card::ManaExt::w4c_want7`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W4cWant7Ext {
    /// Turns the lane's hooks on; every card using the lane sets it.
    pub on: bool,
    /// "This creature is the chosen type in addition to its other types."
    pub is_chosen_type: bool,
    /// "{T}: Add [one of these colors]. Activate only if this land entered this turn or if you control
    /// a basic land.", besides `CardDef::mana`.
    pub colors_if_entered_or_basic: Option<[bool; 5]>,
    /// "{T}: Add one mana of any color. Spend this mana only to cast artifact spells or activate
    /// abilities of artifacts.", besides `CardDef::mana`.
    pub any_color_for_artifacts: bool,
    /// The activated ability with "Tap X untapped artifacts you control" in its cost.
    pub taps_x_artifacts: Option<usize>,
    /// The activated ability with "Remove N +1/+1 counters from among artifacts you control" in its
    /// cost, and N.
    pub plus_counters_from_artifacts: Option<(usize, u8)>,
    /// "Each creature you control that you've put one or more +1/+1 counters on this turn has
    /// hexproof."
    pub hexproof_if_you_put_counters: bool,
    /// Its enters triggers read the X it was cast with, kept with them once it's gone (CR 107.3m).
    pub enters_trigger_x: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant7State {
    /// Some object in the game uses this lane (never cleared).
    pub on: bool,
    /// Who put +1/+1 counters on what this turn: (player, object, its zcc, turn).
    put: Vec<(PlayerId, ObjId, u32, u32)>,
    /// Base power until end of turn: (object, its zcc, turn, power, how many type changes set its base
    /// power and toughness then: a later one wins, CR 613.7).
    base_power: Vec<(ObjId, u32, u32, i32, usize)>,
    /// A copy of a permanent spell about to enter as a token, and the X copied with it. Used in every
    /// game, whatever `on` says.
    copy_x: Option<(ObjId, u8)>,
    /// What this lane's Auras were attached to as they last left the battlefield: (Aura, (host, zcc)).
    last_host: Vec<(ObjId, (ObjId, u32))>,
}

const ALL_COLORS: [bool; 5] = [true; 5];

impl Game {
    pub(super) fn w4c7_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c7.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_want7.on);
    }

    fn w4c7_ext(&self, id: ObjId) -> W4cWant7Ext {
        self.def_of(id).mana_ext.w4c_want7
    }

    pub(super) fn w4c7_effect(&mut self, item: &StackItem, e: W4cWant7Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cWant7Effect::AddOneColorForSpells(n) => self.ask(
                p,
                Decision::LpPbAsk {
                    source: src,
                    player: p,
                    why: LpPbWhy::W4cWant7Color(n),
                },
            ),
            W4cWant7Effect::CountersArtifactCreaturesAndVehicles => {
                let these: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| {
                        let t = self.types_of(x);
                        (t.artifact && t.creature) || self.has_subtype(x, "Vehicle")
                    })
                    .collect();
                for x in these {
                    self.add_counters(x, 1);
                }
            }
            W4cWant7Effect::LookTopPerArtifact => {
                let x = self.permanents(p).filter(|&a| self.types_of(a).artifact).count();
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(x).copied().collect();
                if !cards.is_empty() {
                    let look = Decision::LookPick {
                        cards,
                        pick: Pick::Any,
                        to: LookTo::Hand,
                        rest: Some(LookRest::W4cBottomRandomTakeOne),
                    };
                    self.ask(p, look);
                }
            }
            W4cWant7Effect::BasePowerPerSubtype(sub) => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                let n = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count() as i32;
                let (zcc, turn, set) = (self.obj(src).zcc, self.turn, self.w4c7_base_changes(src));
                self.w4c7.base_power.retain(|e| e.0 != src && e.2 == turn);
                self.w4c7.base_power.push((src, zcc, turn, n, set));
            }
            W4cWant7Effect::AuraCopyNeedsHost => {
                let aura = match item.targets.first() {
                    Some(&Chosen::Object(x, _)) => x,
                    _ => return,
                };
                if self.w4c7_needs_host(aura) && self.w4c7_aura_hosts(aura, p).is_empty() {
                    let r = self.resolving.as_mut().expect("resolving");
                    r.remaining.clear();
                }
            }
            W4cWant7Effect::AttachAuraCopies => self.w4c7_next_aura_copy(p),
            W4cWant7Effect::CountersOnEnchanted { double } => {
                let host = if self.obj(src).zone == Zone::Battlefield {
                    self.obj(src).attached_to
                } else {
                    let last = self.w4c7.last_host.iter().find(|e| e.0 == src);
                    last.map(|e| e.1)
                };
                let Some((x, zcc)) = host else { return };
                if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
                    let n = if double { self.obj(x).counters } else { 1 };
                    self.add_counters(x, n);
                }
            }
        }
    }

    /// `id` is about to leave the battlefield: what it's attached to is remembered.
    pub(super) fn w4c7_leaving(&mut self, id: ObjId) {
        self.w4c7.last_host.retain(|e| e.0 != id);
        if let (true, Some(host)) = (self.w4c7_ext(id).on, self.obj(id).attached_to) {
            self.w4c7.last_host.push((id, host));
        }
    }

    // ----- A token copy of an Aura enters attached (CR 303.4f) -----

    /// An Aura that enters attached; Animate Dead and the like find their creature on their own.
    fn w4c7_needs_host(&self, x: ObjId) -> bool {
        let d = self.def_of(x);
        d.aura && !d.reanimating_aura
    }

    /// What a copy of `aura` (or `aura` itself, just created) could enchant under `p`'s control: a
    /// `Pick` for each permanent, a `ChoosePlayer` for each player.
    pub(super) fn w4c7_aura_hosts(&self, aura: ObjId, p: PlayerId) -> Vec<Action> {
        let mut v: Vec<Action> = self.aura_hosts(aura, p).into_iter().map(Action::Pick).collect();
        let filter = self.def_of(aura).spell.as_ref().and_then(|s| s.targets.first());
        if let Some(&f) = filter {
            // It isn't targeted, so shroud and hexproof don't matter.
            let f = Filter {
                triggering: true,
                ..f
            };
            // The copy could enchant the Aura it copies (Steal Enchantment).
            if !self.last_created.contains(&aura)
                && !self.protected_from(aura, aura)
                && self.target_ok(&f, p, Target::Object(aura))
            {
                v.push(Action::Pick(aura));
            }
            v.extend(
                self.seats()
                    .filter(|&q| self.target_ok(&f, p, Target::Player(q)))
                    .map(Action::ChoosePlayer),
            );
        }
        v
    }

    /// Asks what the next unattached Aura among the tokens just created enchants.
    fn w4c7_next_aura_copy(&mut self, p: PlayerId) {
        let next = self.last_created.iter().copied().find(|&x| {
            let o = self.obj(x);
            o.zone == Zone::Battlefield
                && o.attached_to.is_none()
                && o.enchanted_player.is_none()
                && self.w4c7_needs_host(x)
                && !self.w4c7_aura_hosts(x, p).is_empty()
        });
        if let Some(source) = next {
            self.ask(
                p,
                Decision::LpPbAsk {
                    source,
                    player: p,
                    why: LpPbWhy::W4cWant7Host,
                },
            );
        }
    }

    pub(super) fn w4c7_host_chosen(&mut self, aura: ObjId, p: PlayerId, a: Action) {
        match a {
            Action::Pick(x) => {
                let zcc = self.obj(x).zcc;
                self.obj_mut(aura).attached_to = Some((x, zcc));
            }
            Action::ChoosePlayer(q) => self.obj_mut(aura).enchanted_player = Some(q),
            _ => return,
        }
        self.w4c7_next_aura_copy(p);
    }

    // ----- "Add N mana of any one color. Spend this mana only to cast instant and sorcery spells." -----

    pub(super) fn w4c7_color_chosen(&mut self, p: PlayerId, n: u8, a: Action) {
        if let Action::Mode(c) = a {
            let mut mask = [false; 5];
            mask[c as usize % 5] = true;
            self.add_restricted_mana(p, RestrictedManaUse::W4cInstantOrSorcerySpell, mask, n as u32);
        }
    }

    // ----- Mana -----

    /// Dark Fortress: its own mana now, both abilities together (one tap makes one mana).
    pub(super) fn w4c7_land_mana(&self, p: PlayerId, id: ObjId) -> Option<ManaSource> {
        let colors = self.w4c7_ext(id).colors_if_entered_or_basic?;
        let mut m = self.def_of(id).mana?;
        let ok = self.obj(id).entered_turn == self.turn
            || self.permanents(p).any(|x| {
                let t = self.types_of(x);
                t.land && t.basic
            });
        if ok {
            for (c, &has) in m.colors.iter_mut().zip(&colors) {
                *c |= has;
            }
        }
        Some(m)
    }

    /// Power Depot: any color as well, when its restricted ability may pay for `spell`.
    pub(super) fn w4c7_widen_source(
        &self,
        id: ObjId,
        mut m: ManaSource,
        spell: PayFor,
    ) -> (ObjId, ManaSource) {
        let own = self.w4c7_ext(id).any_color_for_artifacts
            && !self.lost_abilities(id)
            && !self.blood_mooned(id)
            && !self.toxic_land(id);
        if own && matches!(spell, PayFor::Spell(c) | PayFor::Ability(c) if self.types_of(c).artifact) {
            m.colors = ALL_COLORS;
        }
        (id, m)
    }

    /// The colors this lane's abilities let `p`'s land `l` produce, whether or not they could be
    /// activated now (CR 106.7).
    pub(super) fn w4c7_could_produce(&self, p: PlayerId, l: ObjId) -> ManaSource {
        let x = self.w4c7_ext(l);
        let granted = self.permanents(p).any(|a| {
            !self.lost_abilities(a)
                && self.def_of(a).lands_you_control_have.iter().any(|a| {
                    a.ability
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::LaneW4cWant7(W4cWant7Effect::AddOneColorForSpells(_))))
                })
        });
        ManaSource {
            colors: if granted || x.any_color_for_artifacts {
                ALL_COLORS
            } else {
                x.colors_if_entered_or_basic.unwrap_or_default()
            },
            colorless: false,
        }
    }

    // ----- "Remove N +1/+1 counters from among artifacts you control" -----

    /// N, if ability `n` of `id` has this cost.
    pub(super) fn w4c7_counter_cost(&self, id: ObjId, n: usize) -> Option<u8> {
        if !self.w4c7.on {
            return None;
        }
        self.w4c7_ext(id)
            .plus_counters_from_artifacts
            .filter(|e| e.0 == n)
            .map(|e| e.1)
    }

    /// The artifacts of `p` with a +1/+1 counter left once one comes off each of `chosen`.
    fn w4c7_counter_options(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| {
                let taken = chosen.iter().filter(|&&c| c == x).count() as i32;
                self.types_of(x).artifact && self.obj(x).counters > taken
            })
            .collect()
    }

    /// One activation for each artifact the first counter can come off.
    pub(super) fn w4c7_counter_actions(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        let need = i32::from(self.w4c7_counter_cost(id, n).unwrap_or(0));
        let from = self.w4c7_counter_options(p, &[]);
        if from.iter().map(|&x| self.obj(x).counters).sum::<i32>() < need {
            return Vec::new();
        }
        from.into_iter().map(|c| Action::ActivateWith(id, n, c)).collect()
    }

    /// `Decision::PayWithObjects` for this lane's activation costs: what can be picked next.
    pub(super) fn w4c7_cost_objects(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        self.w4c7_counter_cost(id, n)?;
        Some(self.w4c7_counter_options(p, chosen))
    }

    /// Takes the counters off, after the mana. An artifact gone meanwhile (sacrificed for that mana)
    /// has none left to remove, so the cost isn't paid and `Game::apply` rolls the activation back.
    pub(super) fn w4c7_pay_counters(&mut self, id: ObjId, n: usize, victim: Option<ObjId>) {
        if self.w4c7_counter_cost(id, n).is_none() {
            return;
        }
        let extra = std::mem::take(&mut self.s16.cost_extra);
        for c in victim.into_iter().chain(extra) {
            let o = self.obj_mut(c);
            if o.zone == Zone::Battlefield && o.counters > 0 {
                o.counters -= 1;
            } else {
                self.pay_failed = Some("a +1/+1 counter to remove is gone".to_string());
                return;
            }
        }
    }

    // ----- "Tap X untapped artifacts you control" -----

    pub(super) fn w4c7_taps_x(&self, id: ObjId, n: usize) -> bool {
        self.w4c7.on && self.w4c7_ext(id).taps_x_artifacts == Some(n)
    }

    /// One activation for each X that can be paid, its mana included.
    pub(super) fn w4c7_tap_x_actions(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        (0..=30u8)
            .take_while(|&x| self.w4c7_can_tap(p, id, n, &[], x as usize))
            .filter(|&x| {
                let item = StackItem {
                    kind: StackKind::Activated(n),
                    x,
                    ..Game::casting(id, p)
                };
                self.trigger_can_target(&item, &self.activated_of(id, n).ability)
            })
            .map(|x| Action::ActivateX {
                id,
                n,
                victim: None,
                x,
            })
            .collect()
    }

    /// The artifacts `p` can tap next for X: those that leave the rest of the cost payable.
    pub(super) fn w4c7_tap_options(
        &self,
        p: PlayerId,
        id: ObjId,
        (n, x): (usize, u8),
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        let Some(more) = (x as usize).checked_sub(chosen.len() + 1) else {
            return Vec::new();
        };
        self.w4c7_untapped_artifacts(p, id)
            .into_iter()
            .filter(|c| !chosen.contains(c))
            .filter(|&c| {
                let with: Vec<ObjId> = chosen.iter().copied().chain([c]).collect();
                self.w4c7_can_tap(p, id, n, &with, more)
            })
            .collect()
    }

    fn w4c7_untapped_artifacts(&self, p: PlayerId, id: ObjId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != id && self.types_of(x).artifact && !self.obj(x).tapped)
            .collect()
    }

    /// Whether `chosen` and `more` other artifacts can be tapped with the mana still payable: the ones
    /// that make the least mana are tried, so it's never true when the cost couldn't be paid.
    fn w4c7_can_tap(&self, p: PlayerId, id: ObjId, n: usize, chosen: &[ObjId], more: usize) -> bool {
        let sources = self.untapped_sources(p);
        let makes = |x: ObjId| {
            let units = sources.iter().filter(|s| s.0 == x).count();
            units.max(usize::from(Game::has_mana_ability(self.def_of(x))))
        };
        let mut rest = self.w4c7_untapped_artifacts(p, id);
        rest.retain(|x| !chosen.contains(x));
        if rest.len() < more {
            return false;
        }
        rest.sort_by_key(|&x| makes(x));
        let tap: Vec<ObjId> = chosen
            .iter()
            .copied()
            .chain(rest.into_iter().take(more))
            .collect();
        if tap.iter().all(|&x| makes(x) == 0) {
            return true; // the mana was checked before
        }
        let mut g = self.clone();
        for x in tap {
            g.obj_mut(x).tapped = true;
        }
        let a = g.activated_of(id, n).clone();
        let (cost, exclude, source, _) = g.activation_bill(p, id, &a, None, 0, None);
        g.can_pay_for(p, &cost, exclude, PayFor::Ability(source))
    }

    /// X is chosen: the artifacts next, one at a time.
    pub(super) fn w4c7_ask_taps(&mut self, p: PlayerId, id: ObjId, n: usize, x: u8) {
        self.ask(
            p,
            Decision::PayWithObjects {
                source: id,
                cost: ObjectsCost::W4cTapXArtifacts(n, x),
                chosen: Vec::new(),
                need: x,
            },
        );
    }

    /// Taps the artifacts picked, before the mana is paid, so none of them pays it.
    pub(super) fn w4c7_pay_taps(&mut self, id: ObjId, n: usize, x: u8) {
        if x > 0 && self.w4c7_taps_x(id, n) {
            for c in std::mem::take(&mut self.s16.cost_extra) {
                self.become_tapped(c);
            }
        }
    }

    // ----- A copy of a permanent spell has the spell's X (CR 107.3m, 707.10) -----

    /// The spell copy `item` is about to enter as the token `id`: entering resets its X.
    pub(super) fn w4c7_spell_copy_enters(&mut self, id: ObjId, item: &StackItem) {
        self.w4c7.copy_x = (item.x > 0).then_some((id, item.x));
    }

    /// `id` has moved, and what enters with X or triggers on entering hasn't been looked at yet.
    pub(super) fn w4c7_keep_copy_x(&mut self, id: ObjId) {
        if let Some((_, x)) = self.w4c7.copy_x.take_if(|c| c.0 == id) {
            self.obj_mut(id).x = x;
        }
    }

    // ----- "When this enters, create X ..." -----

    /// `id` entered: its triggers, just put aside for the stack, take its X with them.
    pub(super) fn w4c7_trigger_x(&mut self, id: ObjId) {
        if self.w4c7_ext(id).enters_trigger_x {
            let x = self.obj(id).x;
            for t in self.triggered.iter_mut().filter(|t| t.source == id) {
                t.x = x;
            }
        }
    }

    // ----- "Each creature you control that you've put one or more +1/+1 counters on this turn" -----

    /// `p` put +1/+1 counters on `id`.
    pub(super) fn w4c7_plus_put(&mut self, p: PlayerId, id: ObjId) {
        let entry = (p, id, self.obj(id).zcc, self.turn);
        self.w4c7.put.retain(|e| e.3 == entry.3);
        if !self.w4c7.put.contains(&entry) {
            self.w4c7.put.push(entry);
        }
    }

    pub(super) fn w4c7_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        let p = o.controller;
        if self.w4c7.put.contains(&(p, id, o.zcc, self.turn))
            && o.zone == Zone::Battlefield
            && self.types_of(id).creature
            && self
                .permanents(p)
                .any(|x| self.w4c7_ext(x).hexproof_if_you_put_counters && !self.lost_abilities(x))
        {
            return k.with(Keywords::HEXPROOF);
        }
        k
    }

    // ----- Base power until end of turn -----

    fn w4c7_base_changes(&self, id: ObjId) -> usize {
        self.type_changes(id).filter(|c| c.base_pt.is_some()).count()
    }

    pub(super) fn w4c7_base_power(&self, id: ObjId) -> Option<i32> {
        let o = self.obj(id);
        self.w4c7
            .base_power
            .iter()
            .find(|e| (e.0, e.1, e.2) == (id, o.zcc, self.turn) && o.zone == Zone::Battlefield)
            .filter(|e| self.w4c7_base_changes(id) <= e.4)
            .map(|e| e.3)
    }

    // ----- "Whenever you cast a spell that targets a creature you control" -----

    /// The spell `item` was cast: once per spell, however many it targets. A copy isn't cast.
    pub(super) fn w4c7_spell_cast(&mut self, item: &StackItem) {
        let p = item.controller;
        let yours = item.kind == StackKind::Spell
            && item.targets.iter().any(|t| match *t {
                Chosen::Object(x, _) => {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield && o.controller == p && self.types_of(x).creature
                }
                Chosen::Player(_) => false,
            });
        if yours {
            self.fire(p, When::W4cYouCastSpellTargetingYourCreature, None);
        }
    }
}
