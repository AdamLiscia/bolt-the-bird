//! Pool-grow round 2 (lane PC): the engine pieces the round's 55 cards need (card text:
//! assets/CMD_oracle_ext.json; scripts: bolt-cards/src/scripts/pg_grow_r2_pc.rs; tests:
//! bolt-cards/tests/pg_grow_r2_pc.rs). Every static hook sits behind the per-game gate
//! [`GrowPcState::on`], which only a card with a [`crate::card::GrowPcExt`] piece turns on, so games
//! without these cards play exactly as before. Effects ([`GrowPcEffect`]) run only from these
//! cards' abilities.

use super::s16::ObjectsCost;
use super::*;
use crate::card::GrowPcExt;
use crate::effect::GrowPcEffect;

/// Pool-grow round 2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct GrowPcState {
    /// A card with a round 2 piece has been in this game (any zone, either face).
    pub on: bool,
    /// A creature-type choice asked as a round 2 ability resolves: (its source, the kind, a token
    /// def), as `GrowPcEffect::ChooseTypeThen`.
    pub type_choice: Option<(ObjId, u8, usize)>,
    /// Everything Comes to Dust spells cast: (the spell, its zcc on the stack, the creature types of
    /// the creatures that convoked it).
    pub convoked: Vec<(ObjId, u32, Vec<String>)>,
    /// The Unagi's ward—waterbend being paid: (the full cost, what it would counter).
    pub waterbend: Option<(ManaCost, ObjId)>,
    /// Winnowing mid-resolution: the players still to choose for, and the creatures chosen.
    pub winnow: Option<Winnow>,
    // ---- round 6 (game/gr_pc6.rs) ----
    /// Pit of Offerings' exiled cards: (the Pit, its zcc, the card, the card's zcc in exile).
    pub pit: Vec<(ObjId, u32, ObjId, u32)>,
    /// Keywords lost until end of turn: (the object, its zcc, the turn, the keywords).
    pub lost: Vec<(ObjId, u32, u32, Keywords)>,
    /// Haste until end of turn for a creature spell cast with Thundermane Dragon's permission:
    /// (the spell, its zcc on the stack, the turn), granted as it enters.
    pub haste_cast: Vec<(ObjId, u32, u32)>,
    /// Haste until end of turn: (the permanent, its zcc, the turn).
    pub haste: Vec<(ObjId, u32, u32)>,
    /// `Decision::PermanentsFromHandUpTo` for Anticausal Vestige: the mana value cap (it enters
    /// tapped).
    pub hand_mv_cap: Option<u32>,
    /// `Decision::MayCreatureFromHand` for Norwood Priestess: green only.
    pub green_only: bool,
    /// `Decision::SacrificeNonland` for Witherbloom Charm: any permanent.
    pub sacrifice_any: bool,
    /// `Decision::PickOneOf` for Stinging Study: the commander whose mana value is X.
    pub study: bool,
    /// The turn attackers were last declared (Norwood Priestess: "before attackers are declared").
    pub attackers_declared_turn: u32,
    /// Codie's "When you next cast a spell this turn": (you, the Codie, the turn).
    pub codie: Vec<(PlayerId, ObjId, u32)>,
    /// `Decision::PickOneOf` for Eladamri, Korvecdal: the card to reveal.
    pub korvecdal: bool,
    /// Finale of Promise (X 10 or more): cards whose spell is copied twice as it's cast.
    pub finale_copy: Vec<ObjId>,
    /// Finale of Promise's free-cast window: its cards are cast from the graveyard (both of them).
    pub finale_window: bool,
    /// Finale of Promise's copies are in `Game::pending_copies`, choosing targets one at a time.
    pub finale_copies: bool,
    // ---- round 7 (game/gr_pc7.rs) ----
    /// Afterlife 1 until end of turn: (the creature, its zcc, the turn, the card whose trigger
    /// makes the Spirit, that trigger, its controller).
    pub afterlife: Vec<(ObjId, u32, u32, ObjId, usize, PlayerId)>,
    /// Gaius van Baelsar's sacrifice in progress: 1 a creature token, 2 an enchantment (0: none).
    pub sac_kind: u8,
    /// Indoraptor's enrage being answered: (its source, the damage).
    pub indoraptor: Option<(ObjId, i32)>,
    /// Meathook Massacre II's "pay 3 life" being answered: (the card, who gets it, whether paying
    /// returns it).
    pub meathook: Option<(ObjId, PlayerId, bool)>,
    /// Temporal Extortion's offer: (the spell, the players still to be asked).
    pub extortion: Option<(ObjId, Vec<PlayerId>)>,
    /// Valakut Awakening's cards put on the bottom so far (`Decision::HandToBottom`).
    pub awakening: Option<u8>,
    /// Altar of the Wretched's "you may sacrifice a nontoken creature" being answered.
    pub altar: Option<ObjId>,
    /// Omenpath Journey's search in progress (its source).
    pub omenpath: Option<ObjId>,
    /// Cards exiled with an Omenpath Journey: (the Journey, its zcc, the card, the card's zcc).
    pub omenpath_cards: Vec<(ObjId, u32, ObjId, u32)>,
    /// Veilstone Amulet: (the player whose creatures are shielded, the turn).
    pub veilstone: Vec<(PlayerId, u32)>,
    /// Tinybones' window: cards that may be cast with mana of any type.
    pub tinybones: Vec<ObjId>,
    /// Zodiark's "sacrifices half" in progress (the Zodiark).
    pub zodiark: Option<ObjId>,
    /// Dragon's Approach's "you may exile" being answered (the spell).
    pub approach: Option<ObjId>,
    /// Knollspine Dragon's "you may discard your hand" being answered (cards to draw).
    pub knollspine: Option<i32>,
    /// Craft paid: (the crafted card, the total power, the keywords of the exiled cards).
    pub craft_paid: Vec<(ObjId, i32, Keywords)>,
    /// Crafted permanents: (the permanent, its zcc, the keywords it has).
    pub crafted: Vec<(ObjId, u32, Keywords)>,
    // ---- round 11 (game/gr_pc11.rs) ----
    /// Final Fortune's extra turns, by their place in `Game::extra_turns`: (that place, the
    /// player, the card whose trigger makes them lose, that trigger).
    pub doomed_extra: Vec<(usize, PlayerId, ObjId, u8)>,
    /// The doomed extra turn being taken: (its turn number, the player, the card, its trigger).
    pub doomed_turn: Vec<(u32, PlayerId, ObjId, u8)>,
    /// A choice in progress for a round 11 card (`Decision::May`, `Decision::PickOneOf`,
    /// `Decision::ChooseNumber` and the others round 11 reuses): what it's for.
    pub ask: Option<Ask11>,
    /// Apple of Eden's exiled cards: (the card, its zcc, the Apple, the player who may play it).
    pub apple: Vec<(ObjId, u32, ObjId, PlayerId)>,
    /// Tishana's Tidebinder: (the permanent, its zcc, the Tidebinder, its zcc).
    pub tidebound: Vec<(ObjId, u32, ObjId, u32)>,
    /// Flesh Duplicate's copies with vanishing: (the permanent, its zcc).
    pub vanishing: Vec<(ObjId, u32)>,
    /// Imposter Mech's Vehicle copies: (the permanent, its zcc, its crew number).
    pub mechs: Vec<(ObjId, u32, u8)>,
    /// Commandeer or Firestorm being cast while its cost's cards are picked: (the card, its mode).
    pub pending_cast: Option<(ObjId, CastMode)>,
}

/// What a round 11 choice in progress is for (see [`GrowPcState::ask`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Ask11 {
    /// Commandeer: the second blue card to exile (`Decision::PickOneOf`), for this spell.
    SecondBlue(ObjId),
    /// Firestorm: the cards still to discard for its cost.
    FirestormDiscard(ObjId, u8),
    /// Hidden Strings: tap or untap this permanent (`Decision::May`).
    TapOrUntap(ObjId),
    /// Necrodominance: how much life to pay (`Decision::ChooseNumber`).
    NecroLife,
    /// Praetor's Grasp: the card to exile from this opponent's library (`Decision::PickOneOf`).
    Grasp(PlayerId),
    /// Volatile Stormdrake: pay this much energy or sacrifice this creature (`Decision::May`).
    StormdrakeEnergy(ObjId, u32),
    /// Inti: discarding for its reflexive trigger (`Decision::DiscardReflexive`).
    IntiDiscard,
    /// Mind into Matter: the permanent card to put onto the battlefield tapped
    /// (`Decision::PermanentFromHandMvAtMost`).
    MindIntoMatter,
}

/// Winnowing's choices so far (see `GrowPcEffect::Winnowing`).
#[derive(Clone, Debug, Default)]
pub struct Winnow {
    pub chooser: PlayerId,
    pub left: Vec<PlayerId>,
    pub chosen: Vec<(PlayerId, ObjId)>,
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gate for a card
    /// with a round 2 piece, either face.
    pub(super) fn grpc_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| f.gr_pc != GrowPcExt::default();
        self.grpc.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// The round 2 permanents on the battlefield whose abilities apply, with `f` true.
    fn grpc_any(&self, f: impl Fn(&GrowPcExt) -> bool) -> bool {
        self.battlefield
            .iter()
            .any(|&x| f(&self.def_of(x).gr_pc) && !self.lost_abilities(x))
    }

    pub(super) fn grpc_effect(&mut self, item: &StackItem, legal: &[bool], e: GrowPcEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            GrowPcEffect::DamageEachCreaturePerCreature => {
                // Chain Reaction: X is counted as it resolves (CR 608.2h).
                let x = self
                    .battlefield
                    .iter()
                    .filter(|&&c| self.types_of(c).creature)
                    .count() as i32;
                let to = Recipient::EachCreature {
                    without_flying: false,
                };
                self.run_effect(
                    item,
                    legal,
                    Effect::Damage {
                        amount: x,
                        kicked: None,
                        to,
                    },
                );
            }
            GrowPcEffect::GainsInfectEot(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let (zcc, turn) = (self.obj(id).zcc, self.turn);
                        self.infect_until_eot.push((id, zcc, turn));
                    }
                }
            }
            GrowPcEffect::TapOpponentsCreatures => {
                let theirs: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.obj(x).controller != p)
                    .collect();
                for c in theirs {
                    self.become_tapped(c);
                }
            }
            GrowPcEffect::LoyaltyEachPlaneswalkerYouControl => {
                for w in self.permanents(p).collect::<Vec<_>>() {
                    if self.types_of(w).planeswalker {
                        let n = self.w4c_doublers_effect_puts(p, w, 1);
                        self.obj_mut(w).loyalty += n;
                        self.counters_placed(p, n);
                    }
                }
            }
            GrowPcEffect::TokenWithCounters { def, n } => {
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.add_counters(t, n as i32);
                }
            }
            GrowPcEffect::LandBecomesElementalPerEnchantment(slot) => {
                // Destiny Spinner: X is counted as it resolves (CR 608.2h) and doesn't change after.
                let x = self
                    .permanents(p)
                    .filter(|&c| self.types_of(c).enchantment)
                    .count() as i32;
                let e = Effect::SlotBecomesCreatureUntilEot {
                    slot,
                    power: x,
                    toughness: x,
                    subtype: "Elemental",
                    keywords: Keywords::TRAMPLE.with(Keywords::HASTE),
                };
                self.run_effect(item, legal, e);
            }
            GrowPcEffect::EshkiCast => {
                // "That spell's power": the creature spell's, as it is (on the stack) or was last.
                let power = item.extra.map_or(0, |s| self.power(s));
                self.run_effect(item, legal, Effect::CountersSelf { n: 1 });
                if power >= 4 {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                }
                if power >= 6 {
                    // Eshki's power after its counter (or as it last existed, CR 608.2h).
                    let amount = self.power(src);
                    let to = Recipient::EachOpponent;
                    self.run_effect(
                        item,
                        legal,
                        Effect::Damage {
                            amount,
                            kicked: None,
                            to,
                        },
                    );
                }
            }
            GrowPcEffect::RevealUntilOntoBattlefield { creature } => {
                // Raph & Mikey (a creature, tapped and attacking, CR 506.3a) and The Regalia (a land,
                // tapped); the rest on the bottom in a random order.
                let mut revealed = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[p].library.last() {
                    self.players[p].library.pop();
                    let t = self.def_of(c).types;
                    if (creature && t.creature) || (!creature && t.land) {
                        found = Some(c);
                        break;
                    }
                    revealed.push(c);
                }
                if let Some(c) = found {
                    self.players[p].library.push(c);
                    self.move_to(c, Zone::Battlefield);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                        if creature && self.combat.is_some() && self.types_of(c).creature {
                            if let Some(cb) = self.combat.as_mut() {
                                cb.attackers.push(c);
                            }
                            self.mppa_token_attacks(c, item); // more than two players: whom it attacks
                        }
                    }
                }
                self.rng.shuffle(&mut revealed);
                for c in revealed {
                    self.players[p].library.insert(0, c);
                }
            }
            GrowPcEffect::DiscoverSpellManaValue => {
                // Monstrous Vortex: "that spell's mana value" (CR 202.3: X counted on the stack).
                let Some(s) = item.extra else {
                    return;
                };
                let x = self
                    .items
                    .iter()
                    .find(|i| i.source == s && i.kind == StackKind::Spell)
                    .map_or(0, |i| i.x);
                let cost = self.def_of(s).cost;
                let mv = cost.mana_value() + cost.x as u32 * x as u32;
                self.discover(p, mv);
            }
            GrowPcEffect::CounterThenSpentIfWizard(slot) => {
                // Mana Sculpt: the mana spent to cast it (CR 601.2h), added at your next main phase
                // if you control a Wizard as it resolves.
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let wizard = self.permanents(p).any(|x| self.has_subtype(x, "Wizard"));
                    let spent = self.obj(id).mana_spent;
                    if wizard && spent > 0 {
                        let (turn, step) = (self.turn, self.step);
                        self.next_main_colorless.push((p, spent, turn, step));
                    }
                }
                self.run_effect(item, legal, Effect::Counter(slot));
            }
            GrowPcEffect::BelladonnaResolution => {
                // "If this is the first/second/third time this ability has resolved this turn."
                let turn = self.turn;
                let o = self.obj_mut(src);
                o.resolved_this_turn = if o.resolved_this_turn.0 == turn {
                    (turn, o.resolved_this_turn.1 + 1)
                } else {
                    (turn, 1)
                };
                let e = match o.resolved_this_turn.1 {
                    1 => Effect::GainLife { who: Who::You, n: 1 },
                    2 => Effect::Draw { who: Who::You, n: 1 },
                    3 => Effect::CountersAll { who: Who::You, n: 1 },
                    _ => return,
                };
                self.run_effect(item, legal, e);
            }
            GrowPcEffect::DoorsOfDurinReveal => {
                let Some(&c) = self.players[p].library.last() else {
                    return;
                };
                if !self.def_of(c).types.creature {
                    return; // revealed, stays on top
                }
                self.move_to(c, Zone::Battlefield);
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                self.obj_mut(c).tapped = true;
                if self.combat.is_some() && self.types_of(c).creature {
                    if let Some(cb) = self.combat.as_mut() {
                        cb.attackers.push(c); // CR 506.3a: attacking without being declared
                    }
                    self.mppa_token_attacks(c, item);
                }
                let zcc = self.obj(c).zcc;
                let mut k = Keywords::NONE;
                if self.permanents(p).any(|x| self.has_subtype(x, "Dwarf")) {
                    k = k.with(Keywords::TRAMPLE);
                }
                if self.permanents(p).any(|x| self.has_subtype(x, "Elf")) {
                    k = k.with(Keywords::HEXPROOF);
                }
                if k != Keywords::NONE {
                    self.until_your_next_turn.push((c, zcc, k, p));
                }
            }
            GrowPcEffect::FynnPoison => {
                if let Some(q) = item.about {
                    let n = self.vorinclex_scale(p, 2);
                    self.gain_poison(q, n, Some(src));
                    self.counters_placed(p, n);
                }
            }
            GrowPcEffect::ChooseTypeThen { kind, def } => {
                let options = self.creature_types_known_to(p);
                if !options.is_empty() {
                    self.grpc.type_choice = Some((src, kind, def));
                    self.ask(p, Decision::ChooseCreatureType { card: src, options });
                }
            }
            GrowPcEffect::TokenIfCastOffTurn { def } => {
                // "If it's not their turn" (an intervening if, CR 603.4): checked as it resolves.
                let caster = item.extra.map(|s| self.obj(s).controller);
                if caster.is_some_and(|q| q != self.active) {
                    self.run_effect(
                        item,
                        legal,
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n: 1,
                        },
                    );
                }
            }
            GrowPcEffect::ExileAllButConvokersKin => {
                let zcc = self.obj(src).zcc;
                let kin: Vec<String> = self
                    .grpc
                    .convoked
                    .iter()
                    .filter(|e| e.0 == src && e.1 == zcc)
                    .flat_map(|e| e.2.clone())
                    .collect();
                let all: Vec<ObjId> = self.battlefield.clone();
                for x in all {
                    let t = self.types_of(x);
                    let spared = t.creature && kin.iter().any(|k| self.has_subtype(x, k));
                    if ((t.creature && !spared) || t.artifact || t.enchantment)
                        && self.obj(x).zone == Zone::Battlefield
                    {
                        self.move_to(x, Zone::Exile);
                    }
                }
                self.grpc.convoked.retain(|e| e.0 != src);
            }
            GrowPcEffect::Winnowing => {
                let active = self.active;
                let mut left: Vec<PlayerId> = self.seats().filter(|&q| !self.has_left(q)).collect();
                left.sort_by_key(|&q| self.turn_dist(active, q));
                self.grpc.winnow = Some(Winnow {
                    chooser: p,
                    left,
                    chosen: Vec::new(),
                });
                self.grpc_winnow_next();
            }
            e @ (GrowPcEffect::AddGreenPerCreatureYouControl
            | GrowPcEffect::PitExile
            | GrowPcEffect::RedPerNamesakeInGraveyards
            | GrowPcEffect::ManaPerSacrificedMv { .. }
            | GrowPcEffect::TokensPerCounterOnSource { .. }
            | GrowPcEffect::LoseKeywordsEot { .. }
            | GrowPcEffect::MaySacrificePermanent
            | GrowPcEffect::ShallowGrave
            | GrowPcEffect::StingingStudy
            | GrowPcEffect::AnimistsAwakening
            | GrowPcEffect::PermanentFromHandMvAtMostLandsTapped
            | GrowPcEffect::GreenCreatureFromHand
            | GrowPcEffect::CountersOnYourCreaturesSourcePower
            | GrowPcEffect::DamageOpponentsAndTheirPlaneswalkersPerLandCard
            | GrowPcEffect::CodieNextSpell
            | GrowPcEffect::CodieExileUntilLesser
            | GrowPcEffect::RevealCreatureFromHandOrTop
            | GrowPcEffect::FinaleCast
            | GrowPcEffect::PrepareSourceWhenSlotHitsPlayer(_)) => self.grpc6_effect(item, legal, e),
            e @ (GrowPcEffect::AfterlifeYourCreaturesEot { .. }
            | GrowPcEffect::GrantCreatureTokensEot(_)
            | GrowPcEffect::TokenWithCountersPerLibraryCard { .. }
            | GrowPcEffect::TokensPerCreatureTargetPlayersControl { .. }
            | GrowPcEffect::ExileNamesakesForDragon
            | GrowPcEffect::TokensPerSpellManaValue { .. }
            | GrowPcEffect::ReturnTappedWithCounter(_)
            | GrowPcEffect::EachPlayerSacrificesKind(_)
            | GrowPcEffect::IndoraptorEnrage
            | GrowPcEffect::MillThenTokensPerManaValue { .. }
            | GrowPcEffect::DiscardHandDrawDamageToSlot(_)
            | GrowPcEffect::EachPlayerSacrificesSourceX
            | GrowPcEffect::MeathookYours
            | GrowPcEffect::MeathookTheirs
            | GrowPcEffect::ReanimateMvAtMostLifeGained(_)
            | GrowPcEffect::OmenpathSearch
            | GrowPcEffect::OmenpathPut
            | GrowPcEffect::BounceNonlandTargetPlayerControls(_)
            | GrowPcEffect::CasualtyCopy
            | GrowPcEffect::TemporalExtortion
            | GrowPcEffect::CastFromGraveyardAnyMana(_)
            | GrowPcEffect::HandToBottomDrawPlusOne
            | GrowPcEffect::ValakutCheck
            | GrowPcEffect::VeilstoneShield
            | GrowPcEffect::EachPlayerSearchTwoBasics(_)
            | GrowPcEffect::ZodiarkSacrificeHalf
            | GrowPcEffect::AltarSacrificeDrawMill
            | GrowPcEffect::CraftReturnTransformed) => self.grpc7_effect(item, legal, e),
            e @ (GrowPcEffect::DrawFourKeepX
            | GrowPcEffect::DrawXPutPermanentTapped
            | GrowPcEffect::ExtraTurnThenLose { .. }
            | GrowPcEffect::AppleExileHand(_)
            | GrowPcEffect::AppleOwnerDraws
            | GrowPcEffect::AppleReturn
            | GrowPcEffect::GainControlOfSpell(_)
            | GrowPcEffect::ExchangeSpellAndCreature
            | GrowPcEffect::CounterToHand(_)
            | GrowPcEffect::CounterIfManaValueX(_)
            | GrowPcEffect::TuckSpell(_)
            | GrowPcEffect::TidebinderCounter(_)
            | GrowPcEffect::StormdrakeExchange(_)
            | GrowPcEffect::MayTapOrUntap(_)
            | GrowPcEffect::PumpPerDiscardDrawOnHit { .. }
            | GrowPcEffect::MayDiscardReflexive { .. }
            | GrowPcEffect::ExileTopPlayableUntilNextEndStep
            | GrowPcEffect::DemonOrDeliriumAny
            | GrowPcEffect::PraetorsGrasp(_)
            | GrowPcEffect::PayAnyLifeDraw) => self.grpc11_effect(item, legal, e),
            GrowPcEffect::FightReflexiveOnExcess(n) => {
                let (Some(a), Some(b)) = (
                    Game::slot_object(item, legal, 0),
                    Game::slot_object(item, legal, 1),
                ) else {
                    return;
                };
                // CR 120.4a: excess is damage beyond lethal (1 from a deathtouch source).
                let before = self.obj(b).damage;
                let left = (self.toughness(b) - before).max(0);
                let lethal = if self.keywords(a).has(Keywords::DEATHTOUCH) {
                    left.min(1)
                } else {
                    left
                };
                self.run_effect(item, legal, Effect::FightBetween { a: 0, b: 1 });
                let dealt = self.obj(b).damage - before;
                if dealt > lethal {
                    self.run_effect(item, legal, Effect::Reflexive(n as usize));
                }
            }
        }
    }

    /// Mox Opal (metalcraft, CR 207.2c): `id`'s mana ability can't be activated with fewer
    /// artifacts than it asks for.
    pub(super) fn grpc_mana_blocked(&self, id: ObjId) -> bool {
        let need = self.def_of(id).gr_pc.mana_only_with_artifacts as usize;
        need > 0 && {
            let p = self.obj(id).controller;
            self.permanents(p).filter(|&x| self.types_of(x).artifact).count() < need
        }
    }

    /// Leyline of Punishment ("Damage can't be prevented.") and Frenzied Baloth ("Combat damage
    /// can't be prevented."), CR 615.12: prevention effects don't apply to this damage.
    pub(super) fn grpc_unpreventable(&self) -> bool {
        self.grpc_any(|g| g.damage_cant_be_prevented)
            || (self.in_combat_damage && self.grpc_any(|g| g.combat_damage_cant_be_prevented))
    }

    /// Destiny Spinner: "Creature and enchantment spells you control can't be countered." (the
    /// enchantment half; the creature half is `your_creature_spells_uncounterable`).
    pub(super) fn grpc_uncounterable(&self, id: ObjId) -> bool {
        self.types_of(id).enchantment
            && self.permanents(self.obj(id).controller).any(|x| {
                self.def_of(x).gr_pc.your_enchantment_spells_uncounterable && !self.lost_abilities(x)
            })
    }

    /// Hexing Squelcher: "Other creatures you control have 'Ward—Pay 2 life.'" (CR 702.21a): the
    /// ward life costs granted to creature `id`, one for each Squelcher.
    pub(super) fn grpc_granted_ward_life(&self, id: ObjId) -> Vec<i32> {
        if !self.types_of(id).creature {
            return Vec::new();
        }
        self.permanents(self.obj(id).controller)
            .filter(|&x| x != id && !self.lost_abilities(x))
            .map(|x| self.def_of(x).gr_pc.others_ward_life as i32)
            .filter(|&n| n > 0)
            .collect()
    }

    /// Sandwurm Convergence: "Creatures with flying can't attack you or planeswalkers you control."
    /// (CR 508.1c) Whether `attacker` may attack player `q` (or a planeswalker `q` controls).
    pub(super) fn grpc_cant_attack(&self, attacker: ObjId, q: PlayerId) -> bool {
        self.keywords(attacker).has(Keywords::FLYING)
            && self
                .permanents(q)
                .any(|x| self.def_of(x).gr_pc.flyers_cant_attack_you && !self.lost_abilities(x))
    }

    /// Vishgraz, the Doomhive: "+1/+1 for each poison counter your opponents have."
    pub(super) fn grpc_pt_bonus(&self, id: ObjId) -> i32 {
        if !self.def_of(id).gr_pc.pt_per_opponents_poison || self.lost_abilities(id) {
            return 0;
        }
        let c = self.obj(id).controller;
        self.opponents(c).map(|q| self.players[q].poison).sum()
    }

    /// Stranglehold: "Your opponents can't search libraries." A search decision `d` asked of `p`
    /// while an opponent of `p` controls one: the search finds nothing (as an unpaid Leonin
    /// Arbiter's), and "then shuffle" still happens.
    pub(super) fn grpc_search_locked(&mut self, p: PlayerId, d: &Decision) {
        if self.lppd_searched_library(p, d).is_none() {
            return;
        }
        let locked = self.opponents(p).any(|q| {
            self.permanents(q)
                .any(|x| self.def_of(x).gr_pc.opponents_cant_search && !self.lost_abilities(x))
        });
        if locked {
            self.lppd.arbiter_refused = Some(self.lppd_search_key(p));
        }
    }

    /// A permanent just entered: Slumbering Trudge's stun counters ("three minus X") and tapped
    /// entry (X ≤ 2), CR 614.1c.
    pub(super) fn grpc_entered(&mut self, id: ObjId) {
        if self.def_of(id).gr_pc.enters_stunned_three_minus_x {
            let x = self.obj(id).x as i32;
            let by = self.obj(id).controller;
            let n = self.w4c_doublers_effect_puts(by, id, (3 - x).max(0));
            self.counters_placed(by, n);
            let o = self.obj_mut(id);
            o.stun += n;
            if x <= 2 {
                o.tapped = true;
            }
        }
        self.grpc6_entered(id); // Thundermane Dragon's haste (game/gr_pc6.rs)
        self.grpc7_entered(id); // Indoraptor's bloodthirst X (game/gr_pc7.rs)
        self.grpc11_entered(id); // Spider-Punk's riot (game/gr_pc11.rs)
    }

    /// Tinder Wall: "target creature it's blocking" — `x` is blocked by `source` this combat.
    pub(super) fn grpc_blocked_by(&self, source: ObjId, x: ObjId) -> bool {
        self.combat
            .as_ref()
            .is_some_and(|c| c.blocks.iter().any(|&(b, a)| b == source && a == x))
    }
}

impl Game {
    /// Dictate of the Twin Gods: each one doubles every source's damage (CR 616.1: applied with
    /// the other doublers, after prevention).
    pub(super) fn grpc_damage_doubling(&self) -> i32 {
        let n = self
            .battlefield
            .iter()
            .filter(|&&x| self.def_of(x).gr_pc.doubles_all_damage && !self.lost_abilities(x))
            .count();
        1 << n.min(10)
    }

    /// Groundchuck & Dirtbag: how many extra {G} a land `p` taps for mana adds (a triggered mana
    /// ability, CR 605.1b, resolving at once).
    pub(super) fn grpc_lands_add_green(&self, p: PlayerId) -> usize {
        self.permanents(p)
            .filter(|&x| self.def_of(x).gr_pc.lands_tap_add_green && !self.lost_abilities(x))
            .count()
    }

    /// Vernal Equinox: card `c` is a creature or enchantment spell any player may cast as though it
    /// had flash.
    pub(super) fn grpc_flash(&self, c: ObjId) -> bool {
        let t = self.def_of(c).types;
        (t.creature || t.enchantment) && self.grpc_any(|g| g.creature_enchantment_flash_for_all)
    }

    /// March of the World Ooze: a creature its controller controls has base power and toughness
    /// 6/6 (layer 7b).
    pub(super) fn grpc_base_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let o = self.obj(id);
        (o.zone == Zone::Battlefield
            && self.types_of(id).creature
            && self
                .permanents(o.controller)
                .any(|x| self.def_of(x).gr_pc.your_creatures_base_six && !self.lost_abilities(x)))
        .then_some((6, 6))
    }

    /// `p` is losing life now: Valgavoth's "whenever an opponent loses life for the first time
    /// during each of their turns" (called before the loss is recorded for this turn).
    pub(super) fn grpc_life_loss(&mut self, p: PlayerId) {
        if p != self.active || self.life_lost_turn[p].0 == self.turn {
            return;
        }
        for q in self.opponents(p).collect::<Vec<_>>() {
            for v in self.permanents(q).collect::<Vec<_>>() {
                let n = self.def_of(v).gr_pc.first_life_loss_on_their_turn_trigger;
                if n > 0 && !self.lost_abilities(v) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n as usize - 1),
                        about: Some(p),
                        ..Game::casting(v, q)
                    });
                }
            }
        }
    }

    /// The creature type chosen as a round 2 ability resolves (Kindred Charge, Orcrist): false for
    /// any other "choose a creature type".
    pub(super) fn grpc_type_chosen(&mut self, card: ObjId, t: &str) -> bool {
        let Some((src, kind, def)) = self.grpc.type_choice else {
            return false;
        };
        let Some(r) = self.resolving.as_ref() else {
            return false;
        };
        if src != card || r.item.source != card {
            return false;
        }
        self.grpc.type_choice = None;
        let item = r.item.clone();
        let p = item.controller;
        let mine: Vec<ObjId> = self.creatures(p).filter(|&c| self.has_subtype(c, t)).collect();
        match kind {
            0 => {
                // Kindred Charge: a token copy of each, with haste, exiled at the next end step.
                for c in mine {
                    let one = StackItem {
                        targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                        ..item.clone()
                    };
                    self.copies_exile_at_end(&one, &[true], 0, 1);
                }
            }
            _ => {
                let n = mine.len().min(u8::MAX as usize) as u8;
                if n > 0 {
                    self.run_effect(
                        &item,
                        &[],
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n,
                        },
                    );
                }
            }
        }
        true
    }

    /// The Unagi's ward—waterbend {N} being asked (the resolving item is its ward trigger).
    fn grpc_waterbend_ward(&self) -> Option<ObjId> {
        self.resolving
            .as_ref()
            .filter(|r| matches!(r.item.kind, StackKind::Ward { .. }))
            .map(|r| r.item.source)
            .filter(|&s| self.def_of(s).gr_pc.ward_waterbend)
    }

    /// `p`'s untapped artifacts and creatures not in `chosen`: each can be tapped to pay {1} of a
    /// waterbend cost (CR 702.21a ward; waterbend: "you can tap your untapped artifacts and creatures
    /// to help pay. Each one pays for {1}").
    fn grpc_waterbend_helpers(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| !chosen.contains(&x) && !self.obj(x).tapped)
            .filter(|&x| self.types_of(x).artifact || self.types_of(x).creature)
            .collect()
    }

    /// Whether `p` can still pay `cost` with `tapped` tapped for waterbend (each paying {1}), more
    /// helpers and mana paying the rest.
    fn grpc_waterbend_payable(&self, p: PlayerId, cost: &ManaCost, tapped: &[ObjId]) -> bool {
        if tapped.len() > cost.generic as usize {
            return false;
        }
        let mut g = self.clone();
        for &h in tapped {
            g.obj_mut(h).tapped = true;
        }
        let mut c = *cost;
        c.generic -= tapped.len() as u8;
        if g.can_pay(p, &c, None) {
            return true;
        }
        // More helpers: those that aren't mana sources first (tapping one never costs mana).
        let sources: Vec<ObjId> = g.untapped_sources(p).into_iter().map(|e| e.0).collect();
        let mut more = g.grpc_waterbend_helpers(p, tapped);
        more.sort_by_key(|x| sources.contains(x));
        for k in 1..=more.len().min(c.generic as usize) {
            let mut h = g.clone();
            for &x in &more[..k] {
                h.obj_mut(x).tapped = true;
            }
            let mut rest = c;
            rest.generic -= k as u8;
            if h.can_pay(p, &rest, None) {
                return true;
            }
        }
        false
    }

    /// `Decision::PayWard`'s Yes for the Unagi's ward: offered if mana and helpers can pay.
    pub(super) fn grpc_ward_payable(&self, p: PlayerId, cost: &ManaCost) -> Option<bool> {
        if !self.grpc.on {
            return None;
        }
        if let Some(life) = self.grpc7_ward_life() {
            // Gisa: "Ward—{2}, Pay 2 life." (CR 119.4: life can be paid only if you have it)
            return Some(self.players[p].life >= life && self.can_pay(p, cost, None));
        }
        self.grpc_waterbend_ward()
            .is_some()
            .then(|| self.grpc_waterbend_payable(p, cost, &[]))
    }

    /// `Decision::PayWard` answered Yes for the Unagi's ward: the payer picks the artifacts and
    /// creatures to tap (`Decision::PayWithObjects`, `ObjectsCost::GrPcWaterbend`), then mana pays
    /// the rest. False for any other ward.
    pub(super) fn grpc_pay_ward(&mut self, p: PlayerId, cost: &ManaCost, against: ObjId) -> bool {
        if !self.grpc.on {
            return false;
        }
        if let Some(life) = self.grpc7_ward_life() {
            self.pay_mana(p, cost, None); // Gisa: both parts (game/gr_pc7.rs)
            self.pay_life(p, life);
            return true;
        }
        let Some(source) = self.grpc_waterbend_ward() else {
            return false;
        };
        if cost.generic == 0 || self.grpc_waterbend_helpers(p, &[]).is_empty() {
            self.pay_mana(p, cost, None);
            return true;
        }
        self.grpc.waterbend = Some((*cost, against));
        let need = cost.generic;
        self.ask(
            p,
            Decision::PayWithObjects {
                source,
                cost: ObjectsCost::GrPcWaterbend,
                chosen: Vec::new(),
                need,
            },
        );
        true
    }

    /// `Decision::PayWithObjects` for waterbend: the helpers `p` may tap next (each leaving the cost
    /// payable).
    pub(super) fn grpc_waterbend_options(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        let Some((cost, _)) = self.grpc.waterbend else {
            return Vec::new();
        };
        self.grpc_waterbend_helpers(p, chosen)
            .into_iter()
            .filter(|&x| {
                let mut t = chosen.to_vec();
                t.push(x);
                self.grpc_waterbend_payable(p, &cost, &t)
            })
            .collect()
    }

    /// Waterbend's `Yes` (done tapping; mana pays the rest): offered if mana alone pays the rest.
    pub(super) fn grpc_waterbend_done_ok(&self, p: PlayerId, cost: ObjectsCost, chosen: &[ObjId]) -> bool {
        let (ObjectsCost::GrPcWaterbend, Some((full, _))) = (cost, self.grpc.waterbend) else {
            return false;
        };
        let mut g = self.clone();
        for &h in chosen {
            g.obj_mut(h).tapped = true;
        }
        let mut c = full;
        c.generic -= chosen.len().min(c.generic as usize) as u8;
        g.can_pay(p, &c, None)
    }

    /// Answers waterbend's `Decision::PayWithObjects`: `Pick` taps one more (paying once all of the
    /// generic part is tapped for), `Yes` pays the rest with mana, `No` doesn't pay (the ward
    /// counters the spell or ability).
    pub(super) fn grpc_waterbend_answer(
        &mut self,
        p: PlayerId,
        source: ObjId,
        mut chosen: Vec<ObjId>,
        need: u8,
        a: Action,
    ) {
        let Some((cost, against)) = self.grpc.waterbend else {
            return;
        };
        match a {
            Action::Pick(x) => {
                chosen.push(x);
                if chosen.len() < need as usize {
                    self.ask(
                        p,
                        Decision::PayWithObjects {
                            source,
                            cost: ObjectsCost::GrPcWaterbend,
                            chosen,
                            need,
                        },
                    );
                    return;
                }
            }
            Action::Yes => {}
            _ => {
                self.grpc.waterbend = None;
                self.counter_from(against);
                return;
            }
        }
        self.grpc.waterbend = None;
        for &h in &chosen {
            self.become_tapped(h);
        }
        let mut c = cost;
        c.generic -= chosen.len().min(c.generic as usize) as u8;
        self.pay_mana(p, &c, None);
    }
}

impl Game {
    /// Dazzling Theater: `p` controls one with its left door unlocked, and `c` is a creature spell.
    pub(super) fn grpc_room_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).types.creature
            && self.permanents(p).any(|x| {
                self.def_of(x).gr_pc.room_creature_spells_convoke
                    && self.door_applies(x, 0)
                    && !self.lost_abilities(x)
            })
    }

    /// Prop Room: `o` controls one with its right door unlocked.
    pub(super) fn grpc_room_untap(&self, o: PlayerId) -> bool {
        self.permanents(o).any(|x| {
            self.def_of(x).gr_pc.room_untap_on_others_untap
                && self.door_applies(x, 1)
                && !self.lost_abilities(x)
        })
    }

    /// The creatures that could convoke `c` for `p` now: untapped, not mana sources (CR 702.51a).
    pub(super) fn grpc_convoke_candidates(&self, p: PlayerId, c: ObjId) -> Vec<ObjId> {
        let sources: Vec<ObjId> = self.untapped_sources(p).into_iter().map(|e| e.0).collect();
        self.creatures(p)
            .filter(|&x| x != c && !self.obj(x).tapped && !sources.contains(&x))
            .collect()
    }

    /// After paying for `c`: those of `before` now tapped convoked it; their creature types are
    /// remembered as they were then (CR 702.51c, last known information).
    pub(super) fn grpc_note_convokers(&mut self, c: ObjId, before: Vec<ObjId>) {
        if self.w3cf.on {
            self.w3cf_note_convokers(c, &before); // Lethal Scheme (game/w3c_f.rs)
        }
        let mut types: Vec<String> = Vec::new();
        for x in before {
            if self.obj(x).tapped {
                types.extend(
                    self.def_of(x)
                        .subtypes
                        .iter()
                        .filter(|s| self.has_subtype(x, s))
                        .cloned(),
                );
            }
        }
        types.sort();
        types.dedup();
        let zcc = self.obj(c).zcc;
        let live: Vec<bool> = self
            .grpc
            .convoked
            .iter()
            .map(|e| self.obj(e.0).zcc == e.1)
            .collect();
        let mut i = 0;
        self.grpc.convoked.retain(|_| {
            i += 1;
            live[i - 1]
        });
        self.grpc.convoked.push((c, zcc, types));
    }

    /// Winnowing: ask the chooser about the next player with a creature, or finish.
    fn grpc_winnow_next(&mut self) {
        loop {
            let Some(w) = self.grpc.winnow.as_mut() else {
                return;
            };
            let Some(q) = w.left.first().copied() else {
                break;
            };
            let chooser = w.chooser;
            let cards: Vec<ObjId> = self.creatures(q).collect();
            if cards.is_empty() {
                self.grpc.winnow.as_mut().expect("winnow").left.remove(0);
                continue;
            }
            self.ask(
                chooser,
                Decision::PickOneOf {
                    cards,
                    to_hand: false,
                },
            );
            return;
        }
        let w = self.grpc.winnow.take().expect("winnow");
        for (q, keep) in w.chosen {
            let doomed: Vec<ObjId> = self
                .creatures(q)
                .filter(|&x| x != keep && !self.shares_creature_type(x, keep))
                .filter(|&x| !self.cant_be_sacrificed(x))
                .collect();
            for x in doomed {
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, q);
            }
        }
    }

    /// Winnowing: the chooser picked `c` for the next player.
    pub(super) fn grpc_winnow_picked(&mut self, c: ObjId) {
        if let Some(w) = self.grpc.winnow.as_mut() {
            if !w.left.is_empty() {
                let q = w.left.remove(0);
                w.chosen.push((q, c));
            }
        }
        self.grpc_winnow_next();
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    /// Whether creatures `a` and `b` share a creature type (changelings have all).
    fn shares_creature_type(&self, a: ObjId, b: ObjId) -> bool {
        if self.w4c_becomes2.on && self.w4c_becomes2_share(a, b) {
            return true; // game/w4c_becomes2.rs
        }
        self.def_of(a)
            .subtypes
            .iter()
            .any(|s| self.has_subtype(a, s) && self.has_subtype(b, s))
            || self
                .def_of(b)
                .subtypes
                .iter()
                .any(|s| self.has_subtype(b, s) && self.has_subtype(a, s))
            || (self.w4ty.on && self.w4ty_share_type(a, b)) // game/w4c_type.rs
    }
}

impl Game {
    /// Combat damage from `a` to a player just made the triggers from `before` on: Fynn's triggers
    /// trigger only if the creature had deathtouch as the damage was dealt (CR 603.2: the event is
    /// checked as it happens), each recording the player hit.
    pub(super) fn grpc_combat_hit(&mut self, before: usize, a: ObjId) {
        let deathtouch = self.keywords(a).has(Keywords::DEATHTOUCH);
        let hit = self.defending_player(a);
        let mut i = before;
        while i < self.triggered.len() {
            if self.def_of(self.triggered[i].source).gr_pc.deathtouch_hits_poison {
                if !deathtouch {
                    self.triggered.remove(i);
                    continue;
                }
                self.triggered[i].about = Some(hit);
            }
            i += 1;
        }
    }
}
