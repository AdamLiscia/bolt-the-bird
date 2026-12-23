//! Push 4 core piece "trig3": triggers on damage to players, attacks and players losing
//! ([`W4cTrig3When`]), what they do ([`W4cTrig3Effect`]), and static abilities ([`W4cTrig3Ext`]): Szadek's
//! replacement of combat damage, convoke for legendary creature spells, Survivors that can't fight, and
//! "Exile two cards from your graveyard" in a cost.
//!
//! Gate: [`W4cTrig3State::on`], set only when a card with a piece of this module exists in the game.
//! Every hook is behind it, so other games play exactly as before.
//!
//! The damage triggers are recorded at the end of `Game::deal_damage`, so prevented and redirected
//! damage is right. The item of a trigger about a creature has it in `extra`, with its zone-change count
//! in `division`, as for `DmgTrig` (game/w4c_dmgtrig.rs).

use super::*;

/// This piece's triggers ([`When::LaneW4cTrig3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrig3When {
    /// "Whenever [this] deals damage to a player", you too, combat or not. `about`: that player;
    /// `amount`: the damage.
    ThisDealsToPlayer,
    /// "When a source an opponent controls deals damage to you", once for each source.
    OpponentsSourceDealsToYou,
    /// "Whenever this creature deals combat damage to a creature": `extra` is that creature.
    ThisHitsCreature,
    /// "Whenever a player attacks enchanted player with one or more creatures." `about`: the attacking
    /// player. A creature attacking a planeswalker or battle doesn't attack the player (CR 506.2).
    EnchantedPlayerAttacked,
    /// "Whenever you attack with one or more [subtype]s": `amount` is how many attack.
    YouAttackWith(&'static str),
    /// "Whenever your commander attacks", once for each; it's yours if you own it (CR 903.3).
    YourCommanderAttacks,
    /// "Whenever a player loses the game", once for each player, in a game that goes on.
    PlayerLoses,
}

/// This piece's effects ([`Effect::LaneW4cTrig3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrig3Effect {
    /// "Destroy that creature at end of combat": the creature the trigger is about.
    DestroyThatAtEndOfCombat,
    /// "Put a bounty counter on [slot]. For as long as that creature has a bounty counter on it, it has
    /// 'When this creature dies, each opponent draws a card and gains 2 life.'" Each time this resolves
    /// gives the ability once more.
    BountyCounter(u8),
    /// "Each opponent draws a card and gains `n` life", opponents of the ability's controller.
    EachOpponentDrawsAndGains(i32),
    /// "Each player loses `n` life. Put a +1/+1 counter on this creature for each 1 life lost this
    /// way."
    EachPlayerLosesToGrow(i32),
    /// "Gain control of all [subtype]s."
    GainControlOfAll(&'static str),
    /// "That attacking player may tap or untap [slot], a target of their choice": they choose the
    /// target as the trigger goes on the stack and answer `Decision::May` as it resolves.
    AttackerMayTapOrUntap(u8),
    /// "Return target artifact, creature, or enchantment card from your graveyard to your hand." Other
    /// cards aren't legal targets of an ability with this.
    ReturnArtifactCreatureEnchantment(u8),
}

/// This piece's static abilities on a card (`CardDef::zones.w4c_trig3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTrig3Ext {
    /// "If [this] would deal combat damage to a player, instead put that many +1/+1 counters on it and
    /// that player mills that many cards." (Szadek)
    pub combat_damage_mills: bool,
    /// "Legendary creature spells you cast have convoke." (We Ride at Dawn)
    pub legendary_creatures_convoke: bool,
    /// "[Subtype]s your opponents control can't block, and they can't attack you or planeswalkers you
    /// control." (Varchild)
    pub opponents_cant_fight_with: Option<&'static str>,
    /// Its ability with `Activated::forage` costs "Exile two cards from your graveyard" instead, the
    /// player naming both. Needs `lp_hz.forage_named` and `lp_pd.forage_cards_only` too. (Varina)
    pub exile_two_cards: bool,
}

/// A creature to destroy at end of combat (CR 603.7).
#[derive(Clone, Copy, Debug)]
pub struct Doomed {
    pub source: ObjId,
    pub source_zcc: u32,
    pub controller: PlayerId,
    pub creature: ObjId,
    pub zcc: u32,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTrig3State {
    /// A card with a piece of this module has been in this game (any zone, either face).
    pub on: bool,
    pub doomed: Vec<Doomed>,
    /// Who has the ability that goes with a bounty counter: the creature (id, zcc), once for each time
    /// it was given. It ends with the last bounty counter; the counters are `Object::w4cdr_counters`.
    pub bounties: Vec<(ObjId, u32)>,
    /// The permanent a player is being asked whether to tap or untap.
    pub asked: Option<ObjId>,
}

/// The numbers of the triggers no definition lists: the bounty's and the end of combat's.
const BOUNTY_TRIGGER: usize = 1 << 27;
const DOOM_TRIGGER: usize = 1 << 28;
/// Both, for `w4c_dmgtrig2::unlisted`: triggers that stay when their source is its own card again.
pub(super) const UNLISTED: [usize; 2] = [BOUNTY_TRIGGER, DOOM_TRIGGER];

/// Bounty counters, a kind of `Game::counter_kinds_on`: the number and the place (`w4cdr_counters[1]`) are
/// lane dietrig's (`W4CDR_BOUNTY`, Bounty Board). A bounty counter is a bounty counter (CR 122.1).
pub(super) const BOUNTY: u8 = 16;

static DESTROY: Effect = Effect::Destroy(0);

fn uses_piece(d: &crate::card::CardDef) -> bool {
    let ours = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cTrig3(_)));
    d.zones.w4c_trig3 != W4cTrig3Ext::default()
        || d.triggers
            .iter()
            .any(|t| matches!(t.when, When::LaneW4cTrig3(_)) || ours(&t.ability))
        || d.activated.iter().any(|a| ours(&a.ability))
        || d.spell.as_ref().is_some_and(ours)
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`).
    pub(super) fn w4c_trig3_note_def(&mut self, def: usize) {
        if !self.w4c_trig3.on {
            let d = &self.defs[def];
            self.w4c_trig3.on = uses_piece(d) || d.back.as_deref().is_some_and(uses_piece);
        }
        if !self.w4c_dmgmod.on {
            // It asks who controlled a source that has left: dmgmod remembers that (game/w4c_dmgmod.rs).
            let asks = |d: &crate::card::CardDef| {
                let when = When::LaneW4cTrig3(W4cTrig3When::OpponentsSourceDealsToYou);
                d.triggers.iter().any(|t| t.when == when)
            };
            let d = &self.defs[def];
            self.w4c_dmgmod.on = asks(d) || d.back.as_deref().is_some_and(asks);
        }
    }

    fn w4c_trig3_ext(&self, id: ObjId) -> W4cTrig3Ext {
        if self.lost_abilities(id) {
            W4cTrig3Ext::default()
        } else {
            self.def_of(id).zones.w4c_trig3
        }
    }

    // ---------------------------------------------------------------- triggers

    /// The triggers of `x` that `when` accepts, with its result.
    fn w4c_trig3_of<T>(&self, x: ObjId, when: impl Fn(W4cTrig3When) -> Option<T>) -> Vec<(usize, T)> {
        if self.lost_abilities(x) {
            return Vec::new();
        }
        let triggers = self.def_of(x).triggers.iter().enumerate();
        triggers
            .filter_map(|(n, tr)| match tr.when {
                When::LaneW4cTrig3(w) => when(w).map(|t| (n, t)),
                _ => None,
            })
            .collect()
    }

    /// Trigger `n` of `x` triggers, with what `item` says about it.
    fn w4c_trig3_fire(&mut self, x: ObjId, n: usize, item: StackItem) {
        let zcc = self.obj(x).zcc;
        // A copy may be its own card again before the trigger goes on the stack (`push_item`).
        if self.obj(x).printed_def.is_some() {
            let ability = self.def_of(x).triggers[n].ability.clone();
            self.trigger_snapshots.retain(|e| !(e.0 == x && e.2 == n));
            self.trigger_snapshots.push((x, zcc, n, ability));
        }
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            source_zcc: Some(zcc),
            ..item
        });
    }

    /// `source` has dealt `amount` damage to `target`, after everything that changes it.
    pub(super) fn w4c_trig3_dealt(&mut self, source: ObjId, target: Target, amount: i32) {
        if amount <= 0 {
            return;
        }
        // The resolving ability whose source this is, if that source has left since.
        let by_old = (self.resolving.as_ref()).filter(|r| {
            r.item.source == source
                && !matches!(r.item.kind, StackKind::Spell | StackKind::SpellCopy)
                && !self.still_same_source(&r.item)
        });
        let left = by_old.is_some() || self.w4c_dmgtrig.by_old_object;
        // Its last controller (CR 608.2h); if that isn't known, its ability's.
        let o = self.obj(source);
        let known = o.zone != Zone::Battlefield
            && self
                .w4c_dmgmod
                .last
                .iter()
                .any(|e| (e.id, e.zcc) == (source, o.zcc));
        let controller = match by_old {
            Some(r) if !known => r.item.controller,
            _ => self.w4c_dmgtrig_source(source).controller,
        };
        if self.obj(source).zone == Zone::Battlefield && !left {
            let hit = match target {
                Target::Player(_) => Some(W4cTrig3When::ThisDealsToPlayer),
                Target::Object(c) => Some(W4cTrig3When::ThisHitsCreature)
                    .filter(|_| self.in_combat_damage && self.types_of(c).creature),
            };
            for (n, ()) in self.w4c_trig3_of(source, |w| (Some(w) == hit).then_some(())) {
                let mut item = Game::casting(source, controller);
                item.amount = amount;
                match target {
                    Target::Player(q) => item.about = Some(q),
                    Target::Object(c) => {
                        item.extra = Some(c);
                        item.division = self.obj(c).zcc.to_le_bytes().to_vec();
                    }
                }
                self.w4c_trig3_fire(source, n, item);
            }
        }
        if let Target::Player(q) = target {
            if controller == q {
                return;
            }
            let ours = |w: W4cTrig3When| (w == W4cTrig3When::OpponentsSourceDealsToYou).then_some(());
            for x in self.permanents(q).collect::<Vec<_>>() {
                for (n, ()) in self.w4c_trig3_of(x, ours) {
                    let item = StackItem {
                        about: Some(controller),
                        amount,
                        ..Game::casting(x, q)
                    };
                    self.w4c_trig3_fire(x, n, item);
                }
            }
        }
    }

    /// The active player has declared attackers.
    pub(super) fn w4c_trig3_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        if attackers.is_empty() {
            return;
        }
        let a = self.active;
        let attacked: Vec<PlayerId> = attackers
            .iter()
            .filter_map(|&c| self.lpo_attacked_player(c))
            .collect();
        for x in self.battlefield.clone() {
            let controller = self.obj(x).controller;
            // How many times each triggers, and its amount.
            let fired = self.w4c_trig3_of(x, |w| {
                let count = |f: &dyn Fn(ObjId) -> bool| attackers.iter().filter(|&&c| f(c)).count();
                let (times, amount) = match w {
                    W4cTrig3When::EnchantedPlayerAttacked => {
                        let cursed = self.obj(x).enchanted_player;
                        (usize::from(cursed.is_some_and(|q| attacked.contains(&q))), 0)
                    }
                    W4cTrig3When::YouAttackWith(sub) if controller == a => {
                        let n = count(&|c| self.has_subtype(c, sub));
                        (n.min(1), n as i32)
                    }
                    W4cTrig3When::YourCommanderAttacks => {
                        let yours = |c: ObjId| self.is_commander(c) && self.obj(c).owner == controller;
                        (count(&yours), 0)
                    }
                    _ => (0, 0),
                };
                (times > 0).then_some((times, amount))
            });
            for (n, (times, amount)) in fired {
                for _ in 0..times {
                    let item = StackItem {
                        about: Some(a),
                        amount,
                        ..Game::casting(x, controller)
                    };
                    self.w4c_trig3_fire(x, n, item);
                }
            }
        }
    }

    /// Players have lost and left a game that goes on.
    pub(super) fn w4c_trig3_players_left(&mut self, who: &[PlayerId]) {
        let ours = |w: W4cTrig3When| (w == W4cTrig3When::PlayerLoses).then_some(());
        for x in self.battlefield.clone() {
            let controller = self.obj(x).controller;
            for (n, ()) in self.w4c_trig3_of(x, ours) {
                for &q in who {
                    let item = StackItem {
                        about: Some(q),
                        ..Game::casting(x, controller)
                    };
                    self.w4c_trig3_fire(x, n, item);
                }
            }
        }
    }

    /// `id` is about to leave the battlefield for `to`: the ability a bounty counter gave it.
    pub(super) fn w4c_trig3_leaving(&mut self, id: ObjId, to: Zone) {
        let zcc = self.obj(id).zcc;
        let bounties = &mut self.w4c_trig3.bounties;
        let before = bounties.len();
        bounties.retain(|&b| b != (id, zcc));
        let times = before - bounties.len();
        // For as long as it has a bounty counter on it.
        let times = if self.obj(id).w4cdr_counters[1] > 0 {
            times
        } else {
            0
        };
        if times == 0 || to != Zone::Graveyard || !self.types_of(id).creature || self.lost_abilities(id) {
            return;
        }
        let e = Effect::LaneW4cTrig3(W4cTrig3Effect::EachOpponentDrawsAndGains(2));
        let controller = self.obj(id).controller;
        self.w4c_trig3_unlisted(BOUNTY_TRIGGER, e, times, Game::casting(id, controller), zcc);
    }

    /// A bounty counter is about to be put on `id`: if it has none now, what an earlier one gave it is
    /// over.
    pub(super) fn w4c_trig3_new_bounty(&mut self, id: ObjId) {
        if self.obj(id).w4cdr_counters[1] == 0 {
            self.w4c_trig3.bounties.retain(|b| b.0 != id);
        }
    }

    /// The end of combat step begins: the creatures Ohran Viper damaged. No trigger for a player who has
    /// left the game (CR 800.4d).
    pub(super) fn w4c_trig3_end_of_combat(&mut self) {
        for d in std::mem::take(&mut self.w4c_trig3.doomed) {
            if self.has_left(d.controller) {
                continue;
            }
            let e = Effect::LaneW4cDmgtrig(w4c_dmgtrig::W4cDmgtrigEffect::WithThatPermanent(&DESTROY));
            let item = StackItem {
                extra: Some(d.creature),
                division: d.zcc.to_le_bytes().to_vec(),
                ..Game::casting(d.source, d.controller)
            };
            self.w4c_trig3_unlisted(DOOM_TRIGGER, e, 1, item, d.source_zcc);
        }
    }

    /// A trigger no definition lists, `times` times: `e`, as trigger `n` of the item's source when that
    /// had zone-change count `zcc`.
    fn w4c_trig3_unlisted(&mut self, n: usize, e: Effect, times: usize, item: StackItem, zcc: u32) {
        let source = item.source;
        self.trigger_snapshots
            .retain(|e| !(e.0 == source && e.1 == zcc && e.2 == n));
        self.trigger_snapshots
            .push((source, zcc, n, Ability::new(vec![], vec![e])));
        for _ in 0..times {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(zcc),
                ..item.clone()
            });
        }
    }

    /// Who chooses the targets of the trigger `item`, `who` otherwise: the attacking player for Curse of
    /// Inertia. Its controller still controls it, so what's legal is checked against them.
    pub(super) fn w4c_trig3_target_chooser(&self, item: &StackItem, who: PlayerId) -> PlayerId {
        let theirs = |e: &Effect| matches!(e, Effect::LaneW4cTrig3(W4cTrig3Effect::AttackerMayTapOrUntap(_)));
        match item.about {
            Some(q) if !self.has_left(q) && self.ability_of(item).effects.iter().any(theirs) => q,
            _ => who,
        }
    }

    /// Whether `x` can be a target of `item`, as far as this piece knows.
    pub(super) fn w4c_trig3_slot_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let picky = |e: &Effect| {
            matches!(
                e,
                Effect::LaneW4cTrig3(W4cTrig3Effect::ReturnArtifactCreatureEnchantment(_))
            )
        };
        let t = self.types_of(x);
        t.artifact || t.creature || t.enchantment || !self.ability_of(item).effects.iter().any(picky)
    }

    // ---------------------------------------------------------------- static abilities

    /// Whether `amount` damage by `source` to a player is replaced by milling (Szadek, CR 614.1a). The
    /// damaged player orders this and the other effects (CR 616.1). As in the rest of
    /// `Game::deal_damage` that's fixed, not asked: the order that costs them the least. Whatever prevents
    /// damage comes first; nothing that would raise it applies, as no damage is dealt after this.
    pub(super) fn w4c_trig3_mills(&self, source: ObjId, amount: i32) -> bool {
        amount > 0
            && self.in_combat_damage
            && self.obj(source).zone == Zone::Battlefield
            && self.w4c_trig3_ext(source).combat_damage_mills
    }

    /// The counters and the milling instead of the `amount` damage that wasn't prevented.
    pub(super) fn w4c_trig3_mill_instead(&mut self, source: ObjId, q: PlayerId, amount: i32) {
        if amount > 0 {
            self.add_counters(source, amount);
            self.mill(q, amount as usize);
        }
    }

    /// Whether the spell `c` has convoke because of a permanent of `p`, who casts it.
    pub(super) fn w4c_trig3_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        let t = &self.def_of(c).types;
        t.legendary
            && t.creature
            && self
                .permanents(p)
                .any(|x| self.w4c_trig3_ext(x).legendary_creatures_convoke)
    }

    /// Whether `x`'s holder forbids `c` to fight: `c` is another player's, and of that subtype.
    fn w4c_trig3_holds(&self, x: ObjId, c: ObjId) -> bool {
        let sub = self.w4c_trig3_ext(x).opponents_cant_fight_with;
        self.obj(x).controller != self.obj(c).controller && sub.is_some_and(|s| self.has_subtype(c, s))
    }

    pub(super) fn w4c_trig3_cant_block(&self, blocker: ObjId) -> bool {
        (self.battlefield.iter()).any(|&x| self.w4c_trig3_holds(x, blocker))
    }

    /// Whether `attacker` can't attack `q` or a planeswalker `q` controls.
    pub(super) fn w4c_trig3_cant_attack(&self, attacker: ObjId, q: PlayerId) -> bool {
        self.permanents(q).any(|x| self.w4c_trig3_holds(x, attacker))
    }

    /// Whether the cost of `id`'s ability is two graveyard cards, not a forage's three.
    pub(super) fn w4c_trig3_exiles_two(&self, id: ObjId) -> bool {
        self.def_of(id).zones.w4c_trig3.exile_two_cards
    }

    /// The `Action::ActivateWith`s for that ability, the first card named: each graveyard card, if
    /// there are two.
    pub(super) fn w4c_trig3_exile_actions(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        let cards = self.forage_cards(p, id);
        if cards.len() < 2 {
            return Vec::new();
        }
        cards
            .into_iter()
            .map(|c| Action::ActivateWith(id, n, c))
            .collect()
    }

    // ---------------------------------------------------------------- effects

    pub(super) fn w4c_trig3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTrig3Effect) {
        let me = item.controller;
        match e {
            W4cTrig3Effect::DestroyThatAtEndOfCombat => {
                let zcc = <[u8; 4]>::try_from(item.division.as_slice());
                if let (Some(creature), Ok(zcc)) = (item.extra, zcc) {
                    self.w4c_trig3.doomed.push(Doomed {
                        source: item.source,
                        source_zcc: item.source_zcc.unwrap_or(self.obj(item.source).zcc),
                        controller: me,
                        creature,
                        zcc: u32::from_le_bytes(zcc),
                    });
                }
            }
            W4cTrig3Effect::BountyCounter(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w3ch_put(me, c, BOUNTY, 1);
                    if self.obj(c).w4cdr_counters[1] > 0 {
                        let zcc = self.obj(c).zcc;
                        self.w4c_trig3.bounties.push((c, zcc));
                    }
                }
            }
            W4cTrig3Effect::EachOpponentDrawsAndGains(n) => {
                let all: Vec<PlayerId> = self.opponents(me).collect();
                for &q in &all {
                    self.draw(q);
                }
                for q in all {
                    self.gain_life(q, n);
                }
            }
            W4cTrig3Effect::EachPlayerLosesToGrow(n) => {
                let mut lost = 0;
                for q in self.seats().collect::<Vec<_>>() {
                    let before = self.players[q].life;
                    self.lose_life(q, n);
                    lost += (before - self.players[q].life).max(0);
                }
                let src = item.source;
                if lost > 0 && self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.add_counters(src, lost);
                }
            }
            W4cTrig3Effect::GainControlOfAll(sub) => {
                let all: Vec<ObjId> = (self.battlefield.iter().copied())
                    .filter(|&x| self.has_subtype(x, sub))
                    .collect();
                for x in all {
                    self.lppd_give_control(x, me); // out of combat too (CR 506.4)
                }
            }
            W4cTrig3Effect::ReturnArtifactCreatureEnchantment(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cTrig3Effect::AttackerMayTapOrUntap(slot) => {
                if let (Some(x), Some(q)) = (Game::slot_object(item, legal, slot), item.about) {
                    if !self.has_left(q) {
                        self.w4c_trig3.asked = Some(x);
                        self.ask(q, Decision::May);
                    }
                }
            }
        }
    }

    /// The attacking player's answer: true if `d` was this piece's question (the caller then goes on
    /// resolving). A tapped permanent is untapped and an untapped one tapped; the other would do
    /// nothing.
    pub(super) fn w4c_trig3_decide(&mut self, d: &Decision, a: Action) -> bool {
        if !matches!(d, Decision::May) {
            return false;
        }
        let Some(x) = self.w4c_trig3.asked.take() else {
            return false;
        };
        if a == Action::Yes && self.obj(x).zone == Zone::Battlefield {
            if self.obj(x).tapped {
                self.untap_by_effect(x);
            } else {
                self.become_tapped(x);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;
    use crate::Color;

    const PLAINS: usize = 0;
    const BEAR: usize = 1; // 2/2
    const SURVIVOR: usize = 2; // 1/1
    const VARCHILD: usize = 3;
    const DAWN: usize = 4;
    const LEGEND: usize = 5; // a legendary creature, {1}{W}
    const RELIC: usize = 6; // legendary, no creature, {1}{W}

    fn defs() -> Arc<Vec<CardDef>> {
        let none = Keywords::NONE;
        let creature = |name| CardDef::creature(name, "{1}{W}", 2, 2, none);
        let mut survivor = CardDef::creature("Survivor", "", 1, 1, none);
        survivor.subtypes = vec!["Survivor".into()];
        let mut varchild = creature("Varchild");
        varchild.zones.w4c_trig3.opponents_cant_fight_with = Some("Survivor");
        let mut dawn = creature("Dawn");
        dawn.types.creature = false;
        dawn.types.enchantment = true;
        dawn.zones.w4c_trig3.legendary_creatures_convoke = true;
        let mut legend = creature("Legend");
        legend.types.legendary = true;
        let mut relic = creature("Relic");
        relic.types.creature = false;
        relic.types.artifact = true;
        relic.types.legendary = true;
        Arc::new(vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, none),
            survivor,
            varchild,
            dawn,
            legend,
            relic,
        ])
    }

    /// Four seats at 40 life, with nothing on the battlefield.
    fn four() -> Game {
        let deck = vec![PLAINS; 99];
        let decks: Vec<&[usize]> = (0..4).map(|_| deck.as_slice()).collect();
        let cmd = [BEAR];
        let cmds: Vec<&[usize]> = (0..4).map(|_| cmd.as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [true; MAX_SEATS],
        };
        Game::new_commander_seats(defs(), &decks, &cmds, options, 7, 0)
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        let id = g.add_card(p, def, Zone::Battlefield);
        g.obj_mut(id).since_turn = 0;
        id
    }

    #[test]
    fn survivors_of_other_players_cant_block_or_attack_the_holder() {
        let mut g = four();
        g.turn = 3;
        let (mine, theirs) = (put(&mut g, 0, SURVIVOR), put(&mut g, 1, SURVIVOR));
        let (bear, attacker) = (put(&mut g, 1, BEAR), put(&mut g, 2, BEAR));
        assert!(!g.w4c_trig3.on && g.can_block(theirs, attacker));
        let varchild = put(&mut g, 0, VARCHILD);
        assert!(g.w4c_trig3.on);
        assert!(!g.can_block(theirs, attacker), "whoever attacks whom");
        assert!(g.can_block(bear, attacker) && g.can_block(mine, attacker));
        let can =
            |g: &Game, q: PlayerId, c: ObjId| g.as_defender(q, |g| g.attack_candidates(1).any(|x| x == c));
        assert!(!can(&g, 0, theirs) && can(&g, 0, bear));
        assert!(can(&g, 2, theirs), "the others can be attacked");
        g.move_to(varchild, Zone::Graveyard);
        assert!(can(&g, 0, theirs) && g.can_block(theirs, attacker));
    }

    #[test]
    fn gaining_control_of_all_of_a_subtype_leaves_the_rest() {
        let mut g = four();
        let varchild = put(&mut g, 2, VARCHILD);
        let all: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, SURVIVOR)).collect();
        let bear = put(&mut g, 1, BEAR);
        let item = Game::casting(varchild, 2);
        let zcc = g.obj(all[0]).zcc;
        g.control_until_eot.push((all[0], zcc, 3));
        g.w4c_trig3_effect(&item, &[], W4cTrig3Effect::GainControlOfAll("Survivor"));
        assert!(all.iter().all(|&x| g.obj(x).controller == 2));
        assert!(
            g.control_until_eot.is_empty(),
            "an older effect that ends doesn't undo it"
        );
        assert_eq!(g.obj(bear).controller, 1);
    }

    #[test]
    fn only_your_legendary_creature_spells_convoke() {
        let mut g = four();
        let cards: Vec<ObjId> = [LEGEND, RELIC, BEAR]
            .into_iter()
            .map(|d| g.add_card(0, d, Zone::Hand))
            .collect();
        let theirs = g.add_card(1, LEGEND, Zone::Hand);
        put(&mut g, 0, DAWN);
        let has: Vec<bool> = cards.iter().map(|&c| g.w4c_trig3_convoke(0, c)).collect();
        assert_eq!(has, [true, false, false]);
        assert!(!g.w4c_trig3_convoke(1, theirs));
        // Two creatures pay {1}{W}: one of them is white.
        put(&mut g, 0, BEAR);
        put(&mut g, 0, BEAR);
        let sources = |g: &Game, c| g.convoke_sources(0, None, PayFor::Spell(c)).len();
        assert_eq!((sources(&g, cards[0]), sources(&g, cards[2])), (2, 0));
    }

    #[test]
    fn a_bounty_pays_only_when_the_creature_dies() {
        for (to, fires) in [(Zone::Graveyard, 2), (Zone::Exile, 0), (Zone::Hand, 0)] {
            let mut g = four();
            put(&mut g, 0, VARCHILD); // the gate
            let bear = put(&mut g, 1, BEAR);
            let item = StackItem {
                targets: vec![Chosen::Object(bear, g.obj(bear).zcc)],
                ..Game::casting(bear, 0)
            };
            for _ in 0..2 {
                g.w4c_trig3_effect(&item, &[true], W4cTrig3Effect::BountyCounter(0));
            }
            g.move_to(bear, to);
            let fired: Vec<PlayerId> = g.triggered.iter().map(|t| t.controller).collect();
            assert_eq!(fired, vec![1; fires], "{to:?}");
            assert!(g.w4c_trig3.bounties.is_empty());
        }
    }

    #[test]
    fn a_bounty_counter_is_a_counter() {
        let mut g = four();
        put(&mut g, 0, VARCHILD); // the gate
        let bear = put(&mut g, 1, BEAR);
        let item = StackItem {
            targets: vec![Chosen::Object(bear, g.obj(bear).zcc)],
            ..Game::casting(bear, 0)
        };
        let bounty = W4cTrig3Effect::BountyCounter(0);
        g.w4c_trig3_effect(&item, &[true], bounty);
        assert_eq!(g.w3ch_counters(bear), [(BOUNTY, 1)]);
        assert!(g.has_counter(bear) && g.proliferable(bear));
        // Another counter, but no second ability.
        g.proliferate_one(2, bear);
        assert_eq!(g.w3ch_counters(bear), [(BOUNTY, 2)]);
        // One off: it still has one. The last one off: the ability is over, also once there's a new one.
        assert_eq!(g.w3ch_remove(bear, BOUNTY, 1), 1);
        let mut dies = g.clone();
        dies.move_to(bear, Zone::Graveyard);
        assert_eq!(dies.triggered.len(), 1);
        assert_eq!(dies.obj(bear).w4cdr_counters, [0; 2]);
        assert!(g.remove_counter_kind(bear, BOUNTY));
        g.w4c_trig3_effect(&item, &[true], bounty);
        g.move_to(bear, Zone::Graveyard);
        assert_eq!(g.triggered.len(), 1);
    }
}
