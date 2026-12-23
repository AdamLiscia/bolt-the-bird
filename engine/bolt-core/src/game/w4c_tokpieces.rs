//! Push 4 lane "tokpieces": what a few tokens' own abilities, and the cards that make them, need.
//!
//! - `When::W4cTokFirstMainFromGraveyard`: "at the beginning of your first main phase", of a card in
//!   your graveyard (Old One Eye).
//! - [`W4cRally`]: "[some creatures] attack each combat if able", a static ability of a permanent (CR
//!   508.1d). The declaration of attackers asks `Game::mpmb_must_attack`, which asks here.
//! - [`W4cTokExt::crews_plus`]: "crews Vehicles as though its power were N greater", without saddling
//!   Mounts that way (`ZonesExt::crews_as_power_plus` does both).
//! - [`W4cTokExt::wants`]: the name of the cards its `W3cOnly::NamedAsWanted` targets have.
//! - [`W4cTokEffect`]: an Aura token on each target, a dead creature's damage to its controller, that
//!   controller's search, and a sacrifice that returns a card with haste until end of turn.
//!
//! The hooks wait for a flag in [`W4cTokState`], set only by a card or token that uses them.

use super::*;

/// Whose creatures attack each combat if able.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRally {
    /// "Creatures you control" (Goblin Spymaster's Goblin).
    Yours,
    /// "All creatures" (Thantis, the Warweaver).
    All,
    /// "Creatures enchanted player controls" (Curse of the Nightly Hunt).
    EnchantedPlayers,
}

/// A card's or token's static text, in `ManaExt::w4c_tok` (behind a reference, so that `CardDef` stays
/// small).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTokExt {
    pub rally: Option<W4cRally>,
    /// "Crews Vehicles as though its power were N greater."
    pub crews_plus: i32,
    /// "... target card named [this]" (`W3cOnly::NamedAsWanted`).
    pub wants: &'static str,
}

/// This lane's effects (`Effect::LaneW4cTok`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTokEffect {
    /// For each target still legal, create an Aura token `def` attached to it.
    AuraOnEachTarget { def: usize },
    /// Of an Aura's `When::EnchantedCreatureDies` (the creature in `extra`, the player who controlled
    /// it in `about`: not a target): that creature deals `n` damage to that player.
    DeadCreatureHitsItsController(i32),
    /// Of the same trigger: the player in `about` may search their library for `what` and put it `to`,
    /// then shuffles (Pattern of Rebirth).
    ItsControllerSearches { what: SearchFor, to: SearchTo },
    /// Create the set's Treasure token. A grown token can't name another token's number.
    Treasure,
    /// Sacrifice the source, and return the card in this slot from your graveyard to the battlefield.
    /// It gains haste until end of turn.
    SacrificeSelfReturnWithHaste(u8),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTokState {
    /// Some object has been a card with [`W4cTokExt::rally`].
    pub rally: bool,
    /// Some object has been a card with [`W4cTokExt::crews_plus`].
    pub crews: bool,
    /// Some object has been a card with `When::W4cTokFirstMainFromGraveyard`.
    pub first_main: bool,
}

impl Game {
    /// Sets this lane's flags (called from `note_def_gates`).
    pub(super) fn w4c_tok_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        if let Some(e) = d.mana_ext.w4c_tok {
            self.w4c_tok.rally |= e.rally.is_some();
            self.w4c_tok.crews |= e.crews_plus != 0;
        }
        self.w4c_tok.first_main |= d
            .triggers
            .iter()
            .any(|t| t.when == When::W4cTokFirstMainFromGraveyard);
    }

    /// Whether `x` has the name `source`'s ability asks for (`W3cOnly::NamedAsWanted`).
    pub(super) fn w4c_tok_wanted(&self, source: ObjId, x: ObjId) -> bool {
        let e = self.def_of(source).mana_ext.w4c_tok;
        e.is_some_and(|e| self.def_of(x).name == e.wants)
    }

    /// `p`'s first main phase began: the triggers of cards in their graveyard.
    pub(super) fn w4c_tok_first_main(&mut self, p: PlayerId) {
        for c in self.players[p].graveyard.clone() {
            for n in 0..self.def_of(c).triggers.len() {
                if self.def_of(c).triggers[n].when == When::W4cTokFirstMainFromGraveyard {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(c, p)
                    });
                }
            }
        }
    }

    /// Whether a permanent makes the creature `id` attack each combat if able.
    pub(super) fn w4c_tok_must_attack(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        self.battlefield.iter().any(|&x| {
            let Some(who) = self.def_of(x).mana_ext.w4c_tok.and_then(|e| e.rally) else {
                return false;
            };
            let its = match who {
                W4cRally::Yours => self.obj(x).controller == p,
                W4cRally::All => true,
                W4cRally::EnchantedPlayers => self.obj(x).enchanted_player == Some(p),
            };
            its && !self.lost_abilities(x)
        })
    }

    /// How much greater `c`'s power counts for crewing only.
    pub(super) fn w4c_tok_crews_plus(&self, c: ObjId) -> i32 {
        if self.w4c_tok.crews && !self.lost_abilities(c) {
            self.def_of(c).mana_ext.w4c_tok.map_or(0, |e| e.crews_plus)
        } else {
            0
        }
    }

    /// What `Game::crew_power` counts too much of these creatures when they saddle a Mount.
    pub(super) fn w4c_tok_not_for_saddling(&self, riders: &[ObjId]) -> i32 {
        riders
            .iter()
            .map(|&c| (c, self.w4c_tok_crews_plus(c)))
            .filter(|e| e.1 != 0)
            .map(|(c, _)| {
                let both = self.def_of(c).zones.crews_as_power_plus;
                self.crew_power(c) - (self.power(c) + both).max(0)
            })
            .sum()
    }

    pub(super) fn w4c_tok_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTokEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cTokEffect::AuraOnEachTarget { def } => {
                for slot in 0..item.targets.len() {
                    let there = |&c: &ObjId| self.obj(c).zone == Zone::Battlefield;
                    let Some(c) = Game::slot_object(item, legal, slot as u8).filter(there) else {
                        continue;
                    };
                    let zcc = self.obj(c).zcc;
                    self.create_token(p, def);
                    for a in self.last_created.clone() {
                        if self.obj(a).zone == Zone::Battlefield && self.def_of(a).aura {
                            self.obj_mut(a).attached_to = Some((c, zcc));
                        }
                    }
                }
            }
            W4cTokEffect::DeadCreatureHitsItsController(n) => {
                if let (Some(c), Some(q)) = (item.extra, item.about) {
                    if !self.has_left(q) {
                        self.deal_damage(c, Target::Player(q), n);
                    }
                }
            }
            W4cTokEffect::ItsControllerSearches { what, to } => {
                if let Some(q) = item.about {
                    self.ask(q, Decision::Search { what, to, left: 1 }); // no one, if they left
                }
            }
            W4cTokEffect::Treasure => {
                let treasure = self.defs.iter().position(|d| d.token && d.name == "Treasure");
                if let Some(def) = treasure {
                    let make = Effect::CreateToken {
                        who: Who::You,
                        def,
                        n: 1,
                    };
                    self.run_effect(item, legal, make);
                }
            }
            W4cTokEffect::SacrificeSelfReturnWithHaste(slot) => {
                let o = self.obj(src);
                if o.zone == Zone::Battlefield && o.controller == p && !self.cant_be_sacrificed(src) {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                }
                let there = |&c: &ObjId| self.obj(c).zone == Zone::Graveyard;
                if let Some(c) = Game::slot_object(item, legal, slot).filter(there) {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords: Keywords::HASTE,
                            dies: None,
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{W3cBAct, W3cBEffect, W3cBWho};
    use crate::{Ability, CommanderOptions, Trigger};

    const LEADER: usize = 0;
    const BEAR: usize = 1;
    const OLD_ONE: usize = 2; // Old One Eye's Fast Healing
    const PILOT: usize = 3; // a 1/1 that crews as though its power were 2 greater
    const MOUNT: usize = 4; // Saddle 4
    const VEHICLE: usize = 5; // Crew 4

    static CREWS: W4cTokExt = W4cTokExt {
        rally: None,
        crews_plus: 2,
        wants: "",
    };

    fn defs() -> Arc<Vec<CardDef>> {
        let mut leader = CardDef::creature("Leader", "{9}", 1, 1, Keywords::NONE);
        leader.types.legendary = true;
        let mut old_one = CardDef::creature("Old One", "{5}{G}", 6, 6, Keywords::TRAMPLE);
        let heal = Effect::LaneW3cB(W3cBEffect::May {
            who: W3cBWho::You,
            act: W3cBAct::Discard(2),
            then: &[Effect::ReturnSelfToHand],
            otherwise: &[],
        });
        old_one.triggers.push(Trigger {
            when: When::W4cTokFirstMainFromGraveyard,
            ability: Ability::new(vec![], vec![heal]),
        });
        let mut pilot = CardDef::creature("Pilot", "{W}", 1, 1, Keywords::NONE);
        pilot.mana_ext.w4c_tok = Some(&CREWS);
        let mut mount = CardDef::creature("Mount", "{W}", 3, 3, Keywords::NONE);
        mount.activated.push(Activated {
            saddle: 4,
            ability: Ability::new(vec![], vec![]),
            ..Activated::default()
        });
        let mut vehicle = CardDef::creature("Vehicle", "{W}", 3, 3, Keywords::NONE);
        vehicle.types.creature = false;
        vehicle.types.artifact = true;
        vehicle.activated.push(Activated {
            crew: 4,
            ability: Ability::new(vec![], vec![Effect::CrewedSelf]),
            ..Activated::default()
        });
        let bear = CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE);
        Arc::new(vec![leader, bear, old_one, pilot, mount, vehicle])
    }

    fn game(seats: usize) -> Game {
        let deck = vec![BEAR; 60];
        let decks: Vec<&[usize]> = (0..seats).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..seats).map(|_| [LEADER].as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs(), &decks, &cmd, options, 7, 0);
        g.auto_pass = false;
        g
    }

    fn act(g: &mut Game, a: Action) {
        g.apply(a)
            .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
    }

    /// Passes until `p`'s first main phase, or until something is asked.
    fn to_main(g: &mut Game, p: PlayerId) {
        let mut guard = 0;
        while !(g.step == Step::Main1 && g.active == p) && !matches!(g.pending, Pending::Decide(_)) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?}", g.pending);
            act(g, Action::PassPriority);
        }
        while !matches!(g.pending, Pending::Decide(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
            act(g, Action::PassPriority);
        }
    }

    fn hand_of(g: &mut Game, p: PlayerId, n: usize) {
        for c in g.players[p].hand.clone() {
            g.move_to(c, Zone::Library);
        }
        for _ in 0..n {
            g.add_card(p, BEAR, Zone::Hand);
        }
    }

    #[test]
    fn a_card_in_your_graveyard_heals_at_your_first_main_phase() {
        for (seats, p) in [(2, 1), (4, 2)] {
            for yes in [true, false] {
                let mut g = game(seats);
                let one = g.add_card(p, OLD_ONE, Zone::Graveyard);
                assert!(g.w4c_tok.first_main);
                g.start_turn(5, p);
                hand_of(&mut g, p, 3); // and the turn's draw
                to_main(&mut g, p);
                assert_eq!(g.pending, Pending::Decide(p), "{seats} seats");
                let before = g.players[p].hand.len();
                act(&mut g, if yes { Action::Yes } else { Action::No });
                let mut guard = 0;
                while matches!(g.pending, Pending::Decide(_)) {
                    guard += 1;
                    assert!(guard < 5);
                    let a = g.legal_actions()[0]; // which cards to discard
                    act(&mut g, a);
                }
                let after = g.players[p].hand.len();
                if yes {
                    assert_eq!(g.obj(one).zone, Zone::Hand, "{seats} seats");
                    assert_eq!(after, before - 2 + 1);
                } else {
                    assert_eq!(g.obj(one).zone, Zone::Graveyard);
                    assert_eq!(after, before);
                }
            }
        }
    }

    #[test]
    fn it_needs_two_cards_its_owners_turn_and_the_graveyard() {
        // One card in hand: nothing to ask.
        let mut g = game(2);
        let one = g.add_card(1, OLD_ONE, Zone::Graveyard);
        g.start_turn(5, 1);
        hand_of(&mut g, 1, 0);
        to_main(&mut g, 1);
        assert!(!matches!(g.pending, Pending::Decide(_)));
        assert_eq!(g.obj(one).zone, Zone::Graveyard);
        // Another player's turn, and on the battlefield: no trigger.
        let mut g = game(4);
        g.add_card(1, OLD_ONE, Zone::Graveyard);
        g.add_card(2, OLD_ONE, Zone::Battlefield);
        g.start_turn(6, 2);
        to_main(&mut g, 2);
        assert!(!matches!(g.pending, Pending::Decide(_)));
        assert!(g.items.is_empty());
    }

    #[test]
    fn the_greater_power_crews_but_does_not_saddle() {
        let mut g = game(2);
        assert!(!g.w4c_tok.crews && !g.w4c_tok.rally && !g.w4c_tok.first_main);
        let pilot = g.add_card(0, PILOT, Zone::Battlefield);
        let bear = g.add_card(0, BEAR, Zone::Battlefield);
        let mount = g.add_card(0, MOUNT, Zone::Battlefield);
        let vehicle = g.add_card(0, VEHICLE, Zone::Battlefield);
        assert!(g.w4c_tok.crews && !g.w4c_tok.rally);
        assert_eq!(g.crew_power(pilot), 3);
        assert_eq!(g.w4c_tok_not_for_saddling(&[pilot, bear]), 2);
        g.obj_mut(mount).tapped = true; // so that it doesn't crew
        g.start_turn(3, 0);
        g.obj_mut(mount).tapped = true;
        to_main(&mut g, 0);
        let l = g.legal_actions();
        // Crew 4: the Pilot's 3 and the Bear's 2. Saddle 4: only 1 and 2.
        assert!(l.contains(&Action::ActivateWith(vehicle, 0, pilot)), "{l:?}");
        assert!(!l.contains(&Action::ActivateWith(mount, 0, pilot)), "{l:?}");
        // With a second Bear, 5 saddle it; the Pilot and one Bear still don't.
        let second = g.add_card(0, BEAR, Zone::Battlefield);
        act(&mut g, Action::ActivateWith(mount, 0, pilot));
        act(&mut g, Action::Pick(bear));
        if matches!(g.pending, Pending::Decide(_)) {
            assert!(!g.legal_actions().contains(&Action::Yes), "1 and 2 aren't 4");
            act(&mut g, Action::Pick(second));
        }
        if matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::Yes);
        }
        for c in [pilot, bear, second] {
            assert!(g.obj(c).tapped);
        }
    }
}
