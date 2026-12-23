//! Pool-grow round 3 (lane PD): the engine pieces the round's 51 cards need (card text:
//! assets/CMD_oracle_ext.json; scripts: bolt-cards/src/scripts/pg_grow_r3_pd.rs; tests:
//! bolt-cards/tests/pg_grow_r3_pd.rs). Every static hook sits behind the per-game gate
//! [`GrowPdState::on`], which only a card with a [`crate::card::GrowPdExt`] piece or a
//! [`GrowPdEffect`] turns on, so games without these cards play exactly as before.
//!
//! The choices (Heartwood Storyteller's draws, Gluntch's players, Master of Ceremonies' money,
//! friends or secrets, Tivit's votes, Elspeth's −3 pick) are asked as lane PB's
//! `Decision::LpPbAsk` with the `LpPbWhy::GrPd*` reasons, one player at a time.

use super::*;
use crate::card::GrowPdExt;
use crate::effect::GrowPdEffect;

/// An object and its zone-change counter, to tell it's still the same object (CR 400.7).
pub type Linked = (ObjId, u32);

/// Pool-grow round 3's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct GrowPdState {
    /// A card with a round 3 piece has been in this game (any zone, either face).
    pub on: bool,
    /// Obscuring Haze: (the player, the turn) whose opponents' creatures deal no damage.
    pub haze: Vec<(PlayerId, u32)>,
    /// Grafted Exoskeletons on the battlefield: (it, its zcc, what it was last attached to).
    pub exo: Vec<(ObjId, u32, Option<Linked>)>,
    /// A choice in progress.
    pub ask: Option<GrPdAsk>,
    /// The creatures the last "each player sacrifices a creature" took, and who sacrificed each.
    pub each_sacrificed: Vec<(ObjId, PlayerId)>,
    /// Amazing Spider-Man has been in this game (gates the web-slinging casts).
    pub web: bool,
    /// Mnemonic Betrayal: the exiled cards (and their zcc) that go back at the next end step.
    pub betrayed: Vec<(ObjId, u32)>,
    /// Serra Paragon: the turn each player last used its permission.
    pub paragon_turn: [u32; MAX_SEATS],
    /// Serra Paragon: the cards played or cast with its permission, watched for the granted
    /// trigger.
    pub paragon: Vec<ParagonMark>,
    // ---- round 8 ----
    /// Barrenton Medic: (player, damage left to prevent, turn).
    pub player_shields: Vec<(PlayerId, i32, u32)>,
    /// Meren of Clan Nel Toth: each player's experience counters (CR 122.1).
    pub experience: [u32; MAX_SEATS],
    /// Karn, the Great Creator's +1: (the artifact, its zcc, Karn's controller) until that player's
    /// next turn.
    pub karn: Vec<(ObjId, u32, PlayerId)>,
    /// Seedtime: the turn each player last cast a blue spell.
    pub blue_cast_turn: [u32; MAX_SEATS],
    /// The Tomb of Aclazotz: (player, turn) permissions to cast a creature spell from the graveyard.
    pub tomb: Vec<(PlayerId, u32)>,
    /// The Tomb of Aclazotz: creature spells cast with it, Vampires as they enter.
    pub tomb_cast: Vec<ObjId>,
    /// The Sensational She-Hulk: (it, turn) once its damage was dealt this turn.
    pub hulk_done: Vec<(ObjId, u32)>,
    /// Thran Vigil: an artifact or creature card left this player's graveyard during their turn.
    pub vigil_pending: [bool; MAX_SEATS],
    /// Gerrard's Hourglass Pendant: the cards being returned, which enter tapped (the battlefield
    /// entry check reads this; empty otherwise).
    pub enter_tapped: Vec<ObjId>,
    /// Round 12's state (game/gr_pd12.rs).
    pub r12: super::gr_pd12::GrowPd12State,
}

/// A card played or cast with Serra Paragon's permission (see [`GrowPdState::paragon`]).
#[derive(Clone, Copy, Debug)]
pub struct ParagonMark {
    pub card: ObjId,
    /// Its zcc when the permission was used (in the graveyard, or on the stack).
    pub marked: u32,
    /// Its zcc on the battlefield, once it's there.
    pub on_battlefield: Option<u32>,
    /// The Serra Paragon and its granted trigger's number.
    pub source: ObjId,
    pub trigger: u8,
}

/// A round 3 choice in progress (see [`GrowPdState::ask`]).
#[derive(Clone, Debug, Default)]
pub struct GrPdAsk {
    pub source: Option<ObjId>,
    /// The spell or ability's controller.
    pub controller: PlayerId,
    /// Players still to answer, in order.
    pub left: Vec<PlayerId>,
    /// Gluntch: the players chosen so far.
    pub chosen: Vec<PlayerId>,
    /// Gluntch's Treasure and Master of Ceremonies' Treasure / Citizen token defs; Tivit's Clue and
    /// Treasure.
    pub defs: [usize; 2],
    /// Master of Ceremonies: (player, 0 money / 1 friends / 2 secrets). Tivit: (voter, 0 evidence /
    /// 1 bribery).
    pub picks: Vec<(PlayerId, u8)>,
    /// Tivit: the controller may still vote an additional time.
    pub extra_vote: bool,
    /// Elspeth's −3: the cards looked at. Transmute Artifact: the card found.
    pub cards: Vec<ObjId>,
    /// Transmute Artifact: the sacrificed artifact's mana value.
    pub mv: u32,
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gate for a card
    /// with a round 3 piece, either face.
    pub(super) fn grpd_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| f.gr_pd != GrowPdExt::default();
        self.grpd.on |= has(d) || d.back.as_deref().is_some_and(has);
        let web = |f: &crate::card::CardDef| f.gr_pd.legendary_web_slinging;
        self.grpd.web |= web(d) || d.back.as_deref().is_some_and(web);
    }

    /// The permanents on the battlefield whose round 3 piece `f` picks, abilities intact.
    fn grpd_with<'a>(&'a self, f: impl Fn(&GrowPdExt) -> bool + 'a) -> impl Iterator<Item = ObjId> + 'a {
        self.battlefield
            .iter()
            .copied()
            .filter(move |&x| f(&self.def_of(x).gr_pd) && !self.lost_abilities(x))
    }

    /// Rising of the Day: "Legendary creatures you control get +1/+0."
    pub(super) fn grpd_power_bonus(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).legendary || !self.types_of(id).creature {
            return 0;
        }
        let p = o.controller;
        self.grpd_with(|e| e.legendary_creatures_power != 0)
            .filter(|&x| self.obj(x).controller == p)
            .map(|x| self.def_of(x).gr_pd.legendary_creatures_power)
            .sum()
    }

    /// The Tarrasque: "has haste and ward {10} as long as it was cast": whether `id` has them now.
    fn grpd_cast_tarrasque(&self, id: ObjId) -> u8 {
        let o = self.obj(id);
        let n = self.def_of(id).gr_pd.haste_ward_if_cast;
        if n > 0 && o.zone == Zone::Battlefield && o.was_cast && !self.lost_abilities(id) {
            n
        } else {
            0
        }
    }

    pub(super) fn grpd_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let k = if self.grpd.r12.no_first_strike.is_empty() {
            k
        } else {
            self.grpd12_keywords(id, k) // Urborg (game/gr_pd12.rs)
        };
        if self.grpd_cast_tarrasque(id) > 0 {
            k.with(Keywords::HASTE)
        } else {
            k
        }
    }

    pub(super) fn grpd_ward(&self, id: ObjId) -> Option<ManaCost> {
        let n = self.grpd_cast_tarrasque(id);
        (n > 0).then(|| ManaCost {
            generic: n,
            ..ManaCost::default()
        })
    }

    /// Absolute Virtue (CR 702.16k): whether player `q` has protection from player `from` (an
    /// opponent): no damage from sources `from` controls, no targeting by `from`'s spells and
    /// abilities (Auras included).
    pub(super) fn grpd_player_protected(&self, q: PlayerId, from: PlayerId) -> bool {
        q != from
            && self
                .grpd_with(|e| e.you_protection_from_opponents)
                .any(|x| self.obj(x).controller == q)
    }

    /// Obscuring Haze: damage `source` would deal is prevented (a creature controlled by an
    /// opponent of a player who cast it this turn).
    pub(super) fn grpd_damage_prevented(&self, source: ObjId) -> bool {
        if self.grpd.haze.is_empty() || !self.types_of(source).creature {
            return false;
        }
        let c = self.obj(source).controller;
        let turn = self.turn;
        self.grpd
            .haze
            .iter()
            .any(|&(p, t)| t == turn && p != c && self.opponents(p).any(|q| q == c))
    }

    /// Necrogen Rotpriest: a creature with toxic dealt combat damage to player `p`; each Rotpriest
    /// its controller controls triggers ("that player gets an additional poison counter").
    pub(super) fn grpd_toxic_hit(&mut self, source: ObjId, p: PlayerId) {
        let c = self.obj(source).controller;
        let priests: Vec<(ObjId, u8)> = self
            .grpd_with(|e| e.toxic_hit_trigger.is_some())
            .filter(|&x| self.obj(x).controller == c)
            .filter_map(|x| self.def_of(x).gr_pd.toxic_hit_trigger.map(|k| (x, k)))
            .collect();
        for (x, k) in priests {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(k as usize),
                about: Some(p),
                ..Game::casting(x, c)
            });
        }
    }

    /// Grand Arbiter Augustin IV: "Spells your opponents cast cost {1} more to cast." for `p`.
    pub(super) fn grpd_opponent_tax(&self, p: PlayerId) -> u8 {
        let n: u32 = self
            .grpd_with(|e| e.opponents_spells_cost_more > 0)
            .filter(|&x| self.obj(x).controller != p)
            .map(|x| self.def_of(x).gr_pd.opponents_spells_cost_more as u32)
            .sum();
        n.min(255) as u8
    }

    /// The round 3 discounts permanent `x` (abilities intact, checked by the caller) gives spell
    /// `c`: Grand Arbiter's per color, Herald of War's per +1/+1 counter on it.
    pub(super) fn grpd_discount_from(&self, x: ObjId, c: ObjId) -> usize {
        let e = &self.def_of(x).gr_pd;
        let d = self.def_of(c);
        let mut n: usize = (0..5)
            .filter(|&i| d.colors[i])
            .map(|i| e.color_discounts[i] as usize)
            .sum();
        if let Some((a, b)) = e.subtypes_discount_per_counter {
            if d.subtypes.iter().any(|s| s == a || s == b) {
                n += self.obj(x).counters.max(0) as usize;
            }
        }
        n
    }

    /// Urban Utopia: whether land `id` is enchanted by an Aura granting "{T}: Add one mana of any
    /// color."
    pub(super) fn grpd_land_any_color(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.types_of(id).land
            && self
                .grpd_with(|e| e.enchanted_land_any_color)
                .any(|a| self.obj(a).attached_to == Some((id, zcc)))
    }

    /// Grafted Exoskeleton, checked with state-based actions: "Whenever this Equipment becomes
    /// unattached from a permanent, sacrifice that permanent." It becomes unattached when it's
    /// moved to another creature, when it leaves the battlefield, or when it falls off (CR 704.5n).
    pub(super) fn grpd_unattach_watch(&mut self) {
        let mut keep = Vec::new();
        for (e, ez, was) in std::mem::take(&mut self.grpd.exo) {
            let o = self.obj(e);
            let here = o.zone == Zone::Battlefield && o.zcc == ez;
            let now = if here { o.attached_to } else { None };
            if let (Some((c, cz)), true) = (was, now != was) {
                let k = self.def_of(e).gr_pd.sacrifice_when_unattached;
                if let Some(k) = k {
                    // A leaves-the-battlefield trigger looks back in time (CR 603.10a): it still
                    // triggers when the Equipment itself left.
                    let controller = o.controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k as usize),
                        extra: Some(c),
                        amount: cz as i32,
                        ..Game::casting(e, controller)
                    });
                }
            }
            if here {
                keep.push((e, ez, now));
            }
        }
        for x in self
            .grpd_with(|e| e.sacrifice_when_unattached.is_some())
            .collect::<Vec<_>>()
        {
            let z = self.obj(x).zcc;
            if !keep.iter().any(|k| k.0 == x && k.1 == z) {
                keep.push((x, z, self.obj(x).attached_to));
            }
        }
        self.grpd.exo = keep;
    }

    /// Firemane Commando: the active player attacked with two or more creatures; each Commando of
    /// another player triggers ("they draw a card if none of those creatures attacked you").
    pub(super) fn grpd_player_attacks_two(&mut self) {
        let active = self.active;
        let commandos: Vec<(ObjId, u8)> = self
            .grpd_with(|e| e.other_player_attacks_two_trigger.is_some())
            .filter(|&x| self.obj(x).controller != active)
            .filter_map(|x| {
                self.def_of(x)
                    .gr_pd
                    .other_player_attacks_two_trigger
                    .map(|k| (x, k))
            })
            .collect();
        for (x, k) in commandos {
            let c = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(k as usize),
                about: Some(active),
                ..Game::casting(x, c)
            });
        }
    }

    /// Heartwood Storyteller: player `p` cast a noncreature spell; each Storyteller of an opponent of
    /// theirs triggers ("each of that player's opponents may draw a card").
    pub(super) fn grpd_noncreature_cast(&mut self, p: PlayerId) {
        let tellers: Vec<(ObjId, u8)> = self
            .grpd_with(|e| e.noncreature_cast_by_opponent_trigger.is_some())
            .filter(|&x| self.obj(x).controller != p)
            .filter_map(|x| {
                self.def_of(x)
                    .gr_pd
                    .noncreature_cast_by_opponent_trigger
                    .map(|k| (x, k))
            })
            .collect();
        for (x, k) in tellers {
            let c = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(k as usize),
                about: Some(p),
                ..Game::casting(x, c)
            });
        }
    }

    /// The mana value of the spell `id` on the stack, X included (CR 202.3e).
    fn grpd_spell_mv(&self, id: ObjId) -> u32 {
        let cost = self.def_of(id).cost;
        let x = self
            .items
            .iter()
            .find(|i| i.kind == StackKind::Spell && i.source == id)
            .map_or(0, |i| i.x);
        cost.mana_value() + cost.x as u32 * x as u32
    }

    /// The players still in the game in turn order, starting with `p` (CR 101.4).
    pub(super) fn grpd_from(&self, p: PlayerId) -> Vec<PlayerId> {
        std::iter::once(p).chain(self.opponents(p)).collect()
    }

    pub(super) fn grpd_ask(&mut self, p: PlayerId, why: LpPbWhy) {
        let source = self
            .grpd
            .ask
            .as_ref()
            .and_then(|a| a.source)
            .expect("a round 3 choice's source");
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why,
            },
        );
    }

    pub(super) fn grpd_effect(&mut self, item: &StackItem, legal: &[bool], e: GrowPdEffect) {
        self.grpd.on = true;
        let p = item.controller;
        let src = item.source;
        let start = |defs: [usize; 2]| GrPdAsk {
            source: Some(src),
            controller: p,
            defs,
            ..GrPdAsk::default()
        };
        match e {
            GrowPdEffect::DoublePowerXTimes(slot) => {
                // "Double target creature's power X times": each doubling adds its power again.
                for _ in 0..item.x.min(30) {
                    match Game::slot_object(item, legal, slot) {
                        Some(id) if self.obj(id).zone == Zone::Battlefield && self.power(id) < 1 << 24 => {
                            self.run_effect(item, legal, Effect::DoublePower(slot));
                        }
                        _ => break,
                    }
                }
            }
            GrowPdEffect::ExileSpell(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if let Some(pos) = self
                        .items
                        .iter()
                        .position(|i| i.kind == StackKind::Spell && i.source == id)
                    {
                        self.items.remove(pos);
                        self.move_to(id, Zone::Exile);
                    }
                }
            }
            GrowPdEffect::CounterProliferateIfMvAtMost(slot, mv) => {
                let small =
                    Game::slot_object(item, legal, slot).is_some_and(|id| self.grpd_spell_mv(id) <= mv);
                self.run_effect(item, legal, Effect::Counter(slot));
                if small {
                    self.run_effect(item, legal, Effect::Proliferate);
                }
            }
            GrowPdEffect::SlotCombatDamageTrigger { slot, trigger } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield {
                        let entry = (c, self.obj(c).zcc, src, trigger, p, self.turn);
                        self.chosen_combat_damage.push(entry);
                    }
                }
            }
            GrowPdEffect::AddGreenPerCreaturePowerAtLeast(n) => {
                let k = self
                    .creatures(p)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .filter(|&c| self.power(c) >= n)
                    .count();
                self.players[p]
                    .pool
                    .extend(std::iter::repeat_n(ManaSource::of(&[crate::Color::Green]), k));
            }
            GrowPdEffect::PreventDamageByOpponentsCreaturesThisTurn => {
                let turn = self.turn;
                self.grpd.haze.retain(|e| e.1 == turn);
                self.grpd.haze.push((p, turn));
            }
            GrowPdEffect::AttackerDrawsIfNoneAttackedYou => {
                let Some(q) = item.about else { return };
                let attackers: Vec<ObjId> = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let at_you = attackers
                    .iter()
                    .any(|&a| self.obj(a).controller == q && self.defending_player(a) == p);
                if !at_you && !self.has_left(q) {
                    self.draw(q);
                }
            }
            GrowPdEffect::OpponentsOfCasterMayDraw => {
                let caster = item.about.unwrap_or(p);
                let mut a = start([0, 0]);
                a.left = self.apnap_opponents(caster).collect();
                self.grpd.ask = Some(a);
                self.grpd_next_may_draw();
            }
            GrowPdEffect::ElspethLook => {
                let lib = &self.players[p].library;
                let cards: Vec<ObjId> = lib.iter().rev().take(7).copied().collect();
                let fits = cards.iter().any(|&c| self.grpd_elspeth_fits(c));
                if fits {
                    let mut a = start([0, 0]);
                    a.cards = cards;
                    self.grpd.ask = Some(a);
                    self.grpd_ask(p, LpPbWhy::GrPdElspethPick);
                } else {
                    self.put_among_rest(p, cards, false);
                }
            }
            GrowPdEffect::SacrificeUnattached => {
                if let Some(c) = item.extra {
                    let o = self.obj(c);
                    if o.zone == Zone::Battlefield && o.zcc as i32 == item.amount {
                        let owner = o.controller;
                        self.sacrifice_chosen(owner, &[c]);
                    }
                }
            }
            GrowPdEffect::PoisonAboutPlayer => {
                if let Some(q) = item.about {
                    self.gain_poison(q, 1, Some(src));
                }
            }
            GrowPdEffect::Gluntch { treasure } => {
                self.grpd.ask = Some(start([treasure, 0]));
                self.grpd_ask(p, LpPbWhy::GrPdGluntchCounters);
            }
            GrowPdEffect::Ceremonies { treasure, citizen } => {
                let mut a = start([treasure, citizen]);
                a.left = self.opponents(p).filter(|&q| !self.has_left(q)).collect();
                self.grpd.ask = Some(a);
                self.grpd_next_ceremony();
            }
            GrowPdEffect::TivitVote { clue, treasure } => {
                let mut a = start([clue, treasure]);
                a.left = self
                    .grpd_from(p)
                    .into_iter()
                    .filter(|&q| !self.has_left(q))
                    .collect();
                a.extra_vote = true;
                self.grpd.ask = Some(a);
                self.grpd_next_vote();
            }
            GrowPdEffect::ExileOpponentsGraveyardsCastThisTurn => self.grpd_betray(p),
            GrowPdEffect::ParagonExileGainTwo => {
                // "exile it and you gain 2 life" (the card is still the one that died: CR 400.7).
                if let Some(c) = item.extra {
                    if self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount {
                        self.move_to(c, Zone::Exile);
                    }
                }
                self.gain_life(p, 2);
            }
            GrowPdEffect::TransmuteArtifact => {
                if self.permanents(p).any(|x| self.types_of(x).artifact) {
                    self.grpd.ask = Some(start([0, 0]));
                    self.grpd_ask(p, LpPbWhy::GrPdTransmuteSacrifice);
                }
            }
            e8 => self.grpd_effect8(item, legal, e8),
        }
    }

    /// Elspeth's −3: a permanent card with mana value 3 or less.
    fn grpd_elspeth_fits(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.types.is_permanent() && d.cost.mana_value() <= 3
    }

    pub(super) fn grpd_next_may_draw(&mut self) {
        let Some(a) = self.grpd.ask.as_mut() else { return };
        if a.left.is_empty() {
            self.grpd.ask = None;
            return;
        }
        let q = a.left.remove(0);
        self.grpd_ask(q, LpPbWhy::GrPdMayDraw);
    }

    pub(super) fn grpd_next_ceremony(&mut self) {
        let Some(a) = self.grpd.ask.as_mut() else { return };
        if a.left.is_empty() {
            // "For each player who chose money, you and that player each create a Treasure token
            // ..." once every opponent has chosen.
            let a = self.grpd.ask.take().expect("ceremony");
            let p = a.controller;
            for kind in 0..3u8 {
                for &(q, _) in a.picks.iter().filter(|e| e.1 == kind) {
                    for who in [p, q] {
                        if self.has_left(who) {
                            continue;
                        }
                        match kind {
                            0 => self.create_token(who, a.defs[0]),
                            1 => self.create_token(who, a.defs[1]),
                            _ => self.draw(who),
                        }
                    }
                }
            }
            return;
        }
        let q = a.left.remove(0);
        a.picks.push((q, 0));
        self.grpd_ask(q, LpPbWhy::GrPdMoney);
    }

    pub(super) fn grpd_next_vote(&mut self) {
        let Some(a) = self.grpd.ask.as_mut() else { return };
        if a.left.is_empty() {
            // "For each evidence vote, investigate. For each bribery vote, create a Treasure token."
            let a = self.grpd.ask.take().expect("vote");
            let p = a.controller;
            let source = a.source.expect("Tivit");
            let evidence = a.picks.iter().filter(|e| e.1 == 0).count();
            let bribery = a.picks.len() - evidence;
            if evidence > 0 {
                let item = Game::casting(source, p);
                let investigate = Effect::Investigate {
                    def: a.defs[0],
                    n: evidence as u8,
                };
                self.run_effect(&item, &[], investigate);
            }
            for _ in 0..bribery {
                self.create_token(p, a.defs[1]);
            }
            return;
        }
        let q = a.left[0];
        self.grpd_ask(q, LpPbWhy::GrPdEvidence);
    }

    /// Whether a `Decision::LpPbAsk` is one of round 3's.
    pub(super) fn grpd_why(why: LpPbWhy) -> bool {
        Self::grpd_why12(why)
            || matches!(
                why,
                LpPbWhy::GrPdMayDraw
                    | LpPbWhy::GrPdGluntchCounters
                    | LpPbWhy::GrPdGluntchDraw
                    | LpPbWhy::GrPdGluntchTreasures
                    | LpPbWhy::GrPdGluntchCreature
                    | LpPbWhy::GrPdMoney
                    | LpPbWhy::GrPdFriends
                    | LpPbWhy::GrPdEvidence
                    | LpPbWhy::GrPdVoteAgain
                    | LpPbWhy::GrPdElspethPick
                    | LpPbWhy::GrPdTransmuteSacrifice
                    | LpPbWhy::GrPdTransmuteSearch
                    | LpPbWhy::GrPdTransmutePay
                    | LpPbWhy::GrPdAttachAura
                    | LpPbWhy::GrPdDuneblastKeep
                    | LpPbWhy::GrPdKarnExiled
                    | LpPbWhy::GrPdVivienSacrifice
                    | LpPbWhy::GrPdVivienMilled
                    | LpPbWhy::GrPdEachSacrifice
            )
    }

    /// Gluntch: the players who may be chosen next, "a second player", "a third player": each a
    /// different player while there are enough players left in the game, else any of them.
    fn grpd_gluntch_choices(&self) -> Vec<PlayerId> {
        let chosen = self.grpd.ask.as_ref().map_or(Vec::new(), |a| a.chosen.clone());
        let all: Vec<PlayerId> = (0..self.n_players()).filter(|&q| !self.has_left(q)).collect();
        let fresh: Vec<PlayerId> = all.iter().copied().filter(|q| !chosen.contains(q)).collect();
        if fresh.is_empty() {
            all
        } else {
            fresh
        }
    }

    pub(super) fn grpd_legal(&self, player: PlayerId, why: LpPbWhy) -> Vec<Action> {
        match why {
            w if Self::grpd_why12(w) => self.grpd_legal12(player, w), // round 12 (game/gr_pd12.rs)
            LpPbWhy::GrPdAttachAura
            | LpPbWhy::GrPdDuneblastKeep
            | LpPbWhy::GrPdKarnExiled
            | LpPbWhy::GrPdVivienSacrifice
            | LpPbWhy::GrPdVivienMilled
            | LpPbWhy::GrPdEachSacrifice => self.grpd_legal8(player, why),
            LpPbWhy::GrPdGluntchCounters | LpPbWhy::GrPdGluntchDraw | LpPbWhy::GrPdGluntchTreasures => self
                .grpd_gluntch_choices()
                .into_iter()
                .map(Action::ChoosePlayer)
                .collect(),
            LpPbWhy::GrPdGluntchCreature => self.creatures(player).map(Action::Pick).collect(),
            LpPbWhy::GrPdElspethPick => self
                .grpd
                .ask
                .as_ref()
                .map_or(Vec::new(), |a| a.cards.clone())
                .into_iter()
                .filter(|&c| self.grpd_elspeth_fits(c))
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
            LpPbWhy::GrPdTransmuteSacrifice => self
                .permanents(player)
                .filter(|&x| self.types_of(x).artifact)
                .map(Action::Pick)
                .collect(),
            LpPbWhy::GrPdTransmuteSearch => self.players[player]
                .library
                .iter()
                .copied()
                .filter(|&c| self.def_of(c).types.artifact)
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
            LpPbWhy::GrPdTransmutePay => {
                let diff = self.grpd.ask.as_ref().map_or(0, |a| {
                    let found = a.cards.first().map_or(0, |&c| self.def_of(c).cost.mana_value());
                    found.saturating_sub(a.mv)
                });
                let cost = ManaCost {
                    generic: diff.min(255) as u8,
                    ..ManaCost::default()
                };
                let mut v = Vec::new();
                if self.can_pay(player, &cost, None) {
                    v.push(Action::Yes);
                }
                v.push(Action::No);
                v
            }
            LpPbWhy::GrPdVoteAgain | LpPbWhy::GrPdMayDraw | LpPbWhy::GrPdMoney | LpPbWhy::GrPdFriends => {
                vec![Action::Yes, Action::No]
            }
            _ => vec![Action::Yes, Action::No], // GrPdEvidence: Yes evidence, No bribery
        }
    }

    pub(super) fn grpd_answer(&mut self, _source: ObjId, player: PlayerId, why: LpPbWhy, a: Action) {
        match why {
            w if Self::grpd_why12(w) => self.grpd_answer12(player, w, a), // round 12 (game/gr_pd12.rs)
            LpPbWhy::GrPdAttachAura
            | LpPbWhy::GrPdDuneblastKeep
            | LpPbWhy::GrPdKarnExiled
            | LpPbWhy::GrPdVivienSacrifice
            | LpPbWhy::GrPdVivienMilled
            | LpPbWhy::GrPdEachSacrifice => self.grpd_answer8(player, why, a),
            LpPbWhy::GrPdMayDraw => {
                if a == Action::Yes {
                    self.draw(player);
                }
                self.grpd_next_may_draw();
            }
            LpPbWhy::GrPdGluntchCounters => {
                let Action::ChoosePlayer(q) = a else { return };
                if let Some(g) = self.grpd.ask.as_mut() {
                    g.chosen.push(q);
                }
                if self.creatures(q).next().is_some() {
                    self.grpd_ask(q, LpPbWhy::GrPdGluntchCreature);
                } else {
                    let p = self.grpd.ask.as_ref().map_or(player, |g| g.controller);
                    self.grpd_ask(p, LpPbWhy::GrPdGluntchDraw);
                }
            }
            LpPbWhy::GrPdGluntchCreature => {
                if let Action::Pick(c) = a {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.add_counters(c, 2);
                    }
                }
                let p = self.grpd.ask.as_ref().map_or(player, |g| g.controller);
                self.grpd_ask(p, LpPbWhy::GrPdGluntchDraw);
            }
            LpPbWhy::GrPdGluntchDraw => {
                let Action::ChoosePlayer(q) = a else { return };
                if let Some(g) = self.grpd.ask.as_mut() {
                    g.chosen.push(q);
                }
                self.draw(q);
                self.grpd_ask(player, LpPbWhy::GrPdGluntchTreasures);
            }
            LpPbWhy::GrPdGluntchTreasures => {
                let Action::ChoosePlayer(q) = a else { return };
                if let Some(g) = self.grpd.ask.take() {
                    self.create_token(q, g.defs[0]);
                    self.create_token(q, g.defs[0]);
                }
            }
            LpPbWhy::GrPdMoney => {
                if a == Action::Yes {
                    self.grpd_next_ceremony();
                } else {
                    self.grpd_ask(player, LpPbWhy::GrPdFriends);
                }
            }
            LpPbWhy::GrPdFriends => {
                if let Some(e) = self.grpd.ask.as_mut().and_then(|g| g.picks.last_mut()) {
                    e.1 = if a == Action::Yes { 1 } else { 2 };
                }
                self.grpd_next_ceremony();
            }
            LpPbWhy::GrPdEvidence => {
                let Some(g) = self.grpd.ask.as_mut() else { return };
                g.picks.push((player, if a == Action::Yes { 0 } else { 1 }));
                if player == g.controller && g.extra_vote {
                    // "While voting, you may vote an additional time."
                    self.grpd_ask(player, LpPbWhy::GrPdVoteAgain);
                } else {
                    if g.left.first() == Some(&player) {
                        g.left.remove(0);
                    }
                    self.grpd_next_vote();
                }
            }
            LpPbWhy::GrPdVoteAgain => {
                let Some(g) = self.grpd.ask.as_mut() else { return };
                g.extra_vote = false;
                if a != Action::Yes && g.left.first() == Some(&player) {
                    g.left.remove(0);
                }
                self.grpd_next_vote();
            }
            LpPbWhy::GrPdTransmuteSacrifice => {
                let Action::Pick(x) = a else { return };
                let mv = self.def_of(x).cost.mana_value();
                self.sacrifice_chosen(player, &[x]);
                if let Some(g) = self.grpd.ask.as_mut() {
                    g.mv = mv;
                }
                self.grpd_ask(player, LpPbWhy::GrPdTransmuteSearch);
            }
            LpPbWhy::GrPdTransmuteSearch => {
                let Action::Pick(c) = a else {
                    self.grpd.ask = None;
                    self.finish_search(player, SearchTo::Hand, None);
                    return;
                };
                let mv = self.grpd.ask.as_ref().map_or(0, |g| g.mv);
                if self.def_of(c).cost.mana_value() <= mv {
                    self.grpd.ask = None;
                    self.move_to(c, Zone::Battlefield);
                    self.finish_search(player, SearchTo::Hand, None);
                } else {
                    if let Some(g) = self.grpd.ask.as_mut() {
                        g.cards = vec![c];
                    }
                    self.grpd_ask(player, LpPbWhy::GrPdTransmutePay);
                }
            }
            LpPbWhy::GrPdTransmutePay => {
                let Some(g) = self.grpd.ask.take() else { return };
                let Some(&c) = g.cards.first() else { return };
                let diff = self.def_of(c).cost.mana_value().saturating_sub(g.mv);
                let cost = ManaCost {
                    generic: diff.min(255) as u8,
                    ..ManaCost::default()
                };
                if a == Action::Yes && self.can_pay(player, &cost, None) {
                    self.pay_mana(player, &cost, None);
                    self.move_to(c, Zone::Battlefield);
                } else {
                    self.move_to(c, Zone::Graveyard);
                }
                self.finish_search(player, SearchTo::Hand, None);
            }
            LpPbWhy::GrPdElspethPick => {
                let Some(g) = self.grpd.ask.take() else { return };
                let mut rest = g.cards;
                if let Action::Pick(c) = a {
                    rest.retain(|&x| x != c);
                    self.move_to(c, Zone::Battlefield);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).shield_counters += 1;
                    }
                }
                self.put_among_rest(g.controller, rest, false);
            }
            _ => {}
        }
    }
}

/// Web-slinging {G}{W}{U}, the cost Amazing Spider-Man gives (CR 702.188a).
const WEB_SLINGING: ManaCost = ManaCost {
    generic: 0,
    colored: [1, 1, 0, 0, 1],
    hybrid: [0; 10],
    x: 0,
    twobrid: [0; 5],
    colorless: 0,
};

impl Game {
    /// Whether `p` controls a permanent giving their legendary spells web-slinging.
    fn grpd_web_source(&self, p: PlayerId) -> bool {
        self.grpd_with(|e| e.legendary_web_slinging)
            .any(|x| self.obj(x).controller == p)
    }

    /// Whether card `c` is a legendary spell that's one or more colors with no alternative cost of
    /// its own (so `CastMode::alt` on it can only mean web-slinging).
    fn grpd_web_card(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.types.legendary
            && !d.types.land
            && d.colors.iter().any(|&k| k)
            && d.alt_cost.is_none()
            && d.lp_pb.sneak.is_none()
            && d.lp_pb.mayhem.is_none()
            && d.mana_ext.alt_cost_ext.is_none()
            && d.mana_ext.escape.is_none()
            && d.mana_ext.madness.is_none()
            && d.lp_ns.miracle.is_none()
    }

    /// The web-slinging cost of `c` cast by `p` with `CastMode::alt`, if that's what it is.
    pub(super) fn grpd_web_cost(&self, p: PlayerId, c: ObjId) -> Option<ManaCost> {
        (self.grpd.web && self.grpd_web_card(c) && self.grpd_web_source(p)).then_some(WEB_SLINGING)
    }

    /// Whether `CastWith(c, x)` by `p` is a web-slinging cast: `x` is a tapped creature `p` controls
    /// to return, and the card has no cast of its own with `x`.
    pub(super) fn grpd_web_slings(&self, p: PlayerId, c: ObjId, x: ObjId) -> bool {
        matches!(self.obj(c).zone, Zone::Hand | Zone::Command)
            && self.obj(c).owner == p
            && self.obj(x).zone == Zone::Battlefield
            && self.obj(x).controller == p
            && self.obj(x).tapped
            && self.types_of(x).creature
            && self.grpd_web_cost(p, c).is_some()
            && !self
                .cast_modes(p, c, false)
                .iter()
                .any(|(a, _)| *a == Action::CastWith(c, x))
    }

    /// Web-slinging (CR 702.188a): each legendary colored spell `p` could cast from their hand or
    /// the command zone, for {G}{W}{U} and returning a tapped creature they control, one action per
    /// tapped creature.
    pub(super) fn grpd_web_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.grpd.web || !self.grpd_web_source(p) {
            return;
        }
        let tapped: Vec<ObjId> = self.creatures(p).filter(|&x| self.obj(x).tapped).collect();
        if tapped.is_empty() {
            return;
        }
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let flash_all = self.permanents(p).any(|x| self.def_of(x).grants_flash);
        let cards: Vec<ObjId> = self.players[p]
            .hand
            .iter()
            .copied()
            .chain(self.command.iter().copied().filter(|&c| self.obj(c).owner == p))
            .filter(|&c| self.grpd_web_card(c))
            .collect();
        for c in cards {
            let d = self.def_of(c);
            if !(sorcery_timing || flash_all || d.types.instant || d.keywords.has(Keywords::FLASH)) {
                continue;
            }
            if let Some(ability) = &d.spell {
                if !self.trigger_can_target(&Game::casting(c, p), ability) {
                    continue;
                }
            }
            let alt = CastMode {
                alt: true,
                ..CastMode::default()
            };
            if !self.mode_affordable(p, c, alt) {
                continue;
            }
            for &x in &tapped {
                if !v.contains(&Action::CastWith(c, x)) && self.grpd_web_slings(p, c, x) {
                    v.push(Action::CastWith(c, x));
                }
            }
        }
    }

    /// Web-slinging's cost: return the tapped creature to its owner's hand.
    pub(super) fn grpd_pay_web(&mut self, x: ObjId) {
        if self.obj(x).zone == Zone::Battlefield {
            self.move_to(x, Zone::Hand);
        }
    }

    /// Mnemonic Betrayal: exile each opponent's graveyard; `p` may cast spells from among them this
    /// turn with mana of any type.
    pub(super) fn grpd_betray(&mut self, p: PlayerId) {
        let turn = self.turn;
        for q in self.opponents(p).collect::<Vec<_>>() {
            for c in self.players[q].graveyard.clone() {
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let o = self.obj_mut(c);
                    o.playable = Some((p, turn));
                    o.playable_cast_only = true; // "cast spells": no land plays
                    o.any_color_mana = true;
                    let zcc = o.zcc;
                    self.grpd.betrayed.push((c, zcc));
                }
            }
        }
    }

    /// Mnemonic Betrayal's delayed trigger, at the beginning of the next end step: the cards still
    /// exiled go back to their owners' graveyards.
    pub(super) fn grpd_end_step_returns(&mut self) {
        for (c, zcc) in std::mem::take(&mut self.grpd.betrayed) {
            if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc {
                self.move_to(c, Zone::Graveyard);
            }
        }
    }
}

impl Game {
    /// Opal Palace: the one mana its paid ability makes for `p`: any color in their commander's
    /// color identity (both partners'), or none without a commander (CR 903.4f).
    pub(super) fn grpd_palace_output(&self, p: PlayerId) -> ManaSource {
        let mut colors = [false; 5];
        for c in [self.commanders[p], self.partners[p]].into_iter().flatten() {
            for (k, &has) in self.def_of(c).color_identity.iter().enumerate() {
                colors[k] |= has;
            }
        }
        ManaSource {
            colors,
            colorless: false,
        }
    }

    /// Opal Palace's mana was spent (`used` paid sources) on `spell`: if that's casting a
    /// commander, it enters with a +1/+1 counter for each time it's been cast from the command
    /// zone this game.
    pub(super) fn grpd_palace_spent(&mut self, used: &[ObjId], spell: PayFor) {
        let PayFor::Spell(c) = spell else { return };
        if !used.iter().any(|&f| self.def_of(f).gr_pd.commander_identity_mana)
            || !self.is_commander(c)
            || self.obj(c).zone != Zone::Stack
            || !self.def_of(c).types.creature
        {
            return;
        }
        let n = self.obj(c).command_zone_casts as i32;
        let zcc = self.obj(c).zcc + 1;
        if n > 0
            && !self
                .spell_enters_with_counters
                .iter()
                .any(|e| e.0 == c && e.1 == zcc)
        {
            self.spell_enters_with_counters.push((c, zcc, n));
        }
    }

    /// Serra Paragon: one `p` controls whose permission is unused this turn (their own turn).
    fn grpd_paragon_for(&self, p: PlayerId) -> Option<(ObjId, u8)> {
        if p != self.active || self.grpd.paragon_turn[p] == self.turn {
            return None;
        }
        self.grpd_with(|e| e.graveyard_play_once.is_some())
            .find(|&x| self.obj(x).controller == p)
            .and_then(|x| self.def_of(x).gr_pd.graveyard_play_once.map(|k| (x, k)))
    }

    /// Serra Paragon's plays: each land in `p`'s graveyard (with a land play left) and each permanent
    /// spell with mana value 3 or less there they could cast now.
    pub(super) fn grpd_paragon_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if self.grpd_paragon_for(p).is_none() {
            return;
        }
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let flash_all = self.permanents(p).any(|x| self.def_of(x).grants_flash);
        for &c in &self.players[p].graveyard {
            let d = self.def_of(c);
            if d.types.land {
                if sorcery_timing && self.land_play_left(p) && !v.contains(&Action::PlayLand(c)) {
                    v.push(Action::PlayLand(c));
                }
                continue;
            }
            let timing = sorcery_timing || flash_all || d.keywords.has(Keywords::FLASH);
            if !d.types.is_permanent() || d.cost.mana_value() > 3 || !timing {
                continue;
            }
            if let Some(ability) = &d.spell {
                if !self.trigger_can_target(&Game::casting(c, p), ability) {
                    continue; // an Aura needs something to enchant
                }
            }
            if self.mode_affordable(p, c, CastMode::default()) {
                v.push(Action::CastFromGraveyardAs(c, PARAGON_CAST));
            }
        }
    }

    /// Serra Paragon's permission is being used for `c`: mark it for the granted trigger.
    pub(super) fn grpd_paragon_use(&mut self, p: PlayerId, c: ObjId) {
        let Some((source, trigger)) = self.grpd_paragon_for(p) else {
            return;
        };
        self.grpd.paragon_turn[p] = self.turn;
        self.grpd.paragon.push(ParagonMark {
            card: c,
            marked: self.obj(c).zcc,
            on_battlefield: None,
            source,
            trigger,
        });
    }

    /// A land played from `p`'s graveyard: whether it's Serra Paragon's permission (no Glacierwood
    /// Siege or Muldrotha permission covers it), which is then used.
    pub(super) fn grpd_paragon_land(&mut self, p: PlayerId, c: ObjId) -> bool {
        let muldrotha = p == self.active
            && !self.graveyard_types_used[p][3]
            && self.permanents(p).any(|x| self.def_of(x).graveyard_permanents);
        if self.obj(c).zone != Zone::Graveyard
            || self.siege_graveyard_lands(p)
            || muldrotha
            || self.grpd_paragon_for(p).is_none()
        {
            return false;
        }
        self.grpd_paragon_use(p, c);
        true
    }

    /// The Serra Paragon marks: note a marked card's zcc once it's on the battlefield; when it's
    /// put into a graveyard from there, its granted trigger fires (a leaves-the-battlefield trigger,
    /// CR 603.10a). Runs with state-based actions.
    pub(super) fn grpd_paragon_watch(&mut self) {
        let mut keep = Vec::new();
        for mut m in std::mem::take(&mut self.grpd.paragon) {
            let o = self.obj(m.card);
            match m.on_battlefield {
                None if o.zone == Zone::Battlefield => {
                    m.on_battlefield = Some(o.zcc);
                    keep.push(m);
                }
                // Still being cast (or paid for) from the graveyard.
                None if o.zone == Zone::Stack || (o.zone == Zone::Graveyard && o.zcc == m.marked) => {
                    keep.push(m)
                }
                None => {}
                Some(z) if o.zone == Zone::Battlefield && o.zcc == z => keep.push(m),
                Some(_) => {} // it left (its trigger fired in `grpd_paragon_died` if it died)
            }
        }
        self.grpd.paragon = keep;
    }

    /// `id` was just put into a graveyard from the battlefield: if Serra Paragon's permission put it
    /// there, its granted trigger fires for its last controller (CR 603.10a).
    pub(super) fn grpd_paragon_died(&mut self, id: ObjId, controller: PlayerId) {
        let zcc = self.obj(id).zcc;
        let Some(i) = self.grpd.paragon.iter().position(|m| {
            m.card == id
                && match m.on_battlefield {
                    Some(z) => z + 1 == zcc,
                    // Entered and died before state-based actions noted it: a land's or a spell's
                    // battlefield zcc is one or two past the graveyard's.
                    None => zcc == m.marked + 2 || zcc == m.marked + 3,
                }
        }) else {
            return;
        };
        let m = self.grpd.paragon.remove(i);
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(m.trigger as usize),
            extra: Some(id),
            amount: zcc as i32,
            ..Game::casting(m.source, controller)
        });
    }
}

/// Pool-grow round 8 (lane PD; scripts: bolt-cards/src/scripts/pg_grow_r8_pd.rs; tests:
/// bolt-cards/tests/pg_grow_r8_pd.rs).
impl Game {
    /// Gerrard's Hourglass Pendant: "If a player would begin an extra turn, that player skips that
    /// turn instead." (CR 614.10)
    pub(super) fn grpd_skip_extra_turns(&mut self) {
        if self.extra_turns.is_empty() || self.grpd_with(|e| e.players_skip_extra_turns).next().is_none() {
            return;
        }
        self.extra_turns.clear();
    }

    /// Karn, the Great Creator: activated abilities of artifacts an opponent of a Karn's controller
    /// controls can't be activated.
    pub(super) fn grpd_artifact_stopped(&self, id: ObjId) -> bool {
        if !self.types_of(id).artifact {
            return false;
        }
        let c = self.obj(id).controller;
        self.grpd_with(|e| e.opponents_artifact_abilities_stopped)
            .any(|k| self.obj(k).controller != c)
    }

    /// Ninja Pizza: a Food `id`'s controller controls one: it has "{T}, Sacrifice this artifact: Add
    /// one mana of any color."
    pub(super) fn grpd_food_mana(&self, id: ObjId) -> bool {
        if self.obj(id).zone != Zone::Battlefield || !self.has_subtype(id, "Food") {
            return false;
        }
        let c = self.obj(id).controller;
        self.grpd_with(|e| e.foods_tap_any_color)
            .any(|x| self.obj(x).controller == c)
    }

    /// A card left `owner`'s graveyard during their turn (Thran Vigil, fired once per batch).
    pub(super) fn grpd_left_graveyard(&mut self, owner: PlayerId, id: ObjId) {
        let t = self.def_of(id).types;
        if t.artifact || t.creature {
            self.grpd.vigil_pending[owner] = true;
        }
    }

    /// Thran Vigil: "Whenever one or more artifact and/or creature cards leave your graveyard during
    /// your turn".
    pub(super) fn grpd_vigil_fire(&mut self) {
        for p in self.seats() {
            if !std::mem::take(&mut self.grpd.vigil_pending[p]) {
                continue;
            }
            let vigils: Vec<(ObjId, u8)> = self
                .grpd_with(|e| e.artifact_or_creature_cards_leave_graveyard_trigger.is_some())
                .filter(|&x| self.obj(x).controller == p)
                .filter_map(|x| {
                    self.def_of(x)
                        .gr_pd
                        .artifact_or_creature_cards_leave_graveyard_trigger
                        .map(|k| (x, k))
                })
                .collect();
            for (x, k) in vigils {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k as usize),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// A permanent died or entered: Ghoulish Procession (nontoken creatures die, once each turn),
    /// Grinding Station (an artifact enters), and The Tomb of Aclazotz's Vampires.
    pub(super) fn grpd_zone_change(&mut self, id: ObjId, dies: bool) {
        if dies {
            if !self.types_of(id).creature || self.is_token(id) {
                return;
            }
            let procs: Vec<(ObjId, u8)> = self
                .grpd_with(|e| e.nontoken_creatures_die_once_trigger.is_some())
                .filter_map(|x| {
                    self.def_of(x)
                        .gr_pd
                        .nontoken_creatures_die_once_trigger
                        .map(|k| (x, k))
                })
                .collect();
            for (x, k) in procs {
                if self.first_trigger_this_turn(x, k as usize) {
                    let c = self.obj(x).controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k as usize),
                        ..Game::casting(x, c)
                    });
                }
            }
            return;
        }
        if let Some(pos) = self.grpd.tomb_cast.iter().position(|&c| c == id) {
            self.grpd.tomb_cast.remove(pos);
            self.obj_mut(id).extra_subtypes.push("Vampire");
        }
        if self.types_of(id).artifact {
            let stations: Vec<(ObjId, u8)> = self
                .grpd_with(|e| e.artifact_enters_trigger.is_some())
                .filter_map(|x| self.def_of(x).gr_pd.artifact_enters_trigger.map(|k| (x, k)))
                .collect();
            for (x, k) in stations {
                let c = self.obj(x).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k as usize),
                    ..Game::casting(x, c)
                });
            }
        }
    }

    /// The Sensational She-Hulk: creature `id` was dealt `amount` damage.
    pub(super) fn grpd_creature_dealt_damage(&mut self, id: ObjId, amount: i32) {
        if !self.types_of(id).creature {
            return;
        }
        let (c, turn) = (self.obj(id).controller, self.turn);
        let hulks: Vec<(ObjId, u8)> = self
            .grpd_with(|e| e.your_creature_dealt_damage_trigger.is_some())
            .filter(|&x| self.obj(x).controller == c && !self.grpd.hulk_done.contains(&(x, turn)))
            .filter_map(|x| {
                self.def_of(x)
                    .gr_pd
                    .your_creature_dealt_damage_trigger
                    .map(|k| (x, k))
            })
            .collect();
        for (x, k) in hulks {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(k as usize),
                amount,
                ..Game::casting(x, c)
            });
        }
    }

    /// Activated Sleeper: the creature cards in graveyards put there from the battlefield this turn.
    pub(super) fn grpd_sleeper_options(&self) -> Vec<ObjId> {
        let turn = self.turn;
        self.seats()
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| {
                let o = self.obj(c);
                self.def_of(c).types.creature && o.graveyard_turn == turn && o.graveyard_from_battlefield
            })
            .collect()
    }

    pub(super) fn grpd_sleeper_asks(&self, card: ObjId) -> bool {
        self.def_of(card).gr_pd.enter_as_copy_of_died_this_turn
            && self.obj(card).zone == Zone::Battlefield
            && !self.grpd_sleeper_options().is_empty()
    }

    /// A new turn of `active`: Karn's +1 animations of theirs end; old permissions go.
    pub(super) fn grpd_turn_began(&mut self, active: PlayerId) {
        let ended: Vec<(ObjId, u32)> = self
            .grpd
            .karn
            .iter()
            .filter(|e| e.2 == active)
            .map(|e| (e.0, e.1))
            .collect();
        for (c, zcc) in ended {
            if self.obj(c).zcc == zcc {
                self.obj_mut(c).eot_creature = None;
            }
        }
        self.grpd.karn.retain(|e| e.2 != active);
        let turn = self.turn;
        self.grpd.tomb.retain(|e| e.1 == turn);
        self.grpd.tomb_cast.clear();
        self.grpd.hulk_done.clear();
        self.grpd.player_shields.clear();
    }

    /// A spell `card` was cast by `p` (Seedtime remembers blue ones).
    pub(super) fn grpd_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.colors_of(card)[crate::Color::Blue as usize] {
            self.grpd.blue_cast_turn[p] = self.turn;
        }
    }

    /// Ajani's Chosen: its triggers for the enchantment `id` entering carry it in `extra`.
    pub(super) fn grpd_enchantment_entered(&mut self, id: ObjId, before: usize) {
        for i in before..self.triggered.len() {
            if self
                .def_of(self.triggered[i].source)
                .gr_pd
                .entering_enchantment_in_extra
            {
                self.triggered[i].extra = Some(id);
            }
        }
    }

    /// Barrenton Medic's shields on player `q`: the damage left after them.
    pub(super) fn grpd_player_shield(&mut self, q: PlayerId, mut amount: i32) -> i32 {
        if self.grpd.player_shields.is_empty() {
            return amount;
        }
        let turn = self.turn;
        for e in self.grpd.player_shields.iter_mut() {
            if amount > 0 && e.0 == q && e.2 == turn && e.1 > 0 {
                let prevented = e.1.min(amount);
                e.1 -= prevented;
                amount -= prevented;
            }
        }
        self.grpd.player_shields.retain(|e| e.1 > 0 && e.2 == turn);
        amount
    }

    /// Yenna: no other permanent its controller controls has the same name as `x`.
    pub(super) fn grpd_unique_name(&self, x: ObjId) -> bool {
        let c = self.obj(x).controller;
        let name = self.def_of(x).name.clone();
        !self.permanents(c).any(|y| y != x && self.def_of(y).name == name)
    }

    fn grpd_tomb_open(&self, p: PlayerId) -> bool {
        let turn = self.turn;
        self.grpd.tomb.iter().any(|e| e.0 == p && e.1 == turn)
    }

    /// The Tomb of Aclazotz: the creature spells in `p`'s graveyard they could cast now.
    pub(super) fn grpd_tomb_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.grpd_tomb_open(p) {
            return;
        }
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let flash_all = self.permanents(p).any(|x| self.def_of(x).grants_flash);
        for &c in &self.players[p].graveyard {
            let d = self.def_of(c);
            if !d.types.creature || d.types.land {
                continue;
            }
            if !(sorcery_timing || flash_all || d.keywords.has(Keywords::FLASH)) {
                continue;
            }
            if self.mode_affordable(p, c, CastMode::default()) {
                v.push(Action::CastFromGraveyardAs(c, TOMB_CAST));
            }
        }
    }

    /// The Tomb of Aclazotz's permission is used for `c`.
    pub(super) fn grpd_tomb_use(&mut self, p: PlayerId, c: ObjId) {
        if let Some(pos) = self.grpd.tomb.iter().position(|e| e.0 == p) {
            self.grpd.tomb.remove(pos);
        }
        self.grpd.tomb_cast.push(c);
    }

    fn grpd_pit_source(&self, p: PlayerId) -> bool {
        self.grpd_with(|e| e.top_spells_sacrificing_nonland)
            .any(|x| self.obj(x).controller == p)
    }

    fn grpd_pit_victim(&self, p: PlayerId, x: ObjId) -> bool {
        let o = self.obj(x);
        o.zone == Zone::Battlefield
            && o.controller == p
            && !self.types_of(x).land
            && !self.cant_be_sacrificed(x)
    }

    /// Whether `CastWith(c, x)` by `p` is Into the Pit's cast: `c` the top card of their library (a
    /// spell with no additional cost of its own), `x` the nonland permanent to sacrifice.
    pub(super) fn grpd_pit_casts(&self, p: PlayerId, c: ObjId, x: ObjId) -> bool {
        let d = self.def_of(c);
        self.obj(c).zone == Zone::Library
            && self.players[p].library.last() == Some(&c)
            && !d.types.land
            && d.extra_cost.is_none()
            && self.grpd_pit_victim(p, x)
            && self.grpd_pit_source(p)
    }

    /// Into the Pit: the top card of `p`'s library, cast by sacrificing each nonland permanent they
    /// could sacrifice (one action each).
    pub(super) fn grpd_pit_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.grpd_pit_source(p) || self.cant_cast_now(p) {
            return;
        }
        let Some(&c) = self.players[p].library.last() else {
            return;
        };
        let d = self.def_of(c);
        if d.types.land || d.extra_cost.is_some() {
            return;
        }
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let flash_all = self.permanents(p).any(|x| self.def_of(x).grants_flash);
        if !(sorcery_timing || flash_all || d.types.instant || d.keywords.has(Keywords::FLASH)) {
            return;
        }
        let castable = d.types.is_permanent() || d.spell.is_some() || !d.modes.is_empty();
        if !castable {
            return;
        }
        if let Some(ability) = &d.spell {
            if !self.trigger_can_target(&Game::casting(c, p), ability) {
                return;
            }
        }
        if !self.mode_affordable(p, c, CastMode::default()) {
            return;
        }
        let victims: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.grpd_pit_victim(p, x))
            .collect();
        for x in victims {
            if !v.contains(&Action::CastWith(c, x)) {
                v.push(Action::CastWith(c, x));
            }
        }
    }

    /// Into the Pit's additional cost: sacrifice `x`.
    pub(super) fn grpd_pay_pit(&mut self, p: PlayerId, x: ObjId) {
        self.move_to(x, Zone::Graveyard);
        self.sacrificed(x, p);
    }

    /// The object or player in `slot`, if still legal.
    pub(super) fn grpd_slot_target(item: &StackItem, legal: &[bool], slot: u8) -> Option<Target> {
        if !legal.get(slot as usize).copied().unwrap_or(false) {
            return None;
        }
        match item.targets.get(slot as usize) {
            Some(&Chosen::Player(q)) => Some(Target::Player(q)),
            Some(&Chosen::Object(o, _)) => Some(Target::Object(o)),
            None => None,
        }
    }

    pub(super) fn grpd_pump(&mut self, c: ObjId, power: i32, toughness: i32) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power,
            toughness,
            keywords: Keywords::NONE,
            dies: None,
        });
    }

    /// The round 8 effects (see [`GrowPdEffect`]).
    pub(super) fn grpd_effect8(&mut self, item: &StackItem, legal: &[bool], e: GrowPdEffect) {
        let p = item.controller;
        let src = item.source;
        let turn = self.turn;
        let start = || GrPdAsk {
            source: Some(src),
            controller: p,
            ..GrPdAsk::default()
        };
        match e {
            GrowPdEffect::MayAttachEnteredAuraToCreated => {
                let (Some(aura), Some(&token)) = (item.extra, self.last_created.last()) else {
                    return;
                };
                let ok = self.obj(aura).zone == Zone::Battlefield
                    && self.def_of(aura).aura
                    && self.obj(token).zone == Zone::Battlefield
                    && self.types_of(token).creature;
                if ok {
                    let mut a = start();
                    a.cards = vec![aura, token];
                    self.grpd.ask = Some(a);
                    self.grpd_ask(p, LpPbWhy::GrPdAttachAura);
                }
            }
            GrowPdEffect::PreventNextToAnyTarget { slot, n } => {
                match Game::grpd_slot_target(item, legal, slot) {
                    Some(Target::Player(q)) => {
                        self.grpd.player_shields.retain(|e| e.2 == turn);
                        self.grpd.player_shields.push((q, n, turn));
                    }
                    Some(Target::Object(c)) if self.obj(c).zone == Zone::Battlefield => {
                        let zcc = self.obj(c).zcc;
                        self.damage_shields_on.push((c, zcc, n, turn));
                    }
                    _ => {}
                }
            }
            GrowPdEffect::PumpSelfBySacrificedPower => {
                if let (Some(v), true) = (item.extra, self.obj(src).zone == Zone::Battlefield) {
                    let x = self.obj(v).last_power.max(0);
                    self.grpd_pump(src, x, 0);
                }
            }
            GrowPdEffect::OpponentsCreaturesGet(pw, t) => {
                let theirs: Vec<ObjId> = self
                    .opponents(p)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .flat_map(|q| self.creatures(q).collect::<Vec<_>>())
                    .collect();
                for c in theirs {
                    self.grpd_pump(c, pw, t);
                }
            }
            GrowPdEffect::KeepOneDestroyRest => {
                if self.battlefield.iter().any(|&x| self.types_of(x).creature) {
                    self.grpd.ask = Some(start());
                    self.grpd_ask(p, LpPbWhy::GrPdDuneblastKeep);
                }
            }
            GrowPdEffect::ReturnPermanentsDiedThisTurnTapped => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let o = self.obj(c);
                        let t = self.def_of(c).types;
                        o.graveyard_turn == turn
                            && o.graveyard_from_battlefield
                            && (t.artifact || t.creature || t.enchantment || t.land)
                    })
                    .collect();
                // They enter tapped (a replacement, CR 614.1c), not tapped after they enter.
                self.grpd.enter_tapped = cards.clone();
                for c in cards {
                    self.move_to(c, Zone::Battlefield);
                }
                self.grpd.enter_tapped.clear();
            }
            GrowPdEffect::DamageAmountToTarget(slot) => {
                if self.grpd.hulk_done.contains(&(src, turn)) {
                    return; // "Do this only once each turn."
                }
                if let Some(t) = Game::grpd_slot_target(item, legal, slot) {
                    self.grpd.hulk_done.push((src, turn));
                    self.deal_damage(src, t, item.amount);
                }
            }
            GrowPdEffect::ArtifactBecomesCreatureMv(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield && !self.types_of(c).creature {
                        let mv = self.def_of(c).cost.mana_value() as i32;
                        self.obj_mut(c).eot_creature = Some((u32::MAX, mv, mv, "", Keywords::NONE));
                        let zcc = self.obj(c).zcc;
                        self.grpd.karn.push((c, zcc, p));
                    }
                }
            }
            GrowPdEffect::ExiledArtifactToHand => {
                let cards: Vec<ObjId> = self
                    .exile
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let o = self.obj(c);
                        o.owner == p && !o.face_down && self.def_of(c).types.artifact
                    })
                    .collect();
                if !cards.is_empty() {
                    let mut a = start();
                    a.cards = cards;
                    self.grpd.ask = Some(a);
                    self.grpd_ask(p, LpPbWhy::GrPdKarnExiled);
                }
            }
            GrowPdEffect::ReanimateLoseManaValue(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        let mv = self.def_of(c).cost.mana_value() as i32;
                        self.run_effect(item, legal, Effect::Reanimate(slot));
                        self.lose_life(p, mv);
                    }
                }
            }
            GrowPdEffect::ExperienceCounter => {
                self.grpd.experience[p] = self.grpd.experience[p].saturating_add(1);
            }
            GrowPdEffect::ReanimateIfExperienceElseHand(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        if self.def_of(c).cost.mana_value() <= self.grpd.experience[p] {
                            self.run_effect(item, legal, Effect::Reanimate(slot));
                        } else {
                            self.move_to(c, Zone::Hand);
                        }
                    }
                }
            }
            GrowPdEffect::DrawLosePerYourArtifact(slot) => {
                if let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) {
                    let x = self.permanents(p).filter(|&a| self.types_of(a).artifact).count() as u32;
                    if x > 0 {
                        self.lose_life(q, x as i32);
                        self.draws_with_dredge(vec![(q, x)], false);
                    }
                }
            }
            GrowPdEffect::SearchArtifactOneMoreThanSacrificed => {
                if let Some(v) = item.extra {
                    let mv = self.def_of(v).cost.mana_value() + 1;
                    let what = SearchFor::GrPdArtifactMvExactly(mv);
                    let to = SearchTo::Battlefield { tapped: false };
                    self.ask(p, Decision::Search { what, to, left: 1 });
                }
            }
            GrowPdEffect::ExtraTurnIfOpponentCastBlue => {
                let blue = self.opponents(p).any(|q| self.grpd.blue_cast_turn[q] == turn);
                if blue {
                    self.extra_turns.push(p);
                }
            }
            GrowPdEffect::TombCreatureFromGraveyardThisTurn => {
                self.grpd.tomb.retain(|e| e.1 == turn);
                self.grpd.tomb.push((p, turn));
            }
            GrowPdEffect::UntapCounterIfArtifactCreature(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.run_effect(item, legal, Effect::UntapTarget(slot));
                        let t = self.types_of(c);
                        if t.artifact && t.creature {
                            self.add_counters(c, 1);
                        }
                    }
                }
            }
            GrowPdEffect::ThreeCountersRobot(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.add_counters(c, 3);
                        if !self.types_of(c).creature {
                            self.obj_mut(c).eot_creature = Some((u32::MAX, 0, 0, "Robot", Keywords::NONE));
                        }
                    }
                }
            }
            GrowPdEffect::TragicSlip(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield {
                        let n = if self.creature_died_this_turn { -13 } else { -1 }; // morbid
                        self.grpd_pump(c, n, n);
                    }
                }
            }
            GrowPdEffect::MaySacrificeCreatureSearchOneMore => {
                if self.creatures(p).any(|x| !self.cant_be_sacrificed(x)) {
                    self.grpd.ask = Some(start());
                    self.grpd_ask(p, LpPbWhy::GrPdVivienSacrifice);
                }
            }
            GrowPdEffect::MillFiveCreaturesToHand => {
                let milled = self.mill(p, 5);
                let cards: Vec<ObjId> = milled
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.creature)
                    .collect();
                if !cards.is_empty() {
                    let mut a = start();
                    a.cards = cards;
                    self.grpd.ask = Some(a);
                    self.grpd_ask(p, LpPbWhy::GrPdVivienMilled);
                }
            }
            GrowPdEffect::YennaCopy(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                let host = self.obj(c).attached_to;
                let aura = self.def_of(c).aura;
                for _ in 0..self.token_doubling(p) {
                    if let Some(id) = self.token_copy_of(p, c) {
                        self.obj_mut(id).not_legendary = true;
                        if let (true, Some(h)) = (aura, host) {
                            self.obj_mut(id).attached_to = Some(h);
                        }
                    }
                }
                if aura {
                    self.run_effect(item, legal, Effect::UntapSelf);
                    self.run_effect(item, legal, Effect::Scry { n: 2 });
                }
            }
            GrowPdEffect::EachPlayerSacrificesCreatureTogether => {
                self.grpd.each_sacrificed.clear(); // an earlier spell's
                let mut a = start();
                a.left = self
                    .grpd_from(self.active)
                    .into_iter()
                    .filter(|&q| !self.has_left(q))
                    .collect();
                self.grpd.ask = Some(a);
                self.grpd_next_each_sacrifice();
            }
            GrowPdEffect::VastlandsFrom(k) => self.vastlands_from(k as usize),
            GrowPdEffect::TargetPlayersDraw(n) => {
                let targeted = |q: &PlayerId| {
                    let mut slots = item.targets.iter().zip(legal);
                    slots.any(|(&c, &ok)| ok && c == Chosen::Player(*q))
                };
                let draws = self.apnap().filter(targeted).map(|q| (q, n as u32)).collect();
                self.draws_with_dredge(draws, false);
            }
            e12 => self.grpd_effect12(item, legal, e12), // round 12 (game/gr_pd12.rs)
        }
    }

    /// Innocent Blood: the next player in turn order chooses (a choice only with two or more
    /// creatures); after the last, every chosen creature is sacrificed together (CR 701.21a).
    pub(super) fn grpd_next_each_sacrifice(&mut self) {
        loop {
            let Some(g) = self.grpd.ask.as_mut() else { return };
            if g.left.is_empty() {
                let there = g.cards.iter().map(|&x| (x, &self.objects[x.0 as usize]));
                let there = there.filter(|e| e.1.zone == Zone::Battlefield);
                self.grpd.each_sacrificed = there.map(|(x, o)| (x, o.controller)).collect();
                let chosen = std::mem::take(&mut g.cards);
                self.grpd.ask = None;
                let owners: Vec<(ObjId, PlayerId)> = chosen
                    .into_iter()
                    .filter(|&x| self.obj(x).zone == Zone::Battlefield)
                    .map(|x| (x, self.obj(x).controller))
                    .collect();
                for &(x, _) in &owners {
                    self.move_to(x, Zone::Graveyard);
                }
                for (x, q) in owners {
                    self.sacrificed(x, q);
                }
                return;
            }
            let q = g.left.remove(0);
            let mine: Vec<ObjId> = self
                .creatures(q)
                .filter(|&x| !self.cant_be_sacrificed(x))
                .collect();
            match mine.len() {
                0 => continue,
                1 => {
                    if let Some(g) = self.grpd.ask.as_mut() {
                        g.cards.push(mine[0]); // no choice to make
                    }
                }
                _ => return self.grpd_ask(q, LpPbWhy::GrPdEachSacrifice),
            }
        }
    }

    pub(super) fn grpd_legal8(&self, player: PlayerId, why: LpPbWhy) -> Vec<Action> {
        let cards = self.grpd.ask.as_ref().map_or(Vec::new(), |a| a.cards.clone());
        let mut v: Vec<Action> = match why {
            LpPbWhy::GrPdAttachAura => return vec![Action::Yes, Action::No],
            LpPbWhy::GrPdEachSacrifice => {
                return self
                    .creatures(player)
                    .filter(|&x| !self.cant_be_sacrificed(x))
                    .map(Action::Pick)
                    .collect()
            }
            LpPbWhy::GrPdDuneblastKeep => self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.types_of(x).creature)
                .map(Action::Pick)
                .collect(),
            LpPbWhy::GrPdKarnExiled => cards
                .into_iter()
                .filter(|&c| self.obj(c).zone == Zone::Exile)
                .map(Action::Pick)
                .collect(),
            LpPbWhy::GrPdVivienSacrifice => self
                .creatures(player)
                .filter(|&x| !self.cant_be_sacrificed(x))
                .map(Action::Pick)
                .collect(),
            LpPbWhy::GrPdVivienMilled => cards
                .into_iter()
                .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                .map(Action::Pick)
                .collect(),
            _ => Vec::new(),
        };
        v.push(Action::No);
        v
    }

    pub(super) fn grpd_answer8(&mut self, player: PlayerId, why: LpPbWhy, a: Action) {
        match why {
            LpPbWhy::GrPdAttachAura => {
                let Some(g) = self.grpd.ask.take() else { return };
                if let (Action::Yes, [aura, token]) = (a, g.cards.as_slice()) {
                    let (aura, token) = (*aura, *token);
                    if self.obj(aura).zone == Zone::Battlefield && self.obj(token).zone == Zone::Battlefield {
                        let zcc = self.obj(token).zcc;
                        self.obj_mut(aura).attached_to = Some((token, zcc));
                    }
                }
            }
            LpPbWhy::GrPdDuneblastKeep => {
                self.grpd.ask = None;
                let keep = match a {
                    Action::Pick(c) => Some(c),
                    _ => None,
                };
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && Some(x) != keep)
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            LpPbWhy::GrPdEachSacrifice => {
                if let (Action::Pick(x), Some(g)) = (a, self.grpd.ask.as_mut()) {
                    g.cards.push(x);
                }
                self.grpd_next_each_sacrifice();
            }
            LpPbWhy::GrPdKarnExiled => {
                self.grpd.ask = None;
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
            }
            LpPbWhy::GrPdVivienSacrifice => {
                self.grpd.ask = None;
                if let Action::Pick(x) = a {
                    let mv = self.def_of(x).cost.mana_value() + 1;
                    self.sacrifice_chosen(player, &[x]);
                    let what = SearchFor::CreatureMvExactly(mv);
                    let to = SearchTo::Battlefield { tapped: false };
                    self.ask(player, Decision::Search { what, to, left: 1 });
                }
            }
            LpPbWhy::GrPdVivienMilled => {
                let Action::Pick(c) = a else {
                    self.grpd.ask = None;
                    return;
                };
                self.move_to(c, Zone::Hand);
                let left = self
                    .grpd
                    .ask
                    .as_ref()
                    .is_some_and(|g| g.cards.iter().any(|&x| self.obj(x).zone == Zone::Graveyard));
                if left {
                    self.grpd_ask(player, LpPbWhy::GrPdVivienMilled);
                } else {
                    self.grpd.ask = None;
                }
            }
            _ => {}
        }
    }
}
