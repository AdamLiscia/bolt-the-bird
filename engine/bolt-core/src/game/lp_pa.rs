//! Lane PA (~/bolt-handoff/merger/phase2/brief_pa.md, Part 2): the pieces Grande's Maralen, Fae
//! Ascendant (NL 553) and DonSpider's Lasagna Fritters (NL 343) need. Each is reached only through
//! its own effect, condition or `CardDef::lp_pa` flag, so every other card plays as before.
//!
//! - Blight Rot's four -1/-1 counters as one event ([`LpPaEffect::MinusCounters`], CR 122.1a).
//! - "Then if there is an Elf card in your graveyard" (Dawnhand Eulogist, Trystan): the rest of
//!   the effects stop unless there is one (CR 608.2c); Elf cards include changelings (CR 702.73a).
//! - Creakwood Safewright's intervening "if" (CR 603.4, `Condition::LpPaElfCardAndSourceMinusCounter`).
//! - Aurora Awakener's vivid reveal: `Decision::PutFromAmong` over the revealed cards (only the
//!   permanent cards can be picked); the rest go to the bottom in a random order.
//! - Harmonized Crescendo: the type is chosen as it resolves (`Decision::ChooseCreatureType` on
//!   the spell, CR 608.2d), then a card for each permanent you control of that type.
//! - Lluwen: "you may put a creature or land card from among the milled cards on top of your
//!   library" (`Decision::LookPick`, `LookTo::Top` from the graveyard).
//! - Maralen, Fae Ascendant: the cards exiled with it this turn; "once each turn, you may cast a
//!   spell with mana value less than or equal to the number of Elves and Faeries you control from
//!   among them without paying its mana cost" (CR 601.2, 118.9), while Maralen is on the
//!   battlefield as the same object (CR 400.7).
//! - Eclipsed Realms: one of eight creature types as it's played, and mana of any color for any
//!   spell or source of that type (`LpPaExt::chosen_type_any_spell_or_source`).
//! - Trystan, Penitent Culler's "you may exile an Elf card from your graveyard"
//!   (`Decision::ExileFromGraveyard`, narrowed to Elf cards while its trigger resolves).

use super::*;
use crate::effect::LpPaEffect;

/// Lane PA's playgroup state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpPaState {
    /// (card, Maralen, Maralen's zone-change count, turn): a card exiled with Maralen that turn.
    pub maralen: Vec<(ObjId, ObjId, u32, u32)>,
    /// (Maralen, its zone-change count, turn): a spell was cast with that Maralen's permission
    /// that turn ("once each turn").
    pub maralen_used: Vec<(ObjId, u32, u32)>,
    /// (Champions of the Perfect, the card exiled to cast it, that card's zone-change count in
    /// exile).
    pub beheld: Vec<(ObjId, ObjId, u32)>,
}

impl Game {
    pub(super) fn lppa_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPaEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpPaEffect::MinusCounters { slot, n } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let n = self.minus_counters_for(id, n as i32); // Vizier of Remedies
                        self.obj_mut(id).counters -= n;
                        self.counters_placed(p, n);
                    }
                }
            }
            LpPaEffect::StopUnlessElfCardInYourGraveyard => {
                if !self.lppa_elf_card_in_graveyard(p) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            LpPaEffect::RemoveMinusCounterSelf => {
                if self.obj(src).zone == Zone::Battlefield && self.obj(src).counters < 0 {
                    self.obj_mut(src).counters += 1;
                }
            }
            LpPaEffect::VividRevealPermanents => {
                let mut colors = [false; 5];
                for x in self.permanents(p).collect::<Vec<_>>() {
                    for (c, has) in self.colors_of(x).into_iter().enumerate() {
                        colors[c] |= has;
                    }
                }
                let x = colors.iter().filter(|&&b| b).count();
                let mut cards = Vec::new();
                let mut permanents = 0;
                for &c in self.players[p].library.iter().rev() {
                    if permanents >= x {
                        break;
                    }
                    cards.push(c);
                    if self.def_of(c).types.is_permanent() {
                        permanents += 1;
                    }
                }
                if !cards.is_empty() {
                    // The revealed cards stay in the library while the player chooses; the rest
                    // (and every nonpermanent card) go to the bottom in a random order.
                    self.ask(
                        p,
                        Decision::PutFromAmong {
                            cards,
                            left: u8::MAX,
                            noncreature_nonland: false,
                            max_mv: None,
                            rest_to_hand: false,
                        },
                    );
                }
            }
            LpPaEffect::ChooseTypeDrawPerPermanent => {
                let mut options = self.creature_types_known_to(p);
                let mine: Vec<String> = self
                    .permanents(p)
                    .flat_map(|c| self.def_of(c).subtypes.clone())
                    .filter(|s| !NONCREATURE_SUBTYPES.contains(&s.as_str()))
                    .collect();
                options.extend(mine);
                options.sort();
                options.dedup();
                options.truncate(64);
                if !options.is_empty() {
                    self.ask(p, Decision::ChooseCreatureType { card: src, options });
                }
            }
            LpPaEffect::MillMayTopCreatureOrLand(n) => {
                let milled: Vec<ObjId> = self
                    .mill(p, n as usize)
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                if milled.iter().any(|&c| self.picks(c, Pick::CreatureOrLand)) {
                    self.ask(
                        p,
                        Decision::LookPick {
                            cards: milled,
                            pick: Pick::CreatureOrLand,
                            to: LookTo::Top,
                            rest: None,
                        },
                    );
                }
            }
            LpPaEffect::TokensPerLandCardInYourGraveyard(def) => {
                let n = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.land)
                    .count();
                self.lppa_tokens(item, legal, def, n);
            }
            LpPaEffect::TokensPerSubtypeCardInYourGraveyard(sub, def) => {
                let n = self.players[p]
                    .graveyard
                    .clone()
                    .into_iter()
                    .filter(|&c| self.has_subtype(c, sub))
                    .count();
                self.lppa_tokens(item, legal, def, n);
            }
            LpPaEffect::MaralenExileTopTwo { slot } => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let top: Vec<ObjId> = self.players[q].library.iter().rev().take(2).copied().collect();
                let (turn, zcc) = (self.turn, self.obj(src).zcc);
                self.lppa.maralen.retain(|e| e.3 == turn);
                for c in top {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone != Zone::Exile {
                        continue;
                    }
                    let o = self.obj_mut(c);
                    o.playable = Some((p, turn));
                    o.playable_cast_only = true; // "cast a spell": not a land
                    o.cast_free = true;
                    self.lppa.maralen.retain(|e| e.0 != c);
                    self.lppa.maralen.push((c, src, zcc, turn));
                }
            }
            LpPaEffect::ReturnBeheldCardToHand => {
                // The source card is the same card object from cast to battlefield (only its zcc
                // changes); the record is the cast that put it there.
                let Some(i) = self.lppa.beheld.iter().rposition(|e| e.0 == src) else {
                    return;
                };
                let (_, x, zcc) = self.lppa.beheld.remove(i);
                if self.obj(x).zone == Zone::Exile && self.obj(x).zcc == zcc {
                    self.move_to(x, Zone::Hand);
                }
            }
            LpPaEffect::MayExileElfCardFromYourGraveyard => {
                if self.lppa_elf_card_in_graveyard(p) {
                    self.ask(
                        p,
                        Decision::ExileFromGraveyard {
                            left: 1,
                            creature_only: false,
                            started: false,
                        },
                    );
                } else if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear(); // "If you do": nothing to exile
                }
            }
        }
    }

    /// `n` tokens `def` for the controller, as `Effect::CreateToken` makes them (replacements and
    /// "whenever a token enters" included).
    fn lppa_tokens(&mut self, item: &StackItem, legal: &[bool], def: usize, n: usize) {
        if n > 0 {
            let n = n.min(255) as u8;
            self.run_effect(
                item,
                legal,
                Effect::CreateToken {
                    who: Who::You,
                    def,
                    n,
                },
            );
        }
    }

    /// An Elf card (changelings included) in `p`'s graveyard.
    fn lppa_elf_card_in_graveyard(&self, p: PlayerId) -> bool {
        self.players[p]
            .graveyard
            .iter()
            .any(|&c| self.has_subtype(c, "Elf"))
    }

    /// Creakwood Safewright: "if there is an Elf card in your graveyard and this creature has a
    /// -1/-1 counter on it" (checked as it triggers and as it resolves, CR 603.4).
    pub(super) fn lppa_elf_and_minus_counter(&self, source: ObjId, controller: PlayerId) -> bool {
        self.lppa_elf_card_in_graveyard(controller)
            && self.obj(source).zone == Zone::Battlefield
            && self.obj(source).counters < 0
    }

    /// Harmonized Crescendo's type, chosen as `card` resolves: draws a card for each permanent its
    /// controller controls of that type. False for any other "choose a creature type".
    pub(super) fn lppa_crescendo_type_chosen(&mut self, card: ObjId, t: &str) -> bool {
        let resolving = self.resolving.as_ref().is_some_and(|r| r.item.source == card);
        if !resolving || !self.def_of(card).lp_pa.draw_per_chosen_type {
            return false;
        }
        let p = self.resolving.as_ref().expect("resolving").item.controller;
        let n = self.permanents(p).filter(|&x| self.has_subtype(x, t)).count();
        for _ in 0..n {
            self.draw(p);
        }
        true
    }

    /// `Decision::ExileFromGraveyard`'s picks: only Elf cards while Trystan, Penitent Culler's
    /// trigger resolves; any card otherwise (unchanged).
    pub(super) fn lppa_graveyard_exile_ok(&self, c: ObjId) -> bool {
        let trystan = self
            .resolving
            .as_ref()
            .is_some_and(|r| self.def_of(r.item.source).lp_pa.exile_elf_card);
        !trystan || self.has_subtype(c, "Elf")
    }

    /// Champions of the Perfect's cast options: one `CastWith` for each `sub` permanent `p` controls
    /// and each `sub` card in `p`'s hand other than the spell itself.
    pub(super) fn lppa_behold_options(&self, p: PlayerId, c: ObjId, sub: &str) -> Vec<(Action, CastMode)> {
        let mine = self.permanents(p).filter(|&x| self.has_subtype(x, sub));
        let in_hand = self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&x| x != c && self.has_subtype(x, sub));
        mine.chain(in_hand)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|x| (Action::CastWith(c, x), CastMode::with(x)))
            .collect()
    }

    /// As Champions of the Perfect's costs are paid: exiles the beheld card `x` and remembers it.
    /// False (nothing done) for any other spell.
    pub(super) fn lppa_behold_exile(&mut self, card: ObjId, x: Option<ObjId>) -> bool {
        let (Some(ExtraCost::LpPaBeholdAndExile(_)), Some(x)) = (&self.def_of(card).extra_cost, x) else {
            return false;
        };
        if matches!(self.obj(x).zone, Zone::Battlefield | Zone::Hand) {
            self.move_to(x, Zone::Exile);
            if self.obj(x).zone == Zone::Exile {
                let zcc = self.obj(x).zcc;
                self.lppa.beheld.push((card, x, zcc));
            }
        }
        true
    }

    /// Eclipsed Realms: "Spend this mana only to cast a spell of the chosen type or activate an
    /// ability of a source of the chosen type" (CR 106.6, 205.3).
    pub(super) fn lppa_chosen_type_mana_ok(&self, spell: PayFor, t: &str) -> bool {
        match spell {
            PayFor::Spell(c) => self.has_subtype(c, t),
            PayFor::Ability(src) => self.has_subtype(src, t),
            PayFor::Other | PayFor::OmenSpell(_) => false,
        }
    }

    /// Maralen's permission for exiled card `c` (true for a card it didn't exile): `p` controls
    /// that Maralen, it's still the same object, no spell was cast with it this turn, and `c`'s
    /// mana value is at most the Elves and Faeries `p` controls.
    pub(super) fn lppa_maralen_allows(&self, p: PlayerId, c: ObjId) -> bool {
        let turn = self.turn;
        let Some(&(_, m, zcc, t)) = self.lppa.maralen.iter().find(|e| e.0 == c) else {
            return true;
        };
        if t != turn {
            return true; // an older entry; the card's own permission decides
        }
        let o = self.obj(m);
        if o.zone != Zone::Battlefield || o.zcc != zcc || o.controller != p || self.lost_abilities(m) {
            return false;
        }
        if self
            .lppa
            .maralen_used
            .iter()
            .any(|&(x, z, u)| x == m && z == zcc && u == turn)
        {
            return false;
        }
        let kin = self
            .creatures(p)
            .filter(|&x| self.has_subtype(x, "Elf") || self.has_subtype(x, "Faerie"))
            .count();
        self.def_of(c).cost.mana_value() as usize <= kin
    }

    /// A spell `card` cast by `p`: if it was exiled with a Maralen this turn, that Maralen's "once
    /// each turn" is used.
    pub(super) fn lppa_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        let Some(&(_, m, zcc, _)) = self
            .lppa
            .maralen
            .iter()
            .find(|e| e.0 == card && e.3 == turn && self.obj(card).from_exile)
        else {
            return;
        };
        let _ = p;
        self.lppa.maralen.retain(|e| e.0 != card);
        self.lppa.maralen_used.retain(|e| e.2 == turn);
        self.lppa.maralen_used.push((m, zcc, turn));
    }
}
