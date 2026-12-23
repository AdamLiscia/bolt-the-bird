//! Push 4 core, lane dmgdies: dying, sacrifices, cards going to and leaving graveyards, and what
//! players do.
//!
//! - [`When::LaneW4cDd`] with a [`W4cDdWhen`]; [`Effect::LaneW4cDd`] with a [`W4cDdEffect`]; one
//!   static per card, [`W4cDdStatic`] (`LpPbExt::w4c_dd`); choices are `LpPbWhy::W4cDdPick`.
//! - A dying permanent is as it last existed on the battlefield (CR 603.10a, 608.2h):
//!   [`W4cDdLast`], taken as it leaves. "Alone" (CR 506.5), "enchanted" and "equipped" are as the
//!   event began, so what left at the same moment still counts.
//! - "It" and "that card" are `StackItem::extra`, and `StackItem::amount` is its zone-change count
//!   then, so an effect never touches a later object that is the same card (CR 400.7).
//! - An event is one instruction, one check of state-based actions, or what a player does with
//!   priority. "Put into a graveyard" triggers don't look back (CR 603.10): they are judged as the
//!   event ends, by the permanents and graveyard cards there then. "Cards leave your graveyard"
//!   looks back, and happens once for an event.
//! - What left earlier in an event still sees what leaves after it (CR 603.10a):
//!   [`Game::w4cdd_gone_watchers`], and `w4cdd_again` for what makes abilities trigger again.
//! - A commander put into the command zone in place of its graveyard still died (CR 903.9a).
//!
//! The triggers' sources are found by three small functions: [`Game::w4cdd_watchers`] (battlefield),
//! `w4cdd_graveyard_watchers` and `w4cdd_sacrifice_watchers`.
//!
//! Everything is behind [`W4cDdState::on`], set only by a card that uses this lane.

use super::*;

/// Trigger numbers for abilities a source's card doesn't have (any more); apart from those of lp_p.rs
/// (1 << 24), w3c_f.rs (1 << 25), and unmerged lanes (1 << 26 to 1 << 28). It fits an i32 too.
/// `Game::trigger_snapshots` has the ability.
const KEPT_TRIGGERS: usize = 1 << 29;

/// The subtypes the lane's triggers ask a permanent that left about.
const ASKED: [&str; 2] = ["Desert", "Phoenix"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdWho {
    /// The source.
    This,
    Another,
    /// "This or another [...]": the source whatever it was, or another that was what's asked.
    ThisOrAnother,
    /// Any permanent, the source too.
    Any,
}

/// Whose permanent it was, from the trigger's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdWhose {
    You,
    Opponent,
    Anyone,
}

/// What the permanent was as it last existed on the battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdWas {
    Creature,
    ArtifactOrCreature,
    Nontoken,
    FaceDown,
    Colorless,
    /// At least one Aura was attached to it.
    Enchanted,
    /// At least one Equipment was attached to it.
    Equipped,
    /// It was the only attacking creature, or the only blocking one (CR 506.5).
    CombatAlone,
    /// An attacking creature you control, or a blocking creature an opponent controls.
    YourAttackerOrTheirBlocker,
    ToughnessLessThan(i32),
    ManaValueAtLeast(u32),
    OwnedByAnotherPlayer,
    /// One of [`ASKED`].
    Subtype(&'static str),
    /// It dealt combat damage to a player this turn.
    HitAPlayerThisTurn,
}

/// The lane's triggers ([`When::LaneW4cDd`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdWhen {
    /// "Whenever [a permanent] dies", or is put into a graveyard from the battlefield.
    Dies {
        who: W4cDdWho,
        whose: W4cDdWhose,
        was: &'static [W4cDdWas],
    },
    /// "When this leaves the battlefield". The amount is its zone-change count there.
    ThisLeaves,
    /// "Whenever another [subtype] you control dies", from its owner's graveyard, where the source
    /// must have been already (CR 603.10a).
    InGraveyardYourSubtypeDies(&'static str),
    /// "Whenever you sacrifice another [permanent] [during your turn]".
    YouSacrificeAnother {
        was: &'static [W4cDdWas],
        your_turn: bool,
    },
    /// "Whenever a creature card is put into an opponent's graveyard from [anywhere, or their
    /// library]".
    CreatureCardToOpponentsGraveyard { from_library: bool },
    /// "Whenever a [subtype] card is put into your graveyard from your hand or library".
    SubtypeCardToYourGraveyardFromHandOrLibrary(&'static str),
    /// "Whenever one or more cards are put into your graveyard from your library"; the amount is how
    /// many card types are among them.
    CardsMilledToYourGraveyard,
    /// "Whenever a land card is put into a graveyard from anywhere", from the source's graveyard.
    InGraveyardLandCardToAGraveyard,
    /// "Whenever an opponent mills a nonland card, if this is in your graveyard".
    InGraveyardOpponentMillsNonland,
    /// "Whenever one or more creature cards leave your graveyard".
    CreatureCardsLeaveYourGraveyard,
    /// "Whenever one or more artifact cards leave your graveyard".
    ArtifactCardsLeaveYourGraveyard,
    /// "Whenever you create one or more tokens for the first time each turn".
    FirstTokensEachTurn,
    /// Equipment: "equipped creature has 'Whenever you cast a noncreature spell, ...'": the
    /// creature's ability, its controller's.
    EquippedYouCastNoncreature,
    /// Equipment: "... 'whenever you draw your third card each turn, ...'", as above.
    EquippedYouDrawThird,
    /// "Whenever an opponent activates an ability of an artifact they control", mana abilities too.
    /// That player is `StackItem::about`.
    OpponentActivatesArtifact,
    /// "Whenever an opponent attacks one or more planeswalkers you control".
    OpponentAttacksYourPlaneswalkers,
    /// "Whenever a permanent you control becomes the target of a spell or ability an opponent
    /// controls".
    YourPermanentTargetedByOpponent,
    /// A Curse: "At the beginning of each end step", about the enchanted player.
    EachEndStepEnchantedPlayer,
    /// "At the beginning of each end step, if a creature card left your graveyard this turn". Once
    /// true it stays true for the turn, so there's nothing to check again on resolution.
    EachEndStepIfCreatureCardLeftYourGraveyard,
}

/// The lane's effects ([`Effect::LaneW4cDd`]). "It" is the trigger's `extra`, only while it is still
/// the object the trigger was about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdEffect {
    /// "Exile it", from the graveyard.
    ExileIt,
    /// "Exile it", remembered as exiled with the source.
    ExileItWithSource,
    /// "If that creature was a token, put a +1/+1 counter on" the source.
    CounterOnSourceIfItWasAToken,
    /// "Return each card exiled with it to the battlefield under your control." The amount is the
    /// source's zone-change count on the battlefield.
    ReturnExiledWithSource,
    /// "Return up to X cards from among cards exiled with this to their owners' hands": X is the
    /// amount; you choose.
    ReturnUpToAmountExiledWithSource,
    /// "Exile it if it's an instant or sorcery card. You may cast that card until the end of your
    /// next turn."
    ExileItIfInstantOrSorceryMayCast,
    /// "Manifest the top card of your library" (CR 701.40).
    ManifestTop,
    /// "Return it to the battlefield under its owner's control": the source.
    ReturnSource,
    /// "Return this card from your graveyard to your hand."
    SourceToHand,
    /// "You may pay life equal to its mana value. If you do, put it onto the battlefield under your
    /// control. It's a [subtype] in addition to its other types."
    MayPayLifePutIt(&'static [&'static str]),
    /// "Put that card onto the battlefield under your control at the beginning of your next end
    /// step."
    PutItAtYourNextEndStep,
    /// What that delayed trigger does.
    PutIt,
    /// Return the creature card in this slot to the battlefield under your control. It gains haste.
    /// "Exile it at the beginning of your next upkeep."
    ReanimateHasteExileAtYourNextUpkeep(u8),
    /// What that delayed trigger does.
    ExileItFromBattlefield,
    /// Permanents you control with one of these subtypes gain the keywords until end of turn, and
    /// the source's card's trigger number `attack` whenever they attack.
    SubtypesGain {
        subtypes: &'static [&'static str],
        keywords: Keywords,
        attack: usize,
    },
    /// "Create X tapped [tokens], where X is the number of cards that were put into your graveyard
    /// from your hand or library this turn."
    TappedTokensPerCardFromHandOrLibrary(usize),
    /// "That player mills X cards, where X is the number of cards put into their graveyard from
    /// anywhere this turn."
    ThatPlayerMillsPerGraveyardCard,
    /// "If you control `at_least` or more [subtype]s, create that many [tokens]. They gain haste."
    TokensPerSubtypeHaste {
        subtype: &'static str,
        at_least: u8,
        def: usize,
    },
    /// "Each opponent loses" the amount.
    EachOpponentLosesAmount,
    /// The source deals this much damage to that player (`StackItem::about`).
    DamageThatPlayer(i32),
    /// Put +1/+1 counters equal to the source's power on the slot; its last known power once it
    /// has left (CR 608.2h).
    CountersEqualToSourcePower(u8),
    /// "Put a +1/+1 counter on this creature."
    CounterOnSource,
    /// "You may discard a card. If you do, draw a card. If a creature card was discarded this way,
    /// draw two cards instead."
    MayDiscardDrawTwoIfCreature,
    /// Annihilator (CR 702.86), given by `SubtypesGain`: the player that creature attacks
    /// (`StackItem::about`) sacrifices this many permanents. The source's card may be another one by
    /// then, so this doesn't ask it who is meant.
    ThatPlayerSacrifices(u8),
}

/// The lane's static abilities (one per card).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdStatic {
    /// "Creatures you control have wither."
    YourCreaturesHaveWither,
    /// "If a Zombie you control would deal combat damage to a player, instead that player mills that
    /// many cards."
    YourZombiesMillInstead,
    /// "If a Warlock you control would die, exile it instead."
    YourWarlocksExiledInstead,
}

/// What `LpPbWhy::W4cDdPick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDdAsk {
    /// `Yes`: pay this much life and put the card onto the battlefield. `No`: don't.
    PayLife(i32),
    /// `Pick` a card to return to its owner's hand; `No`: no more.
    ReturnToHand,
    /// `Pick` a card to discard; `No`: don't.
    Discard,
}

/// The choice in progress ([`W4cDdAsk`]).
#[derive(Clone, Debug)]
pub struct W4cDdPick {
    pub ask: W4cDdAsk,
    pub options: Vec<ObjId>,
    /// How many more may be picked.
    pub left: i32,
    /// The subtypes the card `PayLife` is about gains.
    subtypes: &'static [&'static str],
}

/// A permanent as it last existed on the battlefield.
#[derive(Clone, Debug)]
struct W4cDdLast {
    id: ObjId,
    /// Its zone-change count on the battlefield.
    zcc: u32,
    dies: bool,
    controller: PlayerId,
    owner: PlayerId,
    types: Types,
    token: bool,
    face_down: bool,
    colorless: bool,
    toughness: i32,
    mana_value: u32,
    attacking: bool,
    blocking: bool,
    alone: bool,
    enchanted: bool,
    equipped: bool,
    hit_a_player: bool,
    /// Those of [`ASKED`] it had.
    subtypes: Vec<&'static str>,
    /// Its own lane triggers (none if it had lost its abilities).
    triggers: Vec<(usize, W4cDdWhen, Ability)>,
    /// It was Teysa Karlov, Gandalf the White, Hushbringer or Lorcan, with its abilities.
    teysa: bool,
    gandalf: bool,
    hushbringer: bool,
    exiles_warlocks: bool,
    /// How many Masamunes equipped it.
    masamunes: usize,
    /// A melded permanent's other card (CR 713.8).
    other: Option<ObjId>,
}

impl W4cDdLast {
    /// What Gandalf the White looks for in a permanent that leaves.
    fn legendary_or_artifact(&self) -> bool {
        self.types.legendary || self.types.artifact
    }
}

/// A source whose triggers are looked at.
#[derive(Clone, Debug)]
struct W4cDdWatcher {
    id: ObjId,
    zcc: u32,
    controller: PlayerId,
    triggers: Vec<(usize, W4cDdWhen, Ability)>,
}

/// What the trigger is told.
#[derive(Clone, Copy, Debug, Default)]
struct W4cDdAbout {
    extra: Option<ObjId>,
    amount: i32,
    player: Option<PlayerId>,
}

/// A card that was put into a graveyard.
#[derive(Clone, Debug)]
struct W4cDdArrival {
    id: ObjId,
    /// Its zone-change count in the graveyard.
    zcc: u32,
    owner: PlayerId,
    from: Zone,
    types: Types,
    /// The kindred card type, which [`Types`] doesn't have.
    kindred: bool,
    /// A creature that died put it there.
    creature_died: bool,
    /// So did a legendary permanent or an artifact that left the battlefield.
    legendary_or_artifact_left: bool,
}

/// When a delayed trigger happens (CR 603.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum W4cDdAt {
    YourEndStep,
    YourUpkeep,
}

#[derive(Clone, Debug)]
struct W4cDdDelayed {
    at: W4cDdAt,
    source: ObjId,
    controller: PlayerId,
    /// The object it is about, and its zone-change count.
    it: (ObjId, u32),
    effect: W4cDdEffect,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDdState {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// Permanents on their way out, between `Game::move_to` and the triggers.
    leaving: Vec<W4cDdLast>,
    // ---- this event ----
    /// Something has left the battlefield; the three lists below are as they were before it.
    open: bool,
    attackers: Vec<ObjId>,
    blockers: Vec<ObjId>,
    /// (host, its zone-change count, an Aura, an Equipment) for each attached permanent.
    attached: Vec<(ObjId, u32, bool, bool)>,
    last: Vec<W4cDdLast>,
    entered: Vec<ObjId>,
    arrivals: Vec<W4cDdArrival>,
    /// The players who milled a nonland card, once for each.
    milled_nonland: Vec<PlayerId>,
    /// "One or more cards leave" triggers that have happened: (source, its zcc, trigger).
    left_fired: Vec<(ObjId, u32, usize)>,
    /// The instruction under way: its source, then its text without and with numbers.
    instruction: Option<(ObjId, String, String)>,
    // ---- this turn ----
    /// Cards put into each player's graveyard: (turn, from anywhere, from their hand or library).
    counts: Seats<(u32, u32, u32)>,
    /// The turn a creature card last left each player's graveyard.
    creature_card_left: Seats<u32>,
    /// Creatures that dealt combat damage to a player: (creature, its zcc, turn).
    hit_a_player: Vec<(ObjId, u32, u32)>,
    delayed: Vec<W4cDdDelayed>,
    /// Melded permanents that left: (host card, its zone-change count then, the other card, its own).
    melded_left: Vec<(ObjId, u32, ObjId, u32)>,
    /// How many [`KEPT_TRIGGERS`] numbers are used.
    kept: usize,
    /// The choice in progress.
    pub pick: Option<W4cDdPick>,
}

fn uses_lane(a: &Ability) -> bool {
    let lane = |e: &Effect| matches!(e, Effect::LaneW4cDd(_));
    a.effects.iter().any(lane) || a.modes.iter().any(|m| m.effects.iter().any(lane))
}

/// How many card types (CR 205.2a) are in `types`, besides kindred.
fn card_types(types: &[Types]) -> i32 {
    let has: [fn(&Types) -> bool; 8] = [
        |t| t.artifact,
        |t| t.battle,
        |t| t.creature,
        |t| t.enchantment,
        |t| t.instant,
        |t| t.land,
        |t| t.planeswalker,
        |t| t.sorcery,
    ];
    has.iter().filter(|h| types.iter().any(|t| h(t))).count() as i32
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cdd_note_def(&mut self, def: usize) {
        if self.w4dd.on {
            return;
        }
        let d = &self.defs[def];
        self.w4dd.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w4c_dd.is_some()
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::LaneW4cDd(_)) || uses_lane(&t.ability))
                || f.spell.iter().any(uses_lane)
                || f.activated.iter().any(|a| uses_lane(&a.ability))
                || f.loyalty_abilities.iter().any(|a| uses_lane(&a.1))
        });
    }

    // ---- the triggers' sources ----

    fn w4cdd_triggers(&self, id: ObjId) -> Vec<(usize, W4cDdWhen, Ability)> {
        let triggers = self.def_of(id).triggers.iter().enumerate();
        triggers
            .filter_map(|(n, t)| match t.when {
                When::LaneW4cDd(w) => Some((n, w, t.ability.clone())),
                _ => None,
            })
            .collect()
    }

    /// The permanents with lane triggers, as they are now. bugs18's place to switch: every trigger
    /// from the battlefield is found here.
    fn w4cdd_watchers(&self) -> Vec<W4cDdWatcher> {
        self.battlefield
            .iter()
            .copied()
            // One that is just moving is in the new zone's list already.
            .filter(|&x| self.obj(x).zone == Zone::Battlefield)
            .filter(|&x| {
                let lane = |t: &crate::Trigger| matches!(t.when, When::LaneW4cDd(_));
                self.def_of(x).triggers.iter().any(lane)
                    && !self.lost_abilities(x)
                    // The lane's one Room has its trigger on the left door.
                    && self.door_applies(x, 0)
            })
            .map(|x| W4cDdWatcher {
                id: x,
                zcc: self.obj(x).zcc,
                controller: self.obj(x).controller,
                triggers: self.w4cdd_triggers(x),
            })
            .collect()
    }

    /// The cards in graveyards with lane triggers; most of those say they work only on the
    /// battlefield, by being other kinds of [`W4cDdWhen`].
    fn w4cdd_graveyard_watchers(&self) -> Vec<W4cDdWatcher> {
        self.seats()
            .flat_map(|q| self.players[q].graveyard.iter().copied().map(move |c| (q, c)))
            .filter(|&(_, c)| self.obj(c).zone == Zone::Graveyard)
            .map(|(q, c)| W4cDdWatcher {
                id: c,
                zcc: self.obj(c).zcc,
                controller: q,
                triggers: self.w4cdd_triggers(c),
            })
            .filter(|w| !w.triggers.is_empty())
            .collect()
    }

    /// The permanents that left earlier in this event, as they last existed: leaves-the-battlefield
    /// and sacrifice triggers look back (CR 603.10a), and the engine moves one at a time. One that
    /// has returned meanwhile is among [`Game::w4cdd_watchers`].
    ///
    /// Lane bugs18 replaces the triggers of a watcher that left with those it has on a copy of the
    /// game, except a copy's or a melded permanent's; nothing happens twice with both.
    fn w4cdd_gone_watchers(&self) -> Vec<W4cDdWatcher> {
        self.w4dd
            .last
            .iter()
            .filter(|v| !v.triggers.is_empty() && self.obj(v.id).zone != Zone::Battlefield)
            .map(|v| W4cDdWatcher {
                id: v.id,
                zcc: v.zcc,
                controller: v.controller,
                triggers: v.triggers.clone(),
            })
            .collect()
    }

    /// "Whenever you sacrifice": also the permanents that left in this event, before or with what
    /// was sacrificed (Szarel's ruling).
    fn w4cdd_sacrifice_watchers(&self) -> Vec<W4cDdWatcher> {
        let mut watchers = self.w4cdd_watchers();
        watchers.extend(self.w4cdd_gone_watchers());
        watchers
    }

    /// A trigger number for `ability` of `id`, whose card doesn't have it (`Game::ability_of`).
    fn w4cdd_keep(&mut self, id: ObjId, zcc: u32, ability: Ability) -> usize {
        let n = KEPT_TRIGGERS + self.w4dd.kept;
        self.w4dd.kept += 1;
        self.trigger_snapshots.push((id, zcc, n, ability));
        n
    }

    /// `w`'s trigger `n` happens.
    fn w4cdd_trigger(&mut self, w: &W4cDdWatcher, n: usize, ability: &Ability, about: W4cDdAbout) {
        // A copy, or a back face, that left is its own card's front face again (CR 707.2, 712.8a).
        let printed = self.def_of(w.id).triggers.get(n);
        let has_it = printed.is_some_and(|t| matches!(t.when, When::LaneW4cDd(_)) && t.ability == *ability);
        let n = if has_it {
            n
        } else {
            self.w4cdd_keep(w.id, w.zcc, ability.clone())
        };
        let before = self.triggered.len();
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: about.extra,
            amount: about.amount,
            about: about.player,
            source_zcc: Some(w.zcc),
            ..Game::casting(w.id, w.controller)
        });
        if let Some(it) = about.extra {
            self.fill_triggering(before, it);
        }
    }

    /// Every trigger from the battlefield for which `hit` gives something.
    fn w4cdd_fire(&mut self, hit: impl Fn(&Game, &W4cDdWatcher, W4cDdWhen) -> Option<W4cDdAbout>) {
        for w in self.w4cdd_watchers() {
            for (n, when, ability) in &w.triggers {
                if let Some(about) = hit(self, &w, *when) {
                    self.w4cdd_trigger(&w, *n, ability, about);
                }
            }
        }
    }

    // ---- events ----

    /// What comes next isn't simultaneous with what came before. The triggers of the cards that
    /// were put into graveyards happen now.
    pub(super) fn w4cdd_event_over(&mut self) {
        let s = &mut self.w4dd;
        s.open = false;
        s.attackers.clear();
        s.blockers.clear();
        s.attached.clear();
        let last = std::mem::take(&mut s.last);
        s.entered.clear();
        s.left_fired.clear();
        s.instruction = None;
        let arrivals = std::mem::take(&mut s.arrivals);
        let milled = std::mem::take(&mut s.milled_nonland);
        if !arrivals.is_empty() || !milled.is_empty() {
            self.w4cdd_arrived(&arrivals, &milled, &last);
        }
    }

    /// A player acts. With priority, that's a new event; an answer to a choice is part of the old one
    /// ("each player sacrifices a creature" happens at once, CR 101.4).
    pub(super) fn w4cdd_acts(&mut self) {
        if matches!(self.pending, Pending::Priority(_) | Pending::FreeCast(_)) {
            self.w4cdd_event_over();
        }
    }

    /// `item`'s next instruction is about to happen (CR 608.2c). "Destroy two target creatures" is
    /// one instruction written as two effects, which differ only in the slot's number.
    pub(super) fn w4cdd_effect_begins(&mut self, item: &StackItem, e: Effect) {
        let full = format!("{e:?}");
        let text: String = full.chars().filter(|c| !c.is_ascii_digit()).collect();
        let same = self
            .w4dd
            .instruction
            .as_ref()
            .is_some_and(|i| i.0 == item.source && i.1 == text && i.2 != full);
        if !same {
            self.w4cdd_event_over();
        }
        self.w4dd.instruction = Some((item.source, text, full));
    }

    /// The first permanent of this event is about to leave.
    fn w4cdd_open(&mut self) {
        if self.w4dd.open {
            return;
        }
        let here = |x: &ObjId| self.obj(*x).zone == Zone::Battlefield;
        let (attackers, blockers) = self.combat.as_ref().map_or((Vec::new(), Vec::new()), |c| {
            let mut blockers: Vec<ObjId> = c.blocks.iter().map(|b| b.0).filter(here).collect();
            blockers.sort_unstable_by_key(|b| b.0);
            blockers.dedup();
            (c.attackers.iter().copied().filter(here).collect(), blockers)
        });
        let attached = self
            .battlefield
            .iter()
            .filter_map(|&x| {
                let (o, d) = (self.obj(x), self.def_of(x));
                let (host, zcc) = o.attached_to?;
                let aura = d.aura || d.reanimating_aura || o.bestowed;
                (self.obj(host).zcc == zcc).then(|| (host, zcc, aura, self.has_subtype(x, "Equipment")))
            })
            .collect();
        let s = &mut self.w4dd;
        s.open = true;
        s.attackers = attackers;
        s.blockers = blockers;
        s.attached = attached;
    }

    // ---- moves ----

    /// `id` is about to move, and is still what it was. `headed` is where it was going before a
    /// commander's move to the command zone was considered (`Game::move_to`). Returns the triggers
    /// `w4cdd_hold` set aside, which `move_to` puts back as it ends (`w4cdd_put_back`), so that nothing
    /// that repeats or drops the triggers of this move (Teysa Karlov, Hushbringer) counts them in.
    pub(super) fn w4cdd_moving(
        &mut self,
        id: ObjId,
        from: Zone,
        to: Zone,
        headed: Zone,
    ) -> Vec<(usize, StackItem)> {
        if from == Zone::Stack || to == Zone::Stack {
            self.w4cdd_event_over(); // a cast, or a spell's last step, is its own event
        }
        if from != Zone::Battlefield || to == Zone::Battlefield {
            return Vec::new();
        }
        self.w4cdd_open();
        let held = self.w4cdd_hold(id);
        let dies = match to {
            Zone::Graveyard => true,
            Zone::Command => headed == Zone::Graveyard && !self.w4cdd_dies_elsewhere(id),
            _ => false,
        };
        let last = self.w4cdd_look(id, dies);
        self.w4dd.leaving.push(last);
        held
    }

    /// The permanent `id`, on the battlefield, as it is now.
    fn w4cdd_look(&self, id: ObjId, dies: bool) -> W4cDdLast {
        let (o, d, types) = (self.obj(id), self.def_of(id), self.types_of(id));
        let s = &self.w4dd;
        let combat = self.combat.as_ref();
        let attacking = combat.is_some_and(|c| c.attackers.contains(&id));
        let blocking = combat.is_some_and(|c| c.blocks.iter().any(|b| b.0 == id));
        let on_it = |what: fn(&(ObjId, u32, bool, bool)) -> bool| {
            s.attached.iter().any(|a| (a.0, a.1) == (id, o.zcc) && what(a))
        };
        let front = &self.defs[o.def];
        let melded = self.lpx.melded.iter().find(|m| m.host == id);
        let able = !self.lost_abilities(id);
        let mana_value = if o.face_down || o.eternalized {
            0
        } else if let (true, Some(prototype)) = (o.prototyped, d.mana_ext.prototype) {
            prototype.0.mana_value() // CR 719.3b
        } else if o.transformed && !front.modal_back {
            front.cost.mana_value() // CR 202.3b
        } else if let (Some(m), None) = (melded, o.printed_def) {
            let other = self.obj(m.other).def;
            self.defs[m.host_def].cost.mana_value() + self.defs[other].cost.mana_value()
        // CR 202.3c
        } else {
            d.cost.mana_value()
        };
        W4cDdLast {
            id,
            zcc: o.zcc,
            dies,
            controller: o.controller,
            owner: o.owner,
            types,
            token: self.is_token(id),
            face_down: o.face_down,
            colorless: self.colors_of(id) == [false; 5],
            toughness: if types.creature { self.toughness(id) } else { 0 },
            mana_value,
            attacking,
            blocking,
            alone: (attacking && s.attackers == [id]) || (blocking && s.blockers == [id]),
            enchanted: on_it(|a| a.2),
            equipped: on_it(|a| a.3),
            hit_a_player: s.hit_a_player.contains(&(id, o.zcc, self.turn)),
            subtypes: ASKED.into_iter().filter(|s| self.has_subtype(id, s)).collect(),
            triggers: if able && self.door_applies(id, 0) {
                self.w4cdd_triggers(id)
            } else {
                Vec::new()
            },
            teysa: able && d.lp_pd.teysa,
            gandalf: able && d.lp_pd.gandalf,
            hushbringer: able
                && d.suppresses_triggers == Some(crate::card::Suppression::CreaturesEnteringOrDying),
            exiles_warlocks: able && d.lp_pb.w4c_dd == Some(W4cDdStatic::YourWarlocksExiledInstead),
            masamunes: if types.creature {
                self.grpc7_masamunes(id)
            } else {
                0
            },
            other: melded.map(|m| m.other),
        }
    }

    /// The waiting lane triggers of a copy, or of a back face, that is about to be its own card's
    /// front face again: kept apart with their abilities.
    fn w4cdd_hold(&mut self, id: ObjId) -> Vec<(usize, StackItem)> {
        let o = self.obj(id);
        if o.printed_def.is_none() && !o.transformed {
            return Vec::new();
        }
        self.w4cdd_take(id)
    }

    /// `id`, a melded permanent, has left the battlefield and is about to be its own card again
    /// (CR 713.8): its waiting lane triggers. `Game::lpx_left_battlefield` puts them back once it has
    /// dropped the others; taken out meanwhile, none can happen twice. Its other card is about to move
    /// to the same zone (CR 713.8c).
    pub(super) fn w4cdd_melded(&mut self, id: ObjId) -> Vec<(usize, StackItem)> {
        if !self.w4dd.on {
            return Vec::new();
        }
        if let Some(other) = self.lpx.melded.iter().find(|m| m.host == id).map(|m| m.other) {
            let entry = (id, self.obj(id).zcc, other, self.obj(other).zcc + 1);
            self.w4dd.melded_left.push(entry);
        }
        self.w4cdd_take(id)
    }

    /// Puts what `w4cdd_take` took back where it was: whoever remembered how many triggers were waiting
    /// before a move still finds the new ones after those.
    pub(super) fn w4cdd_put_back(&mut self, taken: Vec<(usize, StackItem)>) {
        for (at, t) in taken {
            let at = at.min(self.triggered.len());
            self.triggered.insert(at, t);
        }
    }

    /// Takes the waiting lane triggers of `id` out of the waiting ones, with their places, and with
    /// their abilities kept.
    fn w4cdd_take(&mut self, id: ObjId) -> Vec<(usize, StackItem)> {
        let mut taken = Vec::new();
        for (at, mut t) in std::mem::take(&mut self.triggered).into_iter().enumerate() {
            let ability = match t.kind {
                StackKind::Trigger(n) if t.source == id => self
                    .def_of(id)
                    .triggers
                    .get(n)
                    .filter(|x| matches!(x.when, When::LaneW4cDd(_)))
                    .map(|x| x.ability.clone()),
                _ => None,
            };
            let kept = matches!(t.kind, StackKind::Trigger(n) if t.source == id && (KEPT_TRIGGERS..KEPT_TRIGGERS << 1).contains(&n));
            if let Some(ability) = ability {
                let zcc = t.source_zcc.unwrap_or(self.obj(id).zcc);
                t.kind = StackKind::Trigger(self.w4cdd_keep(id, zcc, ability));
                t.source_zcc = Some(zcc);
                taken.push((at, t));
            } else if kept {
                taken.push((at, t));
            } else {
                self.triggered.push(t);
            }
        }
        taken
    }

    /// Whether another replacement (not a commander's) keeps `id` from its graveyard, as
    /// `Game::move_to` applies them after a commander's.
    fn w4cdd_dies_elsewhere(&self, id: ObjId) -> bool {
        let (o, d) = (self.obj(id), self.def_of(id));
        (self.turn > 0 && self.cellar_turn[o.owner] == self.turn)
            || d.shuffle_instead_of_graveyard
            || (self.types_of(id).creature
                && (o.exile_if_dies == Some((o.zcc, self.turn))
                    || o.finality
                    || (d.lp_pa.exile_if_would_die && !self.lost_abilities(id))))
    }

    /// `id` has changed zone lists, and its `zone` and `zcc` are about to follow (`Game::move_to`).
    pub(super) fn w4cdd_moved(&mut self, id: ObjId, owner: PlayerId, from: Zone, to: Zone) {
        if to == Zone::Battlefield {
            self.w4dd.entered.push(id);
        }
        if self.is_token(id) || self.obj(id).card_copy {
            return; // not a card
        }
        if from == Zone::Graveyard && to != Zone::Graveyard {
            self.w4cdd_left_graveyard(id, owner);
        }
        if to == Zone::Stack {
            // The cost is paid after the card is on the stack (CR 601.2a, 601.2h): another event, so
            // what escape exiles makes "one or more cards leave your graveyard" happen again.
            self.w4dd.left_fired.clear();
        }
        if to == Zone::Graveyard && from != Zone::Graveyard {
            let s = &self.w4dd;
            // The permanent it was, or was one of the two cards of.
            let was = match from {
                Zone::Battlefield => s.leaving.iter().rfind(|v| v.id == id),
                Zone::Gone => s.last.iter().rfind(|v| v.other == Some(id)),
                _ => None,
            };
            let creature_died = was.is_some_and(|v| v.dies && v.types.creature);
            let legendary_or_artifact_left = was.is_some_and(W4cDdLast::legendary_or_artifact);
            let o = self.obj(id);
            let card = &self.defs[o.printed_def.unwrap_or(o.def)]; // as it is in the graveyard
            let arrival = W4cDdArrival {
                id,
                zcc: o.zcc + 1,
                owner,
                from,
                types: card.types,
                kindred: card.lp_pa.kindred,
                creature_died,
                legendary_or_artifact_left,
            };
            self.w4dd.arrivals.push(arrival);
            let turn = self.turn;
            let c = &mut self.w4dd.counts[owner];
            if c.0 != turn {
                *c = (turn, 0, 0);
            }
            c.1 += 1;
            c.2 += u32::from(matches!(from, Zone::Hand | Zone::Library));
        }
    }

    /// The card `id` leaves its owner's graveyard: "one or more cards leave your graveyard", once in
    /// this event.
    fn w4cdd_left_graveyard(&mut self, id: ObjId, owner: PlayerId) {
        let types = self.def_of(id).types;
        if types.creature {
            self.w4dd.creature_card_left[owner] = self.turn;
        }
        for w in self.w4cdd_watchers() {
            if w.controller != owner || self.w4dd.entered.contains(&w.id) {
                continue;
            }
            for (n, when, ability) in &w.triggers {
                let hit = match when {
                    W4cDdWhen::CreatureCardsLeaveYourGraveyard => types.creature,
                    W4cDdWhen::ArtifactCardsLeaveYourGraveyard => types.artifact,
                    _ => false,
                };
                let key = (w.id, w.zcc, *n);
                if hit && !self.w4dd.left_fired.contains(&key) {
                    self.w4dd.left_fired.push(key);
                    self.w4cdd_trigger(&w, *n, ability, W4cDdAbout::default());
                }
            }
        }
    }

    /// How many times `a` makes an ability of the permanent `w` trigger, which doesn't look back.
    /// "Creatures dying don't cause abilities to trigger" counts only while Hushbringer is still there
    /// (its ruling on "from anywhere"). Teysa Karlov and Gandalf the White count too if they left at the
    /// same time (their rulings). Each adds one (CR 603.2d).
    fn w4cdd_times(&self, w: &W4cDdWatcher, a: &W4cDdArrival, last: &[W4cDdLast]) -> usize {
        if a.creature_died && self.w4cdd_hushbringer() {
            return 0;
        }
        let p = w.controller;
        let mut times = 1;
        if a.creature_died {
            times += self.w4cdd_in_play(p, |d| d.lp_pd.teysa) + self.grpc7_masamunes(w.id);
            times += Game::w4cdd_left_with(last, p, |v| v.teysa);
        }
        if a.legendary_or_artifact_left {
            times += self.w4cdd_in_play(p, |d| d.lp_pd.gandalf);
            times += Game::w4cdd_left_with(last, p, |v| v.gandalf);
        }
        times
    }

    /// How many permanents that are `what`, and have their abilities, `p` controls.
    fn w4cdd_in_play(&self, p: PlayerId, what: fn(&CardDef) -> bool) -> usize {
        self.permanents(p)
            .filter(|&x| what(self.def_of(x)) && !self.lost_abilities(x))
            .count()
    }

    /// How many of the permanents of `p` in `last` were `what`.
    fn w4cdd_left_with(last: &[W4cDdLast], p: PlayerId, what: fn(&W4cDdLast) -> bool) -> usize {
        last.iter().filter(|v| v.controller == p && what(v)).count()
    }

    /// The event that put `arrivals` into graveyards is over; `last` are the permanents that left in it.
    fn w4cdd_arrived(&mut self, arrivals: &[W4cDdArrival], milled_nonland: &[PlayerId], last: &[W4cDdLast]) {
        let is_a = |g: &Game, a: &W4cDdArrival, sub: &str| {
            let o = g.obj(a.id);
            let there = o.zcc == a.zcc && o.zone == Zone::Graveyard;
            (there && g.has_subtype(a.id, sub)) || (!there && g.has_base_subtype(a.id, sub))
        };
        let card = |a: &W4cDdArrival| W4cDdAbout {
            extra: Some(a.id),
            amount: a.zcc as i32,
            player: None,
        };
        for w in self.w4cdd_watchers() {
            for (n, when, ability) in &w.triggers {
                match *when {
                    W4cDdWhen::CreatureCardToOpponentsGraveyard { from_library } => {
                        for a in arrivals {
                            if a.types.creature
                                && a.owner != w.controller
                                && (!from_library || a.from == Zone::Library)
                            {
                                for _ in 0..self.w4cdd_times(&w, a, last) {
                                    self.w4cdd_trigger(&w, *n, ability, card(a));
                                }
                            }
                        }
                    }
                    W4cDdWhen::SubtypeCardToYourGraveyardFromHandOrLibrary(sub) => {
                        for a in arrivals {
                            if a.owner == w.controller
                                && matches!(a.from, Zone::Hand | Zone::Library)
                                && is_a(self, a, sub)
                            {
                                self.w4cdd_trigger(&w, *n, ability, card(a));
                            }
                        }
                    }
                    W4cDdWhen::CardsMilledToYourGraveyard => {
                        let milled = arrivals
                            .iter()
                            .filter(|a| a.owner == w.controller && a.from == Zone::Library);
                        let kindred = milled.clone().any(|a| a.kindred);
                        let types: Vec<Types> = milled.map(|a| a.types).collect();
                        if !types.is_empty() {
                            let about = W4cDdAbout {
                                amount: card_types(&types) + i32::from(kindred),
                                ..W4cDdAbout::default()
                            };
                            self.w4cdd_trigger(&w, *n, ability, about);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Cards, not permanents: nothing makes their abilities trigger again.
        let hushed = self.w4cdd_hushbringer();
        for w in self.w4cdd_graveyard_watchers() {
            for (n, when, ability) in &w.triggers {
                let times = match when {
                    W4cDdWhen::InGraveyardLandCardToAGraveyard => arrivals
                        .iter()
                        .filter(|a| a.types.land && !(hushed && a.creature_died))
                        .count(),
                    W4cDdWhen::InGraveyardOpponentMillsNonland => {
                        milled_nonland.iter().filter(|&&q| q != w.controller).count()
                    }
                    _ => 0,
                };
                for _ in 0..times {
                    self.w4cdd_trigger(&w, *n, ability, W4cDdAbout::default());
                }
            }
        }
    }

    /// `p` milled these cards (`Game::mill`), wherever they went.
    pub(super) fn w4cdd_milled(&mut self, p: PlayerId, cards: &[ObjId]) {
        for &c in cards {
            if !self.def_of(c).types.land {
                self.w4dd.milled_nonland.push(p);
            }
        }
    }

    /// `id` left the battlefield: the lane's triggers (end of `Game::zone_triggers_once`).
    pub(super) fn w4cdd_left(&mut self, id: ObjId) {
        let Some(at) = self.w4dd.leaving.iter().rposition(|v| v.id == id) else {
            return;
        };
        let v = self.w4dd.leaving.remove(at);
        self.w4dd.last.push(v.clone());
        let zcc = self.obj(id).zcc;
        let itself = W4cDdWatcher {
            id,
            zcc,
            controller: v.controller,
            triggers: v.triggers.clone(),
        };
        if v.dies && self.w4cdd_dying_suppressed(&v) {
            return;
        }
        let it = W4cDdAbout {
            extra: Some(id),
            amount: zcc as i32,
            player: None,
        };
        let mut watchers = self.w4cdd_watchers();
        watchers.extend(self.w4cdd_gone_watchers().into_iter().filter(|w| w.id != id));
        watchers.push(itself);
        for w in watchers {
            for (n, when, ability) in &w.triggers {
                match *when {
                    W4cDdWhen::Dies { who, whose, was } => {
                        if v.dies && Game::w4cdd_dies(who, whose, was, &w, &v) {
                            self.w4cdd_trigger(&w, *n, ability, it);
                        }
                    }
                    W4cDdWhen::ThisLeaves if w.id == id => {
                        let about = W4cDdAbout {
                            amount: v.zcc as i32,
                            ..W4cDdAbout::default()
                        };
                        self.w4cdd_trigger(&w, *n, ability, about);
                    }
                    _ => {}
                }
            }
        }
        if !v.dies {
            return;
        }
        for w in self.w4cdd_graveyard_watchers() {
            // It must have been in the graveyard already, not arrive in this event.
            let new = self.w4dd.arrivals.iter().any(|a| (a.id, a.zcc) == (w.id, w.zcc));
            if w.id == id || w.controller != v.controller || new {
                continue;
            }
            for (n, when, ability) in &w.triggers {
                if matches!(when, W4cDdWhen::InGraveyardYourSubtypeDies(s) if v.subtypes.contains(s)) {
                    self.w4cdd_trigger(&w, *n, ability, it);
                }
            }
        }
    }

    /// `id` left the battlefield, and `Game::triggered[before..end]` are the triggers of that: the
    /// lane's happen the additional times that Teysa Karlov, The Masamune and Gandalf the White give
    /// them and that `Game::zone_triggers` doesn't, as it looks only at what is on the battlefield now
    /// and at `id`, and not at a commander put into the command zone. Their rulings: what leaves at the
    /// same time counts, as the source of the ability and as the one that repeats it.
    pub(super) fn w4cdd_again(&mut self, before: usize, end: usize, id: ObjId) {
        let last = &self.w4dd.last;
        let Some(v) = last.iter().rfind(|v| v.id == id) else {
            return;
        };
        let (o, d) = (self.obj(id), self.def_of(id));
        let creature_died = v.dies && v.types.creature;
        let teysa_done = o.zone == Zone::Graveyard && (self.types_of(id).creature || d.types.creature);
        let masamune_done = self.grpc.on && o.zone == Zone::Graveyard && d.types.creature;
        let mut more = Vec::new();
        for t in &self.triggered[before..end] {
            if !self.w4cdd_is_lanes(t) {
                continue;
            }
            let (p, src) = (t.controller, t.source);
            let gone = if src == id {
                Some(v)
            } else {
                last.iter().find(|g| g.id == src && Some(g.zcc) == t.source_zcc)
            };
            let here = gone.is_none() && self.obj(src).zone == Zone::Battlefield;
            if gone.is_none() && !here {
                continue; // a card's in a graveyard
            }
            let seen = here || src == id; // by `lppd_teysa_dying` and `lppd_gandalf_leaving`
            let mut times = 0;
            if creature_died {
                let there = self.w4cdd_in_play(p, |d| d.lp_pd.teysa);
                let done = if seen && teysa_done {
                    there + usize::from(d.lp_pd.teysa && o.controller == p)
                } else {
                    0
                };
                times += (there + Game::w4cdd_left_with(last, p, |g| g.teysa)).saturating_sub(done);
                let worn = self.grpc7_masamunes(src);
                let creature = self.types_of(src).creature || self.def_of(src).types.creature;
                let done = if masamune_done && creature { worn } else { 0 };
                times += gone.map_or(worn, |g| g.masamunes).saturating_sub(done);
            }
            if v.legendary_or_artifact() {
                let there = self.w4cdd_in_play(p, |d| d.lp_pd.gandalf);
                let done = if seen { there } else { 0 };
                times += (there + Game::w4cdd_left_with(last, p, |g| g.gandalf)).saturating_sub(done);
            }
            more.extend(std::iter::repeat_n(t, times).cloned());
        }
        self.triggered.extend(more);
    }

    /// Whether `t` is a trigger of this lane.
    fn w4cdd_is_lanes(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        let printed = self.def_of(t.source).triggers.get(n);
        (KEPT_TRIGGERS..KEPT_TRIGGERS << 1).contains(&n)
            || printed.is_some_and(|x| matches!(x.when, When::LaneW4cDd(_)))
    }

    fn w4cdd_dies(
        who: W4cDdWho,
        whose: W4cDdWhose,
        was: &[W4cDdWas],
        w: &W4cDdWatcher,
        v: &W4cDdLast,
    ) -> bool {
        let own = w.id == v.id;
        let who = match who {
            W4cDdWho::This => own,
            W4cDdWho::Another => !own,
            W4cDdWho::ThisOrAnother if own => return true,
            W4cDdWho::ThisOrAnother | W4cDdWho::Any => true,
        };
        let whose = match whose {
            W4cDdWhose::You => v.controller == w.controller,
            W4cDdWhose::Opponent => v.controller != w.controller,
            W4cDdWhose::Anyone => true,
        };
        who && whose && was.iter().all(|&x| Game::w4cdd_was(x, w.controller, v))
    }

    /// Whether `v` was `was`, for a trigger of `p`.
    fn w4cdd_was(was: W4cDdWas, p: PlayerId, v: &W4cDdLast) -> bool {
        match was {
            W4cDdWas::Creature => v.types.creature,
            W4cDdWas::ArtifactOrCreature => v.types.artifact || v.types.creature,
            W4cDdWas::Nontoken => !v.token,
            W4cDdWas::FaceDown => v.face_down,
            W4cDdWas::Colorless => v.colorless,
            W4cDdWas::Enchanted => v.enchanted,
            W4cDdWas::Equipped => v.equipped,
            W4cDdWas::CombatAlone => v.alone,
            W4cDdWas::YourAttackerOrTheirBlocker => {
                (v.attacking && v.controller == p) || (v.blocking && v.controller != p)
            }
            W4cDdWas::ToughnessLessThan(n) => v.toughness < n,
            W4cDdWas::ManaValueAtLeast(n) => v.mana_value >= n,
            W4cDdWas::OwnedByAnotherPlayer => v.owner != p,
            W4cDdWas::Subtype(s) => v.subtypes.contains(&s),
            W4cDdWas::HitAPlayerThisTurn => v.hit_a_player,
        }
    }

    /// Hushbringer: "Creatures entering or dying don't cause abilities to trigger." One that left in
    /// this event, `v` too, still counts (its ruling).
    fn w4cdd_dying_suppressed(&self, v: &W4cDdLast) -> bool {
        v.types.creature && (self.w4cdd_hushbringer() || self.w4dd.last.iter().any(|g| g.hushbringer))
    }

    /// Whether a Hushbringer is on the battlefield.
    fn w4cdd_hushbringer(&self) -> bool {
        use crate::card::Suppression::CreaturesEnteringOrDying;
        self.battlefield.iter().any(|&x| {
            self.def_of(x).suppresses_triggers == Some(CreaturesEnteringOrDying) && !self.lost_abilities(x)
        })
    }

    /// `p` just sacrificed `id` (`Game::sacrificed`; it has moved).
    pub(super) fn w4cdd_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        let zcc = self.obj(id).zcc;
        let gone = self.w4dd.last.iter().rfind(|v| v.id == id && v.zcc < zcc);
        let Some(v) = gone.cloned() else {
            return;
        };
        let it = W4cDdAbout {
            extra: Some(id),
            amount: zcc as i32,
            player: None,
        };
        for w in self.w4cdd_sacrifice_watchers() {
            if w.controller != p || w.id == id {
                continue;
            }
            for (n, when, ability) in &w.triggers {
                let W4cDdWhen::YouSacrificeAnother { was, your_turn } = *when else {
                    continue;
                };
                let now = !your_turn || self.active == p;
                if now && was.iter().all(|&x| Game::w4cdd_was(x, p, &v)) {
                    self.w4cdd_trigger(&w, *n, ability, it);
                }
            }
        }
    }

    // ---- what players do ----

    /// The token `id` was just created (`Game::zone_triggers`, before the engine counts it, and
    /// outside what "entering doesn't cause abilities to trigger" and its opposite change).
    pub(super) fn w4cdd_token_created(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let (turn, n) = self.tokens_created_count[p];
        if turn == self.turn && n > 0 {
            return; // not the first time this turn
        }
        self.w4cdd_fire(|_, w, when| {
            (when == W4cDdWhen::FirstTokensEachTurn && w.controller == p).then(W4cDdAbout::default)
        });
    }

    /// `p` cast a noncreature spell, or (`third`) drew their third card this turn: the abilities
    /// Equipment gives `p`'s creatures.
    pub(super) fn w4cdd_equipped(&mut self, p: PlayerId, third: bool) {
        let wanted = if third {
            W4cDdWhen::EquippedYouDrawThird
        } else {
            W4cDdWhen::EquippedYouCastNoncreature
        };
        for w in self.w4cdd_watchers() {
            let Some((host, zcc)) = self.obj(w.id).attached_to else {
                continue;
            };
            let o = self.obj(host);
            if o.zcc != zcc || o.zone != Zone::Battlefield || o.controller != p {
                continue;
            }
            for (_, when, ability) in &w.triggers {
                if *when == wanted {
                    let n = self.w4cdd_keep(host, zcc, ability.clone());
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        source_zcc: Some(zcc),
                        ..Game::casting(host, p)
                    });
                }
            }
        }
    }

    /// The permanent whose ability number `n` of `id` is: what an Equipment or Aura says the creature it
    /// is attached to "has" is that creature's.
    pub(super) fn w4cdd_ability_owner(&self, id: ObjId, n: usize) -> ObjId {
        match self.obj(id).attached_to {
            Some((c, z)) if self.activated_of(id, n).granted_to_attached && self.obj(c).zcc == z => c,
            _ => id,
        }
    }

    /// `p` activates an ability of the permanent `id`, before its cost is paid.
    pub(super) fn w4cdd_activates(&mut self, p: PlayerId, id: ObjId) {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || o.controller != p || !self.types_of(id).artifact {
            return;
        }
        self.w4cdd_fire(|_, w, when| {
            (when == W4cDdWhen::OpponentActivatesArtifact && w.controller != p).then_some(W4cDdAbout {
                extra: Some(id),
                amount: 0,
                player: Some(p),
            })
        });
    }

    /// The active player's attacks are declared.
    pub(super) fn w4cdd_attacks_declared(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let attacked: Vec<PlayerId> = c
            .at_planeswalker
            .iter()
            .filter(|(_, x)| self.types_of(*x).planeswalker)
            .map(|(_, x)| self.obj(*x).controller)
            .collect();
        let active = self.active;
        self.w4cdd_fire(|_, w, when| {
            (when == W4cDdWhen::OpponentAttacksYourPlaneswalkers
                && w.controller != active
                && attacked.contains(&w.controller))
            .then_some(W4cDdAbout {
                player: Some(active),
                ..W4cDdAbout::default()
            })
        });
    }

    /// `item` was put on the stack with its targets: once for each permanent it targets.
    pub(super) fn w4cdd_targets(&mut self, item: &StackItem) {
        let mut seen = Vec::new();
        for &t in &item.targets {
            let Chosen::Object(id, _) = t else { continue };
            let o = self.obj(id);
            let whose = o.controller;
            if o.zone != Zone::Battlefield || whose == item.controller || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            self.w4cdd_fire(|_, w, when| {
                (when == W4cDdWhen::YourPermanentTargetedByOpponent && w.controller == whose)
                    .then(W4cDdAbout::default)
            });
        }
    }

    // ---- damage ----

    /// `source` dealt combat damage to a player.
    pub(super) fn w4cdd_hit_a_player(&mut self, source: ObjId) {
        let (zcc, turn) = (self.obj(source).zcc, self.turn);
        let hits = &mut self.w4dd.hit_a_player;
        hits.retain(|h| h.2 == turn);
        if !hits.contains(&(source, zcc, turn)) {
            hits.push((source, zcc, turn));
        }
    }

    /// Whether `p` controls a permanent with the static ability `s`.
    fn w4cdd_has(&self, p: PlayerId, s: W4cDdStatic) -> bool {
        self.permanents(p)
            .any(|x| self.def_of(x).lp_pb.w4c_dd == Some(s) && !self.lost_abilities(x))
    }

    /// Undead Alchemist: true if the damage became a mill. More than one Alchemist changes nothing.
    pub(super) fn w4cdd_damage_becomes_mill(&mut self, source: ObjId, target: Target, amount: i32) -> bool {
        let Target::Player(q) = target else {
            return false;
        };
        let p = self.obj(source).controller;
        if amount <= 0
            || !self.in_combat_damage
            || !self.w4cdd_has(p, W4cDdStatic::YourZombiesMillInstead)
            || !self.has_subtype(source, "Zombie")
        {
            return false;
        }
        self.mill(q, amount as usize);
        true
    }

    /// Massacre Girl, Known Killer: whether the creature `source` has wither from her.
    pub(super) fn w4cdd_wither(&self, source: ObjId) -> bool {
        self.obj(source).zone == Zone::Battlefield
            && self.w4cdd_has(self.obj(source).controller, W4cDdStatic::YourCreaturesHaveWither)
            && self.types_of(source).creature
    }

    /// Lorcan: `id`, which would be put into a graveyard, is exiled instead; also if he left earlier in
    /// this event, as it all happens at once (CR 704.3).
    pub(super) fn w4cdd_exiled_instead(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let with_it = |g: &W4cDdLast| g.exiles_warlocks && g.controller == o.controller;
        o.zone == Zone::Battlefield
            && (self.w4cdd_has(o.controller, W4cDdStatic::YourWarlocksExiledInstead)
                || self.w4dd.last.iter().any(with_it))
            && self.has_subtype(id, "Warlock")
            && (self.types_of(id).creature || self.types_of(id).planeswalker) // "would die"
    }

    // ---- steps and delayed triggers ----

    pub(super) fn w4cdd_end_step(&mut self) {
        let turn = self.turn;
        self.w4cdd_fire(|g, w, when| match when {
            W4cDdWhen::EachEndStepEnchantedPlayer => {
                let player = g.obj(w.id).enchanted_player?;
                Some(W4cDdAbout {
                    player: Some(player),
                    ..W4cDdAbout::default()
                })
            }
            W4cDdWhen::EachEndStepIfCreatureCardLeftYourGraveyard => {
                (turn > 0 && g.w4dd.creature_card_left[w.controller] == turn).then(W4cDdAbout::default)
            }
            _ => None,
        });
        self.w4cdd_due(W4cDdAt::YourEndStep);
    }

    pub(super) fn w4cdd_upkeep(&mut self) {
        self.w4cdd_due(W4cDdAt::YourUpkeep);
    }

    /// The active player's delayed triggers for this step happen.
    fn w4cdd_due(&mut self, at: W4cDdAt) {
        let a = self.active;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4dd.delayed)
            .into_iter()
            .partition(|d| d.at == at && d.controller == a);
        self.w4dd.delayed = wait;
        for d in due {
            let zcc = self.obj(d.source).zcc;
            let ability = Ability::new(Vec::new(), vec![Effect::LaneW4cDd(d.effect)]);
            let n = self.w4cdd_keep(d.source, zcc, ability);
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(d.it.0),
                amount: d.it.1 as i32,
                source_zcc: Some(zcc),
                ..Game::casting(d.source, d.controller)
            });
        }
    }

    // ---- effects ----

    /// "It", if it is still the object the trigger was about, in `zone`.
    fn w4cdd_it(&self, item: &StackItem, zone: Zone) -> Option<ObjId> {
        item.extra
            .filter(|&c| self.obj(c).zone == zone && self.obj(c).zcc as i32 == item.amount)
    }

    /// The same, and a melded permanent's other card: an effect that finds one finds both, and does the
    /// same to each (CR 713.8c).
    fn w4cdd_both(&self, item: &StackItem, zone: Zone) -> Vec<ObjId> {
        let host = item.extra.map(|c| (c, item.amount));
        let others = self
            .w4dd
            .melded_left
            .iter()
            .filter(|m| Some((m.0, m.1 as i32)) == host)
            .filter(|m| self.obj(m.2).zone == zone && self.obj(m.2).zcc == m.3)
            .map(|m| m.2);
        self.w4cdd_it(item, zone).into_iter().chain(others).collect()
    }

    /// The trigger `n` that `Effect::GrantAttackTrigger`'s list has for `src`: the zone-change count
    /// `Game::ability_of` finds it by, if this lane keeps its ability.
    pub(super) fn w4cdd_kept_zcc(&self, src: ObjId, n: usize) -> Option<u32> {
        if !(KEPT_TRIGGERS..KEPT_TRIGGERS << 1).contains(&n) {
            return None;
        }
        self.trigger_snapshots
            .iter()
            .find(|e| e.0 == src && e.2 == n)
            .map(|e| e.1)
    }

    /// The cards still exiled with `src` as the object it was at `zcc`.
    fn w4cdd_exiled_with(&self, src: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|e| (e.0, e.1) == (src, zcc))
            .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
            .collect()
    }

    /// How many cards were put into `p`'s graveyard this turn: (from anywhere, from hand or library).
    fn w4cdd_count(&self, p: PlayerId) -> (u32, u32) {
        let (turn, any, hand_or_library) = self.w4dd.counts[p];
        if turn == self.turn {
            (any, hand_or_library)
        } else {
            (0, 0)
        }
    }

    pub(super) fn w4cdd_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDdEffect) {
        let (p, src) = (item.controller, item.source);
        let src_here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
        match e {
            W4cDdEffect::ExileIt => {
                for c in self.w4cdd_both(item, Zone::Graveyard) {
                    self.move_to(c, Zone::Exile);
                }
            }
            W4cDdEffect::ExileItWithSource => {
                for c in self.w4cdd_both(item, Zone::Graveyard) {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile && !self.is_token(c) {
                        let by = item.source_zcc.unwrap_or(self.obj(src).zcc);
                        let zcc = self.obj(c).zcc;
                        self.exiled_with.push((src, by, c, zcc));
                    }
                }
            }
            W4cDdEffect::CounterOnSourceIfItWasAToken => {
                if src_here && item.extra.is_some_and(|c| self.is_token(c)) {
                    self.add_counters(src, 1);
                }
            }
            W4cDdEffect::ReturnExiledWithSource => {
                for c in self.w4cdd_exiled_with(src, item.amount as u32) {
                    self.move_to_under(c, p);
                }
            }
            W4cDdEffect::ReturnUpToAmountExiledWithSource => {
                // The source was sacrificed for the cost: one zone change ago it was on the
                // battlefield, whichever of the two the entry remembers.
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let mut options = self.w4cdd_exiled_with(src, zcc);
                if let Some(z) = zcc.checked_sub(1) {
                    options.extend(self.w4cdd_exiled_with(src, z));
                }
                let pick = W4cDdPick {
                    ask: W4cDdAsk::ReturnToHand,
                    options,
                    left: item.amount,
                    subtypes: &[],
                };
                self.w4cdd_ask(p, src, pick);
            }
            W4cDdEffect::ExileItIfInstantOrSorceryMayCast => {
                if let Some(c) = self.w4cdd_it(item, Zone::Graveyard) {
                    let t = self.def_of(c).types;
                    if !self.is_token(c) && (t.instant || t.sorcery) {
                        use super::w3c_e::{W3cEEffect, W3cEPlay, W3cEUntil};
                        let play = W3cEPlay::cast(W3cEUntil::YourNextTurn);
                        let about = StackItem {
                            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                            ..item.clone()
                        };
                        self.w3ce_effect(&about, &[true], W3cEEffect::ExileSlot { slot: 0, play });
                    }
                }
            }
            W4cDdEffect::ManifestTop => {
                if let Some(&top) = self.players[p].library.last() {
                    self.manifest(p, top);
                }
            }
            W4cDdEffect::ReturnSource => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.move_to(src, Zone::Battlefield);
                }
            }
            W4cDdEffect::SourceToHand => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.move_to(src, Zone::Hand);
                }
            }
            W4cDdEffect::MayPayLifePutIt(subtypes) => {
                if let Some(c) = self.w4cdd_it(item, Zone::Graveyard) {
                    let n = self.def_of(c).cost.mana_value() as i32;
                    let payable = n == 0 || (self.players[p].life >= n && !self.life_locked(p));
                    if payable {
                        let pick = W4cDdPick {
                            ask: W4cDdAsk::PayLife(n),
                            options: vec![c],
                            left: 1,
                            subtypes,
                        };
                        self.w4cdd_ask(p, src, pick);
                    }
                }
            }
            W4cDdEffect::PutItAtYourNextEndStep => {
                if let Some(c) = self
                    .w4cdd_it(item, Zone::Graveyard)
                    .filter(|&c| !self.is_token(c))
                {
                    self.w4dd.delayed.push(W4cDdDelayed {
                        at: W4cDdAt::YourEndStep,
                        source: src,
                        controller: p,
                        it: (c, self.obj(c).zcc),
                        effect: W4cDdEffect::PutIt,
                    });
                }
            }
            W4cDdEffect::PutIt => {
                if let Some(c) = self.w4cdd_it(item, Zone::Graveyard) {
                    self.move_to_under(c, p);
                }
            }
            W4cDdEffect::ReanimateHasteExileAtYourNextUpkeep(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to_under(c, p);
                if self.obj(c).zone == Zone::Battlefield {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(Keywords::HASTE);
                    let it = (c, o.zcc);
                    self.w4dd.delayed.push(W4cDdDelayed {
                        at: W4cDdAt::YourUpkeep,
                        source: src,
                        controller: p,
                        it,
                        effect: W4cDdEffect::ExileItFromBattlefield,
                    });
                }
            }
            W4cDdEffect::ExileItFromBattlefield => {
                if let Some(c) = self.w4cdd_it(item, Zone::Battlefield) {
                    self.move_to(c, Zone::Exile);
                }
            }
            W4cDdEffect::SubtypesGain {
                subtypes,
                keywords,
                attack,
            } => {
                let turn = self.turn;
                // The granted ability itself is kept: the source may be another card by the time it
                // triggers (a copy that left), or already now.
                let this = Effect::LaneW4cDd(e);
                let granted = self
                    .defs
                    .iter()
                    .find(|d| d.activated.iter().any(|a| a.ability.effects.contains(&this)))
                    .and_then(|d| d.triggers.get(attack))
                    .map(|t| t.ability.clone());
                let Some(granted) = granted else {
                    return;
                };
                let attack = self.w4cdd_keep(src, self.obj(src).zcc, granted);
                for c in self.permanents(p).collect::<Vec<_>>() {
                    if subtypes.iter().any(|s| self.has_subtype(c, s)) {
                        let zcc = self.obj(c).zcc;
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords,
                            dies: None,
                        });
                        self.granted_attack.push((c, zcc, src, attack, turn));
                    }
                }
            }
            W4cDdEffect::TappedTokensPerCardFromHandOrLibrary(def) => {
                for _ in 0..self.w4cdd_count(p).1 {
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).tapped = true;
                    }
                }
            }
            W4cDdEffect::ThatPlayerMillsPerGraveyardCard => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    let n = self.w4cdd_count(q).0 as usize;
                    if n > 0 {
                        self.mill(q, n);
                    }
                }
            }
            W4cDdEffect::TokensPerSubtypeHaste {
                subtype,
                at_least,
                def,
            } => {
                let n = self
                    .permanents(p)
                    .filter(|&x| self.has_subtype(x, subtype))
                    .count();
                if n < at_least as usize {
                    return; // CR 603.4: checked again
                }
                for _ in 0..n {
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        let o = self.obj_mut(t);
                        o.granted = o.granted.with(Keywords::HASTE);
                    }
                }
            }
            W4cDdEffect::EachOpponentLosesAmount => {
                for q in self.opponents(p) {
                    self.lose_life(q, item.amount);
                }
            }
            W4cDdEffect::DamageThatPlayer(n) => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.deal_damage(src, Target::Player(q), n);
                }
            }
            W4cDdEffect::CountersEqualToSourcePower(slot) => {
                let n = if src_here {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                if let Some(c) = Game::slot_object(item, legal, slot).filter(|_| n > 0) {
                    self.add_counters(c, n);
                }
            }
            W4cDdEffect::CounterOnSource => {
                if src_here {
                    self.add_counters(src, 1);
                }
            }
            W4cDdEffect::ThatPlayerSacrifices(n) => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.sacrifice_permanents(q, n);
                }
            }
            W4cDdEffect::MayDiscardDrawTwoIfCreature => {
                let pick = W4cDdPick {
                    ask: W4cDdAsk::Discard,
                    options: self.players[p].hand.clone(),
                    left: 1,
                    subtypes: &[],
                };
                self.w4cdd_ask(p, src, pick);
            }
        }
    }

    // ---- choices ----

    /// Asks `player`, if there's anything to choose.
    fn w4cdd_ask(&mut self, player: PlayerId, source: ObjId, pick: W4cDdPick) {
        if pick.options.is_empty() || pick.left <= 0 {
            return;
        }
        let why = LpPbWhy::W4cDdPick(pick.ask);
        self.w4dd.pick = Some(pick);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    pub(super) fn w4cdd_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4dd.pick.as_ref() else {
            return vec![Action::No];
        };
        match k.ask {
            W4cDdAsk::PayLife(_) => vec![Action::Yes, Action::No],
            W4cDdAsk::ReturnToHand | W4cDdAsk::Discard => {
                let cards = k.options.iter().copied().map(Action::Pick);
                cards.chain([Action::No]).collect()
            }
        }
    }

    pub(super) fn w4cdd_decide(&mut self, source: ObjId, player: PlayerId, a: Action) {
        let Some(mut k) = self.w4dd.pick.take() else {
            return;
        };
        match (k.ask, a) {
            (W4cDdAsk::PayLife(n), Action::Yes) => {
                let Some(&c) = k.options.first() else {
                    return;
                };
                if n > 0 {
                    self.pay_life(player, n);
                }
                // As it enters, so what sees it enter sees its type; for as long as it stays.
                let zcc = self.obj(c).zcc + 1;
                self.obj_mut(c).type_changes.push(TypeChange {
                    zcc,
                    turn: u32::MAX,
                    subtypes: k.subtypes,
                    ..TypeChange::default()
                });
                self.move_to_under(c, player);
            }
            (W4cDdAsk::ReturnToHand, Action::Pick(c)) => {
                self.move_to(c, Zone::Hand);
                k.options.retain(|&x| x != c);
                k.left -= 1;
                self.w4cdd_ask(player, source, k);
            }
            (W4cDdAsk::Discard, Action::Pick(c)) => {
                let creature = self.def_of(c).types.creature;
                self.move_to(c, Zone::Graveyard);
                let n = if creature { 2 } else { 1 };
                for _ in 0..n {
                    self.draw(player);
                }
            }
            _ => {}
        }
    }
}
