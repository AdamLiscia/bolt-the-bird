//! Push 4 core, lane attack2: cards about attacking, blocking and tapping. Everything is behind
//! [`W4cAttack2State::on`], set only by a card with [`W4cAttack2Ext::on`], so every other game
//! plays as before.
//!
//! - "Creatures can't attack you." (Blazing Archon): the player only, not their planeswalkers or
//!   battles; read by `lppb_attack_you_full`, as Crawlspace.
//! - "For each creature you control, you may have that creature assign its combat damage as though
//!   it weren't blocked." (Siege Behemoth): `Decision::AssignAsThoughUnblocked`, as Zilortha.
//! - "Creatures can't block unless their controller pays {X} for each" this turn (War Cadence):
//!   added to the block tax (game/lp_tax.rs).
//! - "Can't attack its owner or planeswalkers its owner controls." (Xantcha): battles they protect can
//!   be attacked.
//! - "Don't untap during that player's next untap step." (Sleep): held for that player only.
//! - "As this creature enters, choose a player", however it enters, and protection from that player
//!   (True-Name Nemesis, CR 702.16).
//! - "Choose left or right" as a triggered ability resolves (Mystic Barrier); the restriction is
//!   Pramikon's (game/lp_pd.rs).
//! - Jace, Architect of Thought: attackers watched until your next turn, two piles made by an
//!   opponent, and a search of each player's library.
//!
//! Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cAttack2Pick`; Jace's piles are
//! `Decision::SplitPiles` and `ChoosePile`, asked the other way round than their first card does: the
//! owner of the cards isn't the one who splits them, and is the one who chooses.

use super::*;

/// The own trigger number of Jace's +1: no card has that many triggers. Every lane that pushes such
/// triggers needs its own numbers, or one card's trigger could run another's effect. In use: from
/// `1 << 24` (game/lp_p.rs), `1 << 25` (game/w3c_f.rs), and in the push 4 lanes `1 << 26` (p1),
/// `1 << 27` and `1 << 28` (trig3), `1 << 29` (dmgdies), `1 << 30` (copy2), `1 << 31` (dmgtrig2).
const JACE_TRIGGER: usize = (1 << 31) + 1;

/// A card's lane pieces ([`crate::card::ManaExt::w4c_attack2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cAttack2Ext {
    /// The card uses one of the lane's pieces: the lane's hooks run in its games.
    pub on: bool,
    /// "Creatures can't attack you."
    pub creatures_cant_attack_you: bool,
    /// "As long as this creature is attacking, for each creature you control, you may have that
    /// creature assign its combat damage as though it weren't blocked."
    pub yours_assign_as_unblocked_while_attacking: bool,
    /// "Can't attack its owner or planeswalkers its owner controls."
    pub cant_attack_owner: bool,
    /// "As this creature enters, choose a player. This creature has protection from the chosen
    /// player." With `LpPdExt::as_enters_any_way`.
    pub protection_from_chosen_player: bool,
}

/// The lane's effects ([`Effect::LaneW4cAttack2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAttack2Effect {
    /// "If you have more life than an opponent, draw a card." (Survival Cache)
    DrawIfMoreLifeThanAnOpponent,
    /// "Destroy all other creatures you control. If it was kicked, destroy all other creatures
    /// instead." (Desolation Giant)
    DestroyOtherCreaturesYoursUnlessKicked,
    /// "Exile all attacking creatures." (Angel of the Dire Hour)
    ExileAttackingCreatures,
    /// "Tap all nonblue creatures. Those creatures don't untap during their controllers' next untap
    /// steps." (Breaching Leviathan)
    TapAndHoldNonblueCreatures,
    /// "Tap all creatures target player controls. Those creatures don't untap during that player's
    /// next untap step.", the player in this slot (Sleep).
    TapAndHoldCreaturesOf(u8),
    /// "This turn, creatures can't block unless their controller pays {X} for each blocking
    /// creature they control." (War Cadence)
    BlockTaxXThisTurn,
    /// "Choose left or right." (Mystic Barrier)
    ChooseLeftOrRight,
    /// Before "draw X cards": what follows counts the cards drawn from here (Read the Runes).
    CountDrawsFromHere,
    /// "For each card drawn this way, discard a card unless you sacrifice a permanent."
    DiscardOrSacrificePerDraw,
    /// "Xantcha's controller loses N life."
    SourceControllerLosesLife(i32),
    /// "Until your next turn, whenever a creature an opponent controls attacks, it gets -1/-0
    /// until end of turn." (Jace, Architect of Thought)
    ShrinkOpponentsAttackers,
    /// Not scripted: that trigger, about the creature in `extra` (its zone-change count as the
    /// amount).
    ShrinkThatAttacker,
    /// "Reveal the top three cards of your library. An opponent separates those cards into two
    /// piles. Put one pile into your hand and the other on the bottom of your library in any
    /// order."
    RevealThreeOpponentPiles,
    /// "For each player, search that player's library for a nonland card and exile it, then that
    /// player shuffles. You may cast those cards without paying their mana costs."
    SearchEachLibraryCastFree,
}

/// What `LpPbWhy::W4cAttack2Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAttack2Ask {
    /// `ChoosePlayer`: the player the entering `source` gets protection from.
    ProtectionFrom,
    /// `Yes`: left (the next player in turn order); `No`: right.
    LeftOrRight,
    /// `Pick` a card in hand to discard, or a permanent to sacrifice.
    DiscardOrSacrifice,
    /// `Pick` a nonland card in this player's library, or `No`: none found.
    SearchLibraryOf(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cAttack2State {
    /// A card with one of the lane's pieces is in the game (never cleared).
    pub on: bool,
    /// (permanent, its zcc, the player chosen as it entered).
    chosen: Vec<(ObjId, u32, PlayerId)>,
    /// (one of the lane's cards, its zcc, whether it was kicked), as it entered.
    kicked: Vec<(ObjId, u32, bool)>,
    /// (card, its zcc since, who controlled it as it last left the battlefield): the lane's cards, and
    /// any that someone other than its owner controlled.
    left_under: Vec<(ObjId, u32, PlayerId)>,
    /// (turn, the {X} per blocker of every War Cadence this turn).
    block_tax: (u32, u32),
    /// Read the Runes: cards its controller had drawn this turn before it drew.
    drawn_before: usize,
    /// Read the Runes: how many cards or permanents are still to go.
    to_pay: usize,
    /// Jace's +1: (Jace, its zcc, whose next turn ends it).
    watches: Vec<(ObjId, u32, PlayerId)>,
    /// Sleep: (creature, its zcc, the player in whose next untap step it doesn't untap).
    held: Vec<(ObjId, u32, PlayerId)>,
    /// Jace's −8: the players whose libraries are still to be searched, and the cards exiled.
    to_search: Vec<PlayerId>,
    found: Vec<(ObjId, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_attack2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_attack2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_attack2.on);
    }

    fn w4c_attack2_ext(&self, id: ObjId) -> W4cAttack2Ext {
        self.def_of(id).mana_ext.w4c_attack2
    }

    /// `id` moved (`zone_triggers`): whether one of the lane's cards entered kicked, and who
    /// controlled it as it left, for an ability that resolves after it's gone (CR 608.2h).
    pub(super) fn w4c_attack2_moved(&mut self, id: ObjId, from: Zone, to: Zone, controller: PlayerId) {
        let ours = self.w4c_attack2_ext(id).on;
        if from == Zone::Battlefield {
            self.w4c_attack2.left_under.retain(|e| e.0 != id);
            if ours || controller != self.obj(id).owner {
                let zcc = self.obj(id).zcc;
                self.w4c_attack2.left_under.push((id, zcc, controller));
            }
        }
        if ours && to == Zone::Battlefield {
            let o = self.obj(id);
            let entry = (id, o.zcc, o.kicked);
            self.w4c_attack2.kicked.push(entry);
        }
    }

    // ---- rules on attacking, blocking and damage ----

    /// Blazing Archon: creatures can't attack the player `q`.
    pub(super) fn w4c_attack2_cant_attack_player(&self, q: PlayerId) -> bool {
        self.permanents(q)
            .any(|x| self.w4c_attack2_ext(x).creatures_cant_attack_you && !self.lost_abilities(x))
    }

    /// Xantcha: `id` can't attack the defending player, who owns it, or their planeswalkers.
    pub(super) fn w4c_attack2_spares_defender(&self, id: ObjId) -> bool {
        self.w4c_attack2_ext(id).cant_attack_owner
            && self.obj(id).owner == self.defender()
            && !self.lost_abilities(id)
    }

    /// Nor is there a battle it could attack instead (`attack_candidates`).
    pub(super) fn w4c_attack2_cant_attack(&self, id: ObjId) -> bool {
        self.w4c_attack2_spares_defender(id) && {
            let (p, multi) = (self.obj(id).controller, self.multi_combat_now());
            !self.battlefield.iter().any(|&b| {
                let protector = self.battle_protector(b);
                protector.is_some_and(|q| q != p && (!multi || q == self.defender()))
                    && !self.lppd_battle_barred(p, b)
            })
        }
    }

    /// War Cadence: what each blocking creature costs its controller this turn.
    pub(super) fn w4c_attack2_block_tax(&self) -> u32 {
        let (turn, x) = self.w4c_attack2.block_tax;
        if turn == self.turn {
            x
        } else {
            0
        }
    }

    /// Whether the active player controls an attacking Siege Behemoth.
    pub(super) fn w4c_attack2_behemoth_attacks(&self, combat: &Combat) -> bool {
        combat.attackers.iter().any(|&a| {
            self.w4c_attack2_ext(a).yours_assign_as_unblocked_while_attacking
                && self.obj(a).zone == Zone::Battlefield
                && self.obj(a).controller == self.active
                && !self.lost_abilities(a)
        })
    }

    /// The blocked attackers with damage to assign in this step, for `ask_unblocked_damage`.
    pub(super) fn w4c_attack2_unblocked_candidates(&self, combat: &Combat, first_strike: bool) -> Vec<ObjId> {
        combat
            .attackers
            .iter()
            .copied()
            .filter(|&a| {
                combat.is_blocked(a)
                    && self.obj(a).zone == Zone::Battlefield
                    && self.obj(a).controller == self.active
                    && self.types_of(a).creature
                    && self.combat_damage_amount(a) > 0
                    && self.deals_damage_now(a, first_strike)
            })
            .collect()
    }

    /// True-Name Nemesis: `source` is controlled by the player `id` has protection from (or owned
    /// by them, where nobody controls it), CR 702.16k. Targeting asks `w4c_attack2_protected_from`.
    pub(super) fn w4c_attack2_protected(&self, id: ObjId, source: ObjId) -> bool {
        self.w4c_attack2_ext(id).protection_from_chosen_player
            && self.w4c_attack2_protected_from(id, self.w4c_attack2_source_controller(source))
    }

    /// True-Name Nemesis: `id` has protection from player `q`, so it "can't be targeted by spells or
    /// abilities the specified player controls", whoever their source belongs to (CR 702.16k).
    pub(super) fn w4c_attack2_protected_from(&self, id: ObjId, q: PlayerId) -> bool {
        self.w4c_attack2_ext(id).protection_from_chosen_player
            && self.obj(id).zone == Zone::Battlefield
            && self.w4c_attack2_chosen(id) == Some(q)
            && !self.lost_abilities(id)
    }

    /// Who controls `source` as it deals damage: the controller of a copied spell, and the last one of
    /// a permanent that has left (CR 608.2h).
    fn w4c_attack2_source_controller(&self, source: ObjId) -> PlayerId {
        let o = self.obj(source);
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        let Some(item) = resolving.filter(|i| i.source == source) else {
            return o.controller;
        };
        match item.kind {
            StackKind::Spell | StackKind::SpellCopy => item.controller,
            _ => match item.source_zcc {
                // It was a permanent as the ability went on the stack, and has left since.
                Some(z) if z != o.zcc => {
                    let left = &self.w4c_attack2.left_under;
                    let last = left.iter().find(|e| (e.0, e.1) == (source, z + 1));
                    last.map_or(o.owner, |e| e.2)
                }
                // Gone before that (sacrificed as a cost, or this is its dies trigger), or a card that
                // works from another zone: the ability is its last controller's, or its owner's.
                _ if o.zone != Zone::Battlefield => item.controller,
                _ => o.controller,
            },
        }
    }

    /// The player chosen as `id` entered.
    fn w4c_attack2_chosen(&self, id: ObjId) -> Option<PlayerId> {
        let zcc = self.obj(id).zcc;
        self.w4c_attack2
            .chosen
            .iter()
            .find(|e| (e.0, e.1) == (id, zcc))
            .map(|e| e.2)
    }

    /// Whether `x`, entering, still needs its player chosen (`lppd_ask_enter_choice`).
    pub(super) fn w4c_attack2_needs_player(&self, x: ObjId) -> bool {
        self.w4c_attack2_ext(x).protection_from_chosen_player && self.w4c_attack2_chosen(x).is_none()
    }

    // ---- choices ----

    pub(super) fn w4c_attack2_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cAttack2Ask) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cAttack2Pick(ask),
            },
        );
    }

    /// `LpPbWhy::W4cAttack2Pick`'s answers.
    pub(super) fn w4c_attack2_legal(&self, player: PlayerId, ask: W4cAttack2Ask) -> Vec<Action> {
        match ask {
            W4cAttack2Ask::ProtectionFrom => self.seats().map(Action::ChoosePlayer).collect(),
            W4cAttack2Ask::LeftOrRight => vec![Action::Yes, Action::No],
            W4cAttack2Ask::DiscardOrSacrifice => self
                .w4c_attack2_discard_or_sacrifice(player)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            W4cAttack2Ask::SearchLibraryOf(q) => self.players[q as usize]
                .library
                .iter()
                .copied()
                .filter(|&c| !self.def_of(c).types.land)
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
        }
    }

    /// A player was chosen for the entering `source`: nothing is resolving, so the priority that was
    /// waiting (`LpPdState::enter_then`) is given now.
    pub(super) fn w4c_attack2_player_chosen(&mut self, source: ObjId, a: Action) {
        if let Action::ChoosePlayer(q) = a {
            let zcc = self.obj(source).zcc;
            self.w4c_attack2.chosen.retain(|e| e.0 != source);
            self.w4c_attack2.chosen.push((source, zcc, q));
        }
        let then = self.lppd.enter_then.take();
        if self.end_turn {
            self.end_the_turn();
        } else {
            self.give_priority(then.unwrap_or(self.active));
        }
    }

    pub(super) fn w4c_attack2_decide(
        &mut self,
        source: ObjId,
        player: PlayerId,
        ask: W4cAttack2Ask,
        a: Action,
    ) {
        match ask {
            W4cAttack2Ask::ProtectionFrom => {} // `w4c_attack2_player_chosen`, before this
            W4cAttack2Ask::LeftOrRight => {
                self.obj_mut(source).chosen_mode = Some((a == Action::No) as u8);
            }
            W4cAttack2Ask::DiscardOrSacrifice => {
                if let Action::Pick(c) = a {
                    let sacrifice = self.obj(c).zone == Zone::Battlefield;
                    self.move_to(c, Zone::Graveyard);
                    if sacrifice {
                        self.sacrificed(c, player);
                    }
                }
                self.w4c_attack2.to_pay = self.w4c_attack2.to_pay.saturating_sub(1);
                self.w4c_attack2_next_payment(source, player);
            }
            W4cAttack2Ask::SearchLibraryOf(q) => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Exile);
                    let o = self.obj(c);
                    // Opposition Agent exiles what its controller's opponents find for its controller.
                    let taken = o.playable.is_some_and(|(k, _)| k != player);
                    if o.zone == Zone::Exile && !taken {
                        let entry = (c, o.zcc);
                        self.w4c_attack2.found.push(entry);
                    }
                }
                self.shuffle_library(q as usize);
                self.w4c_attack2_next_search(source, player);
            }
        }
    }

    // ---- Read the Runes ----

    /// The cards `p` could discard and the permanents they could sacrifice.
    fn w4c_attack2_discard_or_sacrifice(&self, p: PlayerId) -> Vec<ObjId> {
        let mut v = self.players[p].hand.clone();
        v.extend(self.permanents(p).filter(|&x| !self.cant_be_sacrificed(x)));
        v
    }

    fn w4c_attack2_next_payment(&mut self, source: ObjId, p: PlayerId) {
        if self.w4c_attack2.to_pay == 0 || self.w4c_attack2_discard_or_sacrifice(p).is_empty() {
            self.w4c_attack2.to_pay = 0;
            return;
        }
        self.w4c_attack2_ask(source, p, W4cAttack2Ask::DiscardOrSacrifice);
    }

    // ---- Jace, Architect of Thought ----

    /// `active`'s turn began: their Jaces' +1s are over.
    pub(super) fn w4c_attack2_turn_began(&mut self, active: PlayerId) {
        self.w4c_attack2.watches.retain(|e| e.2 != active);
    }

    /// Attackers were declared: Jace's +1 triggers for each one an opponent of its player controls.
    pub(super) fn w4c_attack2_attackers_declared(&mut self) {
        if self.w4c_attack2.watches.is_empty() {
            return;
        }
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for (jace, zcc, p) in self.w4c_attack2.watches.clone() {
            if self.has_left(p) {
                continue;
            }
            for &a in &attackers {
                let o = self.obj(a);
                if o.controller == p {
                    continue;
                }
                let amount = o.zcc as i32;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(JACE_TRIGGER),
                    source_zcc: Some(zcc),
                    extra: Some(a),
                    amount,
                    ..Game::casting(jace, p)
                });
            }
        }
    }

    /// The top three cards of `p`'s library, which Jace's −2 reveals, from the top.
    fn w4c_attack2_top_three(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p].library.iter().rev().take(3).copied().collect()
    }

    /// The cards revealed (public) while Jace's controller chooses which opponent separates them; none
    /// at any other time. Once chosen, `Decision::SplitPiles` has them.
    pub fn w4c_attack2_revealed(&self) -> Vec<ObjId> {
        let next = self
            .resolving
            .as_ref()
            .map(|r| (r.item.controller, r.remaining.front()));
        match (&self.decision, next) {
            (
                Some(Decision::ChooseOpponent { .. }),
                Some((p, Some(Effect::LaneW4cAttack2(W4cAttack2Effect::RevealThreeOpponentPiles)))),
            ) => self.w4c_attack2_top_three(p),
            _ => Vec::new(),
        }
    }

    /// Jace's −2: `opponent` puts the first of `rest` into pile `a` (`Yes`) or `b`; with all of them in
    /// one, their owner chooses a pile.
    pub(super) fn w4c_attack2_split(
        &mut self,
        opponent: PlayerId,
        owner: PlayerId,
        mut rest: Vec<ObjId>,
        mut piles: [Vec<ObjId>; 2],
        answer: Action,
    ) {
        if !rest.is_empty() {
            piles[(answer != Action::Yes) as usize].push(rest.remove(0));
        }
        let [a, b] = piles;
        if rest.is_empty() {
            self.ask(owner, Decision::ChoosePile { a, b, owner });
        } else {
            self.ask(opponent, Decision::SplitPiles { rest, a, b, owner });
        }
    }

    /// Jace's −2: `p` takes a pile, and puts the other on the bottom in any order.
    pub(super) fn w4c_attack2_take_pile(&mut self, p: PlayerId, take: Vec<ObjId>, bottom: Vec<ObjId>) {
        for c in take {
            self.move_to(c, Zone::Hand);
        }
        self.bottom_in_order(p, bottom);
    }

    /// `q`, who was to answer the pending decision, has left the game. If they were separating Jace's
    /// cards, his controller "chooses another opponent" for that (CR 800.4g), who starts afresh.
    pub(super) fn w4c_attack2_chooser_left(&mut self, q: PlayerId) {
        let Some(Decision::SplitPiles { owner, .. }) = self.decision else {
            return;
        };
        if owner == q || self.has_left(owner) {
            return;
        }
        if let Some(r) = self.resolving.as_mut() {
            let again = W4cAttack2Effect::RevealThreeOpponentPiles;
            r.remaining.push_front(Effect::LaneW4cAttack2(again));
        }
    }

    /// Jace's −8: the next library, or, with every one searched, the free casts.
    fn w4c_attack2_next_search(&mut self, source: ObjId, p: PlayerId) {
        while !self.w4c_attack2.to_search.is_empty() {
            let q = self.w4c_attack2.to_search.remove(0);
            if !self.has_left(q) {
                // Another library is another search: Leonin Arbiter's {2} may be paid for it.
                self.lppd.arbiter_refused = None;
                return self.w4c_attack2_ask(source, p, W4cAttack2Ask::SearchLibraryOf(q as u8));
            }
        }
        for (c, zcc) in std::mem::take(&mut self.w4c_attack2.found) {
            if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc {
                self.obj_mut(c).cast_free = true;
                self.free_casts.push(c);
                self.free_caster = p;
            }
        }
    }

    // ---- effects ----

    fn w4c_attack2_tap_and_hold(&mut self, creatures: Vec<ObjId>) {
        for c in creatures {
            self.become_tapped(c);
            self.obj_mut(c).skip_untap = true;
        }
    }

    /// Whether `id` doesn't untap in the untap step of `a` that's happening (Sleep).
    pub(super) fn w4c_attack2_held(&self, id: ObjId, a: PlayerId) -> bool {
        let entry = (id, self.obj(id).zcc, a);
        self.w4c_attack2.held.contains(&entry)
    }

    /// `a`'s untap step has happened: what was held for it no longer is, whoever controls it now.
    pub(super) fn w4c_attack2_untapped(&mut self, a: PlayerId) {
        self.w4c_attack2.held.retain(|e| e.2 != a);
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w4c_attack2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cAttack2Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cAttack2Effect::DrawIfMoreLifeThanAnOpponent => {
                let life = self.players[p].life;
                if self.opponents(p).any(|q| self.players[q].life < life) {
                    self.draw(p);
                }
            }
            W4cAttack2Effect::DestroyOtherCreaturesYoursUnlessKicked => {
                let entered =
                    |e: &&(ObjId, u32, bool)| e.0 == src && item.source_zcc.is_none_or(|z| z == e.1);
                let (zcc, kicked) = self
                    .w4c_attack2
                    .kicked
                    .iter()
                    .rev()
                    .find(entered)
                    .map_or((self.obj(src).zcc, false), |e| (e.1, e.2));
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature)
                    .filter(|&x| kicked || self.obj(x).controller == p)
                    .filter(|&x| (x, self.obj(x).zcc) != (src, zcc))
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            W4cAttack2Effect::ExileAttackingCreatures => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for a in attackers {
                    if self.obj(a).zone == Zone::Battlefield && self.types_of(a).creature {
                        self.move_to(a, Zone::Exile);
                    }
                }
            }
            W4cAttack2Effect::TapAndHoldNonblueCreatures => {
                let creatures = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && !self.colors_of(x)[1])
                    .collect();
                self.w4c_attack2_tap_and_hold(creatures);
            }
            W4cAttack2Effect::TapAndHoldCreaturesOf(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    // That player's next untap step, not the next one of whoever controls it then.
                    for c in self.creatures(q).collect::<Vec<_>>() {
                        self.become_tapped(c);
                        let entry = (c, self.obj(c).zcc, q);
                        self.w4c_attack2.held.push(entry);
                    }
                }
            }
            W4cAttack2Effect::BlockTaxXThisTurn => {
                let x = self.w4c_attack2_block_tax() + item.x as u32;
                self.w4c_attack2.block_tax = (self.turn, x);
            }
            W4cAttack2Effect::ChooseLeftOrRight => {
                let o = self.obj(src);
                if o.zone != Zone::Battlefield || item.source_zcc.is_some_and(|z| z != o.zcc) {
                    return;
                }
                if self.opponents(p).len() > 1 {
                    self.w4c_attack2_ask(src, p, W4cAttack2Ask::LeftOrRight);
                } else {
                    self.obj_mut(src).chosen_mode = Some(0); // the same opponent both ways
                }
            }
            W4cAttack2Effect::CountDrawsFromHere => {
                self.w4c_attack2.drawn_before = self.cards_drawn_this_turn_by(p);
            }
            W4cAttack2Effect::DiscardOrSacrificePerDraw => {
                let drawn = self.cards_drawn_this_turn_by(p);
                self.w4c_attack2.to_pay = drawn.saturating_sub(self.w4c_attack2.drawn_before);
                self.w4c_attack2_next_payment(src, p);
            }
            W4cAttack2Effect::SourceControllerLosesLife(n) => {
                let o = self.obj(src);
                let q = if o.zone == Zone::Battlefield {
                    o.controller
                } else {
                    let left = self.w4c_attack2.left_under.iter().find(|e| e.0 == src);
                    left.map_or(o.controller, |e| e.2)
                };
                if !self.has_left(q) {
                    self.lose_life(q, n);
                }
            }
            W4cAttack2Effect::ShrinkOpponentsAttackers => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let shrink = Effect::LaneW4cAttack2(W4cAttack2Effect::ShrinkThatAttacker);
                self.trigger_snapshots
                    .retain(|e| (e.0, e.1, e.2) != (src, zcc, JACE_TRIGGER));
                self.trigger_snapshots
                    .push((src, zcc, JACE_TRIGGER, Ability::new(vec![], vec![shrink])));
                self.w4c_attack2.watches.push((src, zcc, p));
            }
            W4cAttack2Effect::ShrinkThatAttacker => {
                let Some(c) = item.extra else {
                    return;
                };
                let zcc = self.obj(c).zcc;
                if self.obj(c).zone == Zone::Battlefield && zcc as i32 == item.amount {
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: -1,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cAttack2Effect::RevealThreeOpponentPiles => {
                let rest = self.w4c_attack2_top_three(p);
                if rest.is_empty() {
                    return;
                }
                // They're revealed first: `w4c_attack2_revealed` while the opponent is chosen.
                let Some(q) = self.effect_opponent(p, Effect::LaneW4cAttack2(e)) else {
                    return;
                };
                let (a, b, owner) = (Vec::new(), Vec::new(), p);
                self.ask(q, Decision::SplitPiles { rest, a, b, owner });
            }
            W4cAttack2Effect::SearchEachLibraryCastFree => {
                self.w4c_attack2.to_search = std::iter::once(p).chain(self.opponents(p)).collect();
                self.w4c_attack2.found.clear();
                self.w4c_attack2_next_search(src, p);
            }
        }
    }
}
