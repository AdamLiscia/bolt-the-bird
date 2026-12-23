//! Push 4 core, lane monarch: rules that watch who the monarch is (CR 726).
//!
//! - Conditions ([`W4cMonarchIf`], `Condition::LaneW4cMonarch`): "if there is no monarch", "if you're the
//!   monarch", "if an opponent is the monarch", "if you were the monarch as the turn began".
//! - Triggers ([`W4cMonarchWhen`], `When::LaneW4cMonarch`): becoming the monarch, attacking the monarch, a
//!   legendary creature entering.
//! - Effects ([`W4cMonarchEffect`]): "target player becomes the monarch", "exile it until an opponent
//!   becomes the monarch".
//! - Static text ([`W4cMonarchExt`]): Queen Mother Ramonda's attack restriction, Archon of Coronation's
//!   damage without life loss, Crown of Gondor's equip cost.
//!
//! Becoming the monarch is noticed by comparing the monarch with the last one seen, so it doesn't
//! matter which effect or rule made the change: before each effect of a resolution, before a player
//! would get priority (after state-based actions), and as a player leaves. A player who is the monarch
//! already doesn't become it (ruling on Custodi Lich, 2016-08-23). Each time is counted, so that "until
//! an opponent becomes the monarch" can end before the exile happens (CR 610.3b).
//!
//! A permanent that enters as a copy is asked about after it entered (`w4c_monarch_entered_as_copy`):
//! what watches it entering sees it as the copy.
//!
//! Known limits, left as they are on purpose:
//! - The monarchy passes at once with combat damage to the monarch, where the rules have a trigger on
//!   the stack (CR 726.2). That's older than this lane, and a change would touch every game with a
//!   monarch.
//! - What comes back as an opponent becomes the monarch does so when that's noticed: after the
//!   state-based actions that follow a resolution's last effect, not right after the event (CR 610.3).
//!
//! Every hook is behind `W4cMonarchState::on`, which only a definition with [`W4cMonarchExt::card`]
//! turns on.

use super::*;

/// The lane's static text on a card. `card` is set by every script of the lane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cMonarchExt {
    /// Turns the lane's hooks on.
    pub card: bool,
    /// "As long as you're the monarch, creatures with power N or less can't attack you." Planeswalkers
    /// you control can still be attacked.
    pub small_cant_attack_monarch: Option<u8>,
    /// "As long as you're the monarch, damage doesn't cause you to lose life." It's still dealt.
    pub damage_costs_monarch_no_life: bool,
    /// "[Equip] costs {N} less to activate if you're the monarch."
    pub equip_less_if_monarch: u8,
}

/// Who the monarch is, for the ability's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMonarchIf {
    NoMonarch,
    YouAre,
    OpponentIs,
    /// "If you were the monarch as the turn began" (Knights of the Black Rose).
    YouWereAsTurnBegan,
}

/// The lane's triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMonarchWhen {
    /// "Whenever you become the monarch".
    YouBecome,
    /// "Whenever an opponent becomes the monarch": about that opponent.
    OpponentBecomes,
    /// "Whenever a creature attacks one of your opponents, if that player is the monarch": anyone's
    /// creature, in a `triggering` first slot; about that player. The effect starts with
    /// [`W4cMonarchEffect::StopUnlessThatPlayerIsMonarch`], the condition's second check (CR 603.4).
    CreatureAttacksOpponentMonarch,
    /// "Whenever equipped creature attacks the monarch": about the monarch, so that a
    /// `lppa_about_controls` filter is "that player controls".
    EquippedAttacksMonarch,
    /// "Whenever a legendary creature you control [with mana value N or greater] enters", this one
    /// included.
    LegendaryCreatureYouControlEnters { min_mana_value: u8 },
}

/// The lane's effects ([`Effect::LaneW4cMonarch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMonarchEffect {
    /// The player in the slot becomes the monarch.
    SlotBecomesMonarch(u8),
    /// "Exile [slot] until an opponent becomes the monarch." An opponent who is the monarch already
    /// doesn't end it, nor does the source leaving (rulings on Palace Jailer, 2021-03-19). If one has
    /// become it since the ability triggered, nothing is exiled (CR 610.3b): the trigger's amount is the
    /// first of the times that count (`W4cMonarchState::times`; 0: not known, so none has).
    ExileUntilOpponentBecomesMonarch(u8),
    /// The rest happens only if the player the trigger is about is the monarch now.
    StopUnlessThatPlayerIsMonarch,
}

/// A card exiled until an opponent of `controller` becomes the monarch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    card: ObjId,
    zcc: u32,
    controller: PlayerId,
}

/// Lane monarch's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cMonarchState {
    /// Some object in the game is one of the lane's cards (never cleared).
    pub on: bool,
    /// The monarch as last seen by `w4c_monarch_changed`.
    seen: Option<PlayerId>,
    /// The monarch as this turn began.
    at_turn_start: Option<PlayerId>,
    held: Vec<Held>,
    /// How many times someone has become the monarch.
    times: i32,
    /// Which of those times was each player's latest; 0: none.
    latest: Seats<i32>,
    /// The next life loss is from damage that doesn't cause it (Archon of Coronation).
    no_life_loss: bool,
}

impl Game {
    /// Turns the lane's hooks on for its cards. Whoever is the monarch by then became it earlier.
    pub(super) fn w4c_monarch_note_def(&mut self, def: usize) {
        if !self.w4c_monarch.on && self.defs[def].mana_ext.w4c_monarch.card {
            self.w4c_monarch.on = true;
            self.w4c_monarch.seen = self.w4c_monarch_seat();
        }
    }

    fn w4c_monarch_seat(&self) -> Option<PlayerId> {
        self.monarch.map(|(q, _)| q)
    }

    pub(super) fn w4c_monarch_holds(&self, c: W4cMonarchIf, you: PlayerId) -> bool {
        let monarch = self.w4c_monarch_seat();
        match c {
            W4cMonarchIf::NoMonarch => monarch.is_none(),
            W4cMonarchIf::YouAre => monarch == Some(you),
            W4cMonarchIf::OpponentIs => monarch.is_some_and(|q| q != you),
            W4cMonarchIf::YouWereAsTurnBegan => self.w4c_monarch.at_turn_start == Some(you),
        }
    }

    pub(super) fn w4c_monarch_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cMonarchEffect) {
        match e {
            W4cMonarchEffect::SlotBecomesMonarch(slot) => {
                let ok = legal.get(slot as usize).copied().unwrap_or(false);
                if let (Some(&Chosen::Player(q)), true) = (item.targets.get(slot as usize), ok) {
                    self.monarch = Some((q, item.source));
                }
            }
            W4cMonarchEffect::ExileUntilOpponentBecomesMonarch(slot) => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let latest = self.w4c_monarch.latest.iter().enumerate();
                let mut theirs = latest.filter(|&(q, _)| q != item.controller);
                if item.amount > 0 && theirs.any(|(_, &n)| n >= item.amount) {
                    return; // it has ended already
                }
                self.move_to(card, Zone::Exile);
                if self.obj(card).zone == Zone::Exile {
                    let (zcc, controller) = (self.obj(card).zcc, item.controller);
                    self.w4c_monarch.held.push(Held {
                        card,
                        zcc,
                        controller,
                    });
                }
            }
            W4cMonarchEffect::StopUnlessThatPlayerIsMonarch => {
                if self.w4c_monarch_seat() != Some(self.that_player(item)) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
        }
    }

    /// Whether the monarch isn't the one last seen.
    pub(super) fn w4c_monarch_due(&self) -> bool {
        !self.is_over() && self.w4c_monarch.seen != self.w4c_monarch_seat()
    }

    /// If another player has become the monarch: the triggers, then what was exiled until then comes
    /// back (it wasn't there to trigger).
    pub(super) fn w4c_monarch_changed(&mut self) {
        if !self.w4c_monarch_due() {
            return;
        }
        let now = self.w4c_monarch_seat();
        self.w4c_monarch.seen = now;
        let Some(q) = now else { return };
        self.w4c_monarch.times += 1;
        self.w4c_monarch.latest[q] = self.w4c_monarch.times;
        for p in self.seats() {
            let when = if p == q {
                W4cMonarchWhen::YouBecome
            } else {
                W4cMonarchWhen::OpponentBecomes
            };
            self.w4c_monarch_fire(p, when, Some(q), None);
        }
        let held = std::mem::take(&mut self.w4c_monarch.held);
        // Opponents of a player who has left are still who they were.
        let (back, stay): (Vec<Held>, Vec<Held>) = held.into_iter().partition(|h| h.controller != q);
        self.w4c_monarch.held = stay;
        for h in back {
            if self.obj(h.card).zone == Zone::Exile && self.obj(h.card).zcc == h.zcc {
                self.move_to(h.card, Zone::Battlefield); // under its owner's control
            }
        }
    }

    /// The triggers of `p`'s permanents that watch `when`.
    fn w4c_monarch_fire(
        &mut self,
        p: PlayerId,
        when: W4cMonarchWhen,
        about: Option<PlayerId>,
        that: Option<ObjId>,
    ) {
        for x in self.permanents(p).collect::<Vec<_>>() {
            self.w4c_monarch_fire_source(x, when, about, that);
        }
    }

    fn w4c_monarch_fire_source(
        &mut self,
        x: ObjId,
        when: W4cMonarchWhen,
        about: Option<PlayerId>,
        that: Option<ObjId>,
    ) {
        let before = self.triggered.len();
        self.fire_source(x, When::LaneW4cMonarch(when));
        for t in &mut self.triggered[before..] {
            t.about = about;
            t.extra = that;
        }
        if let Some(c) = that {
            self.fill_triggering(before, c);
        }
    }

    /// Attackers were just declared (CR 508.1). A creature attacking a planeswalker or battle isn't
    /// attacking a player.
    pub(super) fn w4c_monarch_attackers_declared(&mut self) {
        let (Some(monarch), Some(combat)) = (self.w4c_monarch_seat(), self.combat.clone()) else {
            return;
        };
        for a in combat.attackers {
            if combat.at_planeswalker.iter().any(|&(x, _)| x == a) || self.defending_player(a) != monarch {
                continue;
            }
            for p in self.opponents(monarch) {
                let when = W4cMonarchWhen::CreatureAttacksOpponentMonarch;
                self.w4c_monarch_fire(p, when, Some(monarch), Some(a));
            }
            let on = Some((a, self.obj(a).zcc));
            for x in self.battlefield.clone() {
                if self.obj(x).attached_to == on {
                    let when = W4cMonarchWhen::EquippedAttacksMonarch;
                    self.w4c_monarch_fire_source(x, when, Some(monarch), Some(a));
                }
            }
        }
    }

    /// Palace Jailer: its waiting trigger remembers which times of becoming the monarch come after it.
    fn w4c_monarch_exile_triggered(&mut self, id: ObjId) {
        // A change that hasn't been noticed yet came before.
        let next = self.w4c_monarch.times + 1 + i32::from(self.w4c_monarch_due());
        let exiles = |e: &Effect| {
            matches!(
                e,
                Effect::LaneW4cMonarch(W4cMonarchEffect::ExileUntilOpponentBecomesMonarch(_))
            )
        };
        let triggers = &self.def_of(id).triggers;
        let ours: Vec<bool> = triggers
            .iter()
            .map(|t| t.ability.effects.iter().any(exiles))
            .collect();
        for t in &mut self.triggered {
            if let (true, 0, StackKind::Trigger(n)) = (t.source == id, t.amount, &t.kind) {
                if ours.get(*n).copied().unwrap_or(false) {
                    t.amount = next;
                }
            }
        }
    }

    /// `id`, on the battlefield already, has just been given the copiable values it entered with: what
    /// watches for a legendary creature entering looks again, at the copy. The copy's own "when this
    /// enters" triggers are waiting by now.
    pub(super) fn w4c_monarch_entered_as_copy(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let waiting = std::mem::take(&mut self.triggered);
        let about_it = |g: &Game, t: &StackItem| {
            let StackKind::Trigger(n) = &t.kind else {
                return false;
            };
            let when = g.def_of(t.source).triggers.get(*n).map(|x| x.when);
            t.extra == Some(id)
                && matches!(
                    when,
                    Some(When::LaneW4cMonarch(
                        W4cMonarchWhen::LegendaryCreatureYouControlEnters { .. }
                    ))
                )
        };
        self.triggered = waiting.into_iter().filter(|t| !about_it(self, t)).collect();
        let before = self.triggered.len();
        self.w4c_monarch_entered(id);
        self.suppress_zone_triggers(before, id, Zone::Hand, Zone::Battlefield);
        self.entering_triggers_again(before, id);
    }

    /// `id` entered the battlefield.
    pub(super) fn w4c_monarch_entered(&mut self, id: ObjId) {
        self.w4c_monarch_exile_triggered(id);
        let types = self.types_of(id);
        if !(types.creature && types.legendary) {
            return;
        }
        let mana_value = self.def_of(id).cost.mana_value();
        for x in self.permanents(self.obj(id).controller).collect::<Vec<_>>() {
            let mut whens: Vec<W4cMonarchWhen> = Vec::new();
            for t in &self.def_of(x).triggers {
                match t.when {
                    When::LaneW4cMonarch(
                        w @ W4cMonarchWhen::LegendaryCreatureYouControlEnters { min_mana_value },
                    ) if mana_value >= u32::from(min_mana_value) && !whens.contains(&w) => whens.push(w),
                    _ => {}
                }
            }
            for w in whens {
                self.w4c_monarch_fire_source(x, w, None, Some(id));
            }
        }
    }

    /// A turn begins.
    pub(super) fn w4c_monarch_turn_began(&mut self) {
        self.w4c_monarch.at_turn_start = self.w4c_monarch_seat();
    }

    /// Queen Mother Ramonda: whether `attacker` can't attack the player `q` (CR 508.1c).
    pub(super) fn w4c_monarch_cant_attack(&self, attacker: ObjId, q: PlayerId) -> bool {
        self.w4c_monarch_seat() == Some(q)
            && self.permanents(q).any(|x| {
                let most = self.def_of(x).mana_ext.w4c_monarch.small_cant_attack_monarch;
                most.is_some_and(|n| self.power(attacker) <= i32::from(n)) && !self.lost_abilities(x)
            })
    }

    /// Takes the attacks on players that can't be made out of `v`, the declarations on offer to `p`. If
    /// no creature that attacks if able still has an attack without a cost, `p` may be done (CR
    /// 508.1d).
    pub(super) fn w4c_monarch_attacks(&self, p: PlayerId, v: &mut Vec<Action>) {
        let before = v.len();
        v.retain(|a| match *a {
            Action::Attack(c) => !self.w4c_monarch_cant_attack(c, self.defender()),
            Action::AttackPlayer(c, q) => !self.w4c_monarch_cant_attack(c, q),
            _ => true,
        });
        if v.len() == before || v.contains(&Action::FinishAttacks) {
            return;
        }
        let forced = self.must_attack_turn[p] == self.turn && self.turn > 0;
        let must =
            |c: ObjId| self.def_of(c).must_attack || forced || self.is_goaded(c) || self.mpmb_must_attack(c);
        let free = |q: PlayerId, walker: bool| {
            self.as_defender(q, |g| {
                g.attack_tax(q, walker) == 0 && g.lptax_attack_pips(p, walker) == 0
            })
        };
        let required = v.iter().any(|a| match *a {
            Action::Attack(c) => must(c) && free(self.defender(), false),
            Action::AttackPlayer(c, q) => must(c) && free(q, false),
            Action::AttackPlaneswalker(c, w) => {
                must(c) && (self.types_of(w).battle || free(self.attacked_through(w), true))
            }
            _ => false,
        });
        if !required {
            v.push(Action::FinishAttacks);
        }
    }

    /// Archon of Coronation: `p` was dealt damage, and is about to lose that much life. If it doesn't
    /// cause that, the loss is skipped (`w4c_monarch_no_life_loss`): losing 0 life would be an event.
    pub(super) fn w4c_monarch_damage_to(&mut self, p: PlayerId) {
        self.w4c_monarch.no_life_loss = self.w4c_monarch_spares(p);
    }

    /// Whether damage doesn't cause `p` to lose life.
    fn w4c_monarch_spares(&self, p: PlayerId) -> bool {
        self.w4c_monarch_seat() == Some(p)
            && self.permanents(p).any(|x| {
                self.def_of(x).mana_ext.w4c_monarch.damage_costs_monarch_no_life && !self.lost_abilities(x)
            })
    }

    /// Combat damage from a commander counts though it cost `p` no life (CR 903.10a): the damage step
    /// counts the life lost, none here. `from`: the first event of this damage.
    pub(super) fn w4c_monarch_commander_damage(&mut self, source: ObjId, p: PlayerId, from: usize) {
        if !self.is_commander(source) || self.obj(source).owner == p || !self.w4c_monarch_spares(p) {
            return;
        }
        let dealt: i32 = self.events[from..]
            .iter()
            .map(|e| match *e {
                Event::Damage {
                    source: s,
                    target: Target::Player(q),
                    amount,
                } if s == source && q == p => amount.max(0),
                _ => 0,
            })
            .sum();
        self.commander_damage[p] += dealt;
        for e in &mut self.commander_damage_from {
            if e.0 == source && e.1 == p {
                e.2 += dealt; // entered by the damage step, with the life lost
            }
        }
    }

    /// Whether this life loss is the one `w4c_monarch_damage_to` found not to happen.
    pub(super) fn w4c_monarch_no_life_loss(&mut self) -> bool {
        std::mem::take(&mut self.w4c_monarch.no_life_loss)
    }

    /// Crown of Gondor: how much less `src`'s equip ability costs `p`.
    pub(super) fn w4c_monarch_equip_less(&self, p: PlayerId, src: ObjId) -> u32 {
        let n = self.def_of(src).mana_ext.w4c_monarch.equip_less_if_monarch;
        if n > 0 && self.w4c_monarch_seat() == Some(p) && !self.lost_abilities(src) {
            u32::from(n)
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;
    use crate::effect::{Trigger, Who};
    use crate::Color;

    const PLAINS: usize = 0;
    const BEAR: usize = 1; // 2/2
    const SPEAR: usize = 2; // attached: attacks the monarch, destroy target tapped nonland of theirs
    const LICH: usize = 3; // you become the monarch: gain 1
    const ROSE: usize = 4; // an opponent does, if you were as the turn began: they lose 2, you gain 2
    const QUEEN: usize = 5; // power 2 or less can't attack you
    const BRUTE: usize = 6; // 2/2, attacks each combat if able
    const OLD: usize = 7; // no text of the lane

    fn trigger(d: &mut CardDef, when: W4cMonarchWhen, ability: Ability) {
        d.mana_ext.w4c_monarch.card = true;
        let when = When::LaneW4cMonarch(when);
        d.triggers.push(Trigger { when, ability });
    }

    fn defs() -> Arc<Vec<CardDef>> {
        let none = Keywords::NONE;
        let wall = |name| CardDef::creature(name, "{4}{W}", 0, 40, none);
        let gain = |n| Effect::GainLife { who: Who::You, n };
        let mut spear = wall("Spear");
        let theirs = Filter {
            players: false,
            creatures: false,
            planeswalkers: false,
            nonland_permanents: true,
            tapped_only: true,
            lppa_about_controls: true,
            ..Filter::ANY
        };
        let destroy = Ability::new(vec![theirs], vec![Effect::Destroy(0)]);
        trigger(&mut spear, W4cMonarchWhen::EquippedAttacksMonarch, destroy);
        let mut lich = wall("Lich");
        let one = Ability::new(vec![], vec![gain(1)]);
        trigger(&mut lich, W4cMonarchWhen::YouBecome, one);
        let mut rose = wall("Rose");
        let who = Who::ThatPlayer;
        let mut drain = Ability::new(vec![], vec![Effect::LoseLife { who, n: 2 }, gain(2)]);
        drain.condition = Some(Condition::LaneW4cMonarch(W4cMonarchIf::YouWereAsTurnBegan));
        trigger(&mut rose, W4cMonarchWhen::OpponentBecomes, drain);
        let mut queen = wall("Queen");
        queen.mana_ext.w4c_monarch.card = true;
        queen.mana_ext.w4c_monarch.small_cant_attack_monarch = Some(2);
        let mut brute = CardDef::creature("Brute", "{1}{W}", 2, 2, none);
        brute.must_attack = true;
        Arc::new(vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, none),
            spear,
            lich,
            rose,
            queen,
            brute,
            wall("Old"),
        ])
    }

    /// Four seats at 40 life, nothing on the battlefield, each attacker choosing whom it attacks.
    fn four() -> Game {
        let deck = vec![PLAINS; 99];
        let decks: Vec<&[usize]> = (0..4).map(|_| deck.as_slice()).collect();
        let cmd = [BEAR];
        let cmds: Vec<&[usize]> = (0..4).map(|_| cmd.as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [true; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs(), &decks, &cmds, options, 7, 0);
        g.auto_pass = false;
        g.multi_combat = true;
        g
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn life(g: &Game) -> Vec<i32> {
        (0..g.n_players()).map(|p| g.players[p].life).collect()
    }

    /// Passes, with no attacks or blocks, until `done`.
    fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
        let mut guard = 0;
        while !done(g) {
            guard += 1;
            assert!(guard < 1000, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => g.legal_actions()[0],
            };
            g.apply(a).expect("legal");
        }
    }

    fn to_attacks(g: &mut Game) {
        advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    }

    #[test]
    fn equipped_creature_attacking_the_monarch_is_about_what_they_control() {
        let mut g = four();
        let bear = put(&mut g, 0, BEAR);
        let spear = put(&mut g, 0, SPEAR);
        let zcc = g.obj(bear).zcc;
        g.obj_mut(spear).attached_to = Some((bear, zcc));
        let theirs = put(&mut g, 2, OLD);
        let untapped = put(&mut g, 2, OLD);
        let other = put(&mut g, 1, OLD);
        g.start_turn(3, 0);
        g.obj_mut(theirs).tapped = true;
        g.obj_mut(other).tapped = true;
        g.monarch = Some((2, spear));
        let base = g.clone();
        for (q, triggers) in [(1, false), (2, true)] {
            let mut g = base.clone();
            to_attacks(&mut g);
            g.apply(Action::AttackPlayer(bear, q)).expect("legal");
            g.apply(Action::FinishAttacks).expect("legal");
            assert_eq!(g.pending == Pending::ChooseTarget(0), triggers, "attacking {q}");
            if triggers {
                assert_eq!(g.legal_actions(), [Action::Target(Target::Object(theirs))]);
                g.apply(Action::Target(Target::Object(theirs))).expect("legal");
                advance(&mut g, |g| g.items.is_empty());
                assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
            }
            for x in [untapped, other] {
                assert_eq!(g.obj(x).zone, Zone::Battlefield);
            }
        }
        // Nobody is the monarch.
        let mut g = base;
        g.monarch = None;
        to_attacks(&mut g);
        g.apply(Action::AttackPlayer(bear, 2)).expect("legal");
        g.apply(Action::FinishAttacks).expect("legal");
        assert!(g.items.is_empty() && g.pending != Pending::ChooseTarget(0));
    }

    #[test]
    fn becoming_the_monarch_triggers_once_and_only_for_a_new_monarch() {
        let mut g = four();
        let lich = put(&mut g, 0, LICH);
        put(&mut g, 1, LICH);
        g.start_turn(3, 0);
        advance(&mut g, |g| g.step == Step::Main1);
        let start = life(&g);
        let gained = |g: &Game| -> Vec<i32> { life(g).iter().zip(&start).map(|(a, b)| a - b).collect() };
        let crown = |g: &mut Game, q| {
            g.monarch = Some((q, lich));
            g.apply(Action::PassPriority).expect("legal"); // noticed as the next player gets priority
            advance(g, |g| g.items.is_empty() && g.triggered.is_empty());
        };
        crown(&mut g, 0);
        assert_eq!(gained(&g), [1, 0, 0, 0]);
        crown(&mut g, 0); // the monarch already
        assert_eq!(gained(&g), [1, 0, 0, 0]);
        crown(&mut g, 1);
        crown(&mut g, 2);
        assert_eq!(gained(&g), [1, 1, 0, 0]);
        crown(&mut g, 0);
        assert_eq!(gained(&g), [2, 1, 0, 0]);
    }

    #[test]
    fn losing_the_monarchy_you_had_as_the_turn_began() {
        for (began, to, change) in [
            (Some(0), 2, [2, 0, -2, 0]),
            (Some(1), 2, [0; 4]), // it was someone else's
            (None, 2, [0; 4]),
        ] {
            let mut g = four();
            let rose = put(&mut g, 0, ROSE);
            g.start_turn(3, 0);
            g.monarch = began.map(|q| (q, rose));
            advance(&mut g, |g| (g.turn, g.step) == (4, Step::Main1));
            let start = life(&g);
            g.monarch = Some((to, rose));
            g.apply(Action::PassPriority).expect("legal");
            advance(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
            let got: Vec<i32> = life(&g).iter().zip(&start).map(|(a, b)| a - b).collect();
            assert_eq!(got, change, "{began:?}");
        }
    }

    #[test]
    fn a_creature_that_must_attack_need_not_if_it_cant() {
        let mut g = four();
        let brute = put(&mut g, 0, BRUTE);
        let queen = put(&mut g, 1, QUEEN);
        g.start_turn(3, 0);
        g.monarch = Some((1, queen));
        to_attacks(&mut g);
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::AttackPlayer(brute, 1)));
        assert!(legal.contains(&Action::AttackPlayer(brute, 2)));
        assert!(
            !legal.contains(&Action::FinishAttacks),
            "it can attack someone else"
        );
        // Two players: there's nobody else to attack.
        let mut g = Game::empty(defs(), 1, 0);
        g.auto_pass = false;
        for p in 0..2 {
            for _ in 0..10 {
                g.add_card(p, PLAINS, Zone::Library);
            }
        }
        let brute = put(&mut g, 0, BRUTE);
        let queen = put(&mut g, 1, QUEEN);
        g.start_turn(3, 0);
        let mut free = g.clone();
        to_attacks(&mut free);
        assert_eq!(free.legal_actions(), [Action::Attack(brute)]);
        g.monarch = Some((1, queen));
        to_attacks(&mut g);
        assert_eq!(g.legal_actions(), [Action::FinishAttacks]);
        assert!(g.apply(Action::Attack(brute)).is_err());
    }

    #[test]
    fn only_the_lanes_cards_turn_it_on() {
        for def in 0..defs().len() {
            let mut g = Game::empty(defs(), 1, 0);
            put(&mut g, 0, def);
            assert_eq!(g.w4c_monarch.on, (SPEAR..=QUEEN).contains(&def), "{def}");
        }
    }
}
