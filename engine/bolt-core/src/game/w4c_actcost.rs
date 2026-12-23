//! Cards push 4, core lane actcost: unusual activation costs, and payments made as a spell or
//! ability resolves. Scripts in bolt-cards/src/scripts/w4_c_actcost.rs, tests in
//! bolt-core/tests/w4c_actcost.rs and bolt-cards/tests/w4_c_actcost.rs.
//!
//! - [`W4cActcostCost`] (`Activated::w4c_actcost`): objects to sacrifice, tap, untap, return, exile,
//!   discard or take a +1/+1 counter off ([`W4cActcostPart`]), milling, waterbend, and what the
//!   source does to itself. The ability's mana, {T} and life stay in their own fields; a waterbend
//!   cost doesn't (`Activated::mana` is empty then).
//! - [`W4cActcostEffect::MayPay`]: "you may [pay all of this]. If you do / When you do ...", with
//!   mana, life and the same parts, paid together or not at all; [`W4cActcostEffect::MayPayX`]: "you
//!   may pay {X}...".
//! - [`W4cActcostExt`]: "Ward—Pay life equal to its power" and a least mana value for "Ward—Sacrifice".
//!
//! # Rules
//! - A cost is paid whole or not at all (CR 118.3): nothing is offered, and no object is offered
//!   for part of it, unless the rest can still be paid. The same object never pays twice.
//! - Mana abilities are activated before a cost is paid (CR 602.2b, 601.2g): a permanent may be
//!   tapped for mana and then sacrificed or returned. One that would be used up making the mana (a
//!   Treasure), or that the cost taps, is kept out of the mana instead ([`Game::w4ca_plan`]).
//! - A payment as something resolves is a choice made then (CR 608.2d); "when you do" is a
//!   reflexive trigger, whose targets are chosen after the payment (CR 603.12).
//!
//! Every hook in the rest of the engine sits behind [`W4cActcostState::on`], set only when a card
//! whose definition has one of this lane's costs or statics is added to the game, so any other game
//! runs exactly as before. An activation's objects are picked with `Decision::PayWithObjects`; a
//! payment on resolution is asked with `Decision::LpPbAsk` and `LpPbWhy::W4cActcostPick`.

use super::s16::ObjectsCost;
use super::*;

/// More costs (cards push 4, core lane actcost2): game/w4c_actcost2.rs.
#[path = "w4c_actcost2.rs"]
mod second;
pub use second::{
    w4c_actcost2_other_kind, w4c_actcost2_x, W4cActcost2Cost, W4cActcost2Ext, W4cActcost2From,
    W4cActcost2State, W4cActcost2X, W4C_ACTCOST2_MOST,
};

/// Effects for the third group of cards (cards push 4, core lane actcost3): game/w4c_actcost3.rs.
#[path = "w4c_actcost3.rs"]
mod third;
pub use third::W4cActcost3State;

/// What is done with an object that pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cActcostVerb {
    Sacrifice,
    /// Tap an untapped permanent (summoning sickness doesn't matter: it isn't that permanent's {T}).
    Tap,
    /// Untap a tapped permanent.
    Untap,
    ReturnToHand,
    ExileFromGraveyard,
    /// From one player's graveyard, anyone's: every object of the part from the same one.
    ExileFromOneGraveyard,
    Discard,
    /// Remove a +1/+1 counter from it; the same permanent may be named again while it has more.
    TakePlusCounter,
    /// Remove a quest counter from it.
    TakeQuestCounter,
}

/// Which objects can pay: your permanents, or cards in your hand or graveyard. Everything set must
/// hold; the card types are "any of" (none: any). Built from [`W4cActcostWhat::ANY`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cActcostWhat {
    pub artifact: bool,
    pub creature: bool,
    pub land: bool,
    pub instant: bool,
    pub sorcery: bool,
    /// Any of these subtypes (none listed: any).
    pub subtypes: &'static [&'static str],
    /// Or any token ("another creature or token").
    pub or_token: bool,
    pub token: bool,
    /// Not the source.
    pub other: bool,
    pub legendary: bool,
    pub nonland: bool,
    pub tapped: bool,
    /// Has the source's name (grandeur).
    pub same_name: bool,
    pub keyword: Option<Keywords>,
    pub nontoken: bool,
    /// Or a planeswalker ("a creature or planeswalker").
    pub planeswalker: bool,
    /// All of the card types set, not any of them ("an artifact creature").
    pub all_types: bool,
}

impl W4cActcostWhat {
    pub const ANY: W4cActcostWhat = W4cActcostWhat {
        artifact: false,
        creature: false,
        land: false,
        instant: false,
        sorcery: false,
        subtypes: &[],
        or_token: false,
        token: false,
        other: false,
        legendary: false,
        nonland: false,
        tapped: false,
        same_name: false,
        keyword: None,
        nontoken: false,
        planeswalker: false,
        all_types: false,
    };
    pub const ARTIFACT: W4cActcostWhat = W4cActcostWhat {
        artifact: true,
        ..W4cActcostWhat::ANY
    };
    pub const CREATURE: W4cActcostWhat = W4cActcostWhat {
        creature: true,
        ..W4cActcostWhat::ANY
    };
    pub const LAND: W4cActcostWhat = W4cActcostWhat {
        land: true,
        ..W4cActcostWhat::ANY
    };
    pub const TOKEN: W4cActcostWhat = W4cActcostWhat {
        token: true,
        ..W4cActcostWhat::ANY
    };
}

/// "Sacrifice two artifacts", "sacrifice an artifact or discard a nonland card": `n` different
/// objects, each paid in one of the `ways`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cActcostPart {
    pub n: u8,
    /// This many more if the player likes ("one or more": 1 and `u8::MAX`). Only on the last part.
    pub more: u8,
    pub ways: &'static [(W4cActcostVerb, W4cActcostWhat)],
}

/// The unusual parts of an activated ability's cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cActcostCost {
    pub parts: &'static [W4cActcostPart],
    /// "Mill N cards" (a player with fewer cards can't pay, CR 701.17b).
    pub mill: u8,
    /// "Waterbend {N}" (CR 701.67): the whole mana cost, each {1} of it payable by tapping an
    /// untapped artifact or creature you control.
    pub waterbend: u8,
    /// "Waterbend {X}. X can't be 0." (`Action::ActivateX`)
    pub waterbend_x: bool,
    /// "Exert this" (CR 701.43a).
    pub exert_self: bool,
    /// "Put a stun counter on this".
    pub stun_self: bool,
    /// "Unattach this Equipment".
    pub unattach_self: bool,
    /// "Put this card from your graveyard on the bottom of your library".
    pub bottom_self: bool,
}

impl W4cActcostCost {
    /// Whether the player picks objects for it.
    fn asks(&self) -> bool {
        !self.parts.is_empty() || self.waterbend > 0 || self.waterbend_x
    }
}

/// This lane's static text on a card (`LpPbExt::w4c_actcost`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cActcostExt {
    /// "Ward—Pay life equal to its power", counted as the ward trigger resolves.
    pub ward_life_power: bool,
    /// With `CardDef::ward_sacrifice`: only permanents with this mana value or greater.
    pub ward_sacrifice_min_mv: u8,
}

/// What "you may pay ..." asks for: all of it, or nothing (CR 118.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cActcostPrice {
    pub mana: ManaCost,
    pub life: i32,
    pub parts: &'static [W4cActcostPart],
    /// "Waterbend {N}": then `mana` and `parts` are empty.
    pub waterbend: u8,
    /// "Up to N times", as one choice of how many; 0 or 1: once. Mana only.
    pub times: u8,
}

impl W4cActcostPrice {
    pub const FREE: W4cActcostPrice = W4cActcostPrice {
        mana: W4cActcostPrice::mana(0, [0; 5]),
        life: 0,
        parts: &[],
        waterbend: 0,
        times: 1,
    };

    /// A mana cost for a constant: generic, then WUBRG.
    pub const fn mana(generic: u8, colored: [u8; 5]) -> ManaCost {
        ManaCost {
            generic,
            colored,
            hybrid: [0; 10],
            x: 0,
            twobrid: [0; 5],
            colorless: 0,
        }
    }
}

/// What follows a payment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cActcostThen {
    /// "If you do": the rest of the ability's effects, which are skipped when it isn't paid.
    Rest,
    /// "When you do": the source's trigger with this number (a `When::Never` one), then the rest
    /// either way.
    Reflexive(u8),
    /// The same, where paying `k` times or with `k` objects puts trigger number `n + k - 1` on the
    /// stack.
    ReflexiveByCount(u8),
    /// `Reflexive`, about the active player: "that player" of an ability that triggered on each player's
    /// turn (`Filter::lppa_about_controls`).
    ReflexiveAboutActive(u8),
}

/// This lane's effects ([`Effect::LaneW4cActcost`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cActcostEffect {
    /// "You may [pay the price]"; `otherwise` happens if it isn't paid.
    MayPay {
        price: &'static W4cActcostPrice,
        then: W4cActcostThen,
        otherwise: &'static [Effect],
    },
    /// "You may pay {X} [and this mana]. If you do, [the rest]", which reads X as the item's `x`.
    MayPayX(ManaCost),
    /// "Choose up to N creatures, then destroy the rest."
    KeepCreaturesDestroyRest(u8),
    /// "Sacrifice this. If you do, [the rest]."
    SacrificeSourceIfYouDo,
    /// "Choose a color. Target player adds N mana of the chosen color for each" object paid
    /// (`StackItem::amount`).
    TargetPlayerAddsOneColorPerPaid { slot: u8, n: u8 },
    /// "This becomes an artifact creature", with no end.
    BecomeArtifactCreature,
    /// "This creature has base power and toughness P/T until end of turn."
    BaseSelfEot(i32, i32),
    /// "Reveal cards from the top of your library until you reveal an instant or sorcery card. Put
    /// that card into your hand and the rest on the bottom of your library in a random order."
    RevealUntilInstantOrSorcery,
    /// "... and cast that card without paying its mana cost. Then shuffle.", after a search with
    /// `SearchTo::LpPaHold`. The search shuffles the rest at once, which nothing can tell from doing
    /// it after the cast; a card that isn't cast is shuffled in again.
    CastFoundFromLibraryFree,
    /// "Put this card from your graveyard on top of your library."
    PutSelfOnTopOfLibrary,
    /// "If [the creature that entered] has greater power than this, put a +1/+1 counter on this."
    CounterIfWeaker,
    /// "Transform this", where "as this transforms, it becomes a copy of a creature card exiled with
    /// it, except [the rider]", and gets a +1/+1 counter for each creature card exiled with it.
    TransformCopyingExiled(crate::effect::W3cRider),
    /// "Gain control of this", with no end.
    GainControlOfSource,
    /// "Its owner draws that many cards and each other player loses that much life", for the -1/-1
    /// counters it had as it died.
    OwnerDrawsOthersLosePerMinusCounter,
    /// "Put a quest counter on it", the trigger's object.
    QuestCounterOnThat,
    /// "It gets +X/+X until end of turn, where X is the amount of {E} you have", for the creature that
    /// attacked with the source attached to it ([`W4cActcost2Ext::equipped_attacks`]).
    PumpBearerPerEnergy,
    /// "An opponent chooses one of the exiled cards. You put that card on the bottom of your library and
    /// return the other to the battlefield tapped", for the cards the cost exiled.
    OpponentSendsOneToBottom,
    /// "Its controller may pay 1 life. If they do, they draw a card", for the creature that dealt combat
    /// damage: yours, or the trigger's object.
    ControllerMayPayLifeToDraw { yours: bool },
    /// "Exile the top X cards of [the player in `slot`]'s library. You may play lands and cast spells from
    /// among cards exiled this way without paying their mana costs", as this resolves.
    ExileTopXPlayFree { slot: u8 },
    /// "Look at the top X cards of your library. You may reveal [one of these] from among them and put it
    /// into your hand. Put the rest on the bottom of your library in a random order."
    LookAtTopX(crate::effect::Pick),
}

/// What `LpPbWhy::W4cActcostPick` asks. `source` is always the spell or permanent whose effect it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cActcostAsk {
    /// `Yes` pays the price, `No` doesn't.
    Pay,
    /// `Mode(x)` pays with X = x, `No` doesn't pay.
    PayX,
    /// `Mode(n)` pays n times, `No` doesn't pay.
    PayTimes,
    /// `Pick` the next object to pay with; `Yes`: no more, pay; `No`: don't pay (nothing is lost).
    PayWith,
    /// `Pick` another artifact or creature to tap for {1} of a waterbend cost; `Yes`: mana pays the
    /// rest; `No`: don't pay.
    Waterbend,
    /// `Pick` a creature to spare; `No`: no more, destroy the rest.
    Keep,
    /// `Mode(c)`: the color (WUBRG) of the mana.
    ManaColor,
    /// `Pick` the exiled card the source becomes a copy of.
    CopyExiled,
    /// `ChoosePlayer` the opponent who makes the next choice.
    AnOpponent,
    /// Asked of that opponent: `Pick` the exiled card that goes to the bottom of its owner's library;
    /// the other one returns.
    ToBottom,
    /// Asked of the creature's controller: `Yes` pays 1 life and draws a card, `No` doesn't.
    LifeToDraw,
}

/// A question being asked as something resolves.
#[derive(Clone, Copy, Debug)]
enum Asked {
    Pay {
        price: &'static W4cActcostPrice,
        then: W4cActcostThen,
        otherwise: &'static [Effect],
    },
    PayX(ManaCost),
    Keep(u8),
    ManaColor {
        to: PlayerId,
        n: i32,
    },
    CopyExiled(crate::effect::W3cRider),
    AnOpponent,
    ToBottom,
    LifeToDraw,
}

#[derive(Clone, Debug)]
pub struct W4cActcostPending {
    player: PlayerId,
    src: ObjId,
    asked: Asked,
    chosen: Vec<ObjId>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cActcostState {
    /// A card using this lane's costs or statics was added to the game.
    pub on: bool,
    /// The payment or choice being made as something resolves.
    ask: Option<W4cActcostPending>,
    /// The objects picked for the activation in progress.
    picks: Vec<ObjId>,
    /// Its X (waterbend {X}).
    x: u8,
    /// Its picks held back while its mana is paid.
    held: Vec<ObjId>,
    /// The card in the library a free-cast window is open for ([`W4cActcostEffect::CastFoundFromLibraryFree`]).
    library_cast: Option<(PlayerId, ObjId)>,
    /// Lane actcost2's part.
    second: W4cActcost2State,
    /// Lane actcost3's part.
    third: W4cActcost3State,
}

/// A mana payment made together with other things.
#[derive(Clone, Copy)]
struct Bill {
    p: PlayerId,
    src: ObjId,
    mana: ManaCost,
    life: i32,
    exclude: Option<ObjId>,
    pay_for: PayFor,
    /// {T} of the source is part of the same cost.
    taps_src: bool,
}

type Paid = (W4cActcostVerb, ObjId);

/// The part that the `i`-th object pays for.
fn slot(parts: &'static [W4cActcostPart], i: usize) -> Option<&'static W4cActcostPart> {
    let mut end = 0;
    for part in parts {
        end += part.n as usize;
        if i < end {
            return Some(part);
        }
    }
    parts.last().filter(|l| i < end + l.more as usize)
}

/// How many objects the parts need.
fn least(parts: &[W4cActcostPart]) -> usize {
    parts.iter().map(|x| x.n as usize).sum()
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses it (`Game::note_def_gates`).
    pub(super) fn w4ca_note(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4ca.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w4c_actcost != W4cActcostExt::default()
                || f.activated
                    .iter()
                    .any(|a| a.w4c_actcost != W4cActcostCost::default())
        });
        self.w4ca2_note(def); // game/w4c_actcost2.rs
    }

    // ---- objects that pay ----

    fn w4ca_is(&self, src: ObjId, w: &W4cActcostWhat, x: ObjId) -> bool {
        let field = self.obj(x).zone == Zone::Battlefield;
        let d = self.def_of(x);
        let t = if field { self.types_of(x) } else { d.types };
        let typed = !(w.artifact || w.creature || w.land || w.instant || w.sorcery || w.or_token)
            || (w.artifact && t.artifact)
            || (w.creature && t.creature)
            || (w.land && t.land)
            || (w.instant && t.instant)
            || (w.sorcery && t.sorcery)
            || (w.or_token && self.is_token(x));
        let typed = self.w4ca2_typed(w, x, t, typed); // game/w4c_actcost2.rs
        typed
            && (w.subtypes.is_empty() || w.subtypes.iter().any(|s| self.has_subtype(x, s)))
            && (!w.token || self.is_token(x))
            && !(w.other && x == src)
            && (!w.legendary || t.legendary)
            && !(w.nonland && t.land)
            && (!w.tapped || self.obj(x).tapped)
            && (!w.same_name || d.name == self.def_of(src).name)
            && w.keyword.is_none_or(|k| self.keywords(x).has(k))
    }

    /// The objects that can pay `way` for `src`'s cost now. A permanent with several +1/+1 counters
    /// is listed once for each.
    fn w4ca_way(
        &self,
        p: PlayerId,
        src: ObjId,
        taps_src: bool,
        way: &(W4cActcostVerb, W4cActcostWhat),
    ) -> Vec<ObjId> {
        let (verb, what) = way;
        let ok = |x: &ObjId| self.w4ca_is(src, what, *x);
        match verb {
            W4cActcostVerb::ExileFromGraveyard => {
                self.players[p].graveyard.iter().copied().filter(ok).collect()
            }
            W4cActcostVerb::ExileFromOneGraveyard => {
                let graveyards = self.players.iter().flat_map(|q| q.graveyard.iter());
                graveyards.copied().filter(ok).collect()
            }
            W4cActcostVerb::Discard => self.players[p].hand.iter().copied().filter(ok).collect(),
            _ => self
                .permanents(p)
                .filter(ok)
                .flat_map(|x| {
                    let o = self.obj(x);
                    let own_tap = taps_src && x == src;
                    let times = match verb {
                        W4cActcostVerb::Sacrifice => usize::from(!self.cant_be_sacrificed(x)),
                        W4cActcostVerb::Tap => usize::from(!o.tapped && !own_tap),
                        // Tapped for this very cost, then untapped: parts of a cost are paid in any
                        // order (CR 601.2h, 602.2b).
                        W4cActcostVerb::Untap => usize::from(
                            (o.tapped || own_tap)
                                && !self.attached_aura_has(x, |d| d.enchanted_cant_become_untapped),
                        ),
                        W4cActcostVerb::TakePlusCounter => o.counters.clamp(0, 99) as usize,
                        W4cActcostVerb::TakeQuestCounter => usize::from(o.quest > 0),
                        _ => 1,
                    };
                    std::iter::repeat_n(x, times)
                })
                .collect(),
        }
    }

    /// The objects that can pay for `part`, less those `chosen` already (once per time chosen).
    fn w4ca_units(&self, b: &Bill, part: &W4cActcostPart, chosen: &[ObjId]) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = Vec::new();
        for way in part.ways {
            for x in self.w4ca_way(b.p, b.src, b.taps_src, way) {
                if way.0 == W4cActcostVerb::TakePlusCounter || !v.contains(&x) {
                    v.push(x);
                }
            }
        }
        for c in chosen {
            if let Some(i) = v.iter().position(|x| x == c) {
                v.remove(i);
            }
        }
        self.w4ca2_one_graveyard(part, chosen, &mut v); // game/w4c_actcost2.rs
        v
    }

    /// What each object chosen does to pay.
    fn w4ca_paid(&self, b: &Bill, parts: &'static [W4cActcostPart], chosen: &[ObjId]) -> Vec<Paid> {
        chosen
            .iter()
            .enumerate()
            .filter_map(|(i, &x)| {
                let way = slot(parts, i)?
                    .ways
                    .iter()
                    .find(|w| self.w4ca_way(b.p, b.src, b.taps_src, w).contains(&x))?;
                Some((way.0, x))
            })
            .collect()
    }

    /// Different objects for every part `chosen` doesn't cover yet, or `None` if there aren't enough
    /// (CR 118.3): a matching, so an object two parts could use goes where it's needed.
    fn w4ca_fill(
        &self,
        b: &Bill,
        parts: &'static [W4cActcostPart],
        chosen: &[ObjId],
        sources: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        fn seat(
            i: usize,
            options: &[Vec<(ObjId, usize)>],
            used: &mut Vec<Used>,
            seen: &mut Vec<(ObjId, usize)>,
        ) -> bool {
            for &u in &options[i] {
                if seen.contains(&u) {
                    continue;
                }
                seen.push(u);
                match used.iter().position(|e| e.0 == u) {
                    None => {
                        used.push((u, i));
                        return true;
                    }
                    Some(k) => {
                        let other = used[k].1;
                        if seat(other, options, used, seen) {
                            // `other` moved to another object: this one is free for `i`.
                            used.retain(|e| !(e.0 == u && e.1 == other));
                            used.push((u, i));
                            return true;
                        }
                    }
                }
            }
            false
        }
        type Used = ((ObjId, usize), usize);
        let options: Vec<Vec<(ObjId, usize)>> = (chosen.len()..least(parts))
            .map(|i| {
                let mut units = slot(parts, i).map_or(Vec::new(), |x| self.w4ca_units(b, x, chosen));
                units.sort_by_key(|x| sources.contains(x)); // mana sources last: they may pay mana
                let mut out: Vec<(ObjId, usize)> = Vec::new();
                for x in units {
                    let k = out.iter().filter(|e| e.0 == x).count();
                    out.push((x, k));
                }
                out
            })
            .collect();
        let mut used: Vec<Used> = Vec::new();
        for i in 0..options.len() {
            if !seat(i, &options, &mut used, &mut Vec::new()) {
                return None;
            }
        }
        used.sort_by_key(|e| e.1);
        Some(used.into_iter().map(|e| e.0 .0).collect())
    }

    // ---- paying mana together with objects ----

    /// Whether the mana and life of `b` can be paid along with `paid`, and which of those objects
    /// have to be kept out of the mana payment: the ones the cost taps, and the ones the payer would
    /// use up making mana. The rest may be tapped for mana first (CR 601.2g).
    fn w4ca_plan(&self, b: &Bill, paid: &[Paid]) -> Option<Vec<ObjId>> {
        if self.players[b.p].life < b.life || (b.life > 0 && self.life_locked(b.p)) {
            return None; // CR 119.4, 119.8
        }
        let field = |g: &Game, x: ObjId| g.obj(x).zone == Zone::Battlefield;
        let mut held: Vec<ObjId> = paid
            .iter()
            .filter(|e| e.0 == W4cActcostVerb::Tap)
            .map(|e| e.1)
            .collect();
        if b.mana == ManaCost::default() {
            return Some(held);
        }
        loop {
            let mut g = self.clone();
            for &x in &held {
                g.obj_mut(x).tapped = true;
            }
            if !g.can_pay_for(b.p, &b.mana, b.exclude, b.pay_for) {
                return None;
            }
            g.pay_mana_for(b.p, &b.mana, b.exclude, b.pay_for);
            if g.pay_failed.is_some() || g.players[b.p].life < b.life {
                return None;
            }
            let lost: Vec<ObjId> = paid
                .iter()
                .map(|e| e.1)
                .filter(|&x| field(self, x) && !held.contains(&x) && !field(&g, x))
                .collect();
            if lost.is_empty() {
                return Some(held);
            }
            held.extend(lost);
        }
    }

    /// The objects `p` could pick next for `parts`, with `chosen` picked, each leaving the whole
    /// cost payable.
    fn w4ca_next(&self, b: &Bill, parts: &'static [W4cActcostPart], chosen: &[ObjId]) -> Vec<ObjId> {
        let Some(part) = slot(parts, chosen.len()) else {
            return Vec::new();
        };
        let mut options = self.w4ca_units(b, part, chosen);
        options.dedup();
        if options.is_empty() {
            return options;
        }
        let sources: Vec<ObjId> = self.untapped_sources(b.p).into_iter().map(|e| e.0).collect();
        // Cheap first: if the mana is there without any object that could pay, every pick leaves it.
        let mut all = chosen.to_vec();
        for i in chosen.len()..least(parts).max(chosen.len() + 1) {
            all.extend(slot(parts, i).map_or(Vec::new(), |x| self.w4ca_units(b, x, chosen)));
        }
        let mut g = self.clone();
        for &x in all.iter().filter(|&&x| self.obj(x).zone == Zone::Battlefield) {
            g.obj_mut(x).tapped = true;
        }
        let life_ok = |g: &Game| g.w4ca_plan(b, &[]).is_some();
        let free = life_ok(&g);
        options.retain(|&x| {
            let mut c = chosen.to_vec();
            c.push(x);
            let Some(fill) = self.w4ca_fill(b, parts, &c, &sources) else {
                return false;
            };
            c.extend(fill);
            free || self.w4ca_plan(b, &self.w4ca_paid(b, parts, &c)).is_some()
        });
        options
    }

    /// Whether `chosen` can pay for `parts` as it is ("up to", "one or more").
    fn w4ca_enough(&self, b: &Bill, parts: &'static [W4cActcostPart], chosen: &[ObjId]) -> bool {
        !chosen.is_empty()
            && chosen.len() >= least(parts)
            && self.w4ca_plan(b, &self.w4ca_paid(b, parts, chosen)).is_some()
    }

    fn w4ca_hold(&mut self, held: &[ObjId], tapped: bool) {
        for &x in held {
            self.obj_mut(x).tapped = tapped;
        }
    }

    /// The objects do what they pay with.
    fn w4ca_perform(&mut self, p: PlayerId, paid: &[Paid]) {
        for &(verb, x) in paid {
            let zone = self.obj(x).zone;
            let field = zone == Zone::Battlefield;
            match verb {
                W4cActcostVerb::Sacrifice if field => {
                    self.move_to(x, Zone::Graveyard);
                    self.sacrificed(x, p);
                }
                W4cActcostVerb::Tap if field => self.become_tapped(x),
                // A stun counter comes off instead, and the cost is still paid (CR 118.11, 122.1d).
                W4cActcostVerb::Untap if field => self.untap_by_effect(x),
                W4cActcostVerb::ReturnToHand if field => self.move_to(x, Zone::Hand),
                W4cActcostVerb::ExileFromGraveyard if zone == Zone::Graveyard => self.move_to(x, Zone::Exile),
                W4cActcostVerb::ExileFromOneGraveyard if zone == Zone::Graveyard => {
                    self.move_to(x, Zone::Exile)
                }
                W4cActcostVerb::Discard if zone == Zone::Hand => self.move_to(x, Zone::Graveyard),
                W4cActcostVerb::TakePlusCounter if field => self.obj_mut(x).counters -= 1,
                W4cActcostVerb::TakeQuestCounter if field => self.obj_mut(x).quest -= 1,
                _ => {}
            }
        }
    }

    // ---- waterbend (CR 701.67) ----

    /// `p`'s untapped artifacts and creatures not in `tapped`, or `None` helping: each pays for {1}.
    fn w4ca_benders(&self, b: &Bill, tapped: &[ObjId]) -> Vec<ObjId> {
        self.permanents(b.p)
            .filter(|&x| !(tapped.contains(&x) || self.obj(x).tapped || b.taps_src && x == b.src))
            .filter(|&x| self.types_of(x).artifact || self.types_of(x).creature)
            .collect()
    }

    /// Whether mana pays what's left of `b` with `tapped` tapped to help.
    fn w4ca_bend_rest(&self, b: &Bill, tapped: &[ObjId]) -> bool {
        if tapped.len() > b.mana.generic as usize {
            return false;
        }
        let mut mana = b.mana;
        mana.generic -= tapped.len() as u8;
        if mana == ManaCost::default() {
            return true;
        }
        let mut g = self.clone();
        g.w4ca_hold(tapped, true);
        g.can_pay_for(b.p, &mana, b.exclude, b.pay_for)
    }

    /// The same, with more helpers if need be: those that make no mana first, since tapping one
    /// of those never costs any.
    fn w4ca_bendable(&self, b: &Bill, tapped: &[ObjId]) -> bool {
        if self.w4ca_bend_rest(b, tapped) {
            return true;
        }
        let sources: Vec<ObjId> = self.untapped_sources(b.p).into_iter().map(|e| e.0).collect();
        let mut more = self.w4ca_benders(b, tapped);
        more.sort_by_key(|x| sources.contains(x));
        let room = (b.mana.generic as usize).saturating_sub(tapped.len());
        let mut all = tapped.to_vec();
        for x in more.into_iter().take(room) {
            all.push(x);
            if self.w4ca_bend_rest(b, &all) {
                return true;
            }
        }
        false
    }

    /// The helpers that may be tapped next.
    fn w4ca_bend_options(&self, b: &Bill, tapped: &[ObjId]) -> Vec<ObjId> {
        self.w4ca_benders(b, tapped)
            .into_iter()
            .filter(|&x| {
                let mut t = tapped.to_vec();
                t.push(x);
                self.w4ca_bendable(b, &t)
            })
            .collect()
    }

    fn w4ca_bend(&mut self, b: &Bill, tapped: &[ObjId]) {
        for &x in tapped {
            self.become_tapped(x);
        }
        let mut mana = b.mana;
        mana.generic = mana.generic.saturating_sub(tapped.len().min(255) as u8);
        if mana != ManaCost::default() {
            self.pay_mana_for(b.p, &mana, b.exclude, b.pay_for);
        }
    }

    // ---- activated abilities ----

    /// Whether ability `n` of `id` has objects to pick.
    pub(super) fn w4ca_asks(&self, id: ObjId, n: usize) -> bool {
        !self.obj(id).face_down && self.activated_of(id, n).w4c_actcost.asks()
    }

    /// What ability `n` of `id` costs in mana and life, discounts counted.
    fn w4ca_bill(&self, p: PlayerId, id: ObjId, n: usize, x: u8) -> Bill {
        let mut a = self.activated_of(id, n).clone();
        let c = a.w4c_actcost;
        if a.w4c_actcost2.x.is_some() {
            a.mana = a.mana.with_x(x); // {X} in its mana cost
        }
        a.mana.generic = a
            .mana
            .generic
            .saturating_add(c.waterbend)
            .saturating_add(if c.waterbend_x { x } else { 0 });
        let (mana, exclude, source, life) = self.activation_bill(p, id, &a, None, 0, None);
        Bill {
            p,
            src: id,
            mana,
            life: life + a.life,
            exclude,
            pay_for: PayFor::Ability(source),
            taps_src: a.tap || a.sacrifice_self,
        }
    }

    /// Whether the parts of the cost with nothing to pick can be paid.
    pub(super) fn w4ca_cost_ok(&self, p: PlayerId, id: ObjId, a: &Activated) -> bool {
        let c = &a.w4c_actcost;
        self.players[p].library.len() >= c.mill as usize
            && (!c.unattach_self
                || self
                    .obj(id)
                    .attached_to
                    .is_some_and(|(e, z)| self.obj(e).zcc == z))
            && self.w4ca2_cost_ok(p, id, a) // game/w4c_actcost2.rs
    }

    /// The ways to activate ability `n` of `id`, everything else about it being fine: one per first
    /// object, or for waterbend the ability itself (one per X).
    pub(super) fn w4ca_offers(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        let c = self.activated_of(id, n).w4c_actcost;
        if let Some(x) = self.activated_of(id, n).w4c_actcost2.x {
            return self.w4ca2_offers(p, id, n, x); // game/w4c_actcost2.rs
        }
        if !c.parts.is_empty() {
            let b = self.w4ca_bill(p, id, n, 0);
            return self
                .w4ca_next(&b, c.parts, &[])
                .into_iter()
                .map(|x| Action::ActivateWith(id, n, x))
                .collect();
        }
        if !c.waterbend_x {
            let b = self.w4ca_bill(p, id, n, 0);
            return if self.w4ca_bendable(&b, &[]) {
                vec![Action::Activate(id, n)]
            } else {
                Vec::new()
            };
        }
        (1..=99)
            .take_while(|&x| self.w4ca_bendable(&self.w4ca_bill(p, id, n, x), &[]))
            .map(|x| Action::ActivateX {
                id,
                n,
                victim: None,
                x,
            })
            .collect()
    }

    /// Ability `n` of `id` is being activated, with the first object named or this X: the rest is
    /// picked before anything is paid.
    pub(super) fn w4ca_begin(&mut self, p: PlayerId, id: ObjId, n: usize, first: Option<ObjId>, x: u8) {
        self.w4ca.x = x;
        self.w4ca.picks.clear();
        self.w4ca_more(p, id, n, first.into_iter().collect());
    }

    fn w4ca_more(&mut self, p: PlayerId, id: ObjId, n: usize, chosen: Vec<ObjId>) {
        let parts = self.activated_of(id, n).w4c_actcost.parts;
        let parts = self.w4ca2_parts(id, n, parts, self.w4ca.x); // game/w4c_actcost2.rs
        let options = self.w4ca_cost_objects(p, id, n, &chosen);
        if options.is_empty() {
            return self.w4ca_activate(p, id, n, chosen);
        }
        let need = if parts.is_empty() {
            self.w4ca_bill(p, id, n, self.w4ca.x).mana.generic
        } else {
            least(parts).max(chosen.len() + 1).min(255) as u8
        };
        self.ask(
            p,
            Decision::PayWithObjects {
                source: id,
                cost: ObjectsCost::Activate(n),
                chosen,
                need,
            },
        );
    }

    fn w4ca_activate(&mut self, p: PlayerId, id: ObjId, n: usize, chosen: Vec<ObjId>) {
        self.w4ca.picks = chosen;
        if self.w4ca2_has_x(id, n) {
            return self.activate_x(p, id, n, None, self.w4ca.x); // game/w4c_actcost2.rs: X may be 0
        }
        match self.w4ca.x {
            0 => self.activate(p, id, n, None),
            x => self.activate_x(p, id, n, None, x),
        }
    }

    /// For `Decision::PayWithObjects`: what could be picked next.
    pub(super) fn w4ca_cost_objects(&self, p: PlayerId, id: ObjId, n: usize, chosen: &[ObjId]) -> Vec<ObjId> {
        let parts = self.activated_of(id, n).w4c_actcost.parts;
        let parts = self.w4ca2_parts(id, n, parts, self.w4ca.x); // game/w4c_actcost2.rs
        if parts.is_empty() && self.w4ca2_has_x(id, n) {
            return Vec::new(); // X is 0
        }
        let b = self.w4ca_bill(p, id, n, self.w4ca.x);
        if parts.is_empty() {
            self.w4ca_bend_options(&b, chosen)
        } else {
            self.w4ca_next(&b, parts, chosen)
        }
    }

    /// For `Decision::PayWithObjects`: whether `Yes` (no more, pay) is an answer.
    pub(super) fn w4ca_done_ok(&self, p: PlayerId, id: ObjId, cost: ObjectsCost, chosen: &[ObjId]) -> bool {
        let ObjectsCost::Activate(n) = cost else {
            return false;
        };
        if !self.w4ca_asks(id, n) {
            return false;
        }
        let parts = self.activated_of(id, n).w4c_actcost.parts;
        let parts = self.w4ca2_parts(id, n, parts, self.w4ca.x); // game/w4c_actcost2.rs
        let b = self.w4ca_bill(p, id, n, self.w4ca.x);
        if parts.is_empty() {
            self.w4ca_bend_rest(&b, chosen)
        } else {
            self.w4ca_enough(&b, parts, chosen)
        }
    }

    /// Answers `Decision::PayWithObjects` for this lane's costs; false for any other.
    pub(super) fn w4ca_answer(
        &mut self,
        p: PlayerId,
        id: ObjId,
        cost: ObjectsCost,
        chosen: &[ObjId],
        a: Action,
    ) -> bool {
        let ObjectsCost::Activate(n) = cost else {
            return false;
        };
        if !self.w4ca_asks(id, n) {
            return false;
        }
        let mut chosen = chosen.to_vec();
        match a {
            Action::Pick(x) => {
                chosen.push(x);
                self.w4ca_more(p, id, n, chosen);
            }
            Action::Yes => self.w4ca_activate(p, id, n, chosen),
            _ => self.give_priority(p), // not activated: nothing was paid
        }
        true
    }

    /// `Game::activate`: how many objects pay for the ability, for its effect to count.
    pub(super) fn w4ca_amount(&self, id: ObjId, n: usize) -> Option<i32> {
        (!self.w4ca.picks.is_empty() && !self.activated_of(id, n).w4c_actcost.parts.is_empty())
            .then_some(self.w4ca.picks.len() as i32)
    }

    /// `Game::pay_activation`, before the mana: keeps the picked objects that can't also make mana
    /// out of the payment.
    pub(super) fn w4ca_before_mana(&mut self, p: PlayerId, id: ObjId, n: usize) {
        let parts = self.activated_of(id, n).w4c_actcost.parts;
        self.w4ca.held.clear();
        if parts.is_empty() {
            return;
        }
        let b = self.w4ca_bill(p, id, n, 0);
        let b = if self.w4ca2_has_x(id, n) {
            self.w4ca_bill(p, id, n, self.w4ca.x) // game/w4c_actcost2.rs
        } else {
            b
        };
        let paid = self.w4ca_paid(&b, parts, &self.w4ca.picks);
        // `None` (it can't be paid after all): the payment below fails and is rolled back.
        self.w4ca.held = self.w4ca_plan(&b, &paid).unwrap_or_else(|| {
            let taps = paid.iter().filter(|e| e.0 == W4cActcostVerb::Tap);
            taps.map(|e| e.1).collect()
        });
        self.w4ca_hold(&self.w4ca.held.clone(), true);
    }

    /// `Game::pay_activation`, after the mana and {T}: the rest of the cost.
    pub(super) fn w4ca_pay(&mut self, p: PlayerId, id: ObjId, n: usize, x: u8) {
        let held = std::mem::take(&mut self.w4ca.held);
        self.w4ca_hold(&held, false);
        let picks = std::mem::take(&mut self.w4ca.picks);
        self.w4ca.x = 0;
        let c = self.activated_of(id, n).w4c_actcost;
        if c.parts.is_empty() && c.asks() {
            let mut b = self.w4ca_bill(p, id, n, x);
            b.exclude = b.taps_src.then_some(id);
            self.w4ca_bend(&b, &picks);
            if self.pay_failed.is_some() {
                return; // unpayable: `apply` rolls the activation back
            }
        } else if !picks.is_empty() {
            let b = self.w4ca_bill(p, id, n, 0);
            // {T} of the source is paid already: it may be untapped as another part of the cost.
            let paid = self.w4ca_paid(&b, c.parts, &picks);
            self.w4ca_perform(p, &paid);
        }
        self.w4ca2_pay(id, n, &picks); // game/w4c_actcost2.rs
        if c.mill > 0 {
            self.mill(p, c.mill as usize);
        }
        if c.exert_self && self.obj(id).zone == Zone::Battlefield {
            let turn = self.turn;
            let o = self.obj_mut(id);
            o.exerted_turn = Some(turn);
            o.skip_untap = true; // CR 701.43a: it won't untap during your next untap step
        }
        if c.stun_self && self.obj(id).zone == Zone::Battlefield {
            let k = self.doubling(p);
            self.obj_mut(id).stun += k;
            self.counters_placed(p, k);
        }
        if c.unattach_self {
            self.obj_mut(id).attached_to = None; // it stays on the battlefield (CR 701.3d)
        }
        if c.bottom_self && self.obj(id).zone == Zone::Graveyard {
            self.lppa_to_library_bottom(id);
        }
    }

    // ---- ward ----

    /// `Game::ward_check`: "Ward—Pay life equal to its power". The number shown on the stack is its
    /// power now; `alt` marks it to be counted again as it resolves.
    pub(super) fn w4ca_ward(&mut self, id: ObjId, controller: PlayerId, against: ObjId) {
        if self.def_of(id).lp_pb.w4c_actcost.ward_life_power && !self.lost_abilities(id) {
            let life = self.power(id).max(0);
            self.triggered.push(StackItem {
                kind: StackKind::WardLife { life, against },
                alt: true,
                ..Game::casting(id, controller)
            });
        }
    }

    /// `Game::resolve`: that ward trigger, with the power as it is now or as it last was on the
    /// battlefield (CR 608.2h). False for anything else.
    pub(super) fn w4ca_ward_resolves(&mut self, item: &StackItem) -> bool {
        let (StackKind::WardLife { against, .. }, true) = (item.kind, item.alt) else {
            return false;
        };
        let src = item.source;
        let there = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
        let life = if there {
            self.power(src)
        } else {
            self.obj(src).last_power
        }
        .max(0);
        self.resolving = Some(Resolving {
            item: item.clone(),
            legal: Vec::new(),
            remaining: VecDeque::new(),
            acts: true,
        });
        let payer = self.items.iter().rev().find(|i| i.source == against);
        match payer.map(|i| i.controller) {
            Some(payer) => self.ask(payer, Decision::PayWardLife { life, against }),
            None => self.continue_resolving(),
        }
        true
    }

    /// `Game::ward_sacrifice_candidate`: a permanent with too small a mana value can't pay
    /// `source`'s ward.
    pub(super) fn w4ca_ward_refuses(&self, source: ObjId, x: ObjId) -> bool {
        let least = self.def_of(source).lp_pb.w4c_actcost.ward_sacrifice_min_mv;
        let o = self.obj(x);
        // Face down: no mana cost, so 0 (CR 708.2a, 202.3a). A back face has its front's (202.3b).
        let mv = if o.face_down {
            0
        } else {
            self.defs[o.def].cost.mana_value()
        };
        mv < u32::from(least)
    }

    // ---- payments as something resolves ----

    fn w4ca_price_bill(&self, p: PlayerId, src: ObjId, price: &W4cActcostPrice, times: u8) -> Bill {
        let mut mana = price.mana;
        mana.generic = mana.generic.saturating_mul(times).saturating_add(price.waterbend);
        for c in &mut mana.colored {
            *c = c.saturating_mul(times);
        }
        Bill {
            p,
            src,
            mana,
            life: price.life,
            exclude: None,
            pay_for: PayFor::Other,
            taps_src: false,
        }
    }

    fn w4ca_question(&mut self, k: W4cActcostPending) {
        let ask = match k.asked {
            Asked::Pay { price, .. } if price.waterbend > 0 => W4cActcostAsk::Waterbend,
            Asked::Pay { price, .. } if !price.parts.is_empty() => W4cActcostAsk::PayWith,
            Asked::Pay { price, .. } if price.times > 1 => W4cActcostAsk::PayTimes,
            Asked::Pay { .. } => W4cActcostAsk::Pay,
            Asked::PayX(_) => W4cActcostAsk::PayX,
            Asked::Keep(_) => W4cActcostAsk::Keep,
            Asked::ManaColor { .. } => W4cActcostAsk::ManaColor,
            Asked::CopyExiled(_) => W4cActcostAsk::CopyExiled,
            Asked::AnOpponent => W4cActcostAsk::AnOpponent,
            Asked::ToBottom => W4cActcostAsk::ToBottom,
            Asked::LifeToDraw => W4cActcostAsk::LifeToDraw,
        };
        let (source, player) = (k.src, k.player);
        self.w4ca.ask = Some(k);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cActcostPick(ask),
            },
        );
    }

    /// The answers to `LpPbWhy::W4cActcostPick`.
    pub(super) fn w4ca_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4ca.ask.as_ref() else {
            return vec![Action::No];
        };
        self.w4ca_answers(k)
    }

    fn w4ca_answers(&self, k: &W4cActcostPending) -> Vec<Action> {
        let (p, src) = (k.player, k.src);
        let mut v = Vec::new();
        match k.asked {
            Asked::Pay { price, .. } if price.waterbend > 0 => {
                let b = self.w4ca_price_bill(p, src, price, 1);
                v.extend(
                    self.w4ca_bend_options(&b, &k.chosen)
                        .into_iter()
                        .map(Action::Pick),
                );
                if self.w4ca_bend_rest(&b, &k.chosen) {
                    v.push(Action::Yes);
                }
            }
            Asked::Pay { price, .. } if !price.parts.is_empty() => {
                let b = self.w4ca_price_bill(p, src, price, 1);
                v.extend(
                    self.w4ca_next(&b, price.parts, &k.chosen)
                        .into_iter()
                        .map(Action::Pick),
                );
                if self.w4ca_enough(&b, price.parts, &k.chosen) {
                    v.push(Action::Yes);
                }
            }
            Asked::Pay { price, .. } if price.times > 1 => v.extend(
                (1..=price.times)
                    .take_while(|&n| {
                        self.w4ca_plan(&self.w4ca_price_bill(p, src, price, n), &[])
                            .is_some()
                    })
                    .map(Action::Mode),
            ),
            Asked::Pay { price, .. } => {
                if self
                    .w4ca_plan(&self.w4ca_price_bill(p, src, price, 1), &[])
                    .is_some()
                {
                    v.push(Action::Yes);
                }
            }
            Asked::PayX(mana) => v.extend(
                (0..=99)
                    .take_while(|&x| self.can_pay(p, &plus(mana, x), None))
                    .map(Action::Mode),
            ),
            Asked::Keep(_) => v.extend(
                self.battlefield
                    .iter()
                    .copied()
                    .filter(|x| self.types_of(*x).creature && !k.chosen.contains(x))
                    .map(Action::Pick),
            ),
            Asked::ManaColor { .. } => return (0..5).map(Action::Mode).collect(),
            Asked::CopyExiled(_) => return self.w4ca2_exiled(src).into_iter().map(Action::Pick).collect(),
            Asked::AnOpponent => return self.opponents(p).map(Action::ChoosePlayer).collect(),
            Asked::ToBottom => return k.chosen.iter().copied().map(Action::Pick).collect(),
            Asked::LifeToDraw => {
                if self.players[p].life >= 1 && !self.life_locked(p) {
                    v.push(Action::Yes); // CR 119.4, 119.8
                }
            }
        }
        v.push(Action::No);
        v
    }

    /// The answer to `LpPbWhy::W4cActcostPick`.
    pub(super) fn w4ca_decide(&mut self, a: Action) {
        let Some(mut k) = self.w4ca.ask.take() else {
            return;
        };
        let (p, src) = (k.player, k.src);
        match (k.asked, a) {
            (Asked::Pay { price, .. }, Action::Pick(x)) => {
                k.chosen.push(x);
                let b = self.w4ca_price_bill(p, src, price, 1);
                let more = if price.waterbend > 0 {
                    !self.w4ca_bend_options(&b, &k.chosen).is_empty()
                } else {
                    !self.w4ca_next(&b, price.parts, &k.chosen).is_empty()
                };
                if more {
                    self.w4ca_question(k);
                } else {
                    self.w4ca_settle(k, 1);
                }
            }
            (Asked::Pay { .. }, Action::Yes) => self.w4ca_settle(k, 1),
            (Asked::Pay { .. }, Action::Mode(n)) => self.w4ca_settle(k, n),
            (Asked::Pay { then, otherwise, .. }, _) => self.w4ca_declined(then, otherwise),
            (Asked::PayX(mana), Action::Mode(x)) => {
                self.pay_mana(p, &plus(mana, x), None);
                if let Some(r) = self.resolving.as_mut() {
                    r.item.x = x;
                }
            }
            (Asked::PayX(_), _) => self.w4ca_declined(W4cActcostThen::Rest, &[]),
            (Asked::Keep(n), Action::Pick(x)) => {
                k.chosen.push(x);
                if k.chosen.len() < n as usize && self.w4ca_answers(&k).len() > 1 {
                    self.w4ca_question(k);
                } else {
                    self.w4ca_destroy_rest(&k.chosen);
                }
            }
            (Asked::Keep(_), _) => self.w4ca_destroy_rest(&k.chosen),
            (Asked::ManaColor { to, n }, Action::Mode(c)) => {
                for _ in 0..n {
                    self.players[to]
                        .pool
                        .push(ManaSource::of(&[crate::Color::ALL[c as usize % 5]]));
                }
            }
            (Asked::ManaColor { .. }, _) => {}
            (Asked::CopyExiled(rider), Action::Pick(x)) => self.w4ca2_transform(src, Some(x), rider),
            (Asked::CopyExiled(_), _) => {}
            (Asked::AnOpponent, Action::ChoosePlayer(q)) => {
                (k.player, k.asked) = (q, Asked::ToBottom);
                self.w4ca_question(k);
            }
            (Asked::ToBottom, Action::Pick(x)) => self.w4ca2_one_returns(&k.chosen, x),
            (Asked::AnOpponent | Asked::ToBottom, _) => {}
            (Asked::LifeToDraw, Action::Yes) => {
                self.pay_life(p, 1);
                self.draw(p);
            }
            (Asked::LifeToDraw, _) => {}
        }
    }

    /// Pays the whole price, then what follows it.
    fn w4ca_settle(&mut self, k: W4cActcostPending, times: u8) {
        let Asked::Pay {
            price,
            then,
            otherwise,
        } = k.asked
        else {
            return;
        };
        let (p, src) = (k.player, k.src);
        let b = self.w4ca_price_bill(p, src, price, times);
        if price.waterbend > 0 {
            self.w4ca_bend(&b, &k.chosen);
        } else {
            let paid = self.w4ca_paid(&b, price.parts, &k.chosen);
            let Some(held) = self.w4ca_plan(&b, &paid) else {
                return self.w4ca_declined(then, otherwise);
            };
            self.w4ca_hold(&held, true);
            if b.mana != ManaCost::default() {
                self.pay_mana(p, &b.mana, None);
            }
            self.w4ca_hold(&held, false);
            if price.life > 0 {
                self.pay_life(p, price.life);
            }
            self.w4ca_perform(p, &paid);
        }
        let count = k.chosen.len().max(times as usize).max(1) - 1;
        let trigger = match then {
            W4cActcostThen::Rest => return,
            W4cActcostThen::Reflexive(n) => n as usize,
            W4cActcostThen::ReflexiveByCount(n) => n as usize + count,
            W4cActcostThen::ReflexiveAboutActive(n) => {
                return self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n as usize),
                    about: Some(self.active),
                    ..Game::casting(src, p)
                });
            }
        };
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::Reflexive(trigger));
        }
    }

    /// `Game::library_free_casts_to_bottom`: closes this lane's window on a library card, which is
    /// shuffled in if it wasn't cast. False for any other window.
    pub(super) fn w4ca_library_cast_closes(&mut self) -> bool {
        let Some((p, c)) = self.w4ca.library_cast.take() else {
            return false;
        };
        self.free_casts_from_library = false;
        if self.obj(c).zone == Zone::Library {
            self.obj_mut(c).cast_free = false;
            self.shuffle_library(p);
        }
        true
    }

    fn w4ca_declined(&mut self, then: W4cActcostThen, otherwise: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            if then == W4cActcostThen::Rest {
                r.remaining.clear();
            }
            for &e in otherwise.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    fn w4ca_destroy_rest(&mut self, spared: &[ObjId]) {
        let doomed: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature && !spared.contains(&x))
            .collect();
        for x in doomed {
            self.destroy(x);
        }
    }

    /// Resolves [`Effect::LaneW4cActcost`].
    pub(super) fn w4ca_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cActcostEffect) {
        let (p, src) = (item.controller, item.source);
        let new = |asked| W4cActcostPending {
            player: p,
            src,
            asked,
            chosen: Vec::new(),
        };
        match e {
            W4cActcostEffect::MayPay {
                price,
                then,
                otherwise,
            } => {
                let k = new(Asked::Pay {
                    price,
                    then,
                    otherwise,
                });
                // CR 118.3: with no way to pay all of it, there is nothing to choose.
                if self.w4ca_answers(&k).len() == 1 {
                    self.w4ca_declined(then, otherwise);
                } else {
                    self.w4ca_question(k);
                }
            }
            W4cActcostEffect::MayPayX(mana) => {
                let k = new(Asked::PayX(mana));
                if self.w4ca_answers(&k).len() == 1 {
                    self.w4ca_declined(W4cActcostThen::Rest, &[]);
                } else {
                    self.w4ca_question(k);
                }
            }
            W4cActcostEffect::KeepCreaturesDestroyRest(n) => {
                let k = new(Asked::Keep(n));
                if self.w4ca_answers(&k).len() > 1 {
                    self.w4ca_question(k);
                }
            }
            W4cActcostEffect::SacrificeSourceIfYouDo => {
                let there = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
                // CR 701.21a: only its controller can sacrifice it.
                if there && self.obj(src).controller == p && !self.cant_be_sacrificed(src) {
                    self.w4ca_perform(p, &[(W4cActcostVerb::Sacrifice, src)]);
                } else {
                    self.w4ca_declined(W4cActcostThen::Rest, &[]);
                }
            }
            W4cActcostEffect::TargetPlayerAddsOneColorPerPaid { slot, n } => {
                for to in self.players_for(item, legal, crate::effect::Who::TargetPlayer(slot)) {
                    let n = item.amount * i32::from(n);
                    self.w4ca_question(new(Asked::ManaColor { to, n }));
                }
            }
            W4cActcostEffect::PutSelfOnTopOfLibrary => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.move_to(src, Zone::Library);
                }
            }
            W4cActcostEffect::CounterIfWeaker => self.w4ca2_counter_if_weaker(item),
            W4cActcostEffect::GainControlOfSource => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.lppd_give_control(src, p);
                }
            }
            W4cActcostEffect::OwnerDrawsOthersLosePerMinusCounter => self.w4ca2_owner_draws(src),
            W4cActcostEffect::QuestCounterOnThat => {
                if let Some(x) = item.extra {
                    self.w3ch_put(p, x, 8, 1);
                }
            }
            W4cActcostEffect::ControllerMayPayLifeToDraw { yours } => {
                let that = item.extra.map(|x| self.obj(x).controller);
                if let Some(q) = if yours { Some(p) } else { that } {
                    let mut k = new(Asked::LifeToDraw);
                    k.player = q;
                    if !self.has_left(q) && self.w4ca_answers(&k).len() > 1 {
                        self.w4ca_question(k);
                    }
                }
            }
            W4cActcostEffect::ExileTopXPlayFree { slot } => self.w4ca3_exile_and_play(item, legal, slot),
            W4cActcostEffect::LookAtTopX(pick) => {
                let look = Effect::LookAtTop {
                    n: item.x,
                    pick,
                    chosen_to: crate::effect::LookTo::Hand,
                    rest_to: crate::effect::LookRest::BottomRandom,
                };
                if item.x > 0 {
                    self.run_effect(item, legal, look);
                }
            }
            W4cActcostEffect::PumpBearerPerEnergy => self.w4ca2_pump_bearer(item, legal),
            W4cActcostEffect::OpponentSendsOneToBottom => {
                let mut k = new(Asked::AnOpponent);
                k.chosen = self.w4ca2_exiled_last(src);
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                match (&k.chosen[..], &opponents[..]) {
                    ([], _) | (_, []) => {}
                    (&[one], _) => self.w4ca2_one_returns(&[one], one),
                    (_, &[q]) => {
                        (k.player, k.asked) = (q, Asked::ToBottom);
                        self.w4ca_question(k);
                    }
                    _ => self.w4ca_question(k),
                }
            }
            W4cActcostEffect::TransformCopyingExiled(rider) => {
                if self.w4ca2_can_transform(item) {
                    match self.w4ca2_exiled(src)[..] {
                        [] => self.w4ca2_transform(src, None, rider),
                        [one] => self.w4ca2_transform(src, Some(one), rider),
                        _ => self.w4ca_question(new(Asked::CopyExiled(rider))),
                    }
                }
            }
            W4cActcostEffect::CastFoundFromLibraryFree => {
                if let Some(c) = self.lppa.found.take() {
                    self.obj_mut(c).cast_free = true;
                    self.free_casts.push(c);
                    self.free_caster = p;
                    self.free_casts_one = true;
                    self.free_casts_from_library = true;
                    self.w4ca.library_cast = Some((p, c));
                }
            }
            W4cActcostEffect::RevealUntilInstantOrSorcery => {
                let mut rest: Vec<ObjId> = self.players[p].library.iter().rev().copied().collect();
                let spell = |&c: &ObjId| self.def_of(c).types.instant || self.def_of(c).types.sorcery;
                if let Some(k) = rest.iter().position(spell) {
                    let found = rest[k];
                    rest.truncate(k);
                    self.move_to(found, Zone::Hand);
                }
                self.put_among_rest(p, rest, false);
            }
            W4cActcostEffect::BecomeArtifactCreature | W4cActcostEffect::BaseSelfEot(..) => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let change = match e {
                        W4cActcostEffect::BaseSelfEot(power, toughness) => TypeChange {
                            turn: self.turn,
                            base_pt: Some((power, toughness)),
                            ..TypeChange::default()
                        },
                        _ => TypeChange {
                            turn: u32::MAX,
                            artifact: true,
                            creature: true,
                            ..TypeChange::default()
                        },
                    };
                    self.add_type_change(src, change);
                }
            }
        }
    }
}

/// `mana` and {X} with this X.
fn plus(mana: ManaCost, x: u8) -> ManaCost {
    ManaCost {
        generic: mana.generic.saturating_add(x),
        ..mana
    }
}
