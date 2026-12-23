//! Cards push 4, engine lane ones2: precon cards that each need one small piece. Scripts in
//! bolt-cards/src/scripts/w4_c_ones2.rs, tests in bolt-cards/tests/w4_c_ones2.rs.
//!
//! - Cards exiled by a permanent's enters trigger that its leaves trigger returns
//!   ([`W4cOnes2State::linked`]): champion (CR 702.72), Day of the Dragons.
//! - "When your commander deals combat damage to a player", "at the beginning of the monarch's end
//!   step" (Archivist of Gondor).
//! - Split second only if kicked (Molten Disaster).
//! - A few one-off effects ([`W4cOnes2Effect`]).
//!
//! Every hook in the rest of the engine sits behind [`W4cOnes2State::on`], set when a card with
//! [`W4cOnes2Ext::uses`] is added to the game, so any other game runs exactly as before. Questions are
//! `Decision::LpPbAsk` with `LpPbWhy::W4cOnes2Pick`.

use super::w4c_facedown::{W4cFacedownEffect, W4cFacedownWho};
use super::*;

/// This lane's static pieces of a card (`ManaExt::w4c_ones2`, boxed: every card definition has it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cOnes2Ext {
    /// The card uses this lane's hooks.
    pub uses: bool,
    /// "If this spell was kicked, it has split second." (Molten Disaster)
    pub kicked_split_second: bool,
    /// Kicker (CR 702.33a) on a card with {X}: `ManaExt::multikicker` is its cost, and the number of
    /// times is asked after X as for multikicker, but it's one at most.
    pub kicked_once_with_x: bool,
    /// "As this enters, choose artifact, enchantment, instant, sorcery, or planeswalker. Players
    /// can't cast spells of the chosen type." (Archon of Valor's Reach)
    pub nobody_casts_chosen_type: bool,
    /// Altar of the Pantheon, both lines: devotion one more, and the life with its mana.
    pub pantheon: bool,
    /// "Enchanted permanent's activated abilities can't be activated unless they're mana abilities."
    /// (Faith's Fetters)
    pub enchanted_only_mana_abilities: bool,
    /// "You may reveal the first card you draw each turn as you draw it." (Inquisitor Eisenhorn)
    pub may_reveal_first_draw: bool,
    /// "Cast this spell only before attackers are declared." (Master Warcraft)
    pub cast_before_attackers: bool,
    /// Daybound (CR 702.145b), on the front face.
    pub daybound: bool,
    /// Nightbound (CR 702.145e), on the back face.
    pub nightbound: bool,
}

/// This lane's effects ([`Effect::LaneW4cOnes2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes2Effect {
    /// Champion a [subtype] (CR 702.72a): sacrifice the source unless you exile another permanent of
    /// this subtype you control.
    Champion(&'static str),
    /// "Exile all creatures you control. Then create that many [tokens]."
    ExileYourCreaturesCreateThatMany(usize),
    /// The cards the source exiled with one of the two above return to the battlefield, all at once:
    /// under your control, or each under its owner's.
    ReturnLinked { yours: bool },
    /// "Sacrifice all [subtype]s you control."
    SacrificeAllYours(&'static str),
    /// "Exile that player's graveyard": the owner of the card this slot targeted.
    ExileGraveyardOfOwner(u8),
    /// "Return all creatures blocking or blocked by target creature to their owner's hand."
    BounceBlockingOrBlockedBy(u8),
    /// "Return all nonland permanents to their owners' hands. If you return this many or more nontoken
    /// permanents you control this way, ..." (else the rest doesn't happen).
    BounceAllNonlandIfYoursAtLeast(u8),
    /// "You become the monarch" (once more: if there is no monarch, CR 603.4).
    BecomeMonarchIfNone,
    /// "You may put a creature card with this mana value or less from your hand onto the battlefield."
    MayPutCreatureFromHandMvAtMost(u8),
    /// "That source's controller loses that much life unless they sacrifice that many permanents of
    /// their choice" (after `When::W4cOnes2(DealtDamageByOpponentsSource)`).
    ControllerLosesLifeOrSacrifices,
    /// Trade Secrets, whole: the player in this slot draws two cards, then you draw up to four; they
    /// may repeat it.
    TradeSecrets(u8),
    /// Explosion of Riches: you draw a card, then each other player in turn order may.
    EachMayDraw,
    /// The next of those players may draw, if there's one still in the game.
    NextMayDraw,
    /// After it: trigger 0 of the source triggers once for each card drawn that way.
    TriggerPerCardDrawn,
    /// "Put a land card from their graveyard onto the battlefield tapped under your control. It gains
    /// 'If this land would leave the battlefield, exile it instead of putting it anywhere else.'"
    LandFromGraveyardOf(u8),
    /// Monstrosity N (CR 701.37), as `LpHEffect::MonstrosityX` with a fixed number.
    Monstrosity(u8),
    /// "Investigate that many times" (the trigger's amount; the Clue).
    InvestigateAmount(usize),
    /// The rest doesn't happen if the card this trigger is about isn't where it went as it died.
    OnlyIfDeadCardIsThere,
    /// "... and exile it. If you do, create a [token]. It gains 'When this token deals combat damage to
    /// a player, sacrifice it and return the exiled card to the battlefield tapped.'" (the token, the
    /// source's trigger number standing for that ability)
    ExileDeadCardCreateReturner { def: usize, trigger: usize },
    /// That ability.
    SacrificeReturnerForCard,
    /// "Until your next turn, you may cast creature spells as though they had flash, and each creature
    /// you control enters with an additional +1/+1 counter on it." (Arlinn, the Pack's Hope)
    CreaturesFlashAndEnterBigger,
    /// "Until end of turn, [the source] becomes a power/toughness [subtype] creature": no other card
    /// type (CR 205.1a).
    SourceBecomesCreature(i32, i32, &'static str),
    /// "It becomes an Aura with enchant creature. Manifest the top card of your library and attach
    /// [the source] to it."
    BecomeAuraOnManifested,
    /// Assimilate each target (game/w4c_gaps1.rs).
    AssimilateTargets,
    /// The permanent in this slot was assimilated with the source, for `ReturnAssimilated`.
    NoteAssimilated(u8),
    /// "Exile the Borg assimilated with this Saga, then return it to the battlefield under its owner's
    /// control." (The Best of Both Worlds)
    ReturnAssimilated,
    /// "Each tapped creature deals damage to itself equal to its power."
    TappedCreaturesHitThemselves,
}

/// This lane's trigger events (`When::W4cOnes2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes2When {
    /// "When your commander deals combat damage to a player": a commander you own (CR 903.3),
    /// whoever controls it; once for each of them.
    YourCommanderHitsPlayer,
    /// "At the beginning of the monarch's end step".
    MonarchsEndStep,
    /// "Whenever a source an opponent controls deals damage to this creature": the amount is the
    /// trigger's, `StackItem::extra` the source, `StackItem::about` who controlled it.
    DealtDamageByOpponentsSource,
    /// "Whenever another nontoken [subtype] you control dies".
    AnotherNontokenYoursDies(&'static str),
    /// "Whenever you reveal an instant or sorcery card this way" (`may_reveal_first_draw`).
    FirstDrawRevealedInstantOrSorcery,
}

/// This lane's questions (`LpPbWhy::W4cOnes2Pick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes2Ask {
    /// `Pick`: the permanent exiled for champion; `No`: the source is sacrificed.
    Champion(&'static str),
    /// `Pick`: the creature card put onto the battlefield; `No`: none.
    CreatureFromHandMvAtMost(u8),
    /// `Mode(t)`: the card type nobody can cast, in `Decision::ChooseCardType`'s numbers.
    TypeNobodyCasts,
    /// `Yes`: sacrifice this many permanents; `No`: lose this much life.
    SacrificeOrLoseLife(u8),
    /// `Amount`: how many cards you draw, up to this many. The opponent it's shared with.
    DrawUpTo(u8, PlayerId),
    /// `Yes`: Trade Secrets' process once more; its controller.
    RepeatTrade(PlayerId),
    /// `Yes`: draw a card (Explosion of Riches).
    DrawCard,
    /// `Pick`: a land card of this player's graveyard.
    LandFromGraveyardOf(PlayerId),
    /// `Yes`: reveal the card just drawn (`W4cOnes2State::revealing`; not named here, since everybody sees
    /// what a question is).
    RevealDrawn,
}

impl W4cOnes2Ask {
    /// Asked before a player gets priority, or between a draw and what comes after it.
    pub(super) fn before_priority(self) -> bool {
        matches!(self, W4cOnes2Ask::TypeNobodyCasts | W4cOnes2Ask::RevealDrawn)
    }
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cOnes2State {
    /// Whether any object of this game has been a card of this lane. Never cleared.
    pub on: bool,
    /// (the source, its zcc on the battlefield, a card it exiled, that card's zcc in exile).
    pub linked: Vec<(ObjId, u32, ObjId, u32)>,
    /// (the source, its zcc, a permanent assimilated with it, that one's zcc).
    assimilated: Vec<(ObjId, u32, ObjId, u32)>,
    /// Permanents that entered since a player last got priority, with their zcc.
    entered: Vec<(ObjId, u32)>,
    /// First cards of a turn just drawn, not asked about yet: (who may reveal it: the permanent, the card, its zcc).
    drew: Vec<(ObjId, ObjId, u32)>,
    /// The card `W4cOnes2Ask::RevealDrawn` is about.
    revealing: Option<ObjId>,
    /// Timothar's tokens, with the ability each gained.
    returners: Vec<W4cOnes2Returner>,
    /// Master Warcraft: the creature its player just chose, while the active player says what it
    /// attacks.
    chosen_attacker: Option<ObjId>,
    /// Chosen creatures whose attack cost the active player didn't pay: (it, the turn, the combat).
    unpaid_attackers: Vec<(ObjId, u32, u8)>,
    /// What `BecomeAuraOnManifested` made an Aura, with its zcc.
    auras: Vec<(ObjId, u32)>,
    /// `CreaturesFlashAndEnterBigger`: whose, and the turn it ends as.
    arlinn: Vec<(PlayerId, u32)>,
    /// Who gets priority after a question asked before it (`W4cOnes2Ask::before_priority`); `None`: it's
    /// asked while something resolves, which goes on.
    then: Option<PlayerId>,
    /// Permanents that are exiled if they would leave the battlefield, with their zcc.
    exiled_instead: Vec<(ObjId, u32)>,
    /// Explosion of Riches: the players still to be asked, and everyone's draws this turn before it.
    may_draw: Vec<PlayerId>,
    drawn_before: Seats<u32>,
}

/// A token with "When this token deals combat damage to a player, sacrifice it and return the exiled
/// card to the battlefield tapped."
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct W4cOnes2Returner {
    /// The token and its zcc.
    token: (ObjId, u32),
    /// The exiled card and its zcc in exile.
    card: (ObjId, u32),
    /// The permanent that made it, whose trigger of this number stands for the ability.
    source: ObjId,
    trigger: usize,
}

/// The card types Archon of Valor's Reach names, in `Decision::ChooseCardType`'s numbers: artifact,
/// enchantment, instant, planeswalker, sorcery.
const ARCHON_TYPES: [u8; 5] = [0, 2, 3, 5, 6];

impl Game {
    pub(super) fn w4c_ones2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4co2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_ones2.uses);
    }

    /// Hook of split second: whether this spell has it by being kicked.
    pub(super) fn w4c_ones2_split_second(&self, i: &StackItem) -> bool {
        i.kicked && self.def_of(i.source).mana_ext.w4c_ones2.kicked_split_second
    }

    /// Hook of the question how many times a spell with {X} is kicked: the most its text allows.
    pub(super) fn w4c_ones2_kick_limit(&self, c: ObjId) -> u8 {
        if self.def_of(c).mana_ext.w4c_ones2.kicked_once_with_x {
            1
        } else {
            u8::MAX
        }
    }

    /// Hook of its answer `k`: such a spell is a kicked one, as with any kicker.
    pub(super) fn w4c_ones2_kicked(&self, c: ObjId, mode: CastMode, k: u8) -> CastMode {
        let kicker = self.def_of(c).mana_ext.w4c_ones2.kicked_once_with_x;
        CastMode {
            kicked: mode.kicked || (kicker && k > 0),
            ..mode
        }
    }

    /// Hook of `Game::devotion`: "Your devotion to each color and each combination of colors is
    /// increased by one", for each such permanent.
    pub(super) fn w4c_ones2_devotion(&self, p: PlayerId) -> u32 {
        if !self.w4co2.on {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| self.def_of(x).mana_ext.w4c_ones2.pantheon && !self.lost_abilities(x))
            .count() as u32
    }

    /// Hook of a permanent tapped for mana: the rest of Altar of the Pantheon's mana ability.
    pub(super) fn w4c_ones2_tapped_for_mana(&mut self, p: PlayerId, id: ObjId) {
        if !self.w4co2.on || !self.def_of(id).mana_ext.w4c_ones2.pantheon || self.lost_abilities(id) {
            return;
        }
        let gains = self.permanents(p).any(|x| {
            let t = self.types_of(x);
            (t.legendary && t.enchantment) || self.has_subtype(x, "God") || self.has_subtype(x, "Demigod")
        });
        if gains {
            self.gain_life(p, 1);
        }
    }

    /// Hook of `Game::move_to`, off the battlefield: Realmbreaker's lands.
    pub(super) fn w4c_ones2_exiled_instead(&self, id: ObjId) -> bool {
        self.w4co2.exiled_instead.contains(&(id, self.obj(id).zcc)) && !self.lost_abilities(id)
    }

    /// Hook of a permanent entering.
    pub(super) fn w4c_ones2_entered(&mut self, id: ObjId) {
        self.obj_mut(id).chosen_card_type = None; // a new object chooses again
        let zcc = self.obj(id).zcc;
        self.w4co2.entered.push((id, zcc));
    }

    /// Hook of `Game::give_priority`, before `then` gets it: "as this enters, choose" a type, however
    /// it entered and whatever it entered as a copy of (CR 614.12; nobody could act since).
    pub(super) fn w4c_ones2_before_priority(&mut self, then: PlayerId) -> bool {
        while !self.w4co2.entered.is_empty() {
            let (x, zcc) = self.w4co2.entered.remove(0);
            let o = self.obj(x);
            let here = o.zone == Zone::Battlefield && o.zcc == zcc;
            if here && self.def_of(x).mana_ext.w4c_ones2.nobody_casts_chosen_type && !self.lost_abilities(x) {
                self.w4co2.then = Some(then);
                self.w4c_ones2_ask(self.obj(x).controller, x, W4cOnes2Ask::TypeNobodyCasts);
                return true;
            }
        }
        let asks = self.w4c_ones2_asks_reveal();
        if asks {
            self.w4co2.then = Some(then);
        }
        asks
    }

    // ---- "You may reveal the first card you draw each turn as you draw it" (Inquisitor Eisenhorn) ----
    //
    // The player looks at the card and says whether it's revealed (CR 121.9) before anything else happens:
    // during a resolution the draws after it wait in `T9State::deferred`, a question the effect asks waits
    // in `T9State::stashed`, and the next effect waits too. Not held up: the second of the two cards of one
    // doubled draw, and effects that read the drawn cards at once (`T9State::no_defer`).

    /// Asks whether the card just drawn is revealed, if that's still open.
    pub(super) fn w4c_ones2_asks_reveal(&mut self) -> bool {
        while !self.w4co2.drew.is_empty() {
            let (x, card, zcc) = self.w4co2.drew.remove(0);
            let o = self.obj(card);
            if o.zone == Zone::Hand && o.zcc == zcc && !self.has_left(o.owner) {
                self.w4co2.then = None;
                self.w4co2.revealing = Some(card);
                self.w4c_ones2_ask(self.obj(card).owner, x, W4cOnes2Ask::RevealDrawn);
                return true;
            }
        }
        false
    }

    /// Whether something has to wait for that question.
    fn w4c_ones2_reveal_open(&self) -> bool {
        self.resolving.is_some() && !self.w4co2.drew.is_empty()
    }

    /// `Game::draw`'s hook: this draw waits for it (as in game/t9.rs).
    pub(super) fn w4c_ones2_defers_draw(&mut self, p: PlayerId) -> bool {
        let waits = self.w4c_ones2_reveal_open() && self.t9.no_defer == 0 && !self.draw_replacing;
        if waits {
            self.t9.deferred.push_back(p);
        }
        waits
    }

    /// `Game::ask`'s hook: this question waits for it (as in game/t9.rs).
    pub(super) fn w4c_ones2_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        let reveal = LpPbWhy::W4cOnes2Pick(W4cOnes2Ask::RevealDrawn);
        let asks_it = matches!(d, Decision::LpPbAsk { why, .. } if *why == reveal);
        let waits = self.w4c_ones2_reveal_open() && !asks_it;
        if waits {
            self.t9.stashed = Some((p, d.clone()));
        }
        waits
    }

    // ---- daybound and nightbound (CR 702.145) ----

    /// The faces of the double-faced card or token `id` is (CR 701.27a), unless it's face down. Something
    /// that became a copy of a double-faced permanent has no back for that; a token made as a copy of one
    /// has (CR 707.8a), also with an exception.
    fn w4c_ones2_faces(&self, id: ObjId) -> Option<(&CardDef, &CardDef)> {
        let o = self.obj(id);
        if o.face_down || o.printed_def.is_some() {
            return None;
        }
        let front = match o.w3cc.form {
            0 => &self.defs[o.def],
            form => self.w3cc.forms[form as usize - 1].as_ref(),
        };
        front.back.as_deref().map(|back| (front, back))
    }

    /// Hook of `Game::move_to` onto the battlefield: "if it is night and this permanent is represented
    /// by a double-faced card, it enters transformed".
    pub(super) fn w4c_ones2_enters_by_night(&mut self, id: ObjId) {
        let daybound = self
            .w4c_ones2_faces(id)
            .is_some_and(|f| f.0.mana_ext.w4c_ones2.daybound);
        if daybound && self.lppc.night == Some(true) {
            self.obj_mut(id).transformed = true;
        }
    }

    /// Hook of day and night changing and of each check of state-based actions: what daybound and
    /// nightbound do at once (CR 702.145c, d, f, g).
    pub(super) fn w4c_ones2_day_and_night(&mut self) {
        if self.lppc.night.is_none() {
            let has = |f: fn(&W4cOnes2Ext) -> bool| {
                self.battlefield
                    .iter()
                    .any(|&x| f(&self.def_of(x).mana_ext.w4c_ones2) && !self.lost_abilities(x))
            };
            if has(|e| e.daybound) {
                self.lppc.night = Some(false);
            } else if has(|e| e.nightbound) {
                self.lppc.night = Some(true);
            }
        }
        let Some(night) = self.lppc.night else {
            return;
        };
        for x in self.battlefield.clone() {
            let o = self.obj(x);
            let ext = &self.def_of(x).mana_ext.w4c_ones2;
            let turns =
                (night && !o.transformed && ext.daybound) || (!night && o.transformed && ext.nightbound);
            if !turns || self.w4c_ones2_faces(x).is_none() || self.lost_abilities(x) {
                continue;
            }
            // As `Effect::TransformSelf`.
            self.obj_mut(x).transformed = night;
            self.resync_static_source(x);
            self.fire_source(x, When::TransformsIntoThisFace);
            self.lppa_transformed(x);
        }
    }

    // ---- another player chooses which creatures attack (Master Warcraft) ----
    //
    // Only the first part of declaring attackers (CR 508.1a) is that player's. They're asked with
    // `Pending::DeclareAttackers(them)` and answer `Attack(creature)` or `FinishAttacks`; the active
    // player then says which player, planeswalker or battle the creature attacks (CR 508.1b) with
    // `Pending::DeclareAttackers(active)`, if there's a choice, and pays for it (CR 508.1h). Nobody has
    // to pay (CR 508.1d): with a cost on every way to attack they may answer `No`.

    /// Who chooses the attackers, if it isn't the active player.
    fn w4c_ones2_warcraft(&self) -> Option<PlayerId> {
        if !self.w4rs.on {
            return None;
        }
        self.w4rs_attack_chooser().filter(|&c| c != self.active)
    }

    /// Who is asked for active player `a`'s attackers now that they're to be declared.
    pub(super) fn w4c_ones2_attack_declarer(&mut self, a: PlayerId) -> PlayerId {
        self.w4co2.chosen_attacker = None;
        self.w4c_ones2_warcraft().unwrap_or(a)
    }

    /// Hook of `legal_actions`: attacks are listed for the player whose creatures attack.
    pub(super) fn w4c_ones2_attack_side(&self, pending: Pending) -> Pending {
        match pending {
            Pending::DeclareAttackers(p) if self.w4rs.on && p != self.active => {
                Pending::DeclareAttackers(self.active)
            }
            other => other,
        }
    }

    /// Whether the player who chooses the attackers is to answer now.
    pub(super) fn w4c_ones2_choosing_attackers(&self) -> bool {
        self.w4rs.on && matches!(self.pending, Pending::DeclareAttackers(p) if p != self.active)
    }

    /// Whether `Attack(c)` has to be looked up in the filtered list.
    pub(super) fn w4c_ones2_attacker_chosen_for(&self, c: ObjId) -> bool {
        self.w4c_ones2_choosing_attackers() || self.w4co2.chosen_attacker.is_some_and(|x| x != c)
    }

    /// Hook of `legal_actions` on the attacks of the active player's creatures.
    pub(super) fn w4c_ones2_attack_filter(&self, v: &mut Vec<Action>) {
        if self.w4c_ones2_choosing_attackers() {
            let mut creatures: Vec<ObjId> = Vec::new();
            for c in v.iter().filter_map(attacker_of) {
                let unpaid = (c, self.turn, self.combats_this_turn);
                if !creatures.contains(&c) && !self.w4co2.unpaid_attackers.contains(&unpaid) {
                    creatures.push(c);
                }
            }
            let done = v.contains(&Action::FinishAttacks) || creatures.is_empty();
            *v = creatures.into_iter().map(Action::Attack).collect();
            if done {
                v.push(Action::FinishAttacks);
            }
        } else if let Some(c) = self.w4co2.chosen_attacker {
            v.retain(|a| attacker_of(a) == Some(c));
            if !v.iter().any(|&a| self.w4c_ones2_attack_is_free(a)) {
                v.push(Action::No);
            }
        }
    }

    /// Whether this attack costs nothing.
    fn w4c_ones2_attack_is_free(&self, a: Action) -> bool {
        let free = |g: &Game, walker: bool| {
            g.attack_tax(g.defender(), walker) == 0
                && g.lptax_attack_pips(g.active, walker) == 0
                && g.g5_life_tax() == 0
        };
        match a {
            Action::Attack(_) => free(self, false),
            Action::AttackPlayer(_, q) => self.as_defender(q, |g| free(g, false)),
            Action::AttackPlaneswalker(_, w) if self.multi_combat_now() => {
                self.as_defender(self.attacked_through(w), |g| free(g, true))
            }
            Action::AttackPlaneswalker(..) => free(self, true),
            _ => false,
        }
    }

    /// `c` was chosen: the active player says what it attacks. With one way, that costs nothing, it's
    /// returned instead.
    pub(super) fn w4c_ones2_attacker_chosen(&mut self, c: ObjId) -> Option<Action> {
        self.w4co2.chosen_attacker = Some(c);
        self.pending = Pending::DeclareAttackers(self.active);
        let ways = self.legal_actions();
        (ways.len() == 1).then(|| ways[0])
    }

    /// The active player didn't pay for the chosen creature: it doesn't attack this combat.
    pub(super) fn w4c_ones2_attack_declined(&mut self) {
        if let Some(c) = self.w4co2.chosen_attacker {
            let now = (self.turn, self.combats_this_turn);
            self.w4co2.unpaid_attackers.retain(|e| (e.1, e.2) == now);
            self.w4co2.unpaid_attackers.push((c, now.0, now.1));
        }
        self.pending = Pending::DeclareAttackers(self.w4c_ones2_attack_declarer(self.active));
    }

    /// Hook of `declare_attacker`: the next choice.
    pub(super) fn w4c_ones2_attacker_declared(&mut self, c: ObjId) {
        if self.w4co2.chosen_attacker == Some(c) {
            self.pending = Pending::DeclareAttackers(self.w4c_ones2_attack_declarer(self.active));
        }
    }

    /// "Only before attackers are declared": before the turn's first declare attackers step.
    pub(super) fn w4c_ones2_before_attackers(&self) -> bool {
        match self.step {
            Step::Untap | Step::Upkeep | Step::Draw | Step::Main1 => self.combats_this_turn == 0,
            Step::BeginCombat => self.combats_this_turn <= 1,
            _ => false,
        }
    }

    // ---- enchantments that become Auras ----

    /// Whether `id` became an Aura with enchant creature (Lightform).
    pub(super) fn w4c_ones2_became_aura(&self, id: ObjId) -> bool {
        !self.w4co2.auras.is_empty() && self.w4co2.auras.contains(&(id, self.obj(id).zcc))
    }

    /// Hook of state-based actions: such an Aura attached to nothing goes to its owner's graveyard
    /// (CR 704.5m). The check before it unattached the ones on something that isn't a creature now.
    pub(super) fn w4c_ones2_loose_auras(&self, dies: &mut Vec<ObjId>) {
        for &(x, zcc) in &self.w4co2.auras {
            let o = self.obj(x);
            if o.zone == Zone::Battlefield && o.zcc == zcc && o.attached_to.is_none() {
                dies.push(x);
            }
        }
    }

    fn w4c_ones2_aura_on_manifested(&mut self, item: &StackItem, legal: &[bool]) {
        let src = item.source;
        let there = self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield;
        if there {
            let objects = &self.objects;
            self.w4co2
                .auras
                .retain(|&(x, zcc)| x != src && objects[x.0 as usize].zcc == zcc);
            self.w4co2.auras.push((src, self.obj(src).zcc));
        }
        // The card is manifested even if the enchantment is gone.
        let before = self.battlefield.clone();
        self.w4cfd_effect(item, legal, W4cFacedownEffect::ManifestTop(W4cFacedownWho::You));
        let made = self.battlefield.iter().copied().find(|x| !before.contains(x));
        if let (true, Some(x)) = (there, made) {
            let zcc = self.obj(x).zcc;
            self.obj_mut(src).attached_to = Some((x, zcc));
        }
    }

    // ---- Arlinn, the Pack's Hope ----

    /// How many of her +1's effects `p` has now.
    pub(super) fn w4c_ones2_arlinn(&self, p: PlayerId) -> i32 {
        let of = |e: &&(PlayerId, u32)| e.0 == p && self.turn < e.1;
        self.w4co2.arlinn.iter().filter(of).count() as i32
    }

    /// Hook of the +1/+1 counters `id` enters with.
    pub(super) fn w4c_ones2_enter_bonus(&self, id: ObjId, controller: PlayerId) -> i32 {
        if self.w4co2.arlinn.is_empty() || !self.types_of(id).creature {
            return 0;
        }
        self.w4c_ones2_arlinn(controller)
    }

    /// Hook of a card drawn: the first of the turn may be revealed.
    pub(super) fn w4c_ones2_drew(&mut self, p: PlayerId, card: ObjId) {
        if self.turn == 0 || self.draws_this_turn[p] != 1 {
            return;
        }
        let zcc = self.obj(card).zcc;
        let by: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.def_of(x).mana_ext.w4c_ones2.may_reveal_first_draw && !self.lost_abilities(x))
            .collect();
        self.w4co2.drew.extend(by.into_iter().map(|x| (x, card, zcc)));
    }

    /// `card` is revealed as `x` allows, and `x` triggers if it's an instant or sorcery card.
    fn w4c_ones2_revealed(&mut self, x: ObjId, card: ObjId) {
        // Known to everybody while it's in hand this turn, as a card revealed for miracle.
        let (zcc, turn, p) = (self.obj(card).zcc, self.turn, self.obj(card).owner);
        self.lpns.miracle_revealed.retain(|e| e.2 == turn);
        self.lpns.miracle_revealed.push((card, zcc, turn));
        let t = self.def_of(card).types;
        if !(t.instant || t.sorcery) {
            return;
        }
        let when = When::W4cOnes2(W4cOnes2When::FirstDrawRevealedInstantOrSorcery);
        if let Some(n) = self.def_of(x).triggers.iter().position(|t| t.when == when) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, p)
            });
        }
    }

    /// `id` is about to die: which of the creature types that `x`'s "whenever another ... dies" looks for
    /// it has. They look back in time (CR 603.10a), so `Object::last_subtypes` keeps them.
    pub(super) fn w4c_ones2_watched_subtypes(&self, x: ObjId, id: ObjId, subs: &mut Vec<&'static str>) {
        let d = self.def_of(x);
        let listed = d.lp_pb.another_dies_subtypes.unwrap_or(&[]).iter().copied();
        let own = d.triggers.iter().filter_map(|t| match t.when {
            When::W4cOnes2(W4cOnes2When::AnotherNontokenYoursDies(sub)) => Some(sub),
            _ => None,
        });
        for sub in listed.chain(own) {
            if !subs.contains(&sub) && self.has_subtype(id, sub) {
                subs.push(sub);
            }
        }
    }

    /// Hook of a creature that died (`id`, controlled by `p`).
    pub(super) fn w4c_ones2_another_died(&mut self, p: PlayerId, id: ObjId) {
        if self.is_token(id) {
            return;
        }
        for x in self.battlefield.clone() {
            if x == id || self.obj(x).controller != p || self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                let When::W4cOnes2(W4cOnes2When::AnotherNontokenYoursDies(sub)) =
                    self.def_of(x).triggers[n].when
                else {
                    continue;
                };
                if self.obj(id).last_subtypes.contains(&sub) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(id),
                        amount: self.obj(id).zcc as i32,
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// Hook of `Game::decide`: the answer, which isn't part of an effect.
    pub(super) fn w4c_ones2_answered(&mut self, x: ObjId, ask: W4cOnes2Ask, a: Action) {
        match (ask, a) {
            (W4cOnes2Ask::TypeNobodyCasts, Action::Mode(t)) => self.obj_mut(x).chosen_card_type = Some(t),
            (W4cOnes2Ask::RevealDrawn, Action::Yes) => {
                if let Some(card) = self.w4co2.revealing {
                    self.w4c_ones2_revealed(x, card);
                }
            }
            _ => {}
        }
        self.w4co2.revealing = None;
        match self.w4co2.then.take() {
            Some(then) => self.give_priority(then),
            None => self.continue_resolving(),
        }
    }

    /// Whether nobody can cast `c` in this mode (`CastMode::mode`), by its types as that spell.
    pub(super) fn w4c_ones2_type_locked(&self, c: ObjId, mode: Option<u8>) -> bool {
        self.w4c_ones2_types_locked(self.def_of(c), mode)
    }

    fn w4c_ones2_types_locked(&self, d: &CardDef, mode: Option<u8>) -> bool {
        let mut has = [false; 7];
        match (&d.omen, mode) {
            (Some(o), Some(OMEN_MODE)) => has[if o.instant { 3 } else { 6 }] = true,
            _ => {
                let t = d.types;
                has = [
                    t.artifact,
                    t.creature,
                    t.enchantment,
                    t.instant,
                    t.land,
                    t.planeswalker,
                    t.sorcery,
                ];
            }
        }
        self.battlefield.iter().any(|&x| {
            self.def_of(x).mana_ext.w4c_ones2.nobody_casts_chosen_type
                && self.obj(x).chosen_card_type.is_some_and(|t| has[t as usize])
                && !self.lost_abilities(x)
        })
    }

    /// `w4c_ones2_type_locked` for an action that casts; no other action is.
    pub(super) fn w4c_ones2_cast_locked(&self, a: Action) -> bool {
        match a {
            Action::CastOmen(c) => self.w4c_ones2_type_locked(c, Some(OMEN_MODE)),
            // CR 712.8c: "Only the face that will be face up on the stack is evaluated to determine if it
            // can be cast."
            Action::CastModal(c, 1) if self.casts_back_face(c) || self.w4c_control_casts_converted(c) => {
                let front = &self.defs[self.obj(c).def];
                let back = front.back.as_deref().unwrap_or(front);
                self.w4c_ones2_types_locked(back, None)
            }
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastFlashback(c)
            | Action::CastModal(c, _)
            | Action::CastAlternative(c)
            | Action::CastX(c, _)
            | Action::CastFromGraveyard(c)
            | Action::CastFromGraveyardAs(c, _)
            | Action::CastHarmonize(c, _) => self.w4c_ones2_type_locked(c, None),
            _ => false,
        }
    }

    /// Hook of `Game::priority_actions`: whether `a` activates an ability, not a mana ability, of a
    /// permanent Faith's Fetters is on. An ability an Aura or Equipment grants is its bearer's.
    pub(super) fn w4c_ones2_fettered_action(&self, a: Action) -> bool {
        let (id, n, loyalty) = match a {
            Action::Activate(id, n) | Action::ActivateWith(id, n, _) | Action::ActivateX { id, n, .. } => {
                (id, n, false)
            }
            Action::Loyalty(id, n) => (id, n, true),
            _ => return false,
        };
        if n >= ROOM_UNLOCK && !loyalty && self.def_of(id).zones.room {
            return false; // unlocking a door is a special action (CR 709.5e)
        }
        let bearer = match self.obj(id).attached_to {
            Some((c, _)) if !loyalty && self.activated_of(id, n).granted_to_attached => c,
            _ => id,
        };
        let o = self.obj(bearer);
        o.zone == Zone::Battlefield
            && self.battlefield.iter().any(|&f| {
                self.def_of(f).mana_ext.w4c_ones2.enchanted_only_mana_abilities
                    && self.obj(f).attached_to == Some((bearer, o.zcc))
                    && !self.lost_abilities(f)
            })
            && (loyalty || !self.is_mana_ability(id, n))
    }

    // ---- triggers ----

    /// Hook of damage dealt to the creature `id`.
    pub(super) fn w4c_ones2_dealt_damage(&mut self, id: ObjId, source: ObjId, amount: i32) {
        let (p, q) = (self.obj(id).controller, self.obj(source).controller);
        if q == p || self.lost_abilities(id) {
            return;
        }
        let when = When::W4cOnes2(W4cOnes2When::DealtDamageByOpponentsSource);
        for n in 0..self.def_of(id).triggers.len() {
            if self.def_of(id).triggers[n].when == when {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(source),
                    about: Some(q),
                    amount,
                    ..Game::casting(id, p)
                });
            }
        }
    }

    /// `when` happened: each permanent with such a trigger whose controller `whose` says triggers.
    fn w4c_ones2_fire(&mut self, when: W4cOnes2When, whose: impl Fn(PlayerId) -> bool) {
        for x in self.battlefield.clone() {
            let p = self.obj(x).controller;
            if !whose(p) || self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[n].when != When::W4cOnes2(when) {
                    continue;
                }
                // "If there is no monarch" (CR 603.4).
                if when == W4cOnes2When::YourCommanderHitsPlayer && self.monarch.is_some() {
                    continue;
                }
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Hook of `Game::combat_damage`, after it's dealt: the commanders that dealt some to a player.
    pub(super) fn w4c_ones2_combat_damage(&mut self, events_before: usize) {
        let mut hit: Vec<ObjId> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage {
                source,
                target: Target::Player(_),
                amount,
            } = *e
            {
                if amount > 0 && !hit.contains(&source) {
                    hit.push(source);
                }
            }
        }
        for c in hit {
            if self.is_commander(c) {
                let owner = self.obj(c).owner;
                self.w4c_ones2_fire(W4cOnes2When::YourCommanderHitsPlayer, |p| p == owner);
            }
            let as_token = (c, self.obj(c).zcc);
            for r in self.w4co2.returners.clone() {
                if r.token == as_token && !self.lost_abilities(c) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(r.trigger),
                        extra: Some(c),
                        ..Game::casting(r.source, self.obj(c).controller)
                    });
                }
            }
        }
    }

    /// Hook of the beginning of the end step.
    pub(super) fn w4c_ones2_end_step(&mut self) {
        if self.monarch.is_some_and(|(q, _)| q == self.active) {
            self.w4c_ones2_fire(W4cOnes2When::MonarchsEndStep, |_| true);
        }
    }

    // ---- effects ----

    /// The rest of the resolving ability doesn't happen.
    fn w4c_ones2_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    fn w4c_ones2_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cOnes2Ask) {
        let why = LpPbWhy::W4cOnes2Pick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// Exiles `x` for the source of `item`. Its leaves trigger returns the card, unless the source has
    /// left already: that trigger has had its turn, and the card stays exiled.
    fn w4c_ones2_exile_linked(&mut self, src: ObjId, szcc: u32, x: ObjId) {
        self.move_to(x, Zone::Exile);
        let there = self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == szcc;
        if there && self.obj(x).zone == Zone::Exile {
            self.w4co2.linked.push((src, szcc, x, self.obj(x).zcc));
        }
    }

    /// Hook of `id`'s leaves triggers, just collected: one that returns linked cards notes which object
    /// left (its zcc on the battlefield, as the amount). The same card coming back is a new object with
    /// no relation to what the first one exiled (CR 400.7).
    pub(super) fn w4c_ones2_left(&mut self, id: ObjId) {
        let returns: Vec<bool> = self
            .def_of(id)
            .triggers
            .iter()
            .map(|t| {
                let linked =
                    |e: &Effect| matches!(e, Effect::LaneW4cOnes2(W4cOnes2Effect::ReturnLinked { .. }));
                t.when == When::LeavesBattlefield && t.ability.effects.iter().any(linked)
            })
            .collect();
        let was = self.obj(id).zcc as i32 - 1;
        for t in &mut self.triggered {
            let StackKind::Trigger(n) = t.kind else {
                continue;
            };
            if t.source == id && t.source_zcc.is_none() && returns.get(n) == Some(&true) {
                t.amount = was;
            }
        }
    }

    /// The other permanents of subtype `sub` that `p` controls (champion).
    fn w4c_ones2_others(&self, p: PlayerId, src: ObjId, sub: &str) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != src && self.has_subtype(x, sub))
            .collect()
    }

    /// The creature cards in `p`'s hand with mana value `mv` or less.
    fn w4c_ones2_hand_creatures(&self, p: PlayerId, mv: u8) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.def_of(c).types.creature && self.def_of(c).cost.mana_value() <= mv as u32)
            .collect()
    }

    fn w4c_ones2_sacrifice(&mut self, p: PlayerId, xs: Vec<ObjId>) {
        for &x in &xs {
            self.move_to(x, Zone::Graveyard);
        }
        for x in xs {
            self.sacrificed(x, p);
        }
    }

    pub(super) fn w4c_ones2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cOnes2Effect) {
        let (p, src) = (item.controller, item.source);
        let szcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match e {
            W4cOnes2Effect::Champion(sub) => {
                if self.w4c_ones2_others(p, src, sub).is_empty() {
                    self.w4c_ones2_unchampioned(p, src, szcc);
                } else {
                    self.w4c_ones2_ask(p, src, W4cOnes2Ask::Champion(sub));
                }
            }
            W4cOnes2Effect::ExileYourCreaturesCreateThatMany(def) => {
                let xs: Vec<ObjId> = self.creatures(p).collect();
                let mut n = 0;
                for x in xs {
                    self.w4c_ones2_exile_linked(src, szcc, x);
                    n += i32::from(self.obj(x).zone != Zone::Battlefield);
                }
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            W4cOnes2Effect::ReturnLinked { yours } => {
                // Those of the object that left (`w4c_ones2_left`), not of an earlier one of its card.
                let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4co2.linked)
                    .into_iter()
                    .partition(|l| l.0 == src && l.1 as i32 == item.amount);
                self.w4co2.linked = rest;
                let cards: Vec<ObjId> = due
                    .into_iter()
                    .filter(|l| self.obj(l.2).zone == Zone::Exile && self.obj(l.2).zcc == l.3)
                    .map(|l| l.2)
                    .collect();
                for &c in &cards {
                    if yours {
                        self.move_to_under(c, p);
                    } else {
                        self.move_to(c, Zone::Battlefield);
                    }
                }
                self.entered_together(&cards); // CR 603.6a
            }
            W4cOnes2Effect::SacrificeAllYours(sub) => {
                let xs: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.has_subtype(x, sub) && !self.cant_be_sacrificed(x))
                    .collect();
                self.w4c_ones2_sacrifice(p, xs);
            }
            W4cOnes2Effect::ExileGraveyardOfOwner(n) => {
                if let Some(&Chosen::Object(c, _)) = item.targets.get(n as usize) {
                    let q = self.obj(c).owner;
                    for x in self.players[q].graveyard.clone() {
                        self.move_to(x, Zone::Exile);
                    }
                }
            }
            W4cOnes2Effect::BounceBlockingOrBlockedBy(n) => {
                let Some(t) = Game::slot_object(item, legal, n) else {
                    return;
                };
                let mut xs: Vec<ObjId> = Vec::new();
                for &(b, a) in self.combat.iter().flat_map(|c| &c.blocks) {
                    let other = if b == t { a } else { b };
                    if (a == t || b == t) && !xs.contains(&other) {
                        xs.push(other);
                    }
                }
                for x in xs {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Hand);
                    }
                }
            }
            W4cOnes2Effect::BounceAllNonlandIfYoursAtLeast(least) => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land)
                    .collect();
                let yours: Vec<ObjId> = all
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).controller == p && !self.is_token(x))
                    .collect();
                for &x in &all {
                    self.move_to(x, Zone::Hand);
                }
                let back = yours.iter().filter(|&&x| self.obj(x).zone == Zone::Hand);
                if back.count() < least as usize {
                    self.w4c_ones2_stop();
                }
            }
            W4cOnes2Effect::BecomeMonarchIfNone => {
                if self.monarch.is_none() {
                    self.monarch = Some((p, src));
                }
            }
            W4cOnes2Effect::ControllerLosesLifeOrSacrifices => {
                let (Some(q), n) = (item.about, item.amount) else {
                    return;
                };
                if n <= 0 || self.has_left(q) {
                    return;
                }
                let can = self.permanents(q).filter(|&x| !self.cant_be_sacrificed(x));
                if can.count() < n as usize || n > u8::MAX as i32 {
                    self.lose_life(q, n);
                } else {
                    self.w4c_ones2_ask(q, src, W4cOnes2Ask::SacrificeOrLoseLife(n as u8));
                }
            }
            W4cOnes2Effect::TradeSecrets(n) => {
                if let (Some(&Chosen::Player(q)), Some(true)) =
                    (item.targets.get(n as usize), legal.get(n as usize))
                {
                    self.w4c_ones2_trade(p, src, q);
                }
            }
            W4cOnes2Effect::EachMayDraw => {
                self.w4co2.drawn_before = self.draws_this_turn;
                self.w4co2.may_draw = self.opponents(p).collect();
                self.w4c_ones2_queue_may_draw();
                self.draw(p);
            }
            W4cOnes2Effect::NextMayDraw => self.w4c_ones2_next_may_draw(src),
            W4cOnes2Effect::TriggerPerCardDrawn => {
                let before = self.w4co2.drawn_before;
                let drawn: u32 = (0..self.n_players())
                    .map(|q| self.draws_this_turn[q].saturating_sub(before[q]))
                    .sum();
                for _ in 0..drawn {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(0),
                        ..Game::casting(src, p)
                    });
                }
            }
            W4cOnes2Effect::InvestigateAmount(def) => {
                let n = item.amount.clamp(0, u8::MAX as i32) as u8;
                self.run_effect(item, legal, Effect::Investigate { def, n });
            }
            W4cOnes2Effect::BecomeAuraOnManifested => self.w4c_ones2_aura_on_manifested(item, legal),
            W4cOnes2Effect::AssimilateTargets => {
                let mut entered = Vec::new();
                for n in 0..item.targets.len() as u8 {
                    if let Some(c) = Game::slot_object(item, legal, n) {
                        self.w4c_gaps1_assimilate(p, c);
                        entered.push(c);
                    }
                }
                self.entered_together(&entered);
            }
            W4cOnes2Effect::NoteAssimilated(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let entry = (src, szcc, x, self.obj(x).zcc);
                    self.w4co2.assimilated.push(entry);
                }
            }
            W4cOnes2Effect::ReturnAssimilated => {
                // The source may have left by now, so its object is the one the ability came from.
                let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4co2.assimilated)
                    .into_iter()
                    .partition(|a| (a.0, a.1) == (src, szcc));
                self.w4co2.assimilated = rest;
                let mut cards = Vec::new();
                for (_, _, x, zcc) in due {
                    let o = self.obj(x);
                    if o.zone != Zone::Battlefield || o.zcc != zcc || self.phased_out_now(x) {
                        continue; // CR 400.7, 702.26b
                    }
                    // A melded permanent is two cards in exile, and both return (CR 713.8c).
                    let other = self.lpx.melded.iter().find(|m| m.host == x).map(|m| m.other);
                    self.move_to(x, Zone::Exile);
                    cards.push(x);
                    cards.extend(other);
                }
                // A token stays in exile until it ceases to exist (CR 111.8).
                cards.retain(|&c| self.obj(c).zone == Zone::Exile && !self.is_token(c));
                for &c in &cards {
                    self.move_to(c, Zone::Battlefield);
                }
                self.entered_together(&cards); // CR 603.6a
            }
            W4cOnes2Effect::TappedCreaturesHitThemselves => {
                let hits: Vec<(ObjId, i32)> = self
                    .battlefield
                    .iter()
                    .filter(|&&x| self.obj(x).tapped && self.types_of(x).creature)
                    .map(|&x| (x, self.power(x)))
                    .collect();
                for (x, n) in hits {
                    if n > 0 {
                        self.deal_damage(x, Target::Object(x), n);
                    }
                }
            }
            W4cOnes2Effect::CreaturesFlashAndEnterBigger => {
                let (turn, until) = (self.turn, self.next_turn_of(p));
                self.w4co2.arlinn.retain(|e| turn < e.1);
                self.w4co2.arlinn.push((p, until));
            }
            W4cOnes2Effect::SourceBecomesCreature(power, toughness, sub) => {
                if self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield {
                    let change = TypeChange {
                        turn: self.turn,
                        base_pt: Some((power, toughness)),
                        creature_form: Some(sub),
                        ..TypeChange::default()
                    };
                    self.add_type_change(src, change);
                }
            }
            W4cOnes2Effect::OnlyIfDeadCardIsThere => {
                if self.w4c_ones2_dead_card(item).is_none() {
                    self.w4c_ones2_stop();
                }
            }
            W4cOnes2Effect::ExileDeadCardCreateReturner { def, trigger } => {
                let Some(c) = self.w4c_ones2_dead_card(item) else {
                    return;
                };
                self.move_to(c, Zone::Exile);
                let left = self.obj(c).zone != Zone::Graveyard;
                if !left {
                    return;
                }
                let card = (c, self.obj(c).zcc);
                let before = self.battlefield.clone();
                self.create_token(p, def);
                for x in self.battlefield.clone() {
                    if !before.contains(&x) && self.is_token(x) {
                        let token = (x, self.obj(x).zcc);
                        let source = src;
                        self.w4co2.returners.push(W4cOnes2Returner {
                            token,
                            card,
                            source,
                            trigger,
                        });
                    }
                }
            }
            W4cOnes2Effect::SacrificeReturnerForCard => {
                let Some(x) = item.extra else {
                    return;
                };
                let made = self.w4co2.returners.iter().rposition(|r| r.token.0 == x);
                let Some(r) = made.map(|i| self.w4co2.returners.remove(i)) else {
                    return;
                };
                let o = self.obj(x);
                let yours = (o.zone, o.zcc, o.controller) == (Zone::Battlefield, r.token.1, p);
                if yours && !self.cant_be_sacrificed(x) {
                    self.w4c_ones2_sacrifice(p, vec![x]);
                }
                let c = r.card.0;
                if (self.obj(c).zone, self.obj(c).zcc) == (Zone::Exile, r.card.1) {
                    self.move_to_under(c, p); // CR 110.2a: yours, as nothing else is said
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                    }
                }
            }
            W4cOnes2Effect::Monstrosity(n) => {
                let it = StackItem { x: n, ..item.clone() };
                self.lph_effect(&it, legal, crate::effect::LpHEffect::MonstrosityX);
            }
            W4cOnes2Effect::LandFromGraveyardOf(n) => {
                if let (Some(&Chosen::Player(q)), Some(true)) =
                    (item.targets.get(n as usize), legal.get(n as usize))
                {
                    if !self.w4c_ones2_graveyard_lands(q).is_empty() {
                        self.w4c_ones2_ask(p, src, W4cOnes2Ask::LandFromGraveyardOf(q));
                    }
                }
            }
            W4cOnes2Effect::MayPutCreatureFromHandMvAtMost(mv) => {
                if !self.w4c_ones2_hand_creatures(p, mv).is_empty() {
                    self.w4c_ones2_ask(p, src, W4cOnes2Ask::CreatureFromHandMvAtMost(mv));
                }
            }
        }
    }

    /// The card a "dies" trigger is about, if it's still in the graveyard it went to.
    fn w4c_ones2_dead_card(&self, item: &StackItem) -> Option<ObjId> {
        item.extra
            .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount)
    }

    /// Trade Secrets' process, once.
    fn w4c_ones2_trade(&mut self, p: PlayerId, src: ObjId, q: PlayerId) {
        self.draw(q);
        self.draw(q);
        self.w4c_ones2_ask(p, src, W4cOnes2Ask::DrawUpTo(4, q));
    }

    /// The rest of the round waits in the resolution, not in an answer: a player who leaves while
    /// asked gives none, and those after them still get their turn.
    fn w4c_ones2_queue_may_draw(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining
                .push_front(Effect::LaneW4cOnes2(W4cOnes2Effect::NextMayDraw));
        }
    }

    fn w4c_ones2_next_may_draw(&mut self, src: ObjId) {
        while !self.w4co2.may_draw.is_empty() {
            let q = self.w4co2.may_draw.remove(0);
            if !self.has_left(q) {
                self.w4c_ones2_queue_may_draw();
                return self.w4c_ones2_ask(q, src, W4cOnes2Ask::DrawCard);
            }
        }
    }

    fn w4c_ones2_graveyard_lands(&self, q: PlayerId) -> Vec<ObjId> {
        let cards = self.players[q].graveyard.iter().copied();
        cards.filter(|&c| self.def_of(c).types.land).collect()
    }

    /// Nothing was exiled for champion: the source is sacrificed, if it's still there and still yours.
    fn w4c_ones2_unchampioned(&mut self, p: PlayerId, src: ObjId, szcc: u32) {
        let o = self.obj(src);
        if (o.zone, o.zcc, o.controller) == (Zone::Battlefield, szcc, p) && !self.cant_be_sacrificed(src) {
            self.w4c_ones2_sacrifice(p, vec![src]);
        }
    }

    // ---- questions ----

    pub(super) fn w4c_ones2_legal(&self, d: &Decision, player: PlayerId, ask: W4cOnes2Ask) -> Vec<Action> {
        let Decision::LpPbAsk { source, .. } = *d else {
            return Vec::new();
        };
        let picks = match ask {
            W4cOnes2Ask::Champion(sub) => self.w4c_ones2_others(player, source, sub),
            W4cOnes2Ask::CreatureFromHandMvAtMost(mv) => self.w4c_ones2_hand_creatures(player, mv),
            W4cOnes2Ask::TypeNobodyCasts => return ARCHON_TYPES.into_iter().map(Action::Mode).collect(),
            W4cOnes2Ask::RevealDrawn => return vec![Action::Yes, Action::No],
            W4cOnes2Ask::DrawUpTo(n, _) => return (0..=n).map(Action::Amount).collect(),
            W4cOnes2Ask::SacrificeOrLoseLife(_) | W4cOnes2Ask::RepeatTrade(_) | W4cOnes2Ask::DrawCard => {
                return vec![Action::Yes, Action::No]
            }
            W4cOnes2Ask::LandFromGraveyardOf(q) => {
                let lands = self.w4c_ones2_graveyard_lands(q);
                return lands.into_iter().map(Action::Pick).collect();
            }
        };
        picks.into_iter().map(Action::Pick).chain([Action::No]).collect()
    }

    pub(super) fn w4c_ones2_decide(&mut self, source: ObjId, player: PlayerId, ask: W4cOnes2Ask, a: Action) {
        let item_zcc = self.resolving.as_ref().and_then(|r| r.item.source_zcc);
        let szcc = item_zcc.unwrap_or(self.obj(source).zcc);
        match (ask, a) {
            (W4cOnes2Ask::Champion(_), Action::Pick(x)) => self.w4c_ones2_exile_linked(source, szcc, x),
            (W4cOnes2Ask::Champion(_), _) => self.w4c_ones2_unchampioned(player, source, szcc),
            (W4cOnes2Ask::CreatureFromHandMvAtMost(_), Action::Pick(c)) => {
                self.move_to_under(c, player);
            }
            (W4cOnes2Ask::CreatureFromHandMvAtMost(_), _) => {}
            (W4cOnes2Ask::TypeNobodyCasts | W4cOnes2Ask::RevealDrawn, _) => {} // `w4c_ones2_answered`
            (W4cOnes2Ask::SacrificeOrLoseLife(n), Action::Yes) => self.sacrifice_permanents(player, n),
            (W4cOnes2Ask::SacrificeOrLoseLife(n), _) => self.lose_life(player, n as i32),
            (W4cOnes2Ask::DrawUpTo(_, q), a) => {
                if let Action::Amount(n) = a {
                    for _ in 0..n {
                        self.draw(player);
                    }
                }
                self.w4c_ones2_ask(q, source, W4cOnes2Ask::RepeatTrade(player));
            }
            (W4cOnes2Ask::RepeatTrade(p), Action::Yes) => self.w4c_ones2_trade(p, source, player),
            (W4cOnes2Ask::RepeatTrade(_), _) => {}
            (W4cOnes2Ask::DrawCard, a) => {
                if a == Action::Yes {
                    self.draw(player);
                }
            }
            (W4cOnes2Ask::LandFromGraveyardOf(_), Action::Pick(c)) => {
                self.move_to_under(c, player);
                if self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).tapped = true;
                    let zcc = self.obj(c).zcc;
                    self.w4co2.exiled_instead.push((c, zcc));
                }
            }
            (W4cOnes2Ask::LandFromGraveyardOf(_), _) => {}
        }
    }
}

/// The creature this action declares as an attacker.
fn attacker_of(a: &Action) -> Option<ObjId> {
    match *a {
        Action::Attack(c) | Action::AttackPlayer(c, _) | Action::AttackPlaneswalker(c, _) => Some(c),
        _ => None,
    }
}
