//! Push 4 core, lane toplib: cards that look at, name, search for or exile library cards
//! ([`Effect::LaneW4cToplib`]). Looks that game/w4c_p4.rs can already do (Saheeli's Directive) are
//! scripted with it.
//!
//! # Rules
//! - Moonlight Bargain: each card is decided on its own, one payment of 2 life for each kept (CR
//!   119.4: only with 2 life or more, and never while the life total can't change).
//! - Mayael: a power the card defines itself (`*`) is counted in the library too (CR 208.2a), what it
//!   only gets on the battlefield isn't.
//! - Predict: naming comes before the mill (CR 608.2c). The names offered are those of cards the
//!   player can see, and of their own library if that's the one milled; `No` is any other name. A card
//!   milled is looked at in whichever zone it went to (CR 701.17c). A name from the library is
//!   offered by a stand-in object (zone `Gone`), never by the card itself: picking from the library's
//!   own cards would tell `Game::determinize` to leave each where it is, and so what is on top.
//! - Technomancer: the cards enter together (CR 603.6a), any in the graveyard as this resolves, the
//!   just milled ones included.
//! - Strata Scythe: the exiled card is remembered in `Game::exiled_with`, for this Scythe only (CR
//!   400.7), and counts only while it's in exile. The lands counted are everyone's.
//! - Scattering Stroke: an Adventure, Omen or split card counts by the half it was cast as (CR 716.3b,
//!   721.3b, 202.3d); the mana comes from a delayed triggered ability (CR 603.7), which uses the
//!   stack, at the start of the player's next main phase, whichever one that is.
//!
//! Hooks in game.rs run only in a game with a card that needs them ([`W4cToplibState::on`]), or while
//! something of this lane's is waiting.

use super::*;

/// Lane toplib's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cToplibEffect {
    /// "Look at the top `n` cards of your library. You may put a creature card with power `power` or
    /// greater from among them onto the battlefield. Put the rest on the bottom of your library in any
    /// order."
    LookForCreaturePower { n: u8, power: i32 },
    /// "Look at the top `n` cards of your library. For each card, put that card into your graveyard
    /// unless you pay `life` life. Then put the rest into your hand."
    LookPayLifeForEach { n: u8, life: i32 },
    /// "Choose a card name", for the mill of the player in this slot.
    ChooseNameForMill(u8),
    /// The player in this slot mills a card. If it has the chosen name, you draw `hit` cards;
    /// otherwise `miss`.
    MillNamedDraw { slot: u8, hit: u8, miss: u8 },
    /// "Return any number of artifact creature cards with total mana value `n` or less from your
    /// graveyard to the battlefield."
    ReturnArtifactCreatures(u8),
    /// The card a `SearchTo::LpPdHold` search just before found: onto the battlefield if it has this
    /// name, otherwise into your hand.
    FoundToBattlefieldIfNamed(&'static str),
    /// The card a `SearchTo::LpPdHold` search just before found: exiled, imprinted on the source.
    ImprintFound,
    /// Shuffle your library, then exile as many cards from the top as energy was just paid
    /// (`W3cHEffect::MayPayAnyEnergy`). You may play one of them without paying its mana cost.
    ShuffleExilePaidPlayOneFree,
    /// Remembers the mana value of the spell in this slot, before something counters it.
    NoteManaValue(u8),
    /// "At the beginning of your next main phase, ...": the source's trigger of this index (written
    /// with `When::Never`), its amount what `NoteManaValue` remembered.
    AtNextMain { trigger: usize },
    /// Add that much {C}: the trigger's amount.
    AddColorlessAmount,
}

/// The question a `Decision::LookPick` of this lane asks ([`Pick::W4cToplib`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cToplibAsk {
    /// Which creature card with at least this power to put onto the battlefield, if any.
    CreaturePower(i32),
    /// Pay this much life to keep which card? `No`: the rest go to the graveyard.
    PayLifeToKeep(i32),
    /// The name of which of these cards? `No`: a name that isn't here.
    CardName,
    /// Return which card, total mana value at most this? `No`: no more.
    TotalManaValue(u8),
}

#[derive(Clone, Debug)]
struct Asking {
    ask: W4cToplibAsk,
    player: PlayerId,
    cards: Vec<ObjId>,
    chosen: Vec<ObjId>,
}

/// A trigger for a player's next main phase.
#[derive(Clone, Debug)]
struct NextMain {
    source: ObjId,
    player: PlayerId,
    trigger: usize,
    amount: i32,
}

/// Lane toplib's state ([`Game::w4c_toplib`]).
#[derive(Clone, Debug, Default)]
pub struct W4cToplibState {
    /// Some object in the game has been a card with this lane's `When`. Never cleared.
    pub on: bool,
    now: Option<Asking>,
    name: Option<String>,
    mana_value: i32,
    next_main: Vec<NextMain>,
    /// Predict's stand-ins for names in a library, kept for the next one.
    stand_ins: Vec<ObjId>,
    /// Predict's question is about the asked player's own library.
    own_library: bool,
}

impl Game {
    pub(super) fn w4c_toplib_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cToplibEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cToplibEffect::LookForCreaturePower { n, power } => {
                self.w4c_toplib_look(p, n, W4cToplibAsk::CreaturePower(power));
            }
            W4cToplibEffect::LookPayLifeForEach { n, life } => {
                self.w4c_toplib_look(p, n, W4cToplibAsk::PayLifeToKeep(life));
            }
            W4cToplibEffect::ChooseNameForMill(slot) => {
                self.w4c_toplib.name = None;
                let q = Self::w4c_toplib_slot_player(item, legal, slot);
                self.w4c_toplib.own_library = q == Some(p);
                if q == Some(p) {
                    self.w4c_toplib_prepare(p);
                }
                let cards = self.w4c_toplib_names(p);
                if !cards.is_empty() {
                    self.w4c_toplib_ask(p, cards, W4cToplibAsk::CardName);
                }
            }
            W4cToplibEffect::MillNamedDraw { slot, hit, miss } => {
                let name = self.w4c_toplib.name.take();
                let Some(q) = Self::w4c_toplib_slot_player(item, legal, slot) else {
                    return;
                };
                let milled = self.mill(q, 1);
                let found = name.is_some_and(|n| milled.iter().any(|&c| self.def_of(c).name == n));
                let n = if found { hit } else { miss };
                self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
            }
            W4cToplibEffect::ReturnArtifactCreatures(n) => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        d.types.artifact && d.types.creature && d.cost.mana_value() <= u32::from(n)
                    })
                    .collect();
                if !cards.is_empty() {
                    self.w4c_toplib_ask(p, cards, W4cToplibAsk::TotalManaValue(n));
                }
            }
            W4cToplibEffect::FoundToBattlefieldIfNamed(name) => {
                for c in std::mem::take(&mut self.lppd.held) {
                    let there = self.def_of(c).name == name;
                    self.move_to(c, if there { Zone::Battlefield } else { Zone::Hand });
                }
            }
            W4cToplibEffect::ImprintFound => {
                for c in std::mem::take(&mut self.lppd.held) {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let scythe = item.source_zcc.unwrap_or(self.obj(src).zcc);
                        let zcc = self.obj(c).zcc;
                        self.exiled_with.push((src, scythe, c, zcc));
                    }
                }
            }
            W4cToplibEffect::ShuffleExilePaidPlayOneFree => {
                let n = self.w3ch.removed.max(0);
                if n == 0 {
                    return;
                }
                self.shuffle_library(p);
                let top: Vec<ObjId> = {
                    let library = self.players[p].library.iter().rev();
                    library.take(n as usize).copied().collect()
                };
                let mut exiled = Vec::new();
                for c in top {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        exiled.push(c);
                    }
                }
                if exiled.is_empty() {
                    return;
                }
                // As `Game::open_hideaway_free_cast`: "play one of them", a land as a land play.
                for c in exiled {
                    self.obj_mut(c).cast_free = true;
                    self.free_casts.push(c);
                }
                self.free_casts_one = true;
                self.free_casts_lands = true;
                self.free_caster = p;
            }
            W4cToplibEffect::NoteManaValue(slot) => {
                self.w4c_toplib.mana_value = 0;
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w4c_toplib.mana_value = self.w4c_toplib_spell_mv(c) as i32;
                }
            }
            W4cToplibEffect::AtNextMain { trigger } => {
                let amount = self.w4c_toplib.mana_value;
                self.w4c_toplib.next_main.push(NextMain {
                    source: src,
                    player: p,
                    trigger,
                    amount,
                });
            }
            W4cToplibEffect::AddColorlessAmount => {
                for _ in 0..item.amount {
                    self.players[p].pool.push(ManaSource {
                        colorless: true,
                        ..ManaSource::default()
                    });
                }
            }
        }
    }

    fn w4c_toplib_slot_player(item: &StackItem, legal: &[bool], slot: u8) -> Option<PlayerId> {
        let legal = legal.get(slot as usize).copied().unwrap_or(false);
        match item.targets.get(slot as usize) {
            Some(&Chosen::Player(q)) if legal => Some(q),
            _ => None,
        }
    }

    /// Looks at the top `n` cards. Asked even when nothing can be picked: the player sees the cards.
    fn w4c_toplib_look(&mut self, p: PlayerId, n: u8, ask: W4cToplibAsk) {
        let library = self.players[p].library.iter().rev();
        let cards: Vec<ObjId> = library.take(n as usize).copied().collect();
        if !cards.is_empty() {
            self.w4c_toplib_ask(p, cards, ask);
        }
    }

    /// One card for each name `p` can offer now, by name (a library's order isn't given away). Worked out
    /// each time it's asked for, so that it fits a library and hand dealt anew.
    pub(super) fn w4c_toplib_names(&self, p: PlayerId) -> Vec<ObjId> {
        let hidden: Vec<ObjId> = self.hidden_face_down(p).into_iter().map(|(c, _)| c).collect();
        let mut cards: Vec<ObjId> = self.players[p].hand.clone();
        for q in 0..self.n_players() {
            cards.extend(&self.players[q].graveyard);
        }
        let shown = |&&c: &&ObjId| !self.is_token(c) && !self.obj(c).face_down && !hidden.contains(&c);
        let public = [&self.battlefield, &self.exile, &self.stack, &self.command];
        cards.extend(public.into_iter().flatten().filter(shown));
        if self.w4c_toplib.own_library {
            // Also of `p`'s cards that are face down: that one is missing would tell what it is.
            let own = self.objects.iter().filter(|o| {
                let unseen = o.face_down && matches!(o.zone, Zone::Exile | Zone::Battlefield | Zone::Stack);
                o.owner == p
                    && (o.zone == Zone::Library || unseen || hidden.contains(&o.id))
                    && !self.is_token(o.id)
            });
            let defs: Vec<usize> = own.map(|o| o.printed_def.unwrap_or(o.def)).collect();
            let stand_ins = self.w4c_toplib.stand_ins.iter().copied();
            cards.extend(stand_ins.filter(|&c| self.obj(c).owner == p && defs.contains(&self.obj(c).def)));
        }
        cards.sort_by(|&a, &b| self.def_of(a).name.cmp(&self.def_of(b).name));
        cards.dedup_by(|a, b| self.def_of(*a).name == self.def_of(*b).name);
        cards
    }

    /// Makes an object of zone `Gone` for each card of `p`'s in a library, a hand or exile, or face down:
    /// the stand-ins `w4c_toplib_names` may need, for whoever imagines `p`'s hidden cards.
    fn w4c_toplib_prepare(&mut self, p: PlayerId) {
        let own = self.objects.iter().filter(|o| {
            let hidden = matches!(o.zone, Zone::Library | Zone::Hand | Zone::Exile)
                || (o.face_down && matches!(o.zone, Zone::Battlefield | Zone::Stack));
            o.owner == p && hidden && !self.is_token(o.id)
        });
        let mut defs: Vec<usize> = own.map(|o| o.printed_def.unwrap_or(o.def)).collect();
        defs.sort_unstable();
        defs.dedup();
        for def in defs {
            let there = |&c: &ObjId| self.obj(c).def == def && self.obj(c).owner == p;
            if !self.w4c_toplib.stand_ins.iter().any(there) {
                let c = self.add_card(p, def, Zone::Gone);
                self.w4c_toplib.stand_ins.push(c);
            }
        }
    }

    /// The mana value of the spell `c` on the stack, or the one it had, by the half it was cast as (CR
    /// 716.3b, 721.3b, 202.3d) and its X counted (CR 202.3e).
    pub(super) fn w4c_toplib_spell_mv(&self, c: ObjId) -> u32 {
        let spell =
            |i: &&StackItem| i.source == c && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy);
        let here = self.items.iter().rev().find(spell);
        let Some(i) = here.or_else(|| self.cast_snapshots.iter().rev().find(|i| i.source == c)) else {
            return self.def_of(c).cost.mana_value();
        };
        let cost = match &self.def_of(c).omen {
            Some(o) if i.mode == Some(OMEN_MODE) => o.cost,
            _ => self.cast_mana_cost(i),
        };
        cost.mana_value() + u32::from(cost.x) * u32::from(i.x)
    }

    /// The power of the card `c`, which isn't on the battlefield: what it says itself in place of `*` is
    /// counted (CR 208.2a, 604.3), what it "gets" isn't. "You" is its owner.
    fn w4c_toplib_defined_power(&self, c: ObjId) -> i32 {
        let base = self.base_pt(c).0;
        let d = self.def_of(c);
        if !d.zones.w4c_toplib_star {
            return base;
        }
        let p = self.obj(c).owner;
        let mut n = self.lpv_power_bonus(c);
        if self.grpd.on {
            n += self.grpd12_pt_bonus(c); // Tarmogoyf
        }
        if d.pt_opponents_graveyards {
            let theirs = self.opponents(p).map(|q| self.players[q].graveyard.len());
            n += theirs.sum::<usize>() as i32;
        }
        if d.pt_lands {
            n += self.w4c_toplib_count(p, c, Scale::PerLandYouControl);
        }
        if d.pt_hand_size {
            n += self.players[p].hand.len() as i32;
        }
        if d.pt_half_highest_opponent_life {
            let most = self.opponents(p).map(|q| self.players[q].life).max();
            n += (most.unwrap_or(0).max(0) + 1) / 2;
        }
        if d.lp_q.pt_controller_life {
            n += self.players[p].life;
        }
        for s in d
            .statics
            .iter()
            .filter(|s| s.scope == Scope::This && s.condition.is_none())
        {
            if let Some(scale) = s.scale {
                n += s.power * self.w4c_toplib_count(p, c, scale);
            }
        }
        base + n
    }

    /// The counts the live cards with a `*` use, for `c`, a card of `p`'s.
    fn w4c_toplib_count(&self, p: PlayerId, c: ObjId, scale: Scale) -> i32 {
        let mine = |f: &dyn Fn(ObjId) -> bool| self.permanents(p).filter(|&x| f(x)).count();
        let n = match scale {
            Scale::PerLandYouControl => mine(&|x| self.types_of(x).land),
            Scale::PerCreatureYouControl => mine(&|x| self.types_of(x).creature),
            Scale::PerArtifactYouControl => mine(&|x| self.types_of(x).artifact),
            Scale::PerYouControlSubtype(sub) => mine(&|x| self.has_subtype(x, sub)),
            Scale::PerColorAmongYourPermanents => (0..5)
                .filter(|&k| self.permanents(p).any(|x| self.colors_of(x)[k]))
                .count(),
            Scale::PerCardInAllHands => self.players.iter().map(|pl| pl.hand.len()).sum(),
            Scale::PerCardInAllGraveyards => self.players.iter().map(|pl| pl.graveyard.len()).sum(),
            Scale::PerCreatureCardInAllGraveyards => self.lpp_creature_cards_in_graveyards(),
            Scale::LpPaInstantSorceryInYourGraveyard => {
                let mut types = self.players[p].graveyard.iter().map(|&x| self.def_of(x).types);
                types.by_ref().filter(|t| t.instant || t.sorcery).count()
            }
            Scale::LpNCreatureCardsInAllGraveyards | Scale::LpNCrabsOozesHorrorsYouControl => {
                self.lpn_scale(scale, c)
            }
            _ => 0, // a number that can't be determined is 0 (CR 208.2a)
        };
        n as i32
    }

    fn w4c_toplib_ask(&mut self, player: PlayerId, cards: Vec<ObjId>, ask: W4cToplibAsk) {
        self.w4c_toplib_ask_again(Asking {
            ask,
            player,
            cards,
            chosen: Vec::new(),
        });
    }

    fn w4c_toplib_ask_again(&mut self, now: Asking) {
        let left = now.cards.iter().copied();
        let cards: Vec<ObjId> = left.filter(|c| !now.chosen.contains(c)).collect();
        let to = match now.ask {
            W4cToplibAsk::CreaturePower(_) | W4cToplibAsk::TotalManaValue(_) => LookTo::Battlefield,
            W4cToplibAsk::PayLifeToKeep(_) | W4cToplibAsk::CardName => LookTo::Hand,
        };
        let (p, pick) = (now.player, Pick::W4cToplib(now.ask));
        self.w4c_toplib.now = Some(now);
        let rest = None;
        self.ask(
            p,
            Decision::LookPick {
                cards,
                pick,
                to,
                rest,
            },
        );
    }

    /// [`Pick::W4cToplib`]: whether `c` may be picked now.
    pub(super) fn w4c_toplib_offered(&self, c: ObjId) -> bool {
        let Some(now) = self.w4c_toplib.now.as_ref() else {
            return false;
        };
        if now.chosen.contains(&c) {
            return false;
        }
        let d = self.def_of(c);
        match now.ask {
            W4cToplibAsk::CreaturePower(n) => d.types.creature && self.w4c_toplib_defined_power(c) >= n,
            W4cToplibAsk::PayLifeToKeep(n) => {
                self.players[now.player].life >= n && !self.life_locked(now.player)
            }
            W4cToplibAsk::CardName => true,
            W4cToplibAsk::TotalManaValue(n) => {
                let with = now.chosen.iter().chain([&c]);
                let total: u32 = with.map(|&x| self.def_of(x).cost.mana_value()).sum();
                total <= u32::from(n)
            }
        }
    }

    /// The answer to this lane's `Decision::LookPick`.
    pub(super) fn w4c_toplib_picked(&mut self, a: Action) {
        let Some(now) = self.w4c_toplib.now.as_mut() else {
            return;
        };
        let (ask, p) = (now.ask, now.player);
        let picked = match a {
            Action::Pick(c) => {
                now.chosen.push(c);
                Some(c)
            }
            _ => None,
        };
        if let (W4cToplibAsk::PayLifeToKeep(n), Some(_)) = (ask, picked) {
            self.pay_life(p, n);
        }
        let several = matches!(
            ask,
            W4cToplibAsk::PayLifeToKeep(_) | W4cToplibAsk::TotalManaValue(_)
        );
        let Some(now) = self.w4c_toplib.now.clone() else {
            return;
        };
        if several && picked.is_some() && now.cards.iter().any(|&c| self.w4c_toplib_offered(c)) {
            return self.w4c_toplib_ask_again(now);
        }
        self.w4c_toplib.now = None;
        let Asking { cards, chosen, .. } = now;
        match ask {
            W4cToplibAsk::CreaturePower(_) => {
                for c in chosen {
                    self.move_to_under(c, p);
                }
                // One that couldn't enter (Grafdigger's Cage) is one of the rest.
                let left = cards.into_iter();
                let rest = left.filter(|&c| self.obj(c).zone == Zone::Library).collect();
                self.bottom_in_order(p, rest);
            }
            W4cToplibAsk::PayLifeToKeep(_) => {
                let there = |g: &Game, c: ObjId| g.obj(c).zone == Zone::Library;
                for c in cards {
                    if !chosen.contains(&c) && there(self, c) {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
                for c in chosen {
                    if there(self, c) {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W4cToplibAsk::CardName => {
                self.w4c_toplib.name = chosen.first().map(|&c| self.def_of(c).name.clone());
            }
            W4cToplibAsk::TotalManaValue(_) => {
                self.w4p4_enter_under(chosen.into_iter().map(|c| (c, p)).collect());
            }
        }
    }

    // ---- hooks ----

    /// An object is now card `def`: turns the attack hook on for a card that needs it.
    pub(super) fn w4c_toplib_note_def(&mut self, def: usize) {
        let needs = |d: &crate::card::CardDef| {
            let mut whens = d.triggers.iter().map(|t| t.when);
            whens.any(|w| matches!(w, When::W4cToplibEquippedYouControlAttacks))
        };
        let d = &self.defs[def];
        self.w4c_toplib.on |= needs(d) || d.back.as_deref().is_some_and(needs);
    }

    /// Creature `c` was declared as an attacker. `about` is the player it attacks ("defending player").
    pub(super) fn w4c_toplib_attacks(&mut self, c: ObjId) {
        if !self.lpf_equipped(c) {
            return;
        }
        let defending = self.defending_player(c);
        let before = self.triggered.len();
        let p = self.obj(c).controller;
        self.fire(p, When::W4cToplibEquippedYouControlAttacks, None);
        for t in &mut self.triggered[before..] {
            t.extra = Some(c);
            t.about = Some(defending);
        }
    }

    /// `Scale::W4cToplibLandsNamedAsImprinted`: the lands on the battlefield with the name of the card
    /// exiled with `src`.
    pub(super) fn w4c_toplib_scale(&self, src: ObjId) -> usize {
        let zcc = self.obj(src).zcc;
        let imprinted = self.exiled_with.iter().rev().find(|&&(s, z, c, cz)| {
            (s, z) == (src, zcc) && self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz
        });
        let Some(&(_, _, c, _)) = imprinted else {
            return 0;
        };
        let name = &self.def_of(c).name;
        let lands = self.battlefield.iter().copied();
        lands
            .filter(|&x| self.name_of(x) == name && self.types_of(x).land)
            .count()
    }

    /// `a`'s main phase begins.
    pub(super) fn w4c_toplib_main_begins(&mut self, a: PlayerId) {
        let all = std::mem::take(&mut self.w4c_toplib.next_main);
        let (now, later): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| t.player == a);
        self.w4c_toplib.next_main = later;
        for t in now {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(t.trigger),
                amount: t.amount,
                ..Game::casting(t.source, t.player)
            });
        }
    }
}
