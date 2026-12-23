//! Lane D, Faerie Tribal (NL 103) and Prosper (NL 2346): the pieces their cards need. Reached only
//! by these cards' scripts (`Effect::LaneLpD`) and the state they set, so no other card's behaviour
//! depends on them.

use super::*;
use crate::effect::LpDEffect;

/// Lane D's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpDState {
    /// Spells cast for their prowl cost, remembered for the permanent each becomes: (card, its zcc
    /// on the battlefield) (Latchkey Faerie: "if its prowl cost was paid").
    pub prowled: Vec<(ObjId, u32)>,
    /// Birgi, God of Storytelling: (red mana added this turn that isn't lost as steps and phases
    /// end, the turn), per player.
    pub birgi_red: Seats<(u32, u32)>,
    /// Theater of Horrors: (the Theater, its zcc, a card exiled with it, the card's zcc in exile).
    pub theater: Vec<(ObjId, u32, ObjId, u32)>,
    /// The first spell each player cast from exile this turn: (turn, card) (Wild-Magic Sorcerer).
    pub first_exile_cast: Seats<(u32, Option<ObjId>)>,
    /// Cards Expensive Taste exiled from an opponent's library: (card, its zcc in exile), so a land
    /// among them is played under the player's control.
    pub taste: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn lpd_effect(&mut self, item: &StackItem, legal: &[bool], e: LpDEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpDEffect::AddManaPerKindCounter(color) => {
                let n = self.obj(src).kind_counters.max(0) as usize;
                self.players[p]
                    .pool
                    .extend(std::iter::repeat_n(ManaSource::of(&[color]), n));
            }
            LpDEffect::GainLifePerArtifactYouControl(per) => {
                let n = self.permanents(p).filter(|&x| self.types_of(x).artifact).count() as i32;
                if n > 0 {
                    self.gain_life(p, per * n);
                }
            }
            LpDEffect::TargetPlayerLifeBecomes(life) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(0)) {
                    // CR 119.5: the player gains or loses the difference.
                    let now = self.players[q].life;
                    if life > now {
                        self.gain_life(q, life - now);
                    } else if life < now {
                        self.lose_life(q, now - life);
                    }
                }
            }
            LpDEffect::SlotSpellControllerCantCastThisTurn(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if let Some(i) = self
                        .items
                        .iter()
                        .find(|i| i.kind == StackKind::Spell && i.source == id)
                    {
                        let q = i.controller;
                        self.no_more_spells_turn[q] = self.turn;
                    }
                }
            }
            LpDEffect::DrawIfProwled => {
                let key = (src, self.obj(src).zcc);
                if self.lp_d.prowled.contains(&key) {
                    self.draw(p);
                }
            }
            LpDEffect::AddRedUntilEndOfTurn => {
                self.players[p].pool.push(ManaSource::of(&[crate::Color::Red]));
                let turn = self.turn;
                let (n, t) = self.lp_d.birgi_red[p];
                self.lp_d.birgi_red[p] = (if t == turn { n + 1 } else { 1 }, turn);
            }
            LpDEffect::ExileTopXToPlayUntilNextTurn => {
                let until = self.lpd_until_next_turn_end(p);
                for _ in 0..item.x {
                    if let Some(&c) = self.players[p].library.last() {
                        self.move_to(c, Zone::Exile);
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.obj_mut(c).playable = Some((p, until));
                    }
                }
            }
            LpDEffect::ExileTopOfTargetOpponentFaceDownPlayable(n) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(0)) {
                    for _ in 0..n {
                        let Some(&c) = self.players[q].library.last() else {
                            break;
                        };
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            let zcc = self.obj(c).zcc;
                            self.face_down_exiled.push((c, zcc));
                            self.w4bugs_exiled_face_down(c, Some(p), None);
                            self.lp_d.taste.push((c, zcc));
                            self.w4fc_allow(&[c], FreeLimit::ANY);
                            self.obj_mut(c).playable = Some((p, u32::MAX));
                        }
                    }
                }
            }
            LpDEffect::DamageEachOpponentAndTheirsMoreIfCastFromExile { amount, from_exile } => {
                let amount = if self.obj(src).from_exile {
                    from_exile
                } else {
                    amount
                };
                let hit = Effect::DamageEachOpponentAndTheirs {
                    amount,
                    player: true,
                    planeswalkers: false,
                };
                self.run_effect(item, legal, hit);
            }
            LpDEffect::OpponentsExileUntilNonlandYouCastFree => {
                for q in self.opponents(p) {
                    while let Some(&c) = self.players[q].library.last() {
                        self.move_to(c, Zone::Exile);
                        if !self.types_of(c).land {
                            self.obj_mut(c).cast_free = true;
                            self.w4fc_allow(&[c], FreeLimit::ANY);
                            self.free_casts.push(c);
                            self.free_caster = p;
                            break;
                        }
                    }
                }
            }
            LpDEffect::ExileHandDrawThatManyPlayUntilNextTurn => {
                let until = self.lpd_until_next_turn_end(p);
                let cards = self.players[p].hand.clone();
                for &c in &cards {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.obj_mut(c).playable = Some((p, until));
                    }
                }
                for _ in 0..cards.len() {
                    self.draw(p);
                }
            }
            LpDEffect::ExileSlotCastableUntilNextTurnAnyColor(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let until = self.lpd_until_next_turn_end(p);
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        let o = self.obj_mut(c);
                        o.playable = Some((p, until));
                        o.playable_cast_only = true;
                        o.any_color_mana = true;
                    }
                }
            }
            LpDEffect::ExileTopToPlayUntilNextTurnFreeIfCastFromGraveyard(n) => {
                let free = self.obj(src).graveyard_origin;
                let until = self.lpd_until_next_turn_end(p);
                for _ in 0..n {
                    if let Some(&c) = self.players[p].library.last() {
                        self.move_to(c, Zone::Exile);
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        let o = self.obj_mut(c);
                        o.playable = Some((p, until));
                        o.cast_free = free;
                    }
                }
            }
            LpDEffect::ExileTopWithSource => {
                if let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let entry = (src, self.obj(src).zcc, c, self.obj(c).zcc);
                        self.lp_d.theater.push(entry);
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                    }
                }
            }
            LpDEffect::StopUnlessFirstSpellCastFromExileThisTurn => {
                let (turn, first) = self.lp_d.first_exile_cast[p];
                let ok = turn == self.turn && first.is_some() && first == item.extra;
                if !ok {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            LpDEffect::ExileTopOfTargetOpponentChooseOnePlayableAnyColor(n) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(0)) {
                    let mut cards = Vec::new();
                    for _ in 0..n {
                        if let Some(&c) = self.players[q].library.last() {
                            self.move_to(c, Zone::Exile);
                            cards.push(c);
                        }
                    }
                    if !cards.is_empty() {
                        self.ask(
                            p,
                            Decision::LookPick {
                                cards,
                                pick: crate::effect::Pick::Any,
                                to: crate::effect::LookTo::PlayFromExileAnyColor,
                                rest: None,
                            },
                        );
                    }
                }
            }
            LpDEffect::DestroyMvXOfPlayersDamagedBySource => {
                let turn = self.turn;
                let zcc = self.obj(src).zcc;
                let hit = self
                    .combat_damaged_player
                    .iter()
                    .any(|&(s, z, t)| s == src && z == zcc && t == turn);
                if hit {
                    let q = self.defender_of(self.obj(src).controller); // the player it hit
                    let x = item.x as u32;
                    let all: Vec<ObjId> = self
                        .permanents(q)
                        .filter(|&c| !self.types_of(c).land && self.def_of(c).cost.mana_value() == x)
                        .collect();
                    for c in all {
                        self.destroy(c);
                    }
                }
            }
        }
    }

    /// Prowl's condition (CR 702.76a): `p` dealt combat damage to a player this turn with a creature
    /// that shared a creature type with `card` (Latchkey Faerie: a Faerie or Rogue).
    pub(super) fn lpd_prowl_ok(&self, p: PlayerId, card: ObjId) -> bool {
        let turn = self.turn;
        let types = &self.def_of(card).subtypes;
        self.combat_damaged_player.iter().any(|&(s, _, t)| {
            t == turn
                && self.obj(s).controller == p
                && types
                    .iter()
                    .any(|ty| self.has_subtype(s, ty) || self.def_of(s).subtypes.iter().any(|x| x == ty))
        })
    }

    /// A spell cast for its prowl cost: remembered for the permanent it becomes.
    pub(super) fn lpd_prowled(&mut self, card: ObjId) {
        let zcc = self.obj(card).zcc + 1;
        self.lp_d.prowled.retain(|e| e.0 != card);
        self.lp_d.prowled.push((card, zcc));
    }

    /// Jubilant Skybonder: the extra generic mana a spell `p` casts pays for its targets, {N} for
    /// each targeted creature with flying an opponent of `p` controls, per Skybonder that opponent
    /// controls.
    pub(super) fn lpd_targeted_tax(&self, p: PlayerId, targets: &[Chosen]) -> u8 {
        let mut tax: u32 = 0;
        for t in targets {
            if let &Chosen::Object(x, _) = t {
                let o = self.obj(x);
                if o.zone != Zone::Battlefield
                    || o.controller == p
                    || !self.types_of(x).creature
                    || !self.keywords(x).has(Keywords::FLYING)
                {
                    continue;
                }
                tax += self
                    .permanents(o.controller)
                    .filter(|&s| !self.lost_abilities(s))
                    .map(|s| self.def_of(s).mana_ext.your_fliers_targeted_tax as u32)
                    .sum::<u32>();
            }
        }
        tax.min(255) as u8
    }

    /// The last turn of "until the end of your next turn" for `p` (CR 611.2c).
    pub(super) fn lpd_until_next_turn_end(&self, p: PlayerId) -> u32 {
        if self.active == p {
            self.turn + 2
        } else {
            self.turn + 1
        }
    }

    /// Birgi's red mana each player keeps as this step ends: as much as is still in their pool,
    /// up to the amount Birgi added this turn (red spent first is taken to be other red).
    pub(super) fn lpd_birgi_keep(&mut self) -> [u32; MAX_SEATS] {
        let red = ManaSource::of(&[crate::Color::Red]);
        let turn = self.turn;
        let mut keep = [0; MAX_SEATS];
        for (q, k) in keep.iter_mut().enumerate() {
            let (n, t) = self.lp_d.birgi_red[q];
            if t == turn && n > 0 {
                let have = self.players[q].pool.iter().filter(|&&m| m == red).count() as u32;
                *k = n.min(have);
                self.lp_d.birgi_red[q] = (*k, t);
            }
        }
        keep
    }

    /// Puts back the red mana Birgi's ability keeps after the pools empty.
    pub(super) fn lpd_birgi_restore(&mut self, keep: [u32; MAX_SEATS]) {
        let red = ManaSource::of(&[crate::Color::Red]);
        for (q, &k) in keep.iter().enumerate() {
            let have = self.players[q].pool.iter().filter(|&&m| m == red).count() as u32;
            for _ in have..k {
                self.players[q].pool.push(red);
            }
        }
    }

    /// Notes a spell `p` casts from exile (Wild-Magic Sorcerer: "the first spell you cast from
    /// exile each turn").
    pub(super) fn lpd_cast_from_exile(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        if self.lp_d.first_exile_cast[p].0 != turn {
            self.lp_d.first_exile_cast[p] = (turn, Some(card));
        }
    }

    /// Theater of Horrors: during `p`'s turn, if an opponent lost life this turn, `p` may play the
    /// card `c` exiled with a Theater `p` controls.
    pub(super) fn lpd_theater_playable(&self, p: PlayerId, c: ObjId) -> bool {
        if self.lp_d.theater.is_empty()
            || self.active != p
            || !self.opponents(p).any(|q| self.life_lost_this_turn[q])
        {
            return false;
        }
        let zcc = self.obj(c).zcc;
        self.lp_d.theater.iter().any(|&(t, tz, x, xz)| {
            x == c
                && xz == zcc
                && self.obj(t).zcc == tz
                && self.obj(t).zone == Zone::Battlefield
                && self.obj(t).controller == p
                && !self.lost_abilities(t)
        })
    }

    /// A land `p` plays from among Expensive Taste's cards enters under `p`'s control (CR 305.1:
    /// the player who plays a land controls it), not its owner's.
    pub(super) fn lpd_land_played_under_you(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        o.owner != p && o.zone == Zone::Exile && self.lp_d.taste.contains(&(c, o.zcc))
    }
}
