//! Cards push 4, core lane small2: small pieces that finish one or two cards each. Scripts in
//! bolt-cards/src/scripts/w4_c_small2.rs, tests in bolt-cards/tests/w4_c_small2.rs.
//!
//! Every hook in the rest of the engine sits behind [`W4cSmall2State::on`] (or a definition's own
//! field), set only when a card using this lane is added to the game, so any other game runs exactly
//! as before. Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cSmall2Pick`.
//!
//! # Rules
//! - Energy "paid or lost" (CR 107.14, 122.1) counts what really left a player this turn.
//! - "Creatures with ... can't block this turn" changes no characteristic, so it's checked as blocks
//!   are declared, creatures that entered later included (CR 611.2c).
//! - "Becomes attached" (CR 701.3) is seen by comparing what each Aura is attached to with what it was
//!   attached to when last looked, after each effect and before each check of state-based actions. A
//!   change of controller or phasing isn't an attachment.
//! - Permanents that one effect puts onto the battlefield enter together, whatever the order the engine
//!   moves them in, so a static of one of them doesn't change how the others enter (CR 614.12).
//! - An Aura that has left is asked for the creature it enchanted as it left (CR 608.2h).

use super::*;

/// Which objects a target must be, past what the rest of the [`Filter`] says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cSmall2Targets {
    #[default]
    Any,
    /// Basic land cards or permanents.
    BasicLand,
    /// With `graveyard`: discarded this turn, or put there from a library this turn.
    DiscardedOrFromLibraryThisTurn,
    /// What the filter says of spells and permanents, or any card in a graveyard.
    OrAnyGraveyardCard,
}

/// This lane's fields on a definition (`LpPbExt::w4c_small2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cSmall2Ext {
    /// The card needs the lane's records from the start of the game.
    pub on: bool,
    /// "If you would get one or more {E}, you get that many plus one {E} instead."
    pub energy_plus_one: bool,
    /// "Can't be blocked by creatures with toughness N or greater."
    pub no_blockers_with_toughness_at_least: Option<i32>,
    /// "Each other colorless creature you control has bloodthirst N."
    pub others_colorless_bloodthirst: u8,
}

/// This lane's fields on an activated ability (`Activated::w4c_small2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cSmall2Activation {
    /// "Activate only if you've paid or lost N or more {E} this turn."
    pub min_energy_spent: u32,
    /// One mode of a "choose one that hasn't been chosen" ability: once for each object.
    pub unchosen_mode: bool,
}

/// This lane's triggers (`When::W4cSmall2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmall2When {
    /// "Whenever one or more other creatures you control enter, if one or more of them entered from a
    /// graveyard or was cast from a graveyard".
    OtherCreaturesEnterOneFromGraveyard,
    /// "Whenever an Aura you control becomes attached to a creature you control".
    YourAuraAttachedToYourCreature,
}

/// This lane's effects (`Effect::LaneW4cSmall2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmall2Effect {
    /// "The owner of [slot] puts it on their choice of the top or bottom of their library": a spell,
    /// a permanent or a graveyard card.
    OwnerPutsOnTopOrBottom(u8),
    /// "This creature gains your choice of [these] until end of turn."
    GainsOneOf(&'static [Keywords]),
    /// "You may put a +1/+1 counter on a creature" (not targeted).
    MayPutCounterOnCreature,
    /// "Choose odd or even. Return each creature with power of that quality to its owner's hand."
    BounceByPower,
    /// "Choose odd or even. Creatures with mana value of that quality can't block this turn."
    CantBlockByManaValue,
    /// "Target player [slot] loses all rad counters."
    LosesAllRad(u8),
    /// "Sacrifice any number of creatures each with base power or toughness 1 or less. Create that many
    /// [def] tokens."
    SacrificeSmallForTokens(usize),
    /// "You may sacrifice a permanent that shares a card type with [the card in slot]. If you do, return
    /// it to the battlefield and it gains 'If this permanent would leave the battlefield, exile it
    /// instead of putting it anywhere else.'"
    MaySacrificeToReturn(u8),
    /// "Enchanted creature fights [slot]", the source an Aura.
    EnchantedFights(u8),
}

/// What `LpPbWhy::W4cSmall2Pick` asks now, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSmall2Ask {
    /// `Yes`: `source` goes on top of its owner's library; `No`: on the bottom.
    TopOrBottom,
    /// `Mode(i)`: the i-th keyword the card lists.
    WhichKeyword,
    /// `Pick` the creature that gets a +1/+1 counter; `No`: none does.
    CounterOnCreature,
    /// `Mode(0)`: odd power; `Mode(1)`: even power goes back to hand.
    BounceOddOrEven,
    /// `Mode(0)`: creatures with odd mana value can't block; `Mode(1)`: those with even.
    CantBlockOddOrEven,
    /// `Pick` the next creature to sacrifice; `No`: no more.
    SacrificeSmall,
    /// `Pick` the permanent to sacrifice; `No`: don't.
    SacrificeToReturn,
}

/// The choice in progress.
#[derive(Clone, Debug)]
pub struct W4cSmall2Pick {
    pub ask: W4cSmall2Ask,
    pub options: Vec<ObjId>,
    pub chosen: Vec<ObjId>,
    pub keywords: &'static [Keywords],
    /// The token definition, for `SacrificeSmall`.
    pub def: usize,
    /// The card to return, for `SacrificeToReturn`.
    pub card: Option<ObjId>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cSmall2State {
    /// A card using this lane was added to the game.
    pub on: bool,
    /// One that watches Auras being attached was.
    pub watch_auras: bool,
    pub pick: Option<W4cSmall2Pick>,
    /// (turn, how many {E} each player has paid or lost that turn).
    pub energy_spent: [(u32, u32); MAX_SEATS],
    /// Cards as they were discarded, or put into a graveyard from a library: (card, its zone-change
    /// count in the graveyard, turn).
    pub discarded_or_milled: Vec<(ObjId, u32, u32)>,
    /// `W4cSmall2Activation::unchosen_mode` abilities used: (object, zone-change count, ability).
    pub chosen_modes: Vec<(ObjId, u32, usize)>,
    /// "Creatures with [odd: true] mana value can't block this turn": (turn, odd).
    pub cant_block: Vec<(u32, bool)>,
    /// What each Aura was attached to when last looked: (Aura, its count, host, its count).
    pub attached: Vec<(ObjId, u32, ObjId, u32)>,
    /// What each attached permanent was attached to as it left the battlefield, kept while anything is on
    /// the stack: (permanent, its zone-change count there, host, its count).
    pub left_attached: Vec<(ObjId, u32, ObjId, u32)>,
    /// Permanents that give others bloodthirst and entered since the last effect, resolution or check
    /// of state-based actions began: what enters now enters together with them (CR 614.12).
    pub entering_now: Vec<(ObjId, u32)>,
    /// Permanents that are exiled if they would leave: (permanent, its zone-change count).
    pub exile_if_leaves: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn w4s2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w4s2.on |= f.lp_pb.w4c_small2 != W4cSmall2Ext::default()
                || f.triggers.iter().any(|t| matches!(t.when, When::W4cSmall2(_)))
                || f.activated
                    .iter()
                    .any(|a| a.w4c_small2 != W4cSmall2Activation::default());
            self.w4s2.watch_auras |= f
                .triggers
                .iter()
                .any(|t| t.when == When::W4cSmall2(W4cSmall2When::YourAuraAttachedToYourCreature));
        }
    }

    // ---- energy ----

    fn w4s2_energy_plus(&self, q: PlayerId) -> i32 {
        self.permanents(q)
            .filter(|&x| self.def_of(x).lp_pb.w4c_small2.energy_plus_one && !self.lost_abilities(x))
            .count() as i32
    }

    /// How many more {E} `q` gets as they would get `n` (Izzet Generatorium).
    pub(super) fn w4s2_more_energy(&self, q: PlayerId, n: i32) -> i32 {
        if self.w4s2.on && n > 0 {
            self.w4s2_energy_plus(q)
        } else {
            0
        }
    }

    /// The same for `n` {E} counters `putter` puts on `q`, before Vorinclex's scaling of them.
    pub(super) fn w4s2_more_scaled_energy(&self, putter: PlayerId, q: PlayerId, n: i32) -> i32 {
        let more = self.w4s2_more_energy(q, n);
        if more == 0 {
            return 0;
        }
        self.vorinclex_scale(putter, n + more) - self.vorinclex_scale(putter, n)
    }

    /// `q` is paying or losing `n` {E}.
    pub(super) fn w4s2_energy_gone(&mut self, q: PlayerId, n: u32) {
        if !self.w4s2.on {
            return;
        }
        let turn = self.turn;
        let (t, before) = self.w4s2.energy_spent[q];
        self.w4s2.energy_spent[q] = (turn, if t == turn { before } else { 0 } + n);
    }

    /// How many {E} `q` has paid or lost this turn.
    pub fn w4s2_energy_spent(&self, q: PlayerId) -> u32 {
        let (t, n) = self.w4s2.energy_spent[q];
        if t == self.turn {
            n
        } else {
            0
        }
    }

    // ---- activation ----

    /// Whether this lane's limits on ability `n` of `id` let `p` activate it now.
    pub(super) fn w4s2_may_activate(&self, p: PlayerId, id: ObjId, n: usize, a: W4cSmall2Activation) -> bool {
        let zcc = self.obj(id).zcc;
        self.w4s2_energy_spent(p) >= a.min_energy_spent
            && !(a.unchosen_mode && self.w4s2.chosen_modes.contains(&(id, zcc, n)))
    }

    /// Ability `n` of `id`, a mode that can be chosen once, is being activated.
    pub(super) fn w4s2_mode_chosen(&mut self, id: ObjId, n: usize) {
        let zcc = self.obj(id).zcc;
        self.w4s2.chosen_modes.retain(|e| e.0 != id || e.1 == zcc);
        self.w4s2.chosen_modes.push((id, zcc, n));
    }

    // ---- targets ----

    /// `W4cSmall2Targets` of `f`, called only for a value other than `Any`.
    pub(super) fn w4s2_target_ok(&self, f: &Filter, id: ObjId) -> bool {
        let o = self.obj(id);
        match f.w4c_small2 {
            W4cSmall2Targets::BasicLand => {
                let t = self.types_of(id);
                t.basic && t.land
            }
            W4cSmall2Targets::DiscardedOrFromLibraryThisTurn => {
                o.zone == Zone::Graveyard && self.w4s2.discarded_or_milled.contains(&(id, o.zcc, self.turn))
            }
            W4cSmall2Targets::Any | W4cSmall2Targets::OrAnyGraveyardCard => true,
        }
    }

    /// `target_ok` for `W4cSmall2Targets::OrAnyGraveyardCard`: a graveyard card is one whatever it is,
    /// and anything else is checked as the filter without its graveyard half.
    pub(super) fn w4s2_or_card_ok(&self, f: &Filter, controller: PlayerId, id: ObjId) -> bool {
        let f = if self.obj(id).zone == Zone::Graveyard {
            Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                graveyard: Some(false),
                controller: f.controller,
                ..Filter::ANY
            }
        } else {
            Filter {
                graveyard: None,
                w4c_small2: W4cSmall2Targets::Any,
                ..*f
            }
        };
        self.target_ok(&f, controller, Target::Object(id))
    }

    /// Card `id` was just discarded, or put into a graveyard from a library, as the object with count
    /// `zcc`.
    pub(super) fn w4s2_discarded_or_milled(&mut self, id: ObjId, zcc: u32) {
        let turn = self.turn;
        self.w4s2.discarded_or_milled.retain(|e| e.2 == turn && e.0 != id);
        self.w4s2.discarded_or_milled.push((id, zcc, turn));
    }

    // ---- combat ----

    /// Whether this lane keeps `blocker` from blocking `attacker`.
    pub(super) fn w4s2_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let ext = &self.def_of(attacker).lp_pb.w4c_small2;
        let too_tough = ext
            .no_blockers_with_toughness_at_least
            .is_some_and(|n| self.toughness(blocker) >= n)
            && !self.lost_abilities(attacker);
        let odd = !self.def_of(blocker).cost.mana_value().is_multiple_of(2);
        too_tough || self.w4s2.cant_block.contains(&(self.turn, odd))
    }

    // ---- entering ----

    /// Twins of Discord: `id` enters under the control of a player whose permanents give its kind
    /// bloodthirst (CR 702.54a), each instance on its own (CR 702.54c). A permanent entering together
    /// with `id` gives it none, whichever is moved first (CR 614.12).
    pub(super) fn w4s2_entered(&mut self, id: ObjId) {
        if self.def_of(id).lp_pb.w4c_small2.others_colorless_bloodthirst > 0 {
            let zcc = self.obj(id).zcc;
            self.w4s2.entering_now.push((id, zcc));
        }
        if self.obj(id).zone != Zone::Battlefield
            || !self.types_of(id).creature
            || self.lost_abilities(id)
            || self.colors_of(id).iter().any(|&c| c)
        {
            return;
        }
        let p = self.obj(id).controller;
        let hurt = self.opponents(p).any(|q| {
            let (t, total) = self.damage_to_player_turn[q];
            t == self.turn && total > 0
        });
        if !hurt {
            return;
        }
        let instances: Vec<u8> = self
            .permanents(p)
            .filter(|&x| x != id && !self.lost_abilities(x))
            .filter(|&x| !self.w4s2.entering_now.contains(&(x, self.obj(x).zcc)))
            .map(|x| self.def_of(x).lp_pb.w4c_small2.others_colorless_bloodthirst)
            .filter(|&n| n > 0)
            .collect();
        for n in instances {
            self.add_counters(id, i32::from(n));
        }
    }

    /// Creature `c` entered from a graveyard or was cast from one: `d`'s own trigger of this lane gets
    /// it in its batch (with `d` `None`, those of each other permanent of its controller).
    pub(super) fn w4s2_graveyard_creature(&mut self, c: ObjId, d: Option<ObjId>) {
        const WHEN: When = When::W4cSmall2(W4cSmall2When::OtherCreaturesEnterOneFromGraveyard);
        let (p, zcc) = (self.obj(c).controller, self.obj(c).zcc);
        let of: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| x != c && d.is_none_or(|d| d == x) && !self.lost_abilities(x))
            .collect();
        for id in of {
            let hits: Vec<usize> = (0..self.def_of(id).triggers.len())
                .filter(|&n| self.def_of(id).triggers[n].when == WHEN)
                .collect();
            for n in hits {
                self.enter_batch(id, n, p, (c, zcc), false);
            }
        }
    }

    /// `cards` entered in one simultaneous move, one at a time: each also sees those moved before it.
    pub(super) fn w4s2_entered_together(&mut self, cards: &[ObjId]) {
        for (i, &d) in cards.iter().enumerate() {
            for &x in &cards[..i] {
                let from_graveyard = self.obj(x).zone == Zone::Battlefield
                    && self.obj(x).graveyard_origin
                    && self.types_of(x).creature;
                if from_graveyard && self.obj(d).zone == Zone::Battlefield {
                    self.w4s2_graveyard_creature(x, Some(d));
                }
            }
        }
    }

    // ---- attachments and leaving ----

    /// Permanent `id` is about to leave the battlefield.
    pub(super) fn w4s2_leaving(&mut self, id: ObjId) {
        if self.items.is_empty() && self.triggered.is_empty() && self.resolving.is_none() {
            self.w4s2.left_attached.clear(); // no ability is left to ask
        }
        let o = self.obj(id);
        if let Some((host, zcc)) = o.attached_to {
            let left = (id, o.zcc, host, zcc);
            self.w4s2.left_attached.push(left);
        }
    }

    /// Whether `id` has "If this permanent would leave the battlefield, exile it instead of putting it
    /// anywhere else."
    pub(super) fn w4s2_exiled_if_leaves(&self, id: ObjId) -> bool {
        self.w4s2.exile_if_leaves.contains(&(id, self.obj(id).zcc)) && !self.lost_abilities(id)
    }

    /// Fires "whenever an Aura you control becomes attached" for what changed since the last look.
    pub(super) fn w4s2_look_at_auras(&mut self) {
        let mut known = std::mem::take(&mut self.w4s2.attached);
        // Kept while still attached, phased out or not.
        known.retain(|&(a, z, h, hz)| self.obj(a).zcc == z && self.obj(a).attached_to == Some((h, hz)));
        let new: Vec<(ObjId, u32, ObjId, u32)> = self
            .battlefield
            .iter()
            .filter_map(|&a| {
                let o = self.obj(a);
                let d = self.def_of(a);
                let (h, hz) = o.attached_to?;
                let aura = d.aura || d.reanimating_aura || o.bestowed;
                (aura && self.obj(h).zcc == hz).then_some((a, o.zcc, h, hz))
            })
            .filter(|e| !known.contains(e))
            .collect();
        for &(a, _, h, _) in &new {
            let p = self.obj(a).controller;
            if self.obj(h).zone != Zone::Battlefield
                || self.obj(h).controller != p
                || !self.types_of(h).creature
            {
                continue;
            }
            self.fire(
                p,
                When::W4cSmall2(W4cSmall2When::YourAuraAttachedToYourCreature),
                None,
            );
        }
        known.extend(new);
        self.w4s2.attached = known;
    }

    // ---- choices ----

    fn w4s2_ask(&mut self, source: ObjId, player: PlayerId, pick: W4cSmall2Pick) {
        let ask = pick.ask;
        self.w4s2.pick = Some(pick);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cSmall2Pick(ask),
            },
        );
    }

    /// `LpPbWhy::W4cSmall2Pick`'s answers.
    pub(super) fn w4s2_legal(&self, player: PlayerId) -> Vec<Action> {
        let Some(k) = self.w4s2.pick.as_ref() else {
            return vec![Action::No];
        };
        match k.ask {
            W4cSmall2Ask::TopOrBottom => vec![Action::Yes, Action::No],
            W4cSmall2Ask::WhichKeyword => (0..k.keywords.len()).map(|i| Action::Mode(i as u8)).collect(),
            W4cSmall2Ask::BounceOddOrEven | W4cSmall2Ask::CantBlockOddOrEven => {
                vec![Action::Mode(0), Action::Mode(1)]
            }
            W4cSmall2Ask::CounterOnCreature
            | W4cSmall2Ask::SacrificeSmall
            | W4cSmall2Ask::SacrificeToReturn => k
                .options
                .iter()
                .filter(|x| !k.chosen.contains(x))
                // A player may have left the game since it was asked (CR 800.4a).
                .filter(|&&x| {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield
                        && (k.ask == W4cSmall2Ask::CounterOnCreature || o.controller == player)
                })
                .map(|&x| Action::Pick(x))
                .chain(std::iter::once(Action::No))
                .collect(),
        }
    }

    pub(super) fn w4s2_decide(&mut self, source: ObjId, player: PlayerId, a: Action) {
        let Some(mut k) = self.w4s2.pick.take() else {
            return;
        };
        match (k.ask, a) {
            (W4cSmall2Ask::TopOrBottom, a) => self.w4s2_to_library(source, a == Action::Yes),
            (W4cSmall2Ask::WhichKeyword, Action::Mode(i)) => {
                if let Some(&keywords) = k.keywords.get(i as usize) {
                    let zcc = self.obj(source).zcc;
                    self.until_eot.push(Modifier {
                        obj: source,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords,
                        dies: None,
                    });
                }
            }
            (W4cSmall2Ask::CounterOnCreature, Action::Pick(c)) => self.add_counters(c, 1),
            (W4cSmall2Ask::BounceOddOrEven, Action::Mode(m)) => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && self.power(c).rem_euclid(2) != i32::from(m))
                    .collect();
                for c in all {
                    self.move_to(c, Zone::Hand);
                }
            }
            (W4cSmall2Ask::CantBlockOddOrEven, Action::Mode(m)) => {
                let turn = self.turn;
                self.w4s2.cant_block.retain(|e| e.0 == turn);
                self.w4s2.cant_block.push((turn, m == 0));
            }
            (W4cSmall2Ask::SacrificeSmall, Action::Pick(c)) => {
                k.chosen.push(c);
                if k.chosen.len() < k.options.len() {
                    self.w4s2_ask(source, player, k);
                } else {
                    self.w4s2_sacrifice_small(player, k);
                }
            }
            (W4cSmall2Ask::SacrificeSmall, _) => self.w4s2_sacrifice_small(player, k),
            (W4cSmall2Ask::SacrificeToReturn, Action::Pick(x)) => {
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, player);
                if let Some(c) = k.card {
                    self.w4s2_return(player, c);
                }
            }
            _ => {}
        }
    }

    /// `id` goes to its owner's library, a spell off the stack.
    fn w4s2_to_library(&mut self, id: ObjId, top: bool) {
        let spell = self
            .items
            .iter()
            .position(|i| i.kind == StackKind::Spell && i.source == id);
        if let Some(pos) = spell {
            let it = self.items.remove(pos);
            let aftermath = it.mode == Some(OMEN_MODE) && self.def_of(id).aftermath;
            if it.flashback || aftermath || self.w4s2_exiled_leaving_stack(id) {
                // "Instead of putting it anywhere else" (CR 702.34a, 702.127a).
                self.move_to(id, Zone::Exile);
                return;
            }
        }
        let owner = self.obj(id).owner;
        self.move_to(id, Zone::Library);
        let lib = &mut self.players[owner].library;
        if !top {
            if let Some(pos) = lib.iter().position(|&x| x == id) {
                let c = lib.remove(pos);
                lib.insert(0, c); // index 0 is the bottom
            }
        }
    }

    fn w4s2_sacrifice_small(&mut self, p: PlayerId, k: W4cSmall2Pick) {
        let n = k.chosen.len().min(255) as u8;
        for &c in &k.chosen {
            self.move_to(c, Zone::Graveyard);
        }
        for c in k.chosen {
            self.sacrificed(c, p);
        }
        if n > 0 {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.push_front(Effect::CreateToken {
                    who: Who::You,
                    def: k.def,
                    n,
                });
            }
        }
    }

    /// Spirit-Sister's Call: card `c` returns from its owner `p`'s graveyard, exiled if it would leave.
    fn w4s2_return(&mut self, p: PlayerId, c: ObjId) {
        if self.obj(c).zone != Zone::Graveyard {
            return;
        }
        let next = self.obj(c).zcc + 1;
        self.w4s2.exile_if_leaves.retain(|e| e.0 != c);
        if self.def_of(c).aura {
            // CR 303.4f: the Aura's controller chooses what it enchants; with nothing it stays.
            if !self.lpt_aura_hosts(c, false).is_empty() {
                self.w4s2.exile_if_leaves.push((c, next));
                self.lpt_graveyard_permanents_enter(vec![c], Vec::new(), Vec::new(), false);
            }
            return;
        }
        self.w4s2.exile_if_leaves.push((c, next));
        self.move_to_under(c, p);
        if self.obj(c).zone != Zone::Battlefield {
            self.w4s2.exile_if_leaves.retain(|e| e.0 != c);
        }
    }

    /// Whether two objects share a card type (CR 205.2a), kindred included.
    fn w4s2_shares_card_type(&self, a: ObjId, b: ObjId) -> bool {
        let (s, t) = (self.types_of(a), self.types_of(b));
        (s.land && t.land)
            || (s.creature && t.creature)
            || (s.artifact && t.artifact)
            || (s.enchantment && t.enchantment)
            || (s.planeswalker && t.planeswalker)
            || (s.battle && t.battle)
            || (self.def_of(a).lp_pa.kindred && self.def_of(b).lp_pa.kindred)
    }

    // ---- effects ----

    pub(super) fn w4s2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSmall2Effect) {
        let (p, src) = (item.controller, item.source);
        let pick = |ask: W4cSmall2Ask, options: Vec<ObjId>| W4cSmall2Pick {
            ask,
            options,
            chosen: Vec::new(),
            keywords: &[],
            def: 0,
            card: None,
        };
        match e {
            W4cSmall2Effect::OwnerPutsOnTopOrBottom(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let owner = self.obj(id).owner;
                    self.w4s2_ask(id, owner, pick(W4cSmall2Ask::TopOrBottom, Vec::new()));
                }
            }
            W4cSmall2Effect::GainsOneOf(keywords) => {
                let same = item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
                if same && self.obj(src).zone == Zone::Battlefield {
                    let mut k = pick(W4cSmall2Ask::WhichKeyword, Vec::new());
                    k.keywords = keywords;
                    self.w4s2_ask(src, p, k);
                }
            }
            W4cSmall2Effect::MayPutCounterOnCreature => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .collect();
                if !all.is_empty() {
                    self.w4s2_ask(src, p, pick(W4cSmall2Ask::CounterOnCreature, all));
                }
            }
            W4cSmall2Effect::BounceByPower => {
                self.w4s2_ask(src, p, pick(W4cSmall2Ask::BounceOddOrEven, Vec::new()));
            }
            W4cSmall2Effect::CantBlockByManaValue => {
                self.w4s2_ask(src, p, pick(W4cSmall2Ask::CantBlockOddOrEven, Vec::new()));
            }
            W4cSmall2Effect::LosesAllRad(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    self.t8.rad[q].0 = 0;
                }
            }
            W4cSmall2Effect::SacrificeSmallForTokens(def) => {
                let small: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| {
                        let (power, toughness) = self.base_pt(c);
                        (power <= 1 || toughness <= 1) && !self.cant_be_sacrificed(c)
                    })
                    .collect();
                if !small.is_empty() {
                    let mut k = pick(W4cSmall2Ask::SacrificeSmall, small);
                    k.def = def;
                    self.w4s2_ask(src, p, k);
                }
            }
            W4cSmall2Effect::MaySacrificeToReturn(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let mine: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.w4s2_shares_card_type(x, c) && !self.cant_be_sacrificed(x))
                    .collect();
                if !mine.is_empty() {
                    let mut k = pick(W4cSmall2Ask::SacrificeToReturn, mine);
                    k.card = Some(c);
                    self.w4s2_ask(src, p, k);
                }
            }
            W4cSmall2Effect::EnchantedFights(slot) => {
                // The Aura this ability is about, not a new object the card has become (CR 400.7). It may
                // have left before the ability was even put on the stack, which then has the next count.
                let o = self.obj(src);
                let now = item.source_zcc.unwrap_or(o.zcc);
                let host = if o.zone == Zone::Battlefield && o.zcc == now {
                    o.attached_to
                } else {
                    let mut left = self.w4s2.left_attached.iter();
                    left.find(|e| e.0 == src && (e.1 == now || e.1 + 1 == now))
                        .map(|e| (e.2, e.3))
                };
                let (Some((host, zcc)), Some(them)) = (host, Game::slot_object(item, legal, slot)) else {
                    return;
                };
                // CR 701.12b: neither deals damage if either is gone or no longer a creature.
                let fights = |x: ObjId| self.obj(x).zone == Zone::Battlefield && self.types_of(x).creature;
                if self.obj(host).zcc == zcc && fights(host) && fights(them) {
                    let by_host = StackItem {
                        source: host,
                        ..item.clone()
                    };
                    self.run_effect(&by_host, legal, Effect::Fight(slot));
                }
            }
        }
    }
}
