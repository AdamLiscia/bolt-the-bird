//! Push 4 core piece "prevent": damage prevention for a turn, a color of your choice, and damage of one
//! source that can't be prevented. It builds on piece dmgmod (game/w4c_dmgmod.rs), which holds the
//! statics; this piece's additions there are the `W4cPrevent*` kinds of `DmgSource` and
//! `DmgRecipient` (Emmara Tandris, Bitter Feud).
//!
//! - [`W4cPreventShield`]: "prevent all [combat] damage that would be dealt this turn by [these] to
//!   [those]". Which objects those are is checked as the damage would be dealt, not as the effect
//!   begins: it changes no characteristics (CR 611.2c). Chant of Vitu-Ghazi's also gives life.
//! - Sources of a color chosen on resolution, and "you gain protection from the color of your choice
//!   until end of turn" (CR 702.16b, c, e: no damage, no targeting, no Auras).
//!
//! Gate: [`W4cPreventState::on`], set only when a card with [`Effect::LaneW4cPrevent`] exists in the
//! game. It turns on dmgmod's gate too: the sources are read as dmgmod reads them (as they last were
//! once they've left, and with the counters they had as a combat damage step's damage began).
//!
//! Order: as in dmgmod, fixed rather than asked. These preventions come after every change that raises
//! the damage and after dmgmod's own preventions, before Gisela's half and the "next N" shields. Two
//! exceptions, as the affected player would choose (CR 616.1): their own Chant of Vitu-Ghazi comes
//! before the preventions that give nothing ([`Game::w4c_prevent_life_first`]), and somebody else's
//! after the shields that give its caster no life.
//!
//! Known limits: between two Chants of other players the older one applies (the affected player would
//! choose who gains the life), and somebody else's Chant comes before the affected player's own
//! Deflecting Palm. Inkshield's tokens and Panther Habit's counters come before their own Chant.

use super::w4c_dmgmod::LastSource;
use super::*;

/// The sources a [`W4cPreventShield`] stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPreventFrom {
    Any,
    Creatures,
    CreaturesWithoutPlusCounter,
}

/// Whom it protects. "Your": of the player whose spell or ability it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPreventTo {
    Anyone,
    YourCreatures,
    /// Permanents you control with this subtype.
    YourSubtype(&'static str),
    /// Piece prevent2: you, not your permanents (Druid's Deliverance).
    You,
}

/// "Prevent all damage that would be dealt this turn by `from` to `to`."
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cPreventShield {
    pub from: W4cPreventFrom,
    pub to: W4cPreventTo,
    pub combat_only: bool,
    /// "You gain life equal to the damage prevented this way."
    pub you_gain_that_much: bool,
}

/// This piece's effects ([`Effect::LaneW4cPrevent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPreventEffect {
    ThisTurn(&'static W4cPreventShield),
    /// "Prevent all damage that sources of the color of your choice would deal this turn."
    ColorOfYourChoiceThisTurn,
    /// "You gain protection from the color of your choice until end of turn."
    YouGainProtectionFromColorOfYourChoice,
    /// The source deals `n` damage to the target in `slot`; if the spell was kicked, `kicked` instead,
    /// and that damage can't be prevented (Urza's Rage).
    DamageUnpreventableIfKicked {
        slot: u8,
        n: u8,
        kicked: u8,
    },
}

/// What `LpPbWhy::W4cPreventColor` asks: `Mode(n)`, n in WUBRG order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPreventAsk {
    /// Damage from sources of which color to prevent this turn.
    DamageByColor,
    /// Which color to gain protection from until end of turn.
    ProtectionFromColor,
}

/// A shield in effect.
#[derive(Clone, Copy, Debug)]
struct Live {
    by: PlayerId,
    turn: u32,
    shield: &'static W4cPreventShield,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cPreventState {
    /// A card with a piece of this module has been in this game (any zone, either face).
    pub on: bool,
    /// "This turn", oldest first.
    shields: Vec<Live>,
    /// (color, turn): damage by sources of that color is prevented.
    colors: Vec<(u8, u32)>,
    /// (player, color, turn): that player has protection from the color.
    protected: Vec<(PlayerId, u8, u32)>,
    /// Life for damage prevented that hasn't been gained yet: all the damage of a combat damage step
    /// or of one effect is dealt at once, so it's one gain (CR 615.5, 615.13).
    owed: Vec<(PlayerId, i32)>,
    /// The damage being dealt can't be prevented.
    pub this_damage_unpreventable: bool,
}

fn uses_piece(d: &crate::card::CardDef) -> bool {
    d.spell
        .iter()
        .chain(&d.kicked_spell)
        .chain(&d.modes)
        .chain(d.triggers.iter().map(|t| &t.ability))
        .chain(d.activated.iter().map(|a| &a.ability))
        .any(|a| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cPrevent(_))))
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gates for a card with
    /// a piece of this module, either face.
    pub(super) fn w4c_prevent_note_def(&mut self, def: usize) {
        if !self.w4c_prevent.on {
            let d = &self.defs[def];
            if uses_piece(d) || d.back.as_deref().is_some_and(uses_piece) {
                self.w4c_prevent.on = true;
                self.w4c_dmgmod.on = true;
            }
        }
    }

    /// Bitter Feud `x`: the other chosen player, if `p` is one of the two chosen as it entered. Two
    /// players: both are chosen, and nothing was asked (as Sower of Discord, game/mp_pc.rs).
    pub(super) fn w4c_prevent_other_chosen(&self, x: ObjId, p: PlayerId) -> Option<PlayerId> {
        if self.n_players() > 2 {
            self.mppc_sower_other(x, p)
        } else {
            Some(self.next_seat(p))
        }
    }

    fn w4c_prevent_shield_applies(&self, l: &Live, s: &LastSource, target: Target) -> bool {
        if l.turn != self.turn || (l.shield.combat_only && !self.in_combat_damage) {
            return false;
        }
        let from = match l.shield.from {
            W4cPreventFrom::Any => true,
            W4cPreventFrom::Creatures => s.creature,
            W4cPreventFrom::CreaturesWithoutPlusCounter => s.creature && !s.plus_counter,
        };
        let yours = match target {
            Target::Object(id) if self.obj(id).zone == Zone::Battlefield => {
                Some(id).filter(|&id| self.obj(id).controller == l.by)
            }
            _ => None,
        };
        from && match l.shield.to {
            W4cPreventTo::Anyone => true,
            W4cPreventTo::YourCreatures => yours.is_some_and(|id| self.types_of(id).creature),
            W4cPreventTo::YourSubtype(sub) => yours.is_some_and(|id| self.has_subtype(id, sub)),
            W4cPreventTo::You => target == Target::Player(l.by),
        }
    }

    /// Whom damage to `target` affects: that player, or the permanent's controller.
    fn w4c_prevent_affected(&self, target: Target) -> PlayerId {
        match target {
            Target::Player(p) => p,
            Target::Object(id) => self.obj(id).controller,
        }
    }

    /// Whether a shield of the affected player's prevents this damage and gives them life for it. It
    /// comes before every prevention that gives them nothing, as they'd choose (CR 616.1), but after the
    /// changes that raise the damage. Inkshield (a token for each 1 damage) stays first.
    pub(super) fn w4c_prevent_life_first(&self, source: ObjId, target: Target) -> bool {
        let p = self.w4c_prevent_affected(target);
        let mut own = self
            .w4c_prevent
            .shields
            .iter()
            .filter(|l| l.by == p && l.shield.you_gain_that_much)
            .peekable();
        if own.peek().is_none() {
            return false;
        }
        let inkshield = self.in_combat_damage
            && matches!(target, Target::Player(_))
            && self
                .combat_shield_tokens
                .iter()
                .any(|e| e.0 == p && e.1 == self.turn);
        let s = self.w4c_prevent_source(source);
        !inkshield && own.any(|l| self.w4c_prevent_shield_applies(l, &s, target))
    }

    /// Whether this piece prevents this damage (all of it). A Chant of Vitu-Ghazi of the affected
    /// player's comes first, as they'd choose (CR 616.1), then a shield that gives nobody life, then the
    /// oldest.
    pub(super) fn w4c_prevent_prevents(
        &mut self,
        source: ObjId,
        target: Target,
        amount: i32,
        unpreventable: bool,
    ) -> bool {
        if unpreventable || amount <= 0 {
            return false;
        }
        let st = &self.w4c_prevent;
        if st.shields.is_empty() && st.colors.is_empty() && st.protected.is_empty() {
            return false;
        }
        let s = self.w4c_prevent_source(source);
        let affected = self.w4c_prevent_affected(target);
        let shields: Vec<Live> = st
            .shields
            .iter()
            .copied()
            .filter(|l| self.w4c_prevent_shield_applies(l, &s, target))
            .collect();
        let own = shields
            .iter()
            .find(|l| l.by == affected && l.shield.you_gain_that_much);
        let colored = st
            .colors
            .iter()
            .any(|&(k, turn)| turn == self.turn && s.colors[k as usize])
            || matches!(target, Target::Player(q) if self.w4c_prevent_protected(q, &s));
        let by = match own {
            Some(l) => Some(l),
            None if colored => None,
            None => match shields
                .iter()
                .find(|l| !l.shield.you_gain_that_much)
                .or(shields.first())
            {
                Some(l) => Some(l),
                None => return false,
            },
        };
        let gains = by.filter(|l| l.shield.you_gain_that_much).map(|l| l.by);
        self.lpns_damage_prevented(target, amount);
        if let Some(p) = gains {
            match self.w4c_prevent.owed.iter_mut().find(|e| e.0 == p) {
                Some(e) => e.1 = e.1.saturating_add(amount),
                None => self.w4c_prevent.owed.push((p, amount)),
            }
            if !self.in_combat_damage && self.resolving.is_none() {
                self.w4c_prevent_gain_owed(); // no combat damage step or effect to wait for
            }
        }
        true
    }

    /// The damage of a combat damage step or of one effect has been dealt: the life for what was
    /// prevented of it. "Damage to each creature and each player" is two effects in a script, the
    /// players' second, but one event: the life waits for both.
    pub(super) fn w4c_prevent_gain_owed(&mut self) {
        let next = self.resolving.as_ref().and_then(|r| r.remaining.front());
        if let Some(Effect::Damage {
            to: Recipient::EachPlayer,
            ..
        }) = next
        {
            return;
        }
        for (p, n) in std::mem::take(&mut self.w4c_prevent.owed) {
            if !self.has_left(p) {
                self.gain_life(p, n);
            }
        }
    }

    /// Whether player `q` has protection from one of `s`'s colors.
    fn w4c_prevent_protected(&self, q: PlayerId, s: &LastSource) -> bool {
        self.w4c_prevent
            .protected
            .iter()
            .any(|&(p, k, turn)| p == q && turn == self.turn && s.colors[k as usize])
    }

    /// Whether `t` can't be a target of `item`: a player with protection from its source's color,
    /// whoever controls it (CR 702.16b). An emblem's ability has the card that made it as its source
    /// here, but an emblem is colorless.
    pub(super) fn w4c_prevent_untargetable(&self, item: &StackItem, t: Target) -> bool {
        let Target::Player(q) = t else {
            return false;
        };
        !self.w4c_prevent.protected.is_empty()
            && !self.w4c_dmgmod_from_emblem(item)
            && self.w4c_prevent_protected(q, &self.w4c_prevent_source(item.source))
    }

    /// As a state-based action (CR 702.16c, 704.5m): an Aura attached to a player with protection from
    /// its color goes to the graveyard.
    pub(super) fn w4c_prevent_auras(&self, dies: &mut Vec<ObjId>) {
        if self.w4c_prevent.protected.is_empty() {
            return;
        }
        for &id in &self.battlefield {
            if let Some(q) = self.obj(id).enchanted_player {
                if self.w4c_prevent_protected(q, &self.w4c_prevent_source(id)) {
                    dies.push(id);
                }
            }
        }
    }

    /// The cleanup step: "this turn" and "until end of turn" end (CR 514.2).
    pub(super) fn w4c_prevent_turn_ends(&mut self) {
        self.w4c_prevent.shields.clear();
        self.w4c_prevent.colors.clear();
        self.w4c_prevent.protected.clear();
    }

    /// The answers to `LpPbWhy::W4cPreventColor`: each color, always.
    pub(super) fn w4c_prevent_colors() -> Vec<Action> {
        (0..5).map(Action::Mode).collect()
    }

    /// `p` chose a color.
    pub(super) fn w4c_prevent_color_chosen(&mut self, p: PlayerId, ask: W4cPreventAsk, a: Action) {
        let Action::Mode(k) = a else {
            return; // never offered
        };
        let (k, turn) = (k % 5, self.turn);
        match ask {
            W4cPreventAsk::DamageByColor => self.w4c_prevent.colors.push((k, turn)),
            W4cPreventAsk::ProtectionFromColor => self.w4c_prevent.protected.push((p, k, turn)),
        }
    }

    pub(super) fn w4c_prevent_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cPreventEffect) {
        self.w4c_prevent.on = true;
        self.w4c_dmgmod.on = true;
        let p = item.controller;
        let ask = |ask| Decision::LpPbAsk {
            source: item.source,
            player: p,
            why: LpPbWhy::W4cPreventColor(ask),
        };
        match e {
            W4cPreventEffect::ThisTurn(shield) => {
                let turn = self.turn;
                self.w4c_prevent.shields.push(Live { by: p, turn, shield });
            }
            W4cPreventEffect::ColorOfYourChoiceThisTurn => {
                self.ask(p, ask(W4cPreventAsk::DamageByColor));
            }
            W4cPreventEffect::YouGainProtectionFromColorOfYourChoice => {
                self.ask(p, ask(W4cPreventAsk::ProtectionFromColor));
            }
            W4cPreventEffect::DamageUnpreventableIfKicked { slot, n, kicked } => {
                let hit = Effect::Damage {
                    amount: n as i32,
                    kicked: Some(kicked as i32),
                    to: Recipient::Target(slot),
                };
                self.w4c_prevent.this_damage_unpreventable = item.kicked;
                self.run_effect(item, legal, hit);
                self.w4c_prevent.this_damage_unpreventable = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource};
    use super::*;
    use crate::card::CardDef;
    use crate::Color;

    const PLAINS: usize = 0;
    const BEAR: usize = 1; // white 2/2
    const RED: usize = 2; // red 2/2
    const GOLD: usize = 3; // black and red 2/2
    const ROCK: usize = 4; // an artifact, no creature, colorless
    const DOG: usize = 5; // 3/6 Dog
    const CHANT: usize = 6; // an instant of this piece: turns the gate on
    const EMMARA: usize = 7; // your creature tokens take no damage
    const FEUD: usize = 8; // two chosen players: double damage to each other
    const LEYLINE: usize = 9; // damage can't be prevented
    const TOKEN: usize = 10; // a 2/2 token
    const STRANDS: usize = 11; // prevent damage by a chosen color

    static CREATURES_LIFE: W4cPreventShield = W4cPreventShield {
        from: W4cPreventFrom::Creatures,
        to: W4cPreventTo::Anyone,
        combat_only: false,
        you_gain_that_much: true,
    };
    static UNCOUNTERED: W4cPreventShield = W4cPreventShield {
        from: W4cPreventFrom::CreaturesWithoutPlusCounter,
        to: W4cPreventTo::Anyone,
        combat_only: true,
        you_gain_that_much: false,
    };
    static DOGS: W4cPreventShield = W4cPreventShield {
        from: W4cPreventFrom::Any,
        to: W4cPreventTo::YourSubtype("Dog"),
        combat_only: true,
        you_gain_that_much: false,
    };
    static YOUR_CREATURES: W4cPreventShield = W4cPreventShield {
        to: W4cPreventTo::YourCreatures,
        ..DOGS
    };
    static EMMARA_MODS: &[DmgMod] = &[DmgMod {
        source: DmgSource::Any,
        to: DmgRecipient::W4cPreventYourCreatureTokens,
        kind: DmgKind::Any,
        change: DmgChange::PreventAll,
    }];
    static FEUD_MODS: &[DmgMod] = &[DmgMod {
        source: DmgSource::W4cPreventOfChosenPlayer,
        to: DmgRecipient::W4cPreventOtherChosenPlayerOrTheirs,
        kind: DmgKind::Any,
        change: DmgChange::Times(2),
    }];

    fn defs() -> Arc<Vec<CardDef>> {
        let none = Keywords::NONE;
        let colored = |name: &'static str, colors: &[usize]| {
            let mut d = CardDef::creature(name, "{1}{R}", 2, 2, none);
            d.colors = [false; 5];
            for &c in colors {
                d.colors[c] = true;
            }
            d
        };
        let noncreature = |name: &'static str| {
            let mut d = CardDef::creature(name, "{4}", 0, 0, none);
            d.types.creature = false;
            d.colors = [false; 5];
            d
        };
        let instant = |name: &'static str, e: W4cPreventEffect| {
            let mut d = noncreature(name);
            d.types.instant = true;
            d.spell = Some(Ability::new(vec![], vec![Effect::LaneW4cPrevent(e)]));
            d
        };
        let mut rock = noncreature("Rock");
        rock.types.artifact = true;
        let mut dog = colored("Dog", &[0]);
        dog.power = 3;
        dog.toughness = 6;
        dog.subtypes = vec!["Dog".to_string()];
        let mut emmara = noncreature("Emmara");
        emmara.types.enchantment = true;
        emmara.zones.w4c_dmgmod.mods = EMMARA_MODS;
        let mut feud = noncreature("Feud");
        feud.types.enchantment = true;
        feud.zones.w4c_dmgmod.mods = FEUD_MODS;
        let mut leyline = noncreature("Leyline");
        leyline.types.enchantment = true;
        leyline.gr_pc.damage_cant_be_prevented = true;
        let mut token = colored("Token", &[0]);
        token.token = true;
        Arc::new(vec![
            CardDef::basic_land("Plains", Color::White),
            colored("Bear", &[0]),
            colored("Red", &[3]),
            colored("Gold", &[2, 3]),
            rock,
            dog,
            instant("Chant", W4cPreventEffect::ThisTurn(&CREATURES_LIFE)),
            emmara,
            feud,
            leyline,
            token,
            instant("Strands", W4cPreventEffect::ColorOfYourChoiceThisTurn),
        ])
    }

    fn board() -> Game {
        let mut g = Game::empty(defs(), 1, 0);
        g.auto_pass = false;
        for p in 0..2 {
            for _ in 0..10 {
                g.add_card(p, DOG, Zone::Library);
            }
        }
        g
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
        g.add_card(p, def, Zone::Battlefield)
    }

    fn effect(g: &mut Game, p: PlayerId, e: W4cPreventEffect) {
        let card = g.add_card(p, CHANT, Zone::Graveyard);
        g.w4c_prevent_effect(&Game::casting(card, p), &[], e);
    }

    /// `n` damage from `source` to player `p`; the life lost.
    fn hit(g: &mut Game, source: ObjId, p: PlayerId, n: i32) -> i32 {
        let before = g.players[p].life;
        g.deal_damage(source, Target::Player(p), n);
        before - g.players[p].life
    }

    /// `n` damage from `source` to creature `id`; the damage newly marked on it.
    fn mark(g: &mut Game, source: ObjId, id: ObjId, n: i32) -> i32 {
        let before = g.obj(id).damage;
        g.deal_damage(source, Target::Object(id), n);
        g.obj(id).damage - before
    }

    /// `f` as a combat damage step's damage.
    fn combat<R>(g: &mut Game, f: impl FnOnce(&mut Game) -> R) -> R {
        if g.w4c_dmgmod.on {
            g.w4c_dmgmod_combat_begins();
        }
        g.in_combat_damage = true;
        let r = f(g);
        g.in_combat_damage = false;
        if g.w4c_prevent.on {
            g.w4c_prevent_gain_owed();
        }
        r
    }

    #[test]
    fn the_effect_stays_small() {
        assert!(std::mem::size_of::<W4cPreventEffect>() <= 16);
        assert!(std::mem::size_of::<W4cPreventAsk>() <= 1);
    }

    #[test]
    fn the_gate_is_a_card_of_this_piece() {
        let mut g = board();
        put(&mut g, 0, BEAR);
        put(&mut g, 0, LEYLINE);
        assert!(!g.w4c_prevent.on && !g.w4c_dmgmod.on);
        g.add_card(1, CHANT, Zone::Library);
        assert!(g.w4c_prevent.on && g.w4c_dmgmod.on, "in any zone");
    }

    #[test]
    fn existing_prevention_is_unchanged_with_the_gate_on() {
        let run = |ours: bool| {
            let mut g = board();
            let bear = put(&mut g, 0, BEAR);
            let dog = put(&mut g, 1, DOG);
            if ours {
                g.add_card(0, CHANT, Zone::Library);
            }
            let (zcc, turn) = (g.obj(dog).zcc, g.turn);
            g.damage_shields_on.push((dog, zcc, 2, turn)); // as Eiganjo Castle
            let a = mark(&mut g, bear, dog, 3);
            let b = mark(&mut g, bear, dog, 1);
            g.combat_damage_prevented_turn = Some(turn); // as Spore Frog
            let c = combat(&mut g, |g| hit(g, bear, 1, 2));
            let d = hit(&mut g, bear, 1, 2);
            g.damage_to_player_prevented_turn[1] = Some(turn); // as Riot Control
            let e = hit(&mut g, bear, 1, 2);
            put(&mut g, 0, LEYLINE);
            (a, b, c, d, e, hit(&mut g, bear, 1, 2), g.players[0].life)
        };
        assert_eq!(run(true), run(false));
        let r = run(false);
        assert_eq!((r.0, r.1, r.2, r.3, r.4, r.5), (1, 1, 0, 2, 0, 2));
    }

    #[test]
    fn creatures_without_a_counter_deal_no_combat_damage() {
        let mut g = board();
        let (bear, rock) = (put(&mut g, 0, BEAR), put(&mut g, 0, ROCK));
        let big = put(&mut g, 1, BEAR);
        g.obj_mut(big).counters = 1;
        effect(&mut g, 0, W4cPreventEffect::ThisTurn(&UNCOUNTERED));
        assert_eq!(combat(&mut g, |g| hit(g, bear, 1, 2)), 0);
        assert_eq!(combat(&mut g, |g| hit(g, big, 0, 3)), 3, "it has a counter");
        assert_eq!(combat(&mut g, |g| hit(g, rock, 1, 2)), 2, "not a creature");
        assert_eq!(hit(&mut g, bear, 1, 2), 2, "not combat damage");
        // Counters are checked as the damage is dealt, all of a step's at once (CR 510.2).
        let dealt = combat(&mut g, |g| {
            g.obj_mut(bear).counters = 1;
            hit(g, bear, 1, 2)
        });
        assert_eq!(dealt, 0, "it had none as the step's damage began");
        assert_eq!(combat(&mut g, |g| hit(g, bear, 1, 2)), 2);
    }

    #[test]
    fn a_group_is_whoever_is_in_it_as_damage_is_dealt_at_four_seats() {
        let mut g = four();
        let source = put(&mut g, 3, RED);
        let (dog, bear) = (put(&mut g, 0, DOG), put(&mut g, 0, BEAR));
        let theirs = put(&mut g, 1, DOG);
        effect(&mut g, 0, W4cPreventEffect::ThisTurn(&DOGS));
        let later = put(&mut g, 0, DOG);
        for (id, n) in [(dog, 0), (later, 0), (bear, 1), (theirs, 1)] {
            assert_eq!(combat(&mut g, |g| mark(g, source, id, 1)), n);
        }
        assert_eq!(mark(&mut g, source, dog, 1), 1, "not combat damage");
        assert_eq!(combat(&mut g, |g| hit(g, source, 0, 1)), 1, "not you");
        g.obj_mut(theirs).controller = 0;
        g.obj_mut(dog).controller = 2;
        assert_eq!(combat(&mut g, |g| mark(g, source, theirs, 1)), 0, "yours now");
        assert_eq!(combat(&mut g, |g| mark(g, source, dog, 1)), 1, "not yours now");

        effect(&mut g, 0, W4cPreventEffect::ThisTurn(&YOUR_CREATURES));
        assert_eq!(combat(&mut g, |g| mark(g, source, bear, 1)), 0);
        assert_eq!(combat(&mut g, |g| mark(g, source, dog, 1)), 1);
        assert_eq!(combat(&mut g, |g| hit(g, source, 0, 1)), 1);
    }

    #[test]
    fn life_for_damage_prevented_goes_to_the_caster_once_a_step() {
        let mut g = four();
        let (a, b, rock) = (put(&mut g, 1, RED), put(&mut g, 2, BEAR), put(&mut g, 1, ROCK));
        let dog = put(&mut g, 3, DOG);
        effect(&mut g, 0, W4cPreventEffect::ThisTurn(&CREATURES_LIFE));
        assert_eq!(g.players[0].life, 40, "nothing prevented yet");
        combat(&mut g, |g| {
            assert_eq!(hit(g, a, 0, 2), 0);
            assert_eq!(hit(g, b, 3, 3), 0);
            assert_eq!(mark(g, b, dog, 4), 0);
            assert_eq!(
                g.players[0].life, 40,
                "all of it at once, after the step's damage"
            );
            assert_eq!(g.w4c_prevent.owed, [(0, 9)]);
        });
        assert_eq!(g.players[0].life, 49);
        assert_eq!(hit(&mut g, a, 2, 5), 0, "noncombat damage too");
        assert_eq!(g.players[0].life, 54);
        assert_eq!(hit(&mut g, rock, 2, 5), 5, "not a creature");
        put(&mut g, 2, LEYLINE);
        assert_eq!(hit(&mut g, a, 2, 5), 5, "can't be prevented");
        assert_eq!(g.players[0].life, 54);
    }

    #[test]
    fn the_affected_players_own_life_shield_applies_first() {
        let mut g = four();
        let a = put(&mut g, 3, RED);
        effect(&mut g, 0, W4cPreventEffect::ThisTurn(&CREATURES_LIFE));
        effect(&mut g, 1, W4cPreventEffect::ThisTurn(&CREATURES_LIFE));
        let life = |g: &Game| [0, 1, 2].map(|p| g.players[p].life);
        hit(&mut g, a, 1, 2);
        assert_eq!(life(&g), [40, 42, 40]);
        hit(&mut g, a, 2, 2);
        assert_eq!(life(&g), [42, 42, 40], "the older one");
    }

    #[test]
    fn a_shield_that_gives_life_comes_before_those_that_dont() {
        for seats in [2, 4] {
            let new = || if seats == 2 { board() } else { four() };
            let last = seats - 1;
            // As Riot Control on the player and Spore Frog, with damage that's doubled too.
            for (by, doubled) in [(0, false), (0, true), (last, false)] {
                let mut g = new();
                let red = put(&mut g, last, RED);
                effect(&mut g, by, W4cPreventEffect::ThisTurn(&CREATURES_LIFE));
                if doubled {
                    let feud = put(&mut g, 0, FEUD);
                    let zcc = g.obj(feud).zcc;
                    g.mppc.sower.push((feud, zcc, 0, last)); // two seats: both are chosen anyway
                }
                let turn = g.turn;
                g.damage_to_player_prevented_turn[0] = Some(turn);
                g.combat_damage_prevented_turn = Some(turn);
                let before = g.players[by].life;
                let gain = match (by, doubled) {
                    (0, true) => 4,
                    (0, false) => 2,
                    _ => 0, // seat 0 doesn't choose the life of somebody else
                };
                assert_eq!(hit(&mut g, red, 0, 2), if by == 0 { -gain } else { 0 });
                assert_eq!(g.players[by].life - before, gain, "{seats} seats, by {by}");
                combat(&mut g, |g| g.deal_damage(red, Target::Player(0), 2));
                assert_eq!(g.players[by].life - before, 2 * gain, "combat damage");
            }
            // Your creatures too: a token of Emmara's controller's.
            let mut g = new();
            put(&mut g, 0, EMMARA);
            let (red, token) = (put(&mut g, last, RED), put(&mut g, 0, TOKEN));
            effect(&mut g, 0, W4cPreventEffect::ThisTurn(&CREATURES_LIFE));
            let before = g.players[0].life;
            assert_eq!(mark(&mut g, red, token, 3), 0);
            assert_eq!(g.players[0].life - before, 3);
        }
    }

    #[test]
    fn somebody_elses_life_shield_comes_after_one_that_gives_nothing() {
        for seats in [2, 4] {
            for older in [true, false] {
                let mut g = if seats == 2 { board() } else { four() };
                let (red, bear) = (put(&mut g, 0, RED), put(&mut g, 1, BEAR));
                let life = W4cPreventEffect::ThisTurn(&CREATURES_LIFE);
                if older {
                    effect(&mut g, 0, life);
                }
                effect(&mut g, 1, W4cPreventEffect::ThisTurn(&YOUR_CREATURES));
                if !older {
                    effect(&mut g, 0, life);
                }
                let before = g.players[0].life;
                assert_eq!(combat(&mut g, |g| mark(g, red, bear, 1)), 0);
                assert_eq!(g.players[0].life, before, "{seats} seats, older: {older}");
                assert_eq!(mark(&mut g, red, bear, 1), 0, "only the Chant's is left");
                assert_eq!(g.players[0].life, before + 1);
            }
        }
    }

    #[test]
    fn unpreventable_damage_leaves_a_chosen_sources_shield() {
        for seats in [2, 4] {
            for n in [0, lp_pd::HALF_DAMAGE_SHIELD] {
                let mut g = if seats == 2 { board() } else { four() };
                let red = put(&mut g, 1, RED);
                let turn = g.turn;
                g.damage_shields.push((0, red, red, n, turn)); // as Deflecting Palm, Dark Sphere
                g.w4c_prevent.this_damage_unpreventable = true;
                assert_eq!(hit(&mut g, red, 0, 4), 4);
                assert!(g.triggered.is_empty() && g.damage_shields.len() == 1);
                g.w4c_prevent.this_damage_unpreventable = false;
                assert_eq!(hit(&mut g, red, 0, 4), if n == 0 { 0 } else { 2 });
                assert!(g.damage_shields.is_empty());
            }
        }
    }

    #[test]
    fn a_creature_that_left_still_was_one() {
        let mut g = board();
        g.add_card(0, CHANT, Zone::Library);
        let red = put(&mut g, 1, RED);
        g.move_to(red, Zone::Graveyard);
        effect(&mut g, 0, W4cPreventEffect::ThisTurn(&CREATURES_LIFE));
        assert_eq!(hit(&mut g, red, 0, 2), 0);
    }

    #[test]
    fn only_that_damage_is_unpreventable() {
        for kicked in [false, true] {
            let mut g = board();
            let turn = g.turn;
            g.damage_to_player_prevented_turn[1] = Some(turn); // as Riot Control
            let card = g.add_card(0, CHANT, Zone::Graveyard);
            let item = StackItem {
                kicked,
                targets: vec![Chosen::Player(1)],
                ..Game::casting(card, 0)
            };
            let before = g.players[1].life;
            let e = W4cPreventEffect::DamageUnpreventableIfKicked {
                slot: 0,
                n: 3,
                kicked: 10,
            };
            g.w4c_prevent_effect(&item, &[true], e);
            assert_eq!(before - g.players[1].life, if kicked { 10 } else { 0 });
            assert_eq!(hit(&mut g, card, 1, 3), 0, "the next damage is prevented again");
        }
    }

    #[test]
    fn a_color_is_chosen_and_its_sources_deal_no_damage() {
        for k in 0..5u8 {
            let mut g = board();
            let strands = g.add_card(0, STRANDS, Zone::Graveyard);
            let sources = [BEAR, RED, GOLD, ROCK].map(|d| put(&mut g, 1, d));
            let mine = put(&mut g, 0, RED);
            g.resolving = Some(Resolving {
                item: Game::casting(strands, 0),
                legal: Vec::new(),
                remaining: VecDeque::from([Effect::LaneW4cPrevent(
                    W4cPreventEffect::ColorOfYourChoiceThisTurn,
                )]),
                acts: true,
            });
            g.continue_resolving();
            assert_eq!(g.pending, Pending::Decide(0));
            assert_eq!(g.legal_actions(), [0, 1, 2, 3, 4].map(Action::Mode));
            g.apply(Action::Mode(k)).expect("a color");
            assert!(g.decision.is_none() && g.resolving.is_none());
            let dealt = sources.map(|s| hit(&mut g, s, 0, 1));
            let has = |c: &[u8]| i32::from(!c.contains(&k));
            assert_eq!(dealt, [has(&[0]), has(&[3]), has(&[2, 3]), 1], "color {k}");
            assert_eq!(hit(&mut g, mine, 1, 1), has(&[3]), "yours too");
            assert_eq!(combat(&mut g, |g| hit(g, mine, 1, 1)), has(&[3]));
            g.w4c_prevent_turn_ends();
            assert_eq!(hit(&mut g, mine, 1, 1), 1);
        }
    }

    #[test]
    fn your_creature_tokens_take_no_damage_at_four_seats() {
        let mut g = four();
        put(&mut g, 0, EMMARA);
        let source = put(&mut g, 2, RED);
        let (token, bear) = (put(&mut g, 0, TOKEN), put(&mut g, 0, BEAR));
        let theirs = put(&mut g, 1, TOKEN);
        assert_eq!(mark(&mut g, source, token, 1), 0);
        assert_eq!(combat(&mut g, |g| mark(g, source, token, 1)), 0);
        assert_eq!(mark(&mut g, source, bear, 1), 1);
        assert_eq!(mark(&mut g, source, theirs, 1), 1);
        assert_eq!(hit(&mut g, source, 0, 1), 1);
        assert!(!g.w4c_prevent.on, "all of it in piece dmgmod");
    }

    #[test]
    fn chosen_players_deal_each_other_double_damage() {
        // Two seats: both players are chosen.
        let mut g = board();
        put(&mut g, 0, FEUD);
        let (mine, theirs) = (put(&mut g, 0, BEAR), put(&mut g, 1, DOG));
        assert_eq!(hit(&mut g, mine, 1, 2), 4);
        assert_eq!(hit(&mut g, theirs, 0, 2), 4);
        assert_eq!(hit(&mut g, mine, 0, 2), 2, "not to oneself");
        assert_eq!(mark(&mut g, mine, theirs, 1), 2);
        // Four seats: the two chosen as it entered.
        let mut g = four();
        let feud = put(&mut g, 0, FEUD);
        let s: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, DOG)).collect();
        assert_eq!(hit(&mut g, s[1], 3, 1), 1, "nobody chosen");
        let zcc = g.obj(feud).zcc;
        g.mppc.sower.push((feud, zcc, 1, 3));
        for (from, &source) in s.iter().enumerate() {
            for to in 0..4 {
                let n = if (from, to) == (1, 3) || (from, to) == (3, 1) {
                    2
                } else {
                    1
                };
                assert_eq!(hit(&mut g, source, to, 1), n, "{from} to {to}");
            }
        }
        assert_eq!(mark(&mut g, s[1], s[3], 1), 2, "their permanents too");
        assert_eq!(mark(&mut g, s[1], s[0], 1), 1);
    }
}
