//! Cards push 4, core lane gaps4: the pieces of eight cards from the list of gaps in the precons.
//!
//! - Eye of Doom: each player chooses a nonland permanent for a doom counter.
//! - Whims of the Fates: each player separates their permanents into three piles.
//! - From the Ashes: each nonbasic land destroyed may become a basic land.
//! - Wing Shards: a player sacrifices an attacking creature.
//! - Naya Soulbeast: counters for the mana value of everyone's top card.
//! - Exterminator Magmarch: a copy of a spell for another opponent's permanent.
//! - Magus of the Abyss and Magus of the Arena: a target someone other than the ability's controller
//!   chooses ([`W4cGaps4Slot`]).
//!
//! As in game/w4c_eachpick.rs, the rest of a round is queued as the next effect before a player is
//! asked, so it goes on just the same if that player leaves the game. A choice with only one
//! possible answer isn't asked.

use super::*;
use crate::effect::W4cMassAct;

/// This lane's effects ([`Effect::LaneW4cGaps4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps4Effect {
    /// Each player chooses a nonland permanent and puts a doom counter on it.
    EachDoomCounter,
    /// Destroy each permanent with a doom counter on it.
    DestroyDoomed,
    /// Starting with you, each player separates all permanents they control into three piles. Then
    /// each player chooses one of their piles at random and sacrifices those permanents.
    PilesSacrificeOne,
    /// Destroy all nonbasic lands. For each land destroyed this way, its controller may search their
    /// library for a basic land card and put it onto the battlefield.
    NonbasicsIntoBasics,
    /// The target player in this slot sacrifices an attacking creature of their choice.
    SacrificeAttacker(u8),
    /// On `When::CastThisSpell`: each player reveals the top card of their library; the source enters
    /// with a +1/+1 counter for each point of their total mana value.
    EntersWithRevealedManaValue,
    /// `W3cCast::w4c_gaps4_magmarch`: choose a nonland permanent another opponent controls that the
    /// spell could target; copy the spell for it.
    CopyForAnotherOpponent,
    /// Internal: the player asked has answered (or left the game).
    DoomNext,
    /// Internal: likewise, for the piles.
    PilesNext,
    /// Internal: the next player who lost lands to `NonbasicsIntoBasics` may search.
    SearchNext,
    /// Internal: the attacking creature picked is sacrificed.
    SacrificePicked,
    /// Internal: the spell is copied for the permanent picked.
    CopyForPicked,
}

/// Who chooses the target of a slot, and so what it may be ([`Filter::w4c_gaps4`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cGaps4Slot {
    /// The ability's controller, as always.
    #[default]
    Controller,
    /// "That player controls of their choice": the active player chooses one of theirs.
    ActivePlayer,
    /// "Of an opponent's choice they control": the controller chooses an opponent (who has one), who
    /// chooses one of theirs. The stack entry's `about` is that opponent.
    AnOpponent,
}

/// What this lane asks ([`LpPbWhy::W4cGaps4Pick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps4Ask {
    /// `Pick` a nonland permanent for a doom counter.
    Doom,
    /// `Mode(0)`, `Mode(1)` or `Mode(2)`: the pile this permanent (also the question's source) goes
    /// into. Piles still empty are all the same, so only the first of them is offered.
    Pile(ObjId),
    /// `Yes` searches your library for up to this many basic lands; `No` doesn't search.
    SearchBasics(u8),
    /// `Pick` an attacking creature you control to sacrifice.
    Attacker,
    /// `Pick` the permanent the copy targets.
    CopyTarget,
    /// `ChoosePlayer` the opponent who chooses the ability's next target.
    ChoosingOpponent,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cGaps4State {
    /// Doom counters, one entry each: the permanent and its zcc.
    doom: Vec<(ObjId, u32)>,
    /// The player the round started with.
    start: PlayerId,
    /// The player asked.
    at: PlayerId,
    /// The player putting counters now, where that isn't the controller of what's resolving
    /// (`Game::counter_putter`).
    pub(super) putter: Option<PlayerId>,
    /// Doom counters to put.
    picks: Vec<(PlayerId, ObjId)>,
    /// Whose permanent is in which pile.
    piles: Vec<(PlayerId, ObjId, u8)>,
    /// How many basic lands each player may still search for.
    searches: Vec<(PlayerId, u8)>,
    /// The permanent picked for `Attacker` or `CopyTarget`.
    picked: Option<ObjId>,
    /// The copy of an ability whose new targets are being chosen, one of them by an opponent: as it
    /// was copied, with the targets it keeps if they can't be.
    copy: Option<StackItem>,
}

impl Game {
    pub(super) fn w4c_gaps4_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps4Effect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cGaps4Effect::EachDoomCounter => {
                self.w4c_gaps4.picks.clear();
                self.w4c_gaps4.start = self.w4c_bugs11_first();
                self.w4c_gaps4_doom_go(src, Some(self.w4c_gaps4.start));
            }
            W4cGaps4Effect::DoomNext => {
                let next = self.w4c_bugs11_after(self.w4c_gaps4.start, self.w4c_gaps4.at);
                self.w4c_gaps4_doom_go(src, next);
            }
            W4cGaps4Effect::DestroyDoomed => {
                let all = self.battlefield.iter().copied();
                let set: Vec<ObjId> = all.filter(|&x| self.w4c_gaps4_doomed(x)).collect();
                self.w4cmass_acts(item, legal, set, &[W4cMassAct::Destroy]);
            }
            W4cGaps4Effect::PilesSacrificeOne => {
                self.w4c_gaps4.piles.clear();
                self.w4c_gaps4.start = p;
                self.w4c_gaps4_piles_go(Some(p));
            }
            W4cGaps4Effect::PilesNext => {
                let q = self.w4c_gaps4.at;
                if self.has_left(q) || !self.w4c_gaps4_ask_pile(q) {
                    let next = self.w4c_bugs11_after(self.w4c_gaps4.start, q);
                    self.w4c_gaps4_piles_go(next);
                }
            }
            W4cGaps4Effect::NonbasicsIntoBasics => self.w4c_gaps4_nonbasics(item, legal),
            W4cGaps4Effect::SearchNext => {
                while !self.w4c_gaps4.searches.is_empty() {
                    let (q, n) = self.w4c_gaps4.searches.remove(0);
                    if !self.has_left(q) {
                        self.w4c_gaps4_queue(W4cGaps4Effect::SearchNext);
                        self.w4c_gaps4_question(src, q, W4cGaps4Ask::SearchBasics(n));
                        return;
                    }
                }
            }
            W4cGaps4Effect::SacrificeAttacker(slot) => {
                let target = self.players_for(item, legal, Who::TargetPlayer(slot));
                if let [q] = target[..] {
                    self.w4c_gaps4_attacker(src, q);
                }
            }
            W4cGaps4Effect::SacrificePicked => {
                let q = self.w4c_gaps4.at;
                if let Some(x) = self.w4c_gaps4.picked.take().filter(|&x| self.w4c_gaps4_has(q, x)) {
                    self.w4cmass_leave(vec![x], Zone::Graveyard);
                    self.sacrificed(x, q);
                }
            }
            W4cGaps4Effect::EntersWithRevealedManaValue => {
                let tops = self
                    .apnap()
                    .filter_map(|q| self.players[q].library.last().copied());
                let n: i32 = tops.map(|c| self.w4cmass_mana_value(c)).sum();
                // CR 400.7d: on the permanent the spell becomes; not if it's no longer on the stack.
                if n > 0 && self.obj(src).zone == Zone::Stack {
                    let zcc = self.obj(src).zcc + 1;
                    self.spell_enters_with_counters.push((src, zcc, n));
                }
            }
            W4cGaps4Effect::CopyForAnotherOpponent => {
                self.w4c_gaps4.picked = None;
                let options = self.w4c_gaps4_copy_options(item);
                self.w4c_gaps4_queue(W4cGaps4Effect::CopyForPicked);
                if options.len() < 2 {
                    self.w4c_gaps4.picked = options.first().copied();
                } else {
                    self.w4c_gaps4_question(src, p, W4cGaps4Ask::CopyTarget);
                }
            }
            W4cGaps4Effect::CopyForPicked => {
                let picked = self.w4c_gaps4.picked.take();
                if let (Some(x), Some(spell)) = (picked, self.w4c_gaps4_spell(item)) {
                    self.w4c_gaps4_copy_for(&spell, p, x);
                }
            }
        }
    }

    /// `e` happens next, before the rest of what is resolving.
    fn w4c_gaps4_queue(&mut self, e: W4cGaps4Effect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cGaps4(e));
        }
    }

    fn w4c_gaps4_question(&mut self, source: ObjId, player: PlayerId, ask: W4cGaps4Ask) {
        let why = LpPbWhy::W4cGaps4Pick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// Whether `q` controls permanent `x`.
    fn w4c_gaps4_has(&self, q: PlayerId, x: ObjId) -> bool {
        self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == q
    }

    // ---- Eye of Doom ----

    /// Whether permanent `x` has a doom counter on it.
    pub fn w4c_gaps4_doomed(&self, x: ObjId) -> bool {
        self.w4c_gaps4.doom.contains(&(x, self.obj(x).zcc))
    }

    fn w4c_gaps4_nonland(&self) -> Vec<ObjId> {
        let all = self.battlefield.iter().copied();
        all.filter(|&x| !self.types_of(x).land).collect()
    }

    /// Asks `q`, or puts the counters after the last player (CR 101.4: each chooses in turn order,
    /// then they're put at the same time).
    fn w4c_gaps4_doom_go(&mut self, src: ObjId, mut q: Option<PlayerId>) {
        let options = self.w4c_gaps4_nonland();
        while let Some(r) = q {
            if options.len() > 1 && !self.has_left(r) {
                self.w4c_gaps4.at = r;
                self.w4c_gaps4_queue(W4cGaps4Effect::DoomNext);
                self.w4c_gaps4_question(src, r, W4cGaps4Ask::Doom);
                return;
            }
            self.w4c_gaps4.picks.extend(options.first().map(|&x| (r, x)));
            q = self.w4c_bugs11_after(self.w4c_gaps4.start, r);
        }
        let old = std::mem::take(&mut self.w4c_gaps4.doom);
        self.w4c_gaps4.doom = old
            .into_iter()
            .filter(|&(x, z)| self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == z)
            .collect();
        for (r, x) in std::mem::take(&mut self.w4c_gaps4.picks) {
            let there = self.obj(x).zone == Zone::Battlefield;
            if self.has_left(r) || !there || self.cant_have_counters(x) {
                continue;
            }
            // Doubling Season for the permanent's controller, then Vorinclex for who puts it (as
            // `plus_counter_replacements` orders them).
            let n = self.vorinclex_scale(r, self.doubling(self.obj(x).controller));
            if n <= 0 {
                continue;
            }
            let zcc = self.obj(x).zcc;
            self.w4c_gaps4.doom.extend((0..n).map(|_| (x, zcc)));
            // The player who chose it puts it.
            self.w4c_gaps4.putter = Some(r);
            self.counters_placed(r, n);
            self.counter_put_on(x);
            self.w4c_gaps4.putter = None;
        }
    }

    // ---- Whims of the Fates ----

    /// Goes on with `q`'s permanents; after the last player, one pile of each is sacrificed.
    fn w4c_gaps4_piles_go(&mut self, mut q: Option<PlayerId>) {
        while let Some(r) = q {
            if !self.has_left(r) && self.w4c_gaps4_ask_pile(r) {
                return;
            }
            q = self.w4c_bugs11_after(self.w4c_gaps4.start, r);
        }
        self.w4c_gaps4_tidy_piles();
        let piles = std::mem::take(&mut self.w4c_gaps4.piles);
        let mut order: Vec<PlayerId> = piles.iter().map(|e| e.0).collect();
        order.dedup();
        let mut gone: Vec<(PlayerId, ObjId)> = Vec::new();
        for r in order
            .into_iter()
            .filter(|&r| !self.has_left(r))
            .collect::<Vec<_>>()
        {
            let k = self.rng.below(3) as u8;
            let pile = piles.iter().filter(|e| (e.0, e.2) == (r, k)).map(|e| (r, e.1));
            gone.extend(pile.filter(|e| !self.cant_be_sacrificed(e.1)));
        }
        self.w4cmass_leave(gone.iter().map(|e| e.1).collect(), Zone::Graveyard);
        for (r, x) in gone {
            self.sacrificed(x, r);
        }
    }

    /// A player left while piles were made: what left with them is in no pile, and what went back to
    /// its owner (CR 800.4a) isn't in the pile it was in.
    fn w4c_gaps4_tidy_piles(&mut self) {
        let mut piles = std::mem::take(&mut self.w4c_gaps4.piles);
        piles.retain(|e| self.w4c_gaps4_has(e.0, e.1));
        self.w4c_gaps4.piles = piles;
    }

    /// Asks for the pile of `q`'s next permanent. False once each is in one.
    fn w4c_gaps4_ask_pile(&mut self, q: PlayerId) -> bool {
        self.w4c_gaps4_tidy_piles();
        let mut own = self.permanents(q).collect::<Vec<_>>();
        own.retain(|&x| !self.w4c_gaps4.piles.iter().any(|e| e.1 == x));
        if !self.w4c_gaps4.piles.iter().any(|e| e.0 == q) && !own.is_empty() {
            self.w4c_gaps4.piles.push((q, own.remove(0), 0)); // three empty piles: all the same
        }
        let Some(&x) = own.first() else {
            return false;
        };
        self.w4c_gaps4.at = q;
        self.w4c_gaps4_queue(W4cGaps4Effect::PilesNext);
        self.w4c_gaps4_question(x, q, W4cGaps4Ask::Pile(x));
        true
    }

    // ---- From the Ashes ----

    fn w4c_gaps4_nonbasics(&mut self, item: &StackItem, legal: &[bool]) {
        let set: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).land && !self.types_of(x).basic)
            .collect();
        let were: Vec<(ObjId, u32, PlayerId)> = set
            .iter()
            .map(|&x| (x, self.obj(x).zcc, self.obj(x).controller))
            .collect();
        self.w4cmass_acts(item, legal, set, &[W4cMassAct::Destroy]);
        let destroyed = |q: PlayerId| {
            let lands = were.iter().filter(|&&(x, z, c)| c == q && self.obj(x).zcc != z);
            lands.count().min(u8::MAX as usize) as u8
        };
        let searches = self.apnap().map(|q| (q, destroyed(q)));
        self.w4c_gaps4.searches = searches.filter(|e| e.1 > 0).collect();
        self.w4c_gaps4_queue(W4cGaps4Effect::SearchNext);
    }

    // ---- Wing Shards ----

    /// The attacking creatures `q` could sacrifice.
    fn w4c_gaps4_attackers(&self, q: PlayerId) -> Vec<ObjId> {
        let attackers = self.combat.iter().flat_map(|c| c.attackers.iter().copied());
        attackers
            .filter(|&x| self.w4c_gaps4_has(q, x) && self.types_of(x).creature && !self.cant_be_sacrificed(x))
            .collect()
    }

    fn w4c_gaps4_attacker(&mut self, src: ObjId, q: PlayerId) {
        let options = self.w4c_gaps4_attackers(q);
        self.w4c_gaps4.at = q;
        self.w4c_gaps4.picked = None;
        self.w4c_gaps4_queue(W4cGaps4Effect::SacrificePicked);
        if options.len() < 2 {
            self.w4c_gaps4.picked = options.first().copied();
        } else {
            self.w4c_gaps4_question(src, q, W4cGaps4Ask::Attacker);
        }
    }

    // ---- Exterminator Magmarch ----

    /// `W3cCast::w4c_gaps4_magmarch`, for `spell` that `q` cast: the opponent whose nonland permanent
    /// is its only target, if another opponent controls one it could target.
    pub(super) fn w4c_gaps4_magmarch(&self, spell: &StackItem, q: PlayerId) -> Option<PlayerId> {
        let &Chosen::Object(x, z) = spell.targets.first()? else {
            return None;
        };
        let o = self.obj(x);
        let there = o.zone == Zone::Battlefield && o.zcc == z && !self.types_of(x).land;
        let only = spell.targets.iter().all(|t| *t == spell.targets[0]);
        let another = || !self.w4c_gaps4_could_target(spell, q, o.controller).is_empty();
        (there && only && o.controller != q && another()).then_some(o.controller)
    }

    /// The spell that triggered `item`: as it is, or as it was cast if it left the stack since.
    fn w4c_gaps4_spell(&self, item: &StackItem) -> Option<StackItem> {
        let card = item.extra?;
        let on_stack = self
            .items
            .iter()
            .rfind(|i| i.kind == StackKind::Spell && i.source == card);
        let cast = self.cast_snapshots.iter().rfind(|i| i.source == card);
        on_stack.or(cast).cloned()
    }

    /// What the copy for Magmarch's trigger `item` could target now: `amount` is the opponent whose
    /// permanent the spell targets.
    fn w4c_gaps4_copy_options(&self, item: &StackItem) -> Vec<ObjId> {
        let spell = self.w4c_gaps4_spell(item);
        spell.map_or(Vec::new(), |s| {
            self.w4c_gaps4_could_target(&s, item.controller, item.amount as PlayerId)
        })
    }

    /// The nonland permanents of `q`'s opponents other than `not` that `spell` could target, were it
    /// `q`'s: each of its "target" words must be able to.
    fn w4c_gaps4_could_target(&self, spell: &StackItem, q: PlayerId, not: PlayerId) -> Vec<ObjId> {
        let copy = StackItem {
            kind: StackKind::SpellCopy,
            controller: q,
            targets: Vec::new(),
            ..spell.clone()
        };
        let filters = &self.ability_of(spell).targets;
        let filters = &filters[..spell.targets.len().min(filters.len())];
        let could = |x: ObjId| {
            let t = Target::Object(x);
            let fits = |f: &Filter| self.target_ok(f, q, t) && self.slot_ok(&copy, f, t);
            !filters.is_empty() && filters.iter().all(fits)
        };
        self.w4c_gaps4_nonland()
            .into_iter()
            .filter(|&x| ![q, not].contains(&self.obj(x).controller) && could(x))
            .collect()
    }

    /// `q` copies `spell`; the copy targets `x`.
    fn w4c_gaps4_copy_for(&mut self, spell: &StackItem, q: PlayerId, x: ObjId) {
        if self.def_of(spell.source).zones.cant_be_copied {
            return;
        }
        let copy = StackItem {
            kind: StackKind::SpellCopy,
            controller: q,
            targets: vec![Chosen::Object(x, self.obj(x).zcc); spell.targets.len()],
            ..spell.clone()
        };
        self.ward_check(&copy);
        self.push_item(copy);
        self.copied_or_cast_instant_sorcery(q, spell.source);
    }

    // ---- targets someone else chooses ----

    /// `Filter::w4c_gaps4`, for `x` in a slot of `item`'s ability.
    pub(super) fn w4c_gaps4_slot_ok(&self, f: &Filter, item: &StackItem, x: ObjId) -> bool {
        match f.w4c_gaps4 {
            W4cGaps4Slot::Controller => true,
            W4cGaps4Slot::ActivePlayer => self.obj(x).controller == self.active,
            W4cGaps4Slot::AnOpponent => item.about.is_none_or(|q| self.obj(x).controller == q),
        }
    }

    /// Who chooses the next target of `item`, if its filter says it's the active player.
    pub(super) fn w4c_gaps4_target_chooser(&self, item: &StackItem) -> Option<PlayerId> {
        let next = self.ability_of(item).targets.get(item.targets.len())?;
        (next.w4c_gaps4 == W4cGaps4Slot::ActivePlayer).then_some(self.active)
    }

    /// If an opponent chooses the next target of what's being put on the stack: gives them that
    /// choice, or first asks its controller which opponent; with none who could, it's taken back.
    /// False: an ordinary target.
    pub(super) fn w4c_gaps4_opponent_targets(&mut self) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let (p, source) = (c.item.controller, c.item.source);
        let next = self.ability_of(&c.item).targets.get(c.item.targets.len());
        let Some(&f) = next.filter(|f| f.w4c_gaps4 == W4cGaps4Slot::AnOpponent) else {
            return false;
        };
        if let Some(c) = self.choosing.as_mut() {
            c.item.about = None; // an ability's copy: chosen anew
        }
        match self.w4c_gaps4_target_opponents(&f)[..] {
            [] => self.w4c_gaps4_take_back(), // those who could have left the game
            [q] => self.w4c_gaps4_opponent_chosen(q),
            _ => self.w4c_gaps4_question(source, p, W4cGaps4Ask::ChoosingOpponent),
        }
        true
    }

    /// The opponents who control something the next target (filter `f`) could be.
    fn w4c_gaps4_target_opponents(&self, f: &Filter) -> Vec<PlayerId> {
        let Some(c) = self.choosing.as_ref() else {
            return Vec::new();
        };
        let p = c.item.controller;
        let targets: Vec<PlayerId> = self
            .candidates(f, p)
            .into_iter()
            .filter(|&t| self.slot_ok(&c.item, f, t))
            .filter_map(|t| match t {
                Target::Object(x) => Some(self.obj(x).controller),
                Target::Player(_) => None,
            })
            .collect();
        self.opponents(p).filter(|q| targets.contains(q)).collect()
    }

    /// Opponent `q` chooses the next target.
    pub(super) fn w4c_gaps4_opponent_chosen(&mut self, q: PlayerId) {
        if let Some(c) = self.choosing.as_mut() {
            c.item.about = Some(q);
            self.pending = Pending::ChooseTarget(q);
        }
    }

    /// Player `q`, who had to choose a target, has left the game. If it was as a chosen opponent,
    /// the ability's controller chooses another one (CR 800.4g); with none left who could, the
    /// ability is taken back before any cost was paid. True: handled.
    pub(super) fn w4c_gaps4_chooser_left(&mut self, q: PlayerId) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let asked = self.pending == Pending::ChooseTarget(q) && c.item.about == Some(q);
        if !asked || self.has_left(c.item.controller) {
            return false;
        }
        self.w4c_gaps4_opponent_again();
        true
    }

    /// Whether the targets chosen so far are still there: not those of a player who left.
    fn w4c_gaps4_targets_there(&self) -> bool {
        let chosen = self.choosing.iter().flat_map(|c| &c.item.targets);
        chosen.into_iter().all(|t| match *t {
            Chosen::Object(x, z) => self.obj(x).zcc == z,
            Chosen::Player(r) => !self.has_left(r),
        })
    }

    /// An opponent chooses the next target, worked out again after a player left the game.
    fn w4c_gaps4_opponent_again(&mut self) {
        if !(self.w4c_gaps4_targets_there() && self.w4c_gaps4_opponent_targets()) {
            self.w4c_gaps4_take_back();
        }
    }

    /// The spell or ability choosing targets can't get them all: an activation is taken back before
    /// any cost was paid (CR 733.1), a trigger is removed (CR 603.3d), a copy keeps the targets it
    /// has (CR 707.10c).
    fn w4c_gaps4_take_back(&mut self) {
        let Some(c) = self.choosing.take() else {
            return;
        };
        let same = |i: &StackItem| {
            (i.source, i.kind, i.controller) == (c.item.source, c.item.kind, c.item.controller)
        };
        let copy = self.w4c_gaps4.copy.take().filter(same);
        if let Some(copy) = copy.filter(|_| c.pay.is_none() && !c.cast) {
            self.ward_check(&copy);
            self.push_item(copy);
        }
        self.give_priority(c.then);
    }

    /// `fresh`, the pending copy `copy` without its targets, is about to choose new ones. Where an
    /// opponent chooses one, which opponent is chosen anew too (CR 707.10c).
    pub(super) fn w4c_gaps4_copy_chooses(&mut self, copy: &StackItem, fresh: &mut StackItem) {
        let filters = &self.ability_of(copy).targets;
        if filters.iter().any(|f| f.w4c_gaps4 == W4cGaps4Slot::AnOpponent) {
            fresh.about = None;
            self.w4c_gaps4.copy = Some(copy.clone());
        }
    }

    /// A player other than the one asked has left the game. If that leaves this lane's question, or
    /// its choice of a target, without an answer, the game goes on without one.
    pub(super) fn w4c_gaps4_someone_left(&mut self) {
        let slot = self.choosing.as_ref().and_then(|c| {
            let filters = &self.ability_of(&c.item).targets;
            let here = !self.has_left(c.item.controller);
            filters.get(c.item.targets.len()).filter(|_| here)
        });
        let slot = slot.map_or(W4cGaps4Slot::Controller, |f| f.w4c_gaps4);
        if let Pending::ChooseTarget(_) = self.pending {
            if slot == W4cGaps4Slot::Controller
                || (self.w4c_gaps4_targets_there() && !self.legal_actions().is_empty())
            {
                return;
            }
            if slot == W4cGaps4Slot::AnOpponent {
                self.w4c_gaps4_opponent_again();
            } else {
                self.w4c_gaps4_take_back();
            }
            return;
        }
        let Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cGaps4Pick(ask),
            ..
        }) = self.decision
        else {
            return;
        };
        if ask == W4cGaps4Ask::ChoosingOpponent {
            if slot == W4cGaps4Slot::AnOpponent {
                self.decision = None;
                self.w4c_gaps4_opponent_again();
            }
            return;
        }
        let answerable = match ask {
            W4cGaps4Ask::Pile(x) => self.w4c_gaps4_has(self.w4c_gaps4.at, x),
            _ => !self.w4c_gaps4_legal(ask).is_empty(),
        };
        if !answerable && self.resolving.is_some() {
            self.decision = None;
            self.continue_resolving();
            if let Some(q) = self.pending.player().filter(|&q| self.has_left(q)) {
                self.give_priority(q);
            }
        }
    }

    // ---- questions ----

    pub(super) fn w4c_gaps4_legal(&self, ask: W4cGaps4Ask) -> Vec<Action> {
        let s = &self.w4c_gaps4;
        match ask {
            W4cGaps4Ask::Doom => self.w4c_gaps4_nonland().into_iter().map(Action::Pick).collect(),
            W4cGaps4Ask::Pile(x) => {
                let q = self.obj(x).controller;
                let used = s.piles.iter().filter(|e| e.0 == q).map(|e| e.2 + 1).max();
                (0..=used.unwrap_or(0).min(2)).map(Action::Mode).collect()
            }
            W4cGaps4Ask::SearchBasics(_) => vec![Action::Yes, Action::No],
            W4cGaps4Ask::Attacker => {
                let attackers = self.w4c_gaps4_attackers(s.at);
                attackers.into_iter().map(Action::Pick).collect()
            }
            W4cGaps4Ask::CopyTarget => {
                let trigger = self.resolving.as_ref().map(|r| &r.item);
                let options = trigger.map_or(Vec::new(), |i| self.w4c_gaps4_copy_options(i));
                options.into_iter().map(Action::Pick).collect()
            }
            W4cGaps4Ask::ChoosingOpponent => {
                let next = self.choosing.as_ref().and_then(|c| {
                    let filters = &self.ability_of(&c.item).targets;
                    filters.get(c.item.targets.len())
                });
                let who = next.map_or(Vec::new(), |f| self.w4c_gaps4_target_opponents(f));
                who.into_iter().map(Action::ChoosePlayer).collect()
            }
        }
    }

    pub(super) fn w4c_gaps4_answer(&mut self, ask: W4cGaps4Ask, q: PlayerId, a: Action) {
        match (ask, a) {
            (W4cGaps4Ask::Doom, Action::Pick(x)) => self.w4c_gaps4.picks.push((q, x)),
            (W4cGaps4Ask::Pile(x), Action::Mode(k)) => self.w4c_gaps4.piles.push((q, x, k)),
            (W4cGaps4Ask::SearchBasics(left), Action::Yes) => {
                let (what, to) = (SearchFor::BasicLand, SearchTo::Battlefield { tapped: false });
                self.ask(q, Decision::Search { what, to, left });
            }
            (W4cGaps4Ask::Attacker | W4cGaps4Ask::CopyTarget, Action::Pick(x)) => {
                self.w4c_gaps4.picked = Some(x);
            }
            _ => {} // `No`; `ChoosingOpponent` is answered before a resolution (`Game::decide`)
        }
    }
}
