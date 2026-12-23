//! Push 4, core lane bugs5: rules faults in live cards. Tests: bolt-cards/tests/w4_c_bugs5.rs.
use super::*;

/// Cards whose "[a player] may search their library" is one question with the search itself: declining
/// and finding nothing are two answers there (`No` and `Yes`). A card scripted with `may(...)` around
/// its search asks that first and isn't listed. Demolition Field's own search is such a one.
/// `every_may_search_card_can_be_declined` (tests/w4_c_bugs5.rs) fails for a card in neither group.
pub const MAY_SEARCH: &[&str] = &[
    "Arcum Dagsson",
    "Assassin's Trophy",
    "Avengers Disassembled",
    "Boseiju, Who Endures",
    "Burning-Rune Demon",
    "Changeling Wayfinder",
    "Claim Jumper",
    "Demolition Field",
    "Doubling Chant",
    "Erode",
    "Farhaven Elf",
    "Ghost Quarter",
    "Goblin Engineer",
    "Knight of the White Orchid",
    "Krosan Tusker",
    "Light-Paws, Emperor's Voice",
    "Mycosynth Wellspring",
    "Path to Exile",
    "Pattern of Rebirth",
    "Pilgrim's Eye",
    "Price of Freedom",
    "Ratcatcher",
    "Remembrance",
    "Sandworm",
    "Sovereigns of Lost Alara",
    "Space Marine Scout",
    "Strixhaven Skycoach",
    "Sundering Eruption // Volcanic Fissure",
    "Sylvan Ranger",
    "Veteran Explorer",
    "Viridian Emissary",
    "Volatile Fault",
    "Wave of Vitriol",
    "Weird Harvest",
    "White Orchid Phantom",
    "Woodland Bellower",
];

/// The lane's state (`Game::w4b5`).
#[derive(Clone, Debug, Default)]
pub struct W4cB5State {
    /// Creatures that died in the event going on: cleared as each effect, state-based action check
    /// and player action begins.
    pub died_now: Vec<ObjId>,
    /// Exerted permanents that won't untap in the exerting player's next untap step.
    pub exerted: Vec<Exerted>,
    /// Attackers of the declaration going on whose "you may exert" is answered.
    pub exert_asked: Vec<ObjId>,
    /// The search of a player's own library going on, until that library is shuffled.
    pub search: Option<LibrarySearch>,
    /// "You may [search ...]" was answered yes: the effects left when that search is asked.
    pub may_yes: Option<usize>,
    /// "Your library and/or graveyard": the cards looked for and where the one found goes, while
    /// `LpPbWhy::SearchLibraryToo` is asked.
    pub zones: Option<(Pick, LookTo)>,
    /// The library search about to be asked is the "and" in "and/or": it's optional.
    pub library_too: bool,
}

/// A player searching their own library ([`W4cB5State::search`]).
#[derive(Clone, Copy, Debug)]
pub struct LibrarySearch {
    pub player: PlayerId,
    /// `Game::lppd_search_key`: the same search asked again has the same one.
    pub key: lp_pd::SearchKey,
    /// They can't search (Stranglehold, Leonin Arbiter unpaid) and didn't have to: "then shuffle"
    /// is skipped with the search. Or they declined to.
    pub skip_shuffle: bool,
    /// "May search", not answered yet: `No` declines, `Yes` searches and finds nothing.
    pub may: bool,
}

/// A permanent `player` exerted (CR 701.43a). `Object::skip_untap` is set too; `other`: it was set
/// already, by an effect of its own.
#[derive(Clone, Copy, Debug)]
pub struct Exerted {
    pub id: ObjId,
    pub zcc: u32,
    pub player: PlayerId,
    pub other: bool,
}

impl Game {
    /// The opponents of `p` in APNAP order (CR 101.4): "each opponent faces a villainous choice" (CR
    /// 701.55d), whosever turn it is.
    pub(super) fn w4b5_apnap_opponents(&self, p: PlayerId) -> Vec<PlayerId> {
        self.apnap().filter(|&q| q != p).collect()
    }

    /// CR 303.4c, 704.5m: an Aura enchanting a player who left the game goes to its owner's graveyard.
    pub(super) fn w4b5_auras_on_left_players(&self, dies: &mut Vec<ObjId>) {
        dies.extend(self.battlefield.iter().copied().filter(|&x| {
            let o = self.obj(x);
            o.attached_to.is_none()
                && o.enchanted_player.is_some_and(|q| self.has_left(q))
                && self.def_of(x).aura
                && !self.phased_out_now(x)
        }));
    }

    /// The spell `item` is an Adventure, Omen or prepared half: it has only that half's
    /// characteristics (CR 716.3b). A split card's right half and a Room's door aren't these.
    pub(super) fn w4b5_inset(&self, item: &StackItem) -> bool {
        let d = self.def_of(item.source);
        item.mode == Some(OMEN_MODE) && d.omen.is_some() && !d.zones.room && !d.subsystems.split_card
    }

    /// The mana cost of the spell `item`: the half's being cast (CR 709.3b, 709.5b, 716.3b).
    pub(super) fn w4b5_spell_cost(&self, item: &StackItem) -> ManaCost {
        let d = self.def_of(item.source);
        match &d.omen {
            Some(o) if item.mode == Some(OMEN_MODE) && !d.subsystems.split_card => o.cost,
            _ if d.zones.room => d.subsystems.left_cost.unwrap_or(d.cost),
            _ => self.cast_mana_cost(item),
        }
    }

    /// Evolve (CR 702.100a): `c` is bigger than the evolving `src`: greater power and/or toughness.
    /// `gone`: `c` left the battlefield, so as it last was there (CR 608.2h).
    fn w4b5_bigger(&self, c: ObjId, src: ObjId, gone: bool) -> bool {
        let (p, t) = if gone {
            (self.obj(c).last_power, self.obj(c).last_toughness)
        } else {
            (self.power(c), self.toughness(c))
        };
        p > self.power(src) || t > self.toughness(src)
    }

    /// `item` is an evolve trigger. Its creature isn't a target: it resolves without it (CR 608.2h).
    pub(super) fn w4b5_evolves(&self, item: &StackItem) -> bool {
        matches!(item.kind, StackKind::Trigger(_))
            && self
                .ability_of(item)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Evolve(_)))
    }

    /// Creature `c` just entered: an evolve ability it isn't big enough for doesn't trigger (CR
    /// 603.4). The triggers just fired are those from `before`.
    pub(super) fn w4b5_evolve_triggers(&mut self, before: usize, c: ObjId) {
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            if self.w4b5_evolves(t) && !self.w4b5_bigger(c, t.source, false) {
                self.triggered.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Evolve resolves: the creature is compared again (CR 603.4, 702.100a).
    pub(super) fn w4b5_evolve(&mut self, item: &StackItem, slot: u8) {
        let src = item.source;
        if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
            return;
        }
        let Some(&Chosen::Object(c, zcc)) = item.targets.get(slot as usize) else {
            return;
        };
        let gone = self.obj(c).zone != Zone::Battlefield || self.obj(c).zcc != zcc;
        if self.w4b5_bigger(c, src, gone) {
            let had = self.obj(src).counters;
            self.add_counters(src, 1);
            if self.w4cacttrig.on && self.obj(src).counters > had {
                self.w4cacttrig_evolved(src); // game/w4c_acttrig.rs
            }
        }
    }

    /// `p` exerts `c`: it won't untap during `p`'s next untap step (CR 701.43a).
    pub(super) fn w4b5_exert(&mut self, c: ObjId, p: PlayerId) {
        let (turn, zcc) = (self.turn, self.obj(c).zcc);
        let known = self.w4b5.exerted.iter().any(|e| (e.id, e.zcc) == (c, zcc));
        let other = self.obj(c).skip_untap && !known;
        let o = self.obj_mut(c);
        o.exerted_turn = Some(turn);
        o.skip_untap = true;
        let e = Exerted {
            id: c,
            zcc,
            player: p,
            other,
        };
        self.w4b5
            .exerted
            .retain(|e| (e.id, e.zcc, e.player) != (c, zcc, p));
        self.w4b5.exerted.push(e);
    }

    /// `a`'s untap step begins: what another player exerted untaps now (CR 701.43a: "your next untap
    /// step"). `skipped`: this untap step is skipped, so it isn't the next one.
    pub(super) fn w4b5_untap_begins(&mut self, a: PlayerId, skipped: bool) {
        let all = std::mem::take(&mut self.w4b5.exerted);
        for e in all {
            let o = self.obj(e.id);
            if o.zone != Zone::Battlefield || o.zcc != e.zcc {
                continue; // a new object (CR 400.7)
            }
            let due = e.player == a && !skipped;
            if (!due || o.controller != a) && !e.other {
                self.obj_mut(e.id).skip_untap = false;
            }
            if !due {
                self.w4b5.exerted.push(e);
            }
        }
    }

    /// `a`'s untap step is done: the permanents still exerted are marked again.
    pub(super) fn w4b5_untap_done(&mut self, a: PlayerId) {
        for i in 0..self.w4b5.exerted.len() {
            let e = self.w4b5.exerted[i];
            if self.obj(e.id).controller == a {
                self.w4b5.exerted[i].other = false; // that effect's untap step was this one
            }
            self.obj_mut(e.id).skip_untap = true;
        }
    }

    /// The ability "When you do" of a creature that may be exerted as it attacks (Combat Celebrant):
    /// a trigger only the exerting fires.
    fn w4b5_exert_trigger(&self, c: ObjId) -> Option<usize> {
        self.def_of(c)
            .triggers
            .iter()
            .position(|t| t.when == When::Never && t.ability.effects.contains(&Effect::ExertSelfUntapOthers))
    }

    /// The next attacker whose exerting is still to be asked: "If this creature hasn't been exerted
    /// this turn, you may exert it as it attacks", an optional cost to attack (CR 508.1g, 701.43d).
    pub(super) fn w4b5_exert_next(&self) -> Option<ObjId> {
        let combat = self.combat.as_ref()?;
        combat.attackers.iter().copied().find(|&c| {
            !self.w4b5.exert_asked.contains(&c)
                && self.w4b5_exert_trigger(c).is_some()
                && self.obj(c).zone == Zone::Battlefield
                && self.obj(c).exerted_turn != Some(self.turn)
                && !self.lost_abilities(c)
        })
    }

    /// The attackers are chosen: asks about exerting the next one.
    pub(super) fn w4b5_ask_exert(&mut self, p: PlayerId) {
        if let Some(c) = self.w4b5_exert_next() {
            self.ask(
                p,
                Decision::LpPbAsk {
                    source: c,
                    player: p,
                    why: LpPbWhy::W4cB5Exert,
                },
            );
        }
    }

    /// The answer; then the declaration goes on (the next question, or the attack triggers).
    pub(super) fn w4b5_exert_answered(&mut self, p: PlayerId, c: ObjId, a: Action) {
        self.w4b5.exert_asked.push(c);
        if a == Action::Yes {
            self.w4b5_exert(c, p);
            if let Some(n) = self.w4b5_exert_trigger(c) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(c, p)
                });
            }
        }
        self.pending = Pending::DeclareAttackers(p);
        if self.w4b5_exert_next().is_some() {
            return self.w4b5_ask_exert(p);
        }
        let mut events = std::mem::take(&mut self.events);
        events.extend(self.apply(Action::FinishAttacks).expect("the attack was legal"));
        self.events = events;
        self.w4b5.exert_asked.clear();
    }

    /// `p` can't search a library now: an opponent's Stranglehold, or a Leonin Arbiter `p` hasn't paid.
    fn w4b5_cant_search(&self, p: PlayerId) -> bool {
        let turn = self.turn;
        let paid = self.lppd.arbiter_paid.contains(&(p, turn));
        self.battlefield.iter().any(|&x| {
            let d = self.def_of(x);
            let stops = (d.gr_pc.opponents_cant_search && self.obj(x).controller != p)
                || (d.lp_pd.leonin_arbiter && !paid);
            stops && !self.lost_abilities(x) && !self.phased_out_now(x)
        })
    }

    /// `p` searches their library: "whenever an opponent searches their library".
    fn w4b5_searches(&mut self, p: PlayerId) {
        self.fire_opponents_of(p, When::OpponentSearchesLibrary, None);
        if self.w4cacttrig.on {
            self.w4cacttrig_searched(p); // River Song (game/w4c_acttrig.rs)
        }
    }

    fn w4b5_same_search(&self, p: PlayerId) -> bool {
        let key = self.lppd_search_key(p);
        self.w4b5.search.is_some_and(|s| s.player == p && s.key == key)
    }

    /// "You may" was answered yes: if what follows is a search, it was a "may search".
    pub(super) fn w4b5_said_yes(&mut self) {
        let Some(r) = self.resolving.as_ref() else {
            return;
        };
        let once = |e: &&Effect| matches!(e, Effect::OnlyOnceEachTurn);
        let skipped = r.remaining.iter().take_while(once).count();
        self.w4b5.may_yes = r.remaining.len().checked_sub(skipped + 1);
    }

    /// The search being asked follows a "you may" just answered yes.
    fn w4b5_may_was_asked(&self) -> bool {
        let left = self.resolving.as_ref().map(|r| r.remaining.len());
        left.is_some() && self.w4b5.may_yes == left
    }

    /// `ask`: `d` is asked of `p` now. A new search of their own library happens, unless they can't.
    pub(super) fn w4b5_search_asked(&mut self, p: PlayerId, d: &Decision) {
        if self.lppd_searched_library(p, d) != Some(p) || self.w4b5_same_search(p) {
            return;
        }
        let key = self.lppd_search_key(p);
        let locked = self.lppd.arbiter_refused == Some(key);
        let may = self.w4b5_may_search(p);
        self.w4b5.search = Some(LibrarySearch {
            player: p,
            key,
            skip_shuffle: locked && (may || self.w4b5_may_was_asked() || self.w4b5.library_too),
            may: may && !locked,
        });
        self.w4b5.library_too = false;
        if !locked && !may {
            self.w4b5_searches(p);
        }
    }

    /// `p`'s search is over, or there was nothing to ask in it: it counts all the same.
    pub(super) fn w4b5_search_finished(&mut self, p: PlayerId) {
        if self.w4b5_same_search(p) {
            return;
        }
        if !self.w4b5_cant_search(p) {
            self.w4b5_searches(p);
        } else if self.w4b5.library_too {
            self.w4b5.search = Some(LibrarySearch {
                player: p,
                key: self.lppd_search_key(p),
                skip_shuffle: true,
                may: false,
            });
        }
    }

    /// `p`'s library is about to be shuffled, which ends a search. True: that "then shuffle" went
    /// with a search that never happened.
    pub(super) fn w4b5_no_shuffle(&mut self, p: PlayerId) -> bool {
        if !self.w4b5_same_search(p) {
            return false;
        }
        let s = self.w4b5.search.take().expect("a search");
        if self.lppd.arbiter_refused == Some(s.key) {
            self.lppd.arbiter_refused = None; // the next search is a new one
        }
        s.skip_shuffle
    }

    /// "Search your library and/or graveyard for a [card] ... If you search your library this way,
    /// shuffle.": `p` says whether the library is searched too, unless they can't search it.
    pub(super) fn w4b5_ask_zones(&mut self, p: PlayerId, source: ObjId, pick: Pick, to: LookTo) {
        self.w4b5.zones = Some((pick, to));
        let locked = self.opponents(p).any(|q| {
            self.permanents(q)
                .any(|x| self.def_of(x).gr_pc.opponents_cant_search && !self.lost_abilities(x))
        });
        if locked {
            return self.w4b5_zones_chosen(p, false); // Stranglehold: only the graveyard is left
        }
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::SearchLibraryToo,
            },
        );
    }

    /// The zones are chosen: `p` picks among the cards there.
    pub(super) fn w4b5_zones_chosen(&mut self, p: PlayerId, library: bool) {
        let Some((pick, to)) = self.w4b5.zones.take() else {
            return;
        };
        let deep: &[ObjId] = if library { &self.players[p].library } else { &[] };
        let cards: Vec<ObjId> = deep
            .iter()
            .chain(&self.players[p].graveyard)
            .copied()
            .filter(|&c| self.picks(c, pick))
            .collect();
        if library {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneLpPb(crate::effect::LpPbEffect::ShuffleYourLibrary));
            }
            self.w4b5_library_too(p, cards.is_empty());
        }
        if !cards.is_empty() {
            let d = Decision::LookPick {
                cards,
                pick,
                to,
                rest: None,
            };
            self.ask(p, d);
        }
    }

    /// The library is searched too: the pick asked next is a search (`none`: nothing to pick).
    pub(super) fn w4b5_library_too(&mut self, p: PlayerId, none: bool) {
        self.lppd.search_ctx = Some(self.lppd_search_key(p));
        self.w4b5.library_too = true;
        if none {
            self.w4b5_search_finished(p);
            self.w4b5.library_too = false;
        }
    }

    /// The resolving card's search is one `p` may decline in the same question ([`MAY_SEARCH`]).
    pub(super) fn w4b5_may_search(&self, p: PlayerId) -> bool {
        let Some(item) = self.resolving.as_ref().map(|r| &r.item) else {
            return false;
        };
        let name = self.def_of(item.source).name.as_str();
        let listed = |n: &&str| *n == name || n.split(" // ").next() == Some(name);
        MAY_SEARCH.iter().any(listed) && !(name == "Demolition Field" && p == item.controller)
    }

    /// The answers to a "may search" also hold `Yes`: search, and find nothing.
    pub(super) fn w4b5_search_legal(&self, v: &mut Vec<Action>) {
        let (Pending::Decide(p), Some(d)) = (self.pending, self.decision.as_ref()) else {
            return;
        };
        if self.w4b5.search.is_some_and(|s| s.may)
            && self.w4b5_same_search(p)
            && self.lppd_searched_library(p, d) == Some(p)
            && !v.contains(&Action::Yes)
        {
            v.push(Action::Yes);
        }
    }

    /// `p` answers a "may search" with `a`: whether they search is settled. The answer the search
    /// itself gets.
    pub(super) fn w4b5_search_answer(&mut self, p: PlayerId, a: Action) -> Action {
        let search = self.decision.as_ref().map(|d| self.lppd_searched_library(p, d));
        if search != Some(Some(p)) || !self.w4b5_same_search(p) {
            return a;
        }
        let Some(s) = self.w4b5.search.as_mut().filter(|s| s.may) else {
            return a;
        };
        match a {
            Action::No => {
                s.may = false;
                s.skip_shuffle = true;
                a
            }
            Action::Yes | Action::Pick(_) => {
                s.may = false;
                self.w4b5_searches(p);
                if a == Action::Yes {
                    Action::No // it finds nothing
                } else {
                    a
                }
            }
            _ => a, // a card cast while searching (Panglacial Wurm)
        }
    }

    /// A spell or ability starts to resolve: no search is going on. A search key only holds the source,
    /// the turn and the stack's depth, so the same card resolving twice in a turn (Finale of Devastation
    /// cast twice) would otherwise take over what its last search left behind.
    pub(super) fn w4b5_resolution_begins(&mut self) {
        self.w4b5.search = None;
        self.w4b5.may_yes = None;
        self.w4b5.zones = None;
        self.w4b5.library_too = false;
        self.lppd.search_ctx = None;
        self.lppd.arbiter_refused = None;
    }
}
