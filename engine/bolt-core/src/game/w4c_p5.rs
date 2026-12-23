//! Push 4 lane P5: static bonuses and keywords for groups of permanents described by a list of
//! tests, and one-shot effects on the same groups.
//!
//! - A group is a list of [`P5Is`] tests that must all hold ("other Zombies you control": `You`,
//!   `Other`, `Subtype("Zombie")`), with `Any` for "and/or" and `Not` for "non-". The tests read
//!   what the permanent is now: its current controller, types, supertypes, colors, creature types
//!   (changelings and types it gained included), whether it's a token or a commander, whether it's
//!   attacking.
//! - `Scope::W4cP5(P5Static)` puts a group in a `Static`, so bonuses, keywords, protection from
//!   colors, "during your turn" and the static conditions all work on it as on any other scope.
//!   [`P5Static`] can also give the group ward {N}, and can belong to the creature the source is
//!   attached to ("Equipped creature has 'Other commanders you control ...'": `from_host`).
//! - [`W4cP5Effect`] does things to a group as an effect resolves. The group is fixed then
//!   (CR 611.2c): permanents that join it later aren't affected, and ones that leave it still are.
//!
//! Nothing here runs for a card without `Scope::W4cP5` or `Effect::LaneW4cP5`: the ward
//! hook waits for `W4cP5State::on`, the block hook
//! for `walks`, the protection hook for `guards`, the combat damage hook for `hits` and the destroy hooks for `shields`.

use super::*;

/// One test of a permanent. "You" is the controller of the static's source (or of the spell or
/// ability resolving), and "the source" is that object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum P5Is {
    /// You control it.
    You,
    /// It isn't the source.
    Other,
    Creature,
    Artifact,
    Enchantment,
    Legendary,
    Token,
    /// It's a commander, any player's (CR 903.3: a property of the card itself, so a token copy of a
    /// commander isn't one).
    Commander,
    Color(crate::Color),
    Subtype(&'static str),
    Attacking,
    /// It has a counter on it, of any kind.
    Counter,
    /// It has a counter, an Equipment, or an Aura its controller controls (CR 700.9).
    Modified,
    Equipped,
    Enchanted,
    /// It's enchanted by an Aura you control (Kaima, the Fractured Calm).
    EnchantedByYou,
    /// It has all these keywords. In a static this leaves out keywords that other statics give, so
    /// that statics never depend on each other (as `Scope::OtherYourFliers`).
    Has(Keywords),
    /// It has two or more colors.
    Multicolored,
    Untapped,
    /// It's blocking (until combat ends or it leaves combat).
    Blocking,
    /// Its base power and toughness are exactly these, its `*` and effects that set them included,
    /// counters and bonuses not. Only for effects and triggers: in a static it could ask itself.
    BasePt(i32, i32),
    /// At least one of these holds.
    Any(&'static [P5Is]),
    /// All of these hold (inside an `Any`).
    All(&'static [P5Is]),
    Not(&'static P5Is),
}

/// The group a static applies to, and what a `Static` can't give by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct P5Static {
    pub who: &'static [P5Is],
    /// Each of them has ward {N} (0: none).
    pub ward: u8,
    /// Each of them has landwalk of this land type (Goblin King: Mountain).
    pub landwalk: Option<&'static str>,
    /// Each of them has protection from this subtype (Feline Sovereign: Dogs).
    pub protection_from: Option<&'static str>,
    /// The ability is the enchanted or equipped creature's own: that creature is the source and its
    /// controller is "you", and it does nothing while that creature has lost its abilities.
    pub from_host: bool,
}

impl P5Static {
    pub const fn of(who: &'static [P5Is]) -> P5Static {
        P5Static {
            who,
            ward: 0,
            landwalk: None,
            protection_from: None,
            from_host: false,
        }
    }
}

/// Lane P5's effects (`Effect::LaneW4cP5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP5Effect {
    /// The group gets +P/+T and gains `keywords` until end of turn.
    GroupEot {
        who: &'static [P5Is],
        power: i32,
        toughness: i32,
        keywords: Keywords,
    },
    /// Untap the group.
    UntapGroup(&'static [P5Is]),
    /// Put `n` +1/+1 counters on each of the group.
    CountersOnGroup { who: &'static [P5Is], n: i32 },
    /// Destroy the permanent in `slot` if it's tapped now, as this resolves (Deathbringer Liege).
    DestroyIfTapped(u8),
}

/// Lane P5's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cP5State {
    /// Some object has been a card whose group static gives ward.
    pub on: bool,
    /// Some object has been a card whose group static gives landwalk.
    pub walks: bool,
    /// Some object has been a card whose group static gives protection from a subtype.
    pub guards: bool,
    /// Some object has been a card with `When::W4cP5GroupHitsPlayer`.
    pub hits: bool,
    /// Some object has been a card whose group static gives indestructible.
    pub shields: bool,
    /// The effect last destroying permanents (turn, resolutions this turn, effects left after it and
    /// any `Effect::Destroy` that follow it in a row),
    /// and what group statics made indestructible as it started (object, zone-change count).
    pub spared: ((u32, u32, usize), Vec<(ObjId, u32)>),
}

impl Game {
    /// Sets [`W4cP5State::on`] (called from `note_def_gates`).
    pub(super) fn w4c_p5_note_def(&mut self, def: usize) {
        self.w4c_p5.on |= self.defs[def]
            .statics
            .iter()
            .any(|s| matches!(s.scope, Scope::W4cP5(g) if g.ward > 0));
        self.w4c_p5.walks |= self.defs[def]
            .statics
            .iter()
            .any(|s| matches!(s.scope, Scope::W4cP5(g) if g.landwalk.is_some()));
        self.w4c_p5.guards |= self.defs[def]
            .statics
            .iter()
            .any(|s| matches!(s.scope, Scope::W4cP5(g) if g.protection_from.is_some()));
        self.w4c_p5.hits |= self.defs[def]
            .triggers
            .iter()
            .any(|t| matches!(t.when, When::W4cP5GroupHitsPlayer(_)));
        self.w4c_p5.shields |= self.defs[def]
            .statics
            .iter()
            .any(|s| matches!(s.scope, Scope::W4cP5(_)) && s.keywords.has(Keywords::INDESTRUCTIBLE));
    }

    /// `Scope::W4cP5`: whether the static `g` of `src` applies to `id`.
    pub(super) fn w4c_p5_applies(&self, g: &P5Static, src: ObjId, id: ObjId) -> bool {
        let src = if g.from_host {
            let Some((host, zcc)) = self.obj(src).attached_to else {
                return false;
            };
            let h = self.obj(host);
            if h.zone != Zone::Battlefield || h.zcc != zcc || self.lost_abilities(host) {
                return false;
            }
            host
        } else {
            src
        };
        let you = self.obj(src).controller;
        g.who.iter().all(|&t| self.w4c_p5_is(t, id, src, you, false))
    }

    /// The permanents in a group as an effect of `src`, controlled by `you`, resolves.
    pub(super) fn w4c_p5_group(&self, who: &[P5Is], src: ObjId, you: PlayerId) -> Vec<ObjId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&id| who.iter().all(|&t| self.w4c_p5_is(t, id, src, you, true)))
            .collect()
    }

    /// Whether `t` is true of the permanent `id`. `settled`: no static is being worked out, so
    /// keywords can be read with everything that grants them.
    pub(super) fn w4c_p5_is(&self, t: P5Is, id: ObjId, src: ObjId, you: PlayerId, settled: bool) -> bool {
        match t {
            P5Is::You => self.obj(id).controller == you,
            P5Is::Other => id != src,
            P5Is::Creature => self.types_of(id).creature,
            P5Is::Artifact => self.types_of(id).artifact,
            P5Is::Enchantment => self.types_of(id).enchantment,
            P5Is::Legendary => self.types_of(id).legendary,
            P5Is::Token => self.is_token(id),
            P5Is::Commander => self.is_commander(id),
            P5Is::Color(c) => self.colors_of(id)[c as usize],
            P5Is::Subtype(s) => self.has_subtype(id, s),
            P5Is::Attacking => self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id)),
            P5Is::Counter => self.has_counter(id),
            P5Is::Modified => self.lph_is_modified(id),
            P5Is::Equipped => self.lpf_equipped(id),
            P5Is::Enchanted => self.auras_attached_except(id, None) > 0,
            P5Is::EnchantedByYou => {
                let on = Some((id, self.obj(id).zcc));
                self.battlefield.iter().any(|&a| {
                    let d = self.def_of(a);
                    let aura = d.aura || d.reanimating_aura;
                    self.obj(a).attached_to == on && self.obj(a).controller == you && aura
                })
            }
            P5Is::Has(k) if settled => self.keywords(id).has(k),
            P5Is::Has(k) => {
                let o = self.obj(id);
                let own = if self.lost_abilities(id) {
                    Keywords::NONE
                } else {
                    self.def_of(id).keywords.with(o.granted)
                };
                self.modifiers(id)
                    .fold(own.with(o.keyword_counters), |k, m| k.with(m.keywords))
                    .has(k)
            }
            P5Is::Multicolored => self.colors_of(id).iter().filter(|&&c| c).count() >= 2,
            P5Is::Untapped => !self.obj(id).tapped,
            P5Is::Blocking => self.combat.as_ref().is_some_and(|c| c.is_blocking(id)),
            P5Is::BasePt(power, toughness) => self.w4c_scope_base_pt(id) == (power, toughness),
            P5Is::Any(ts) => ts.iter().any(|&t| self.w4c_p5_is(t, id, src, you, settled)),
            P5Is::All(ts) => ts.iter().all(|&t| self.w4c_p5_is(t, id, src, you, settled)),
            P5Is::Not(t) => !self.w4c_p5_is(*t, id, src, you, settled),
        }
    }

    /// Ward {N} from group statics, as `id` becomes the target of a spell or ability from `against`
    /// that an opponent controls: each one triggers (CR 702.21).
    pub(super) fn w4c_p5_ward(&mut self, id: ObjId, against: ObjId) {
        let wards: Vec<u8> = self
            .statics_on(id) // conditions and "during your turn" included
            .filter_map(|s| match s.scope {
                Scope::W4cP5(g) if g.ward > 0 => Some(g.ward),
                _ => None,
            })
            .collect();
        let controller = self.obj(id).controller;
        for n in wards {
            let cost = ManaCost {
                generic: n,
                ..ManaCost::default()
            };
            self.triggered.push(StackItem {
                kind: StackKind::Ward { cost, against },
                ..Game::casting(id, controller)
            });
        }
    }

    /// Whether a group static gives `id` protection from a subtype `source` has (CR 702.16).
    pub(super) fn w4c_p5_protected(&self, id: ObjId, source: ObjId) -> bool {
        self.statics_on(id).any(|s| match s.scope {
            Scope::W4cP5(P5Static {
                protection_from: Some(t),
                ..
            }) => self.has_subtype(source, t),
            _ => false,
        })
    }

    /// `When::W4cP5GroupHitsPlayer`, for the combat damage dealt since `events_before` (one combat
    /// damage step): once for each player the group damaged (CR 603.2c), that player as `about`.
    pub(super) fn w4c_p5_group_hits(&mut self, events_before: usize) {
        let mut hits: Vec<(PlayerId, ObjId)> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage {
                source,
                target: Target::Player(q),
                amount,
            } = *e
            {
                if amount > 0 {
                    hits.push((q, source));
                }
            }
        }
        for src in self.battlefield.clone() {
            if self.lost_abilities(src) {
                continue;
            }
            let you = self.obj(src).controller;
            let whens: Vec<When> = self.def_of(src).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let When::W4cP5GroupHitsPlayer(who) = w else {
                    continue;
                };
                for q in self.seats() {
                    let hit = hits
                        .iter()
                        .any(|h| h.0 == q && who.iter().all(|&t| self.w4c_p5_is(t, h.1, src, you, true)));
                    if hit {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            about: Some(q),
                            ..Game::casting(src, you)
                        });
                    }
                }
            }
        }
    }

    /// Whether a group static's landwalk stops `blocker` from blocking `attacker`: the blocker's
    /// controller, the defending player, controls a land of that type (CR 702.14c).
    pub(super) fn w4c_p5_landwalk(&self, attacker: ObjId, blocker: ObjId) -> bool {
        self.statics_on(attacker).any(|s| match s.scope {
            Scope::W4cP5(P5Static {
                landwalk: Some(t), ..
            }) => self
                .permanents(self.obj(blocker).controller)
                .any(|x| self.types_of(x).land && self.has_subtype(x, t)),
            _ => false,
        })
    }

    /// Whether `id` had indestructible from a group static as the resolving effect started
    /// destroying permanents. "Destroy all creatures" destroys them at the same time (CR 608.2f), but
    /// the engine moves them one by one: without this, a commander would stop being indestructible
    /// once a Bastion Protector had gone in the same Wrath of God.
    pub(super) fn w4c_p5_spared(&mut self, id: ObjId) -> bool {
        let Some(r) = self.resolving.as_ref() else {
            return false;
        };
        // "Destroy six target creatures" is a row of `Effect::Destroy`, one moment too (Hex, Decimate):
        // what's counted is what comes after the row.
        let after = r.remaining.iter().skip_while(|e| matches!(e, Effect::Destroy(_)));
        let now = (self.turn, self.resolutions_this_turn, after.count());
        if self.w4c_p5.spared.0 != now {
            let ids = self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| {
                    self.statics_on(x).any(|s| {
                        matches!(s.scope, Scope::W4cP5(_)) && s.keywords.has(Keywords::INDESTRUCTIBLE)
                    }) && self.keywords(x).has(Keywords::INDESTRUCTIBLE)
                })
                .map(|x| (x, self.obj(x).zcc))
                .collect();
            self.w4c_p5.spared = (now, ids);
        }
        self.w4c_p5.spared.1.contains(&(id, self.obj(id).zcc))
    }

    pub(super) fn w4c_p5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP5Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cP5Effect::GroupEot {
                who,
                power,
                toughness,
                keywords,
            } => {
                let ids = self.w4c_p5_group(who, src, p);
                self.w4c_p5_until_eot(ids, power, toughness, keywords);
            }
            W4cP5Effect::UntapGroup(who) => {
                for id in self.w4c_p5_group(who, src, p) {
                    self.untap_by_effect(id);
                }
            }
            W4cP5Effect::CountersOnGroup { who, n } => {
                for id in self.w4c_p5_group(who, src, p) {
                    self.add_counters(id, n);
                }
            }
            W4cP5Effect::DestroyIfTapped(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot).filter(|&x| self.obj(x).tapped) {
                    self.destroy(id);
                }
            }
        }
    }

    pub(super) fn w4c_p5_until_eot(
        &mut self,
        ids: Vec<ObjId>,
        power: i32,
        toughness: i32,
        keywords: Keywords,
    ) {
        for obj in ids {
            let zcc = self.obj(obj).zcc;
            self.until_eot.push(Modifier {
                obj,
                zcc,
                power,
                toughness,
                keywords,
                dies: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;
    use crate::Color;

    fn body(name: &str, sub: &str, keywords: Keywords) -> CardDef {
        let mut d = CardDef::creature(name, "{1}", 2, 2, keywords);
        d.subtypes = vec![sub.to_string()];
        d
    }

    fn group(
        d: &mut CardDef,
        scope: Scope,
        your_turn_only: bool,
        (power, toughness): (i32, i32),
        keywords: Keywords,
    ) {
        d.statics.push(Static {
            scope,
            your_turn_only,
            condition: None,
            subtype: None,
            lose_abilities: false,
            base_pt: None,
            protection: [false; 5],
            scale: None,
            power,
            toughness,
            keywords,
            set_colors: None,
            becomes_land: false,
        });
    }

    const PESTS: &[P5Is] = &[P5Is::You, P5Is::Attacking, P5Is::Subtype("Pest")];
    const ALL_FLIERS: &[P5Is] = &[P5Is::Creature, P5Is::Has(Keywords::FLYING)];
    const SELF_AND_ENCHANTMENTS: &[P5Is] = &[
        P5Is::You,
        P5Is::Any(&[
            P5Is::Not(&P5Is::Other),
            P5Is::All(&[P5Is::Enchantment, P5Is::Creature]),
        ]),
    ];

    /// 0 a Pest, 1 a Bear, 2 a flier, 3 the attacking-Pest anthem, 4 a source that gives your
    /// creatures flying, 5 a fliers' anthem, 6 the "during your turn" group with ward, 7 an ordinary
    /// anthem, 8 an enchantment creature, 9 an artifact creature.
    fn game() -> Game {
        let source = |name: &str| {
            let mut d = CardDef::creature(name, "{1}", 0, 5, Keywords::NONE);
            d.types.creature = false;
            d.types.enchantment = true;
            d
        };
        let mut pests = source("Pest anthem");
        group(
            &mut pests,
            Scope::W4cP5(P5Static::of(PESTS)),
            false,
            (1, 0),
            Keywords::MENACE,
        );
        let mut wings = source("Wings");
        group(&mut wings, Scope::YourCreatures, false, (0, 0), Keywords::FLYING);
        let mut fliers = source("Fliers' anthem");
        group(
            &mut fliers,
            Scope::W4cP5(P5Static::of(ALL_FLIERS)),
            false,
            (1, 1),
            Keywords::NONE,
        );
        let mut turn = body("Turn", "Human", Keywords::NONE);
        let g = P5Static {
            ward: 2,
            ..P5Static::of(SELF_AND_ENCHANTMENTS)
        };
        group(&mut turn, Scope::W4cP5(g), true, (0, 0), Keywords::LIFELINK);
        let mut anthem = source("Anthem");
        group(&mut anthem, Scope::YourCreatures, false, (1, 1), Keywords::NONE);
        let mut enchanted = body("Nymph", "Nymph", Keywords::NONE);
        enchanted.types.enchantment = true;
        let mut robot = body("Robot", "Robot", Keywords::NONE);
        robot.types.artifact = true;
        let defs = vec![
            body("Pest", "Pest", Keywords::NONE),
            body("Bear", "Bear", Keywords::NONE),
            body("Bird", "Bird", Keywords::FLYING),
            pests,
            wings,
            fliers,
            turn,
            anthem,
            enchanted,
            robot,
            CardDef::basic_land("Plains", Color::White),
        ];
        let mut g = Game::empty(Arc::new(defs), 1, 0);
        for p in 0..2 {
            for _ in 0..10 {
                g.add_card(p, 10, Zone::Library);
            }
        }
        g
    }

    fn pt(g: &Game, id: ObjId) -> (i32, i32) {
        (g.power(id), g.toughness(id))
    }

    fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..200 {
            if done(g) {
                return;
            }
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => g.legal_actions()[0],
            };
            g.apply(a).unwrap();
        }
        panic!("stuck at {:?}", g.pending);
    }

    #[test]
    fn an_attacking_type_gets_its_bonus_only_while_it_attacks() {
        let mut g = game();
        g.auto_pass = false;
        g.add_card(0, 3, Zone::Battlefield);
        let [pest, home, bear] = [0, 0, 1].map(|d| g.add_card(0, d, Zone::Battlefield));
        let theirs = g.add_card(1, 0, Zone::Battlefield);
        g.start_turn(3, 0);
        until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        assert_eq!(pt(&g, pest), (2, 2), "not attacking yet");
        g.apply(Action::Attack(pest)).unwrap();
        g.apply(Action::Attack(bear)).unwrap();
        g.apply(Action::FinishAttacks).unwrap();
        assert_eq!(pt(&g, pest), (3, 2));
        assert!(g.keywords(pest).has(Keywords::MENACE));
        for x in [home, bear, theirs] {
            assert_eq!(
                pt(&g, x),
                (2, 2),
                "a Pest at home, another attacker, an opponent's Pest"
            );
            assert!(!g.keywords(x).has(Keywords::MENACE));
        }
        let before = g.players[1].life;
        until(&mut g, |g| g.step == Step::Main2);
        assert_eq!(pt(&g, pest), (2, 2), "combat is over");
        assert_eq!(g.players[1].life, before - 3 - 2);
    }

    #[test]
    fn a_keyword_test_ignores_other_statics_in_a_static_but_not_in_an_effect() {
        let mut g = game();
        g.add_card(0, 4, Zone::Battlefield); // your creatures have flying
        g.add_card(0, 5, Zone::Battlefield);
        let bear = g.add_card(0, 1, Zone::Battlefield);
        let bird = g.add_card(1, 2, Zone::Battlefield);
        assert!(g.keywords(bear).has(Keywords::FLYING));
        assert_eq!((pt(&g, bear), pt(&g, bird)), ((2, 2), (3, 3)));
        assert_eq!(g.w4c_p5_group(ALL_FLIERS, bird, 1), vec![bear, bird]);
    }

    #[test]
    fn any_and_all_with_your_turn_only_and_ward() {
        let mut g = game();
        let turn = g.add_card(0, 6, Zone::Battlefield);
        let [nymph, bear] = [8, 1].map(|d| g.add_card(0, d, Zone::Battlefield));
        let theirs = g.add_card(1, 8, Zone::Battlefield);
        assert!(g.w4c_p5.on);
        let linked = |g: &Game| [turn, nymph, bear, theirs].map(|x| g.keywords(x).has(Keywords::LIFELINK));
        g.active = 0;
        assert_eq!(linked(&g), [true, true, false, false]);
        for (x, n) in [(turn, 1), (nymph, 1), (bear, 0)] {
            g.triggered.clear();
            g.w4c_p5_ward(x, theirs);
            assert_eq!(g.triggered.len(), n);
        }
        g.active = 1;
        assert_eq!(linked(&g), [false; 4], "only during your turn");
        g.triggered.clear();
        g.w4c_p5_ward(nymph, theirs);
        assert!(g.triggered.is_empty());
    }

    #[test]
    fn an_effect_fixes_its_group_as_it_resolves() {
        let mut g = game();
        g.turn = 1;
        let [robot, bear] = [9, 1].map(|d| g.add_card(0, d, Zone::Battlefield));
        let theirs = g.add_card(1, 9, Zone::Battlefield);
        let item = Game::casting(bear, 0);
        let who: &[P5Is] = &[P5Is::You, P5Is::Artifact, P5Is::Creature];
        let grant = W4cP5Effect::GroupEot {
            who,
            power: 0,
            toughness: 0,
            keywords: Keywords::DEATHTOUCH,
        };
        g.w4c_p5_effect(&item, &[], grant);
        g.w4c_p5_effect(&item, &[], W4cP5Effect::CountersOnGroup { who, n: 1 });
        let late = g.add_card(0, 9, Zone::Battlefield);
        assert_eq!([robot, bear, theirs, late].map(|x| pt(&g, x).0), [3, 2, 2, 2]);
        assert_eq!(
            [robot, bear, theirs, late].map(|x| g.keywords(x).has(Keywords::DEATHTOUCH)),
            [true, false, false, false]
        );
        for x in [robot, theirs] {
            g.objects[x.0 as usize].tapped = true;
        }
        g.w4c_p5_effect(&item, &[], W4cP5Effect::UntapGroup(who));
        assert!(!g.obj(robot).tapped && g.obj(theirs).tapped);
        g.objects[robot.0 as usize].controller = 1;
        assert!(
            g.keywords(robot).has(Keywords::DEATHTOUCH),
            "still, under another player"
        );
    }

    #[test]
    fn an_ordinary_anthem_leaves_the_lane_off() {
        let mut g = game();
        g.add_card(0, 7, Zone::Battlefield);
        let bear = g.add_card(0, 1, Zone::Battlefield);
        let theirs = g.add_card(1, 1, Zone::Battlefield);
        assert_eq!((pt(&g, bear), pt(&g, theirs)), ((3, 3), (2, 2)));
        g.add_card(0, 3, Zone::Battlefield);
        assert_eq!(pt(&g, bear), (3, 3));
        assert!(!g.w4c_p5.on, "no ward from a group");
    }
}
