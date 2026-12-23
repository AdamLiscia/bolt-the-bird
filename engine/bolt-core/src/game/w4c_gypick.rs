//! Push 4 core, lane gypick: cards and permanents picked as an effect resolves, cards returned by how
//! they got into the graveyard, and cards put into a library at a given place.
//!
//! - Picks ask [`Decision::LaneW4cGypick`]. The decision says what may be picked, and the options are
//!   worked out from the zones when they're needed, so it never names a hidden card.
//! - "Put there from the battlefield this turn" is the engine's own mark on each card
//!   (`Object::graveyard_from_battlefield`, `graveyard_turn`), set anew on every move into a graveyard:
//!   a card that left and came back another way doesn't count (CR 400.7).
//! - Cards go to their owner's library, whoever controlled them (CR 400.3).
//!
//! The hook on creatures dying is behind [`W4cGypickState::deaths`], set by the first card with
//! [`When::LaneW4cGypickDiedWithAttachments`]; the one on permanents leaving is behind
//! [`W4cGypickState::mana_values`], set by the first with [`W4cGypickEffect::PutLesserCreatureThenAura`].

use super::*;

/// Cards to pick from your graveyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGypickCard {
    Creature,
    LandOrElf,
    /// A creature card with the greatest power among them.
    GreatestPowerCreature,
}

/// Where a card picked from your graveyard goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGypickTo {
    Hand,
    /// It enters tapped.
    BattlefieldTapped,
}

/// Permanents you control to pick from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGypickYours {
    /// A creature other than the source.
    AnotherCreature,
    /// A green or white creature, the source included.
    GreenOrWhiteCreature,
    TappedLand,
}

/// How many cards of the library stay above the card put there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGypickAbove {
    N(u8),
    /// The spell's X.
    X,
}

/// This lane's effects ([`Effect::LaneW4cGypick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGypickEffect {
    /// Return a card like this from your graveyard; with `may`, you may decline. If there's none,
    /// `otherwise`.
    FromGraveyard {
        what: W4cGypickCard,
        to: W4cGypickTo,
        may: bool,
        otherwise: &'static [Effect],
    },
    /// Return a permanent like this that you control to its owner's hand. With `or_sacrifice`, you may
    /// decline, and then sacrifice the source.
    ReturnYours {
        what: W4cGypickYours,
        or_sacrifice: bool,
    },
    /// Put onto the battlefield under your control all creature cards in all graveyards that were put
    /// there from the battlefield this turn.
    AllThatDiedThisTurn,
    /// Return to the battlefield all permanent cards in your graveyard that were put there from the
    /// battlefield this turn. You choose what each Aura enters attached to (CR 303.4f).
    YoursThatDiedThisTurn,
    /// Return all land cards from your graveyard to the battlefield, then shuffle your graveyard into
    /// your library.
    ReturnLandsShuffleGraveyard,
    /// Exile the source, then return all artifact and creature cards in your graveyard that were put
    /// there from the battlefield this turn.
    ExileThisReturnYoursThatDied,
    /// You may sacrifice a Klingon or Warrior. If you do, return all other Klingon and Warrior creature
    /// cards from your graveyard to the battlefield.
    SacrificeForKlingonsAndWarriors,
    /// Return the source from the graveyard to the battlefield transformed under your control.
    ReturnThisTransformed,
    /// You may put a creature card you own with lesser mana value than the trigger's `extra` from your
    /// hand or the command zone onto the battlefield. If you do, return the source attached to it at the
    /// beginning of the next end step.
    PutLesserCreatureThenAura,
    /// For each token just created, you may attach an Equipment you control to it.
    MayEquipEachCreated,
    /// Return any number of the Aura cards that were attached to the trigger's creature from your
    /// graveyard attached to the creature in this slot, then attach any number of its Equipment.
    ReattachTo(u8),
    /// You may pay {2} and sacrifice an Aura attached to the source. When you do, the source's
    /// `When::Never` trigger, with the Aura as its `extra`.
    MayPaySacrificeAttachedAura,
    /// The rest of `MayPaySacrificeAttachedAura`, once {2} is paid.
    SacrificeAttachedAura,
    /// For each other attacking creature you control, a token copy of the trigger's `extra`, an Aura,
    /// attached to that creature.
    AuraCopyForEachOtherAttacker,
    /// The rest of `AuraCopyForEachOtherAttacker`: the tokens just created go on the next creature.
    AttachCreatedToNext,
    /// Put the permanent in this slot into its owner's library beneath that many cards; on the bottom,
    /// if there are fewer.
    IntoLibraryBeneath { slot: u8, above: W4cGypickAbove },
    /// Counter the spell in this slot; if it's countered this way, it goes to the bottom of its owner's
    /// library instead of the graveyard.
    CounterToBottom(u8),
    /// Put this spell on the bottom of its owner's library.
    ThisSpellToBottom,
    /// Put the source and each creature it's blocking on top of their owners' libraries, then those
    /// players shuffle.
    ThisAndBlockedShuffledAway,
    /// Exile the source from your graveyard and the top `n` cards of your library face down, shuffle
    /// that pile and put it on top of your library.
    ShuffleThisIntoTop(u8),
}

impl W4cGypickEffect {
    /// This as an [`Effect`]. The payload is shared, as `W3cAEffect::effect`'s.
    pub fn effect(self) -> Effect {
        static ALL: std::sync::Mutex<Vec<&'static W4cGypickEffect>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&e) = all.iter().find(|e| ***e == self) {
            return Effect::LaneW4cGypick(e);
        }
        let e: &'static W4cGypickEffect = Box::leak(Box::new(self));
        all.push(e);
        Effect::LaneW4cGypick(e)
    }
}

/// What [`Decision::LaneW4cGypick`] asks: `Pick` one, or `No` where it's optional.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGypickAsk {
    /// The card of your graveyard to return; with `may`, or `No`.
    FromGraveyard {
        what: W4cGypickCard,
        to: W4cGypickTo,
        may: bool,
    },
    /// The permanent to return to its owner's hand; with `or_sacrifice`, `No` sacrifices `source`.
    ReturnYours {
        what: W4cGypickYours,
        source: ObjId,
        zcc: u32,
        or_sacrifice: bool,
    },
    /// The Klingon or Warrior to sacrifice, or `No`.
    SacrificeKlingonOrWarrior,
    /// The Aura attached to `source` to sacrifice.
    SacrificeAttachedAura { source: ObjId },
    /// The creature card with mana value less than `below` to put onto the battlefield from your hand or
    /// the command zone, or `No`. `aura` follows it.
    PutLesserCreature { below: u32, aura: ObjId, zcc: u32 },
    /// The Equipment to attach to `token`, or `No`.
    EquipToken { token: ObjId },
    /// The next Aura card to return attached to `to`, or `No` when done. They were on `dead`.
    ReattachAura { to: ObjId, dead: ObjId, zcc: u32 },
    /// The next Equipment to attach to `to`, or `No` when done.
    ReattachEquipment { to: ObjId, dead: ObjId, zcc: u32 },
}

/// What was attached to a creature as it died.
#[derive(Clone, Debug)]
pub struct W4cGypickDeath {
    pub turn: u32,
    /// The creature, and its zone-change count once in the graveyard.
    pub dead: (ObjId, u32),
    /// The Auras and Equipment, with their zone-change counts on the battlefield.
    pub attached: Vec<(ObjId, u32)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cGypickState {
    /// A card with [`When::LaneW4cGypickDiedWithAttachments`] is in the game.
    pub deaths: bool,
    pub died: Vec<W4cGypickDeath>,
    /// A card with [`W4cGypickEffect::PutLesserCreatureThenAura`] is in the game.
    pub mana_values: bool,
    /// The mana value each permanent that left this turn had there (CR 608.2h: a copy's is what it
    /// copied): the turn, the object with its zone-change count once it left, and the value.
    pub left: Vec<(u32, ObjId, u32, u32)>,
    /// The creatures an effect still goes through, one by one.
    pub hosts: VecDeque<ObjId>,
}

impl Game {
    // ---- Picks ----

    fn w4c_gypick_options(&self, p: PlayerId, ask: W4cGypickAsk) -> Vec<ObjId> {
        match ask {
            W4cGypickAsk::FromGraveyard { what, .. } => {
                let mut cards: Vec<ObjId> = self.players[p].graveyard.clone();
                cards.retain(|&c| {
                    let t = self.def_of(c).types;
                    !self.is_token(c)
                        && match what {
                            W4cGypickCard::LandOrElf => t.land || self.has_subtype(c, "Elf"),
                            _ => t.creature,
                        }
                });
                if what == W4cGypickCard::GreatestPowerCreature {
                    let most = cards.iter().map(|&c| self.w4c_gypick_card_power(c)).max();
                    cards.retain(|&c| Some(self.w4c_gypick_card_power(c)) == most);
                }
                cards
            }
            W4cGypickAsk::ReturnYours { what, source, .. } => self
                .permanents(p)
                .filter(|&x| {
                    let t = self.types_of(x);
                    match what {
                        W4cGypickYours::AnotherCreature => t.creature && x != source,
                        W4cGypickYours::GreenOrWhiteCreature => {
                            let c = self.colors_of(x);
                            t.creature && (c[0] || c[4])
                        }
                        W4cGypickYours::TappedLand => t.land && self.obj(x).tapped,
                    }
                })
                .collect(),
            W4cGypickAsk::SacrificeKlingonOrWarrior => self
                .permanents(p)
                .filter(|&x| self.w4c_gypick_klingon_or_warrior(x) && !self.cant_be_sacrificed(x))
                .collect(),
            W4cGypickAsk::SacrificeAttachedAura { source } => self
                .permanents(p)
                .filter(|&x| self.w4c_gypick_attached(x, source) && self.has_subtype(x, "Aura"))
                .filter(|&x| !self.cant_be_sacrificed(x))
                .collect(),
            W4cGypickAsk::PutLesserCreature { below, .. } => {
                let mine = &self.players[p];
                mine.hand
                    .iter()
                    .chain(&mine.command)
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        self.obj(c).owner == p && d.types.creature && d.cost.mana_value() < below
                    })
                    .collect()
            }
            W4cGypickAsk::EquipToken { token } => self
                .permanents(p)
                .filter(|&x| self.has_subtype(x, "Equipment") && self.lpf_can_attach(x, token, p))
                .collect(),
            W4cGypickAsk::ReattachAura { to, dead, zcc } => self
                .w4c_gypick_were_attached(dead, zcc)
                .filter(|&(x, z)| {
                    let o = self.obj(x);
                    o.zone == Zone::Graveyard && o.zcc == z + 1 && o.owner == p && !self.is_token(x)
                })
                .map(|(x, _)| x)
                .filter(|&x| self.could_enchant(x, to, p))
                .collect(),
            W4cGypickAsk::ReattachEquipment { to, dead, zcc } => self
                .w4c_gypick_were_attached(dead, zcc)
                .filter(|&(x, z)| self.obj(x).zcc == z && self.has_subtype(x, "Equipment"))
                .map(|(x, _)| x)
                .filter(|&x| self.lpf_can_attach(x, to, p) && !self.w4c_gypick_attached(x, to))
                .collect(),
        }
    }

    /// The power of `c`, a card in a graveyard: what's printed, and for a `*` what it counts, which
    /// works in every zone (CR 604.3). "Gets +1/+0 for each" works only on the battlefield (CR 113.6).
    fn w4c_gypick_card_power(&self, c: ObjId) -> i32 {
        let printed = self.base_pt(c).0;
        let d = self.def_of(c);
        if !d.subsystems.w3c_a.star_power || d.subsystems.w3c_a.cda.is_some() {
            return printed; // `base_pt` has counted a `cda`
        }
        let mut n = self.opponents_graveyard_bonus(c) + self.lpv_power_bonus(c);
        if self.grpc.on {
            n += self.grpc11_power_bonus(c) - self.grpc7_pt_bonus(c); // not Gisa's to her Zombies
        }
        for s in d.statics.iter().filter(|s| s.scope == Scope::This) {
            if let Some(scale) = s.scale {
                n += s.power * self.w4c_gypick_star(scale, c);
            }
        }
        printed + n
    }

    /// What a `*` kept as a static with this scale is for `c`, a card in a graveyard ("you" is its owner).
    fn w4c_gypick_star(&self, scale: Scale, c: ObjId) -> i32 {
        let p = self.obj(c).owner;
        let mine = |f: &dyn Fn(ObjId) -> bool| self.permanents(p).filter(|&x| f(x)).count();
        let buried = |f: &dyn Fn(ObjId) -> bool| {
            let cards = self.players.iter().flat_map(|pl| pl.graveyard.iter());
            cards.filter(|&&x| f(x)).count()
        };
        let n = match scale {
            Scale::PerCreatureYouControl => self.creatures(p).count(),
            Scale::PerArtifactYouControl => mine(&|x| self.types_of(x).artifact),
            Scale::PerLandYouControl => mine(&|x| self.types_of(x).land),
            Scale::PerYouControlSubtype(sub) => mine(&|x| self.has_subtype(x, sub)),
            Scale::PerColorAmongYourPermanents => (0..5)
                .filter(|&k| self.permanents(p).any(|x| self.colors_of(x)[k]))
                .count(),
            Scale::PerCardInAllHands => self.players.iter().map(|pl| pl.hand.len()).sum(),
            Scale::PerCardInAllGraveyards => buried(&|_| true),
            Scale::PerCreatureCardInAllGraveyards | Scale::LpNCreatureCardsInAllGraveyards => {
                buried(&|x| self.types_of(x).creature)
            }
            Scale::LpNCrabsOozesHorrorsYouControl => self.lpn_scale(scale, c),
            Scale::LpPaInstantSorceryInYourGraveyard => self.players[p]
                .graveyard
                .iter()
                .filter(|&&x| self.types_of(x).instant || self.types_of(x).sorcery)
                .count(),
            Scale::LpDkSpiritsOrEnchantmentsYouControl => self.lpdk_spirits_or_enchantments(c),
            Scale::W3cA(count) => return self.w3ca_scale(count, c, c),
            _ => 0, // Sewer Nemesis: no player is chosen for a card that isn't on the battlefield
        };
        n as i32
    }

    fn w4c_gypick_klingon_or_warrior(&self, x: ObjId) -> bool {
        self.has_subtype(x, "Klingon") || self.has_subtype(x, "Warrior")
    }

    /// Whether `x` is attached to `to` now.
    fn w4c_gypick_attached(&self, x: ObjId, to: ObjId) -> bool {
        self.obj(x).attached_to == Some((to, self.obj(to).zcc))
    }

    fn w4c_gypick_were_attached(&self, dead: ObjId, zcc: u32) -> impl Iterator<Item = (ObjId, u32)> + '_ {
        self.w4c_gypick
            .died
            .iter()
            .filter(move |d| d.dead == (dead, zcc))
            .take(1)
            .flat_map(|d| d.attached.iter().copied())
    }

    /// Asks `p`, unless there's nothing to choose between.
    fn w4c_gypick_ask(&mut self, p: PlayerId, ask: W4cGypickAsk) {
        let options = self.w4c_gypick_options(p, ask);
        match options[..] {
            [] => self.w4c_gypick_picked(p, ask, None),
            [one] if !Game::w4c_gypick_optional(ask) => self.w4c_gypick_picked(p, ask, Some(one)),
            _ => self.ask(p, Decision::LaneW4cGypick(ask)),
        }
    }

    fn w4c_gypick_optional(ask: W4cGypickAsk) -> bool {
        match ask {
            W4cGypickAsk::SacrificeAttachedAura { .. } => false,
            W4cGypickAsk::FromGraveyard { may, .. } => may,
            W4cGypickAsk::ReturnYours { or_sacrifice, .. } => or_sacrifice,
            _ => true,
        }
    }

    /// `Decision::LaneW4cGypick`'s answers.
    pub(super) fn w4c_gypick_legal(&self, p: PlayerId, ask: W4cGypickAsk) -> Vec<Action> {
        let mut v: Vec<Action> = self
            .w4c_gypick_options(p, ask)
            .into_iter()
            .map(Action::Pick)
            .collect();
        if v.is_empty() || Game::w4c_gypick_optional(ask) {
            v.push(Action::No);
        }
        v
    }

    /// `p` answered `a`.
    pub(super) fn w4c_gypick_decide(&mut self, p: PlayerId, ask: W4cGypickAsk, a: Action) {
        let picked = match a {
            Action::Pick(x) => Some(x),
            _ => None,
        };
        self.w4c_gypick_picked(p, ask, picked);
    }

    /// `p` picked this, or nothing.
    fn w4c_gypick_picked(&mut self, p: PlayerId, ask: W4cGypickAsk, picked: Option<ObjId>) {
        match (ask, picked) {
            (W4cGypickAsk::FromGraveyard { to, .. }, Some(c)) => {
                if to == W4cGypickTo::BattlefieldTapped {
                    // It enters tapped (CR 614.1c), it isn't tapped after it enters.
                    self.grpd.enter_tapped.push(c);
                    self.move_to_under(c, p);
                    self.grpd.enter_tapped.retain(|&x| x != c);
                } else {
                    self.move_to(c, Zone::Hand);
                }
            }
            (W4cGypickAsk::ReturnYours { .. }, Some(x)) => self.move_to(x, Zone::Hand),
            (
                W4cGypickAsk::ReturnYours {
                    source,
                    zcc,
                    or_sacrifice: true,
                    ..
                },
                None,
            ) => {
                let o = self.obj(source);
                let here = o.zone == Zone::Battlefield && o.zcc == zcc && o.controller == p;
                if here && !self.cant_be_sacrificed(source) {
                    self.w4c_gypick_sacrifice(p, source);
                }
            }
            (W4cGypickAsk::SacrificeKlingonOrWarrior, Some(x)) => {
                self.w4c_gypick_sacrifice(p, x);
                let mut cards = self.players[p].graveyard.clone();
                cards.retain(|&c| {
                    c != x && self.def_of(c).types.creature && self.w4c_gypick_klingon_or_warrior(c)
                });
                self.w4c_gypick_enter(cards, p);
            }
            (W4cGypickAsk::SacrificeAttachedAura { source }, Some(x)) => {
                self.w4c_gypick_sacrifice(p, x);
                let triggers = &self.def_of(source).triggers;
                if let Some(n) = triggers.iter().position(|t| t.when == When::Never) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(x),
                        ..Game::casting(source, p)
                    });
                }
            }
            (W4cGypickAsk::PutLesserCreature { aura, zcc, .. }, Some(c)) => {
                self.move_to_under(c, p);
                let a = self.obj(aura);
                if self.obj(c).zone == Zone::Battlefield && a.zone == Zone::Graveyard && a.zcc == zcc {
                    // "The next end step": not one that has begun already (as Gift of Immortality's).
                    let begun = matches!(self.step, Step::End | Step::Cleanup);
                    let from = self.turn + begun as u32;
                    let host_zcc = self.obj(c).zcc;
                    self.lppa.end_attach.push((aura, zcc, c, host_zcc, from));
                }
            }
            (W4cGypickAsk::EquipToken { token }, picked) => {
                if let Some(x) = picked {
                    self.w4c_gypick_attach(x, token);
                }
                self.w4c_gypick_next_token(p);
            }
            (W4cGypickAsk::ReattachAura { to, dead, zcc }, picked) => {
                let mut next = W4cGypickAsk::ReattachEquipment { to, dead, zcc };
                if let Some(x) = picked {
                    let host_zcc = self.obj(to).zcc;
                    if self.put_aura_attached(x, to, host_zcc, p) {
                        next = ask;
                    }
                }
                self.w4c_gypick_ask(p, next);
            }
            (W4cGypickAsk::ReattachEquipment { to, .. }, Some(x)) => {
                self.w4c_gypick_attach(x, to);
                self.w4c_gypick_ask(p, ask);
            }
            (_, None) => {}
        }
    }

    // ---- Moves ----

    fn w4c_gypick_sacrifice(&mut self, p: PlayerId, x: ObjId) {
        self.move_to(x, Zone::Graveyard);
        self.sacrificed(x, p);
    }

    fn w4c_gypick_attach(&mut self, x: ObjId, to: ObjId) {
        let zcc = self.obj(to).zcc;
        let o = self.obj_mut(x);
        o.attached_to = Some((to, zcc));
        o.enchanted_player = None;
    }

    /// `cards` enter under `p`'s control, as one event.
    fn w4c_gypick_enter(&mut self, cards: Vec<ObjId>, p: PlayerId) {
        for &c in &cards {
            self.move_to_under(c, p);
        }
        let mut entered = cards;
        entered.retain(|&c| self.obj(c).zone == Zone::Battlefield);
        self.entered_together(&entered);
    }

    /// The cards of `q`'s graveyard put there from the battlefield this turn.
    fn w4c_gypick_died_this_turn(&self, q: PlayerId) -> Vec<ObjId> {
        let mut cards = self.players[q].graveyard.clone();
        cards.retain(|&c| {
            let o = self.obj(c);
            o.graveyard_from_battlefield && o.graveyard_turn == self.turn && !self.is_token(c)
        });
        cards
    }

    /// `x` goes into its owner's library with `above` cards above it, or on the bottom if there are
    /// fewer. A token or a commander that went elsewhere stays there.
    fn w4c_gypick_into_library(&mut self, x: ObjId, above: usize) {
        let owner = self.obj(x).owner;
        self.move_to(x, Zone::Library);
        let lib = &mut self.players[owner].library; // the top is the end
        if let Some(pos) = lib.iter().position(|&c| c == x) {
            lib.remove(pos);
            lib.insert(lib.len().saturating_sub(above), x);
        }
    }

    fn w4c_gypick_counter_to_bottom(&mut self, p: PlayerId, id: ObjId) {
        let Some(i) = self.targeted_item(id) else {
            return;
        };
        if self.uncounterable(id) {
            return; // it stays on the stack
        }
        if self.items[i].kind != StackKind::Spell {
            self.counter_from(id); // a copy ceases to exist (CR 707.10a)
            return;
        }
        let spell = self.items.remove(i);
        self.events.push(Event::Fizzled { source: id });
        if spell.flashback || self.take_any_graveyard_cast(id) {
            self.leave_stack(id, true); // exiled instead of going anywhere else (CR 702.34a)
        } else {
            self.w4c_gypick_into_library(id, usize::MAX);
        }
        if !self.lppa.watch.is_empty() {
            self.lppa_countered(p); // Baral (game/lp_pa.rs)
        }
    }

    // ---- Triggers ----

    /// `note_def_gates`: a card that asks what was attached to a creature that died.
    pub(super) fn w4c_gypick_note_def(&mut self, def: usize) {
        self.w4c_gypick.deaths |= self.defs[def]
            .triggers
            .iter()
            .any(|t| t.when == When::LaneW4cGypickDiedWithAttachments);
        let lesser = Effect::LaneW4cGypick(&W4cGypickEffect::PutLesserCreatureThenAura);
        self.w4c_gypick.mana_values |= self.defs[def]
            .triggers
            .iter()
            .any(|t| t.ability.effects.contains(&lesser));
    }

    /// Permanent `id` is about to leave the battlefield.
    #[cold]
    pub(super) fn w4c_gypick_note_leaving(&mut self, id: ObjId) {
        let o = self.obj(id);
        let value = if o.eternalized {
            0 // no mana cost
        } else {
            self.def_of(id).cost.mana_value()
        };
        let (turn, zcc) = (self.turn, o.zcc + 1);
        self.w4c_gypick.left.retain(|l| l.0 == turn);
        self.w4c_gypick.left.push((turn, id, zcc, value));
    }

    /// Creature `id`, `p`'s, just died; what was attached to it hasn't moved yet.
    #[cold]
    pub(super) fn w4c_gypick_creature_died(&mut self, id: ObjId, p: PlayerId) {
        let attached: Vec<(ObjId, u32)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to.is_some_and(|(c, _)| c == id))
            .filter(|&x| self.has_subtype(x, "Aura") || self.has_subtype(x, "Equipment"))
            .map(|x| (x, self.obj(x).zcc))
            .collect();
        if attached.is_empty() {
            return;
        }
        let mut watchers: Vec<ObjId> = self.permanents(p).collect();
        watchers.push(id);
        let mut found = false;
        for w in watchers {
            if self.lost_abilities(w) {
                continue;
            }
            for n in 0..self.def_of(w).triggers.len() {
                if self.def_of(w).triggers[n].when == When::LaneW4cGypickDiedWithAttachments {
                    found = true;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(id),
                        amount: self.obj(id).zcc as i32,
                        ..Game::casting(w, p)
                    });
                }
            }
        }
        if found {
            let turn = self.turn;
            self.w4c_gypick.died.retain(|d| d.turn == turn);
            let dead = (id, self.obj(id).zcc);
            self.w4c_gypick.died.push(W4cGypickDeath { turn, dead, attached });
        }
    }

    // ---- Effects ----

    /// Goes on to the next token that could get an Equipment.
    fn w4c_gypick_next_token(&mut self, p: PlayerId) {
        while let Some(token) = self.w4c_gypick.hosts.pop_front() {
            let ask = W4cGypickAsk::EquipToken { token };
            if !self.w4c_gypick_options(p, ask).is_empty() {
                self.w4c_gypick_ask(p, ask);
                return;
            }
        }
    }

    /// `effects` are the next ones of this resolution, in this order.
    fn w4c_gypick_queue(&mut self, effects: &[Effect]) {
        let r = self.resolving.as_mut().expect("resolving");
        for &e in effects.iter().rev() {
            r.remaining.push_front(e);
        }
    }

    pub(super) fn w4c_gypick_effect(&mut self, item: &StackItem, legal: &[bool], e: &W4cGypickEffect) {
        let p = item.controller;
        let src = item.source;
        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match *e {
            W4cGypickEffect::FromGraveyard {
                what,
                to,
                may,
                otherwise,
            } => {
                let ask = W4cGypickAsk::FromGraveyard { what, to, may };
                if self.w4c_gypick_options(p, ask).is_empty() {
                    self.w4c_gypick_queue(otherwise);
                } else {
                    self.w4c_gypick_ask(p, ask);
                }
            }
            W4cGypickEffect::ReturnYours { what, or_sacrifice } => {
                let source = src;
                self.w4c_gypick_ask(
                    p,
                    W4cGypickAsk::ReturnYours {
                        what,
                        source,
                        zcc,
                        or_sacrifice,
                    },
                );
            }
            W4cGypickEffect::AllThatDiedThisTurn => {
                let mut cards = Vec::new();
                for q in self.apnap() {
                    cards.extend(self.w4c_gypick_died_this_turn(q));
                }
                cards.retain(|&c| self.def_of(c).types.creature);
                self.w4c_gypick_enter(cards, p);
            }
            W4cGypickEffect::YoursThatDiedThisTurn => {
                let mut cards = self.w4c_gypick_died_this_turn(p);
                cards.retain(|&c| self.def_of(c).types.is_permanent());
                let (auras, others): (Vec<_>, Vec<_>) = cards
                    .into_iter()
                    .partition(|&c| self.def_of(c).aura || self.def_of(c).reanimating_aura);
                self.lpt_graveyard_permanents_enter(auras, others, Vec::new(), false);
            }
            W4cGypickEffect::ReturnLandsShuffleGraveyard => {
                let mut lands = self.players[p].graveyard.clone();
                lands.retain(|&c| self.def_of(c).types.land);
                self.w4c_gypick_enter(lands, p);
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
            }
            W4cGypickEffect::ExileThisReturnYoursThatDied => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.move_to(src, Zone::Exile);
                }
                let mut cards = self.w4c_gypick_died_this_turn(p);
                cards.retain(|&c| {
                    let t = self.def_of(c).types;
                    c != src && (t.artifact || t.creature)
                });
                self.w4c_gypick_enter(cards, p);
            }
            W4cGypickEffect::SacrificeForKlingonsAndWarriors => {
                self.w4c_gypick_ask(p, W4cGypickAsk::SacrificeKlingonOrWarrior);
            }
            W4cGypickEffect::ReturnThisTransformed => {
                // CR 712.14: only a double-faced card can return transformed.
                let o = self.obj(src);
                if o.zone == Zone::Graveyard && o.zcc == zcc && self.defs[o.def].back.is_some() {
                    self.obj_mut(src).transformed = true;
                    self.move_to_under(src, p);
                    if self.obj(src).zone != Zone::Battlefield {
                        self.obj_mut(src).transformed = false;
                    }
                }
            }
            W4cGypickEffect::PutLesserCreatureThenAura => {
                if let Some(dead) = item.extra {
                    // As it last was on the battlefield (CR 608.2h).
                    let died = |l: &&(u32, ObjId, u32, u32)| l.1 == dead && l.2 == item.amount as u32;
                    let left = self.w4c_gypick.left.iter().rev().find(died);
                    let below = left.map_or_else(|| self.def_of(dead).cost.mana_value(), |l| l.3);
                    self.w4c_gypick_ask(
                        p,
                        W4cGypickAsk::PutLesserCreature {
                            below,
                            aura: src,
                            zcc,
                        },
                    );
                }
            }
            W4cGypickEffect::MayEquipEachCreated => {
                self.w4c_gypick.hosts = self.last_created.iter().copied().collect();
                self.w4c_gypick_next_token(p);
            }
            W4cGypickEffect::ReattachTo(slot) => {
                if let (Some(to), Some(dead)) = (Game::slot_object(item, legal, slot), item.extra) {
                    let zcc = item.amount as u32;
                    self.w4c_gypick_ask(p, W4cGypickAsk::ReattachAura { to, dead, zcc });
                }
            }
            W4cGypickEffect::MayPaySacrificeAttachedAura => {
                const THEN: &[Effect] = &[Effect::LaneW4cGypick(&W4cGypickEffect::SacrificeAttachedAura)];
                let ask = W4cGypickAsk::SacrificeAttachedAura { source: src };
                if self.still_same_source(item) && !self.w4c_gypick_options(p, ask).is_empty() {
                    let cost = crate::mana::ManaCost::parse("{2}").expect("{2}");
                    self.w4c_gypick_queue(&[Effect::LaneW3cB(crate::effect::W3cBEffect::May {
                        who: crate::effect::W3cBWho::You,
                        act: crate::effect::W3cBAct::PayMana(cost),
                        then: THEN,
                        otherwise: &[],
                    })]);
                }
            }
            W4cGypickEffect::SacrificeAttachedAura => {
                self.w4c_gypick_ask(p, W4cGypickAsk::SacrificeAttachedAura { source: src });
            }
            W4cGypickEffect::AuraCopyForEachOtherAttacker => {
                let Some(aura) = item.extra else {
                    return;
                };
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                // A token that couldn't be attached isn't created (CR 303.4i).
                let hosts: VecDeque<ObjId> = attackers
                    .into_iter()
                    .filter(|&x| x != src && self.obj(x).controller == p && self.types_of(x).creature)
                    .filter(|&x| self.could_enchant(aura, x, p))
                    .collect();
                let copy = crate::effect::W3cTokens {
                    lki: true,
                    ..crate::effect::W3cTokens::of(crate::effect::W3cObjs::Extra)
                };
                for _ in 0..hosts.len() {
                    let attach = Effect::LaneW4cGypick(&W4cGypickEffect::AttachCreatedToNext);
                    self.w4c_gypick_queue(&[copy.effect(), attach]);
                }
                self.w4c_gypick.hosts = hosts;
            }
            W4cGypickEffect::AttachCreatedToNext => {
                if let Some(to) = self.w4c_gypick.hosts.pop_front() {
                    for t in self.last_created.clone() {
                        self.w4c_gypick_attach(t, to);
                    }
                }
            }
            W4cGypickEffect::IntoLibraryBeneath { slot, above } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let above = match above {
                            W4cGypickAbove::N(n) => n as usize,
                            W4cGypickAbove::X => item.x as usize,
                        };
                        self.w4c_gypick_into_library(x, above);
                    }
                }
            }
            W4cGypickEffect::CounterToBottom(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.w4c_gypick_counter_to_bottom(p, id);
                }
            }
            W4cGypickEffect::ThisSpellToBottom => {
                // A copy isn't a card, and a spell cast with flashback is exiled as it leaves the stack.
                let card = item.kind == StackKind::Spell && self.obj(src).zone == Zone::Stack;
                if card && !item.flashback {
                    if self.take_any_graveyard_cast(src) {
                        self.leave_stack(src, true);
                    } else {
                        self.w4c_gypick_into_library(src, usize::MAX);
                    }
                }
            }
            W4cGypickEffect::ThisAndBlockedShuffledAway => {
                let here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
                let mut gone: Vec<ObjId> = here.then_some(src).into_iter().collect();
                if let Some(k) = &self.combat {
                    // If the source is gone, what it was blocking as it left (CR 608.2h). A creature that
                    // left combat isn't being blocked, even if its card is back (CR 506.4, 400.7).
                    let blocked = k.blocks.iter().filter(|b| b.0 == src).map(|b| b.1);
                    gone.extend(blocked.filter(|x| k.attackers.contains(x)));
                }
                gone.retain(|&x| self.obj(x).zone == Zone::Battlefield);
                let mut owners: Vec<PlayerId> = Vec::new();
                for x in gone {
                    let owner = self.obj(x).owner;
                    self.put_on_top(x);
                    if !owners.contains(&owner) {
                        owners.push(owner);
                    }
                }
                for q in owners {
                    self.shuffle_library(q);
                }
            }
            W4cGypickEffect::ShuffleThisIntoTop(n) => {
                let o = self.obj(src);
                if o.zone != Zone::Graveyard || o.zcc != zcc || o.owner != p || self.is_token(src) {
                    return; // "If you do"
                }
                self.move_to(src, Zone::Exile);
                if self.obj(src).zone != Zone::Exile {
                    return;
                }
                // The other cards of the pile stay face down all along: they're shuffled where they are.
                self.put_on_top(src);
                let lib = &mut self.players[p].library;
                if lib.last() == Some(&src) {
                    let mut pile = lib.split_off(lib.len().saturating_sub(n as usize + 1));
                    self.rng.shuffle(&mut pile);
                    self.players[p].library.extend(pile);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CardDef, CommanderOptions};
    use std::sync::Arc;

    const LEADER: usize = 0;
    const BEAR: usize = 1;

    fn game() -> Game {
        let mut leader = CardDef::creature("Leader", "{9}", 1, 1, Keywords::NONE);
        leader.types.legendary = true;
        let bear = CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE);
        let deck = vec![BEAR; 99];
        let decks: Vec<&[usize]> = vec![&deck; 4];
        let commanders: Vec<&[usize]> = vec![&[LEADER]; 4];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        Game::new_commander_seats(Arc::new(vec![leader, bear]), &decks, &commanders, options, 7, 0)
    }

    /// Lost to Legend, which waits for its target filter.
    #[test]
    fn fourth_from_the_top_of_its_owners_library() {
        for (size, want) in [(50, 3), (3, 3), (1, 1), (0, 0)] {
            let mut g = game();
            g.players[2].library.truncate(size);
            let x = g.add_card(2, BEAR, Zone::Battlefield);
            g.objects[x.0 as usize].controller = 1;
            let src = g.add_card(0, BEAR, Zone::Battlefield);
            let item = StackItem {
                targets: vec![Chosen::Object(x, g.obj(x).zcc)],
                ..Game::casting(src, 0)
            };
            let above = W4cGypickAbove::N(3);
            g.w4c_gypick_effect(
                &item,
                &[true],
                &W4cGypickEffect::IntoLibraryBeneath { slot: 0, above },
            );
            let lib = &g.players[2].library;
            assert_eq!(lib.len(), size + 1);
            assert_eq!(lib.iter().rev().position(|&c| c == x), Some(want), "{size} cards");
        }
    }
}
