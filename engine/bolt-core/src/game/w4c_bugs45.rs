//! Push 4 core, lane bugs45: a card's other half (Adventure, Omen, split, Room) and its modal back face, cast
//! with a permission for a graveyard: Yawgmoth's Will, Kess, Muldrotha, Karador, Serra Paragon, Rivaz, The
//! Tomb of Aclazotz.
//!
//! They keep their one action (`Action::CastFromGraveyardAs`). A card that could be cast as more than its
//! front then asks which, in a cast window over it (`Pending::FreeCast`), as lane E's ways do: the player
//! chooses before the spell is put onto the stack (CR 712.8b, 716.3a, 721.3a, 709.3a). What fits is
//! `FreeLimit`'s to say (game/w4c_freecast.rs), measured for the half or face being cast.
//!
//! And the top card of a library, where each static ability (Mystic Forge, Glarb ...) is asked about the half
//! or face being cast, and foretold cards, whose foretell cost pays for any of them (CR 702.143a).
//!
//! With Bolas's Citadel beside another ability that lets the same top card be cast, its owner chooses. Each way
//! of casting it is one action; if that way can be paid with mana and with life, they're asked
//! `Decision::MayPayLife` first: `Yes` is the Citadel's life, `No` the spell's own cost (CR 118.9, 601.2b).
//!
//! Not here: Underworld Breach's escape and Dawnhand Dissident, fronts only.
use super::w3c_e::{W3cECards, W3cEWay};
use super::*;

/// What the permission with this number (`Action::CastFromGraveyardAs`) lets be cast.
fn limit_of(tag: u8) -> Option<FreeLimit> {
    let any_mv = |what| Some(FreeLimit::new(u32::MAX, what));
    match tag {
        // Muldrotha: one permanent spell of each type (`Game::has_type`).
        0 => any_mv(W3cECards::Artifact),
        1 => any_mv(W3cECards::Creature),
        2 => any_mv(W3cECards::Enchantment),
        4 => any_mv(W3cECards::Planeswalker),
        KARADOR_CAST | TOMB_CAST => any_mv(W3cECards::Creature),
        YAWGMOTH_CAST => Some(FreeLimit::ANY),
        KESS_CAST => any_mv(W3cECards::InstantOrSorcery),
        RIVAZ_CAST => any_mv(W3cECards::CreatureOfSubtypes(&["Dragon"])),
        PARAGON_CAST => Some(FreeLimit::new(3, W3cECards::Permanent)),
        _ => None,
    }
}

const ALL_FACES: [FreeFace; 3] = [FreeFace::Front, FreeFace::Half, FreeFace::Back];

/// Lane bugs45's own state.
#[derive(Clone, Debug, Default)]
pub struct W4Bugs45State {
    /// A card in the game is Muldrotha or Karador.
    grave: bool,
    /// A card in the game lets the top card of a library be played.
    top: bool,
    /// A card in the game is a modal card with a land back and another front.
    land_backs: bool,
    /// The top card of a library (with its zone-change count) being cast, and whether for life with Bolas's
    /// Citadel (`true`) or as with the other permission for it (`false`).
    life: Option<(ObjId, u32, bool)>,
    /// The cast that waits while its owner is asked which.
    asking: Option<Action>,
}

/// Whether a permanent with this card's abilities lets spells be cast from the top of a library.
fn casts_from_top(d: &CardDef) -> bool {
    d.citadel
        || d.top_spells_min_mana_value.is_some()
        || d.top_spells_subtype.is_some()
        || d.top_spells_creatures
        || d.lp_pb.g9_coven_top_creatures
        || d.lp_pb.g13_top_chosen_type
        || d.gr_pc.top_creatures_power_four_haste
        || d.zones.top_spells_artifact_or_colorless
        || d.zones.top_spells_flash_or_flying
}

impl Game {
    /// Turns on this lane's gates for a card in the game (`Game::note_def_gates`).
    pub(super) fn w4b45_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let grave = |d: &CardDef| d.graveyard_permanents || d.mana_ext.creature_from_graveyard_once_each_turn;
        let top = |d: &CardDef| {
            d.lands_from_top || d.zones.top_cards_if_cast_spell_at_level > 0 || casts_from_top(d)
        };
        let back = d.back.as_deref();
        let on = [
            grave(d) || back.is_some_and(grave),
            top(d) || back.is_some_and(top),
            d.modal_back && !d.types.land && back.is_some_and(|b| b.types.land),
        ];
        let st = &mut self.w4b45;
        st.grave |= on[0];
        st.top |= on[1];
        st.land_backs |= on[2];
    }

    /// The permissions for their graveyard `p` has now. Without the cards that give one this only looks at a
    /// few flags.
    fn w4b45_permissions(&self, p: PlayerId) -> Vec<u8> {
        let mut tags = Vec::new();
        if self.w4b45.grave && p == self.active {
            if self.permanents(p).any(|x| self.def_of(x).graveyard_permanents) {
                let used = &self.graveyard_types_used[p];
                tags.extend([0u8, 1, 2, 4].into_iter().filter(|&t| !used[t as usize]));
            }
            let karador = |x: ObjId| {
                self.def_of(x).mana_ext.creature_from_graveyard_once_each_turn && !self.lost_abilities(x)
            };
            if self.karador_turn[p] != self.turn && self.permanents(p).any(karador) {
                tags.push(KARADOR_CAST);
            }
        }
        if self.yawgmoth_now(p) {
            tags.push(YAWGMOTH_CAST);
        }
        if self.lppa_kess_open(p) {
            tags.push(KESS_CAST);
        }
        if self.lppa_rivaz_open(p) {
            tags.push(RIVAZ_CAST);
        }
        if self.grpd.on && self.grpd_paragon_for(p).is_some() {
            tags.push(PARAGON_CAST);
        }
        if self.grpd.on && self.grpd_tomb_open(p) {
            tags.push(TOMB_CAST);
        }
        tags
    }

    /// The cards in `p`'s graveyard that can be cast with a permission as their half or back face, when
    /// their front alone didn't offer it. One copy of the game answers for all permissions, and it's made only
    /// if one is open and fits a half or a face of a card there.
    pub(super) fn w4b45_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if self.w3ce_trying() {
            return; // on the copy `w3ce_faces` makes
        }
        self.w4b45_life_actions(p, v);
        let tags = self.w4b45_permissions(p);
        if tags.is_empty() {
            return;
        }
        let mut asked: Vec<(ObjId, u8, FreeLimit)> = Vec::new();
        for &c in &self.players[p].graveyard {
            if !self.w4fc_two_ways(c, FreeLimit::ANY) {
                continue;
            }
            for &tag in &tags {
                if let Some(limit) = limit_of(tag).filter(|&l| self.w4fc_any(c, l)) {
                    if !v.contains(&Action::CastFromGraveyardAs(c, tag)) {
                        asked.push((c, tag, limit));
                    }
                }
            }
        }
        if asked.is_empty() {
            return;
        }
        let mut cards: Vec<ObjId> = asked.iter().map(|e| e.0).collect();
        cards.dedup();
        // What can be cast at all: timing, targets and costs are the same for each permission.
        let castable = self.w3ce_faces(p, W3cEWay::NONE, &cards, FreeLimit::ANY);
        for tag in tags {
            for &(c, _, limit) in asked.iter().filter(|e| e.1 == tag) {
                let faces = castable.iter().find(|e| e.0 == c).map_or([false; 3], |e| e.1);
                if ALL_FACES
                    .into_iter()
                    .any(|f| faces[f as usize] && self.w4fc_fits(c, f, limit))
                {
                    v.push(Action::CastFromGraveyardAs(c, tag));
                }
            }
        }
    }

    /// `p` casts `c` with the permission `tag`: if it can be cast as more than its front, opens the window
    /// where they choose. The permission is used, so one of them has to be cast.
    pub(super) fn w4b45_window(&mut self, p: PlayerId, c: ObjId, tag: u8) -> bool {
        let Some(limit) = limit_of(tag).filter(|&l| self.w4fc_two_ways(c, l)) else {
            return false;
        };
        let faces = self.w3ce_faces(p, W3cEWay::NONE, &[c], limit)[0].1;
        if !faces[1] && !faces[2] {
            return false;
        }
        self.w4fc_allow(&[c], limit);
        self.w4b45_open_window(p, c, faces);
        true
    }

    // ----- Lands from a graveyard -----

    /// Whether `c` is a modal card with a land back and another front.
    pub(super) fn w4b45_land_back(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.modal_back && !d.types.land && d.back.as_ref().is_some_and(|b| b.types.land)
    }

    /// Whether `p` may play lands from their graveyard now: Crucible of Worlds and the like, Muldrotha's one
    /// land a turn, Serra Paragon.
    fn w4b45_grave_lands(&self, p: PlayerId) -> bool {
        let muldrotha = p == self.active
            && !self.graveyard_types_used[p][3]
            && self.permanents(p).any(|x| self.def_of(x).graveyard_permanents);
        muldrotha || self.siege_graveyard_lands(p) || (self.grpd.on && self.grpd_paragon_for(p).is_some())
    }

    /// The modal cards `p` can play as their land back from their graveyard, or exiled with Hedonist's Trove.
    /// In that zone the card has only its front's characteristics (CR 712.6a), but "a player playing a modal
    /// double-faced card ... as a land chooses one of its faces that's a land" (CR 712.9), so "play lands
    /// from your graveyard" covers it (the release notes of Zendikar Rising: Sejiri Glacier).
    pub(super) fn w4b45_land_backs(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.w4b45.land_backs {
            return;
        }
        let mut cards: Vec<ObjId> = Vec::new();
        if self.w4b45_grave_lands(p) {
            let grave = self.players[p].graveyard.iter().copied();
            cards.extend(grave.filter(|&c| self.w4b45_land_back(c)));
        }
        if self.w3ce.on {
            cards.extend(self.w3ce_land_backs(p)); // game/w3c_e.rs
        }
        for c in cards {
            if !v.contains(&Action::PlayLand(c)) {
                v.push(Action::PlayLand(c));
            }
        }
    }

    // ----- The top of the library -----

    /// Whether `p` may play lands from the top of their library.
    pub(super) fn w4b45_top_lands(&self, p: PlayerId) -> bool {
        self.w4b45.top
            && self.permanents(p).any(|x| {
                let s = self.def_of(x);
                (s.lands_from_top || s.citadel || self.top_cards_after_a_spell(p, x))
                    && !self.lost_abilities(x)
            })
    }

    /// Whether the abilities of its owner's permanents let `c`, the top card of a library, be cast as its
    /// front, its half and its back.
    pub(super) fn w4b45_top_faces(&self, c: ObjId) -> [bool; 3] {
        let p = self.obj(c).owner;
        if !self.w4b45.top || self.players[p].library.last() != Some(&c) {
            return [false; 3];
        }
        let (mana, life) = (self.w4b45_for_mana(p, c), self.w4b45_citadel(p, c));
        let way = self.w4b45_way(c);
        ALL_FACES.map(|f| (mana[f as usize] && way != Some(true)) || (life[f as usize] && way != Some(false)))
    }

    /// Which of its front, half and back `p` may cast `c`, the top card of their library, as for its cost,
    /// with an ability other than Bolas's Citadel's.
    fn w4b45_for_mana(&self, p: PlayerId, c: ObjId) -> [bool; 3] {
        ALL_FACES.map(|face| {
            self.w4fc_fits(c, face, FreeLimit::ANY)
                && self
                    .permanents(p)
                    .any(|x| self.w4b45_top_allows(p, x, c, face) && !self.lost_abilities(x))
        })
    }

    /// Which of them `p` may cast it as with Bolas's Citadel, paying life equal to its mana value: they can
    /// only pay life they have (CR 119.4), and none if their life total can't change (CR 119.8).
    fn w4b45_citadel(&self, p: PlayerId, c: ObjId) -> [bool; 3] {
        let there = |x: ObjId| self.def_of(x).citadel && !self.lost_abilities(x);
        if !self.permanents(p).any(there) {
            return [false; 3];
        }
        let life = if self.life_locked(p) {
            0
        } else {
            self.players[p].life
        };
        ALL_FACES.map(|face| {
            self.w4fc_fits(c, face, FreeLimit::ANY) && self.w4b45_face_mv(c, face) as i32 <= life.max(0)
        })
    }

    /// The mana value of the spell `c` would be as `face`, with X 0: a half's or a face's own (CR 709.3b,
    /// 712.8c, 716.3b).
    fn w4b45_face_mv(&self, c: ObjId, face: FreeFace) -> u32 {
        let d = self.def_of(c);
        match face {
            FreeFace::Front => d.subsystems.left_cost.unwrap_or(d.cost).mana_value(),
            FreeFace::Half => d.omen.as_ref().map_or(0, |o| o.cost.mana_value()),
            FreeFace::Back => d.back.as_ref().map_or(0, |b| b.cost.mana_value()),
        }
    }

    /// Whether `p` casts `c` in `mode` for life with Bolas's Citadel: they chose to, or nothing else lets
    /// them cast it. "Rather than pay its mana cost" is an alternative cost (CR 118.9), so with another one
    /// (CR 118.9a) or with {X} above 0 (CR 107.3b) it isn't that.
    pub(super) fn w4b45_for_life(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        self.w4b45_life_only(p, c, mode) && !self.w4b45_other_cost(c, mode)
    }

    /// Whether `c`, cast with Bolas's Citadel, can't be cast in `mode`: that has another alternative cost, or
    /// `p` doesn't have the life for the mana value and the spell's additional costs together (CR 119.4).
    pub(super) fn w4b45_life_refuses(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        self.w4b45_life_only(p, c, mode)
            && (self.w4b45_other_cost(c, mode)
                || self.w4b45_face_mv(c, self.w4b45_face_of(c, mode)) as i32 + self.w4b45_more_life(c, mode)
                    > self.players[p].life)
    }

    /// The life the additional costs of `c` take in `mode`: Bitter Triumph's without a card to discard, "pay X
    /// life" (Toxic Deluge), "pay 5 life or pay {2}" (Redirect Lightning).
    fn w4b45_more_life(&self, c: ObjId, mode: CastMode) -> i32 {
        let d = self.def_of(c);
        let triumph = match d.extra_cost {
            Some(ExtraCost::DiscardOrPayLife(n)) if mode.extra.is_none() => n,
            _ => 0,
        };
        let x = if d.mana_ext.pay_x_life {
            i32::from(mode.x)
        } else {
            0
        };
        let instead = d.gr_pc.life_or_generic.filter(|_| mode.alt);
        triumph + x + instead.map_or(0, |(n, _)| i32::from(n))
    }

    /// What `mode` casts `c` as. A back face that's about to be cast is up already (`w4fc_turn_to_back`): the
    /// front then.
    fn w4b45_face_of(&self, c: ObjId, mode: CastMode) -> FreeFace {
        if mode.mode == Some(OMEN_MODE) && self.def_of(c).omen.is_some() {
            FreeFace::Half
        } else {
            FreeFace::Front
        }
    }

    fn w4b45_life_only(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        if !self.w4b45.top || self.obj(c).zone != Zone::Library || self.players[p].library.last() != Some(&c)
        {
            return false;
        }
        if let Some(life) = self.w4b45_way(c) {
            return life;
        }
        if self.obj(c).cast_free || self.free_casts.contains(&c) {
            return false; // an effect lets it be cast
        }
        let i = self.w4b45_face_of(c, mode) as usize;
        self.w4b45_citadel(p, c)[i] && !self.w4b45_for_mana(p, c)[i]
    }

    /// Whether `mode` pays an alternative cost, or a mana cost with {X} above 0.
    pub(super) fn w4b45_other_cost(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        // Redirect Lightning: `alt` says that its additional cost is paid with life.
        (mode.alt && d.gr_pc.life_or_generic.is_none())
            || mode.flashback
            || (mode.x > 0 && d.cost.x > 0)
            || self.w4b45_pitched(c, mode)
    }

    /// Whether `mode` casts `c` for a card or creature rather than its mana cost (Force of Will).
    pub(super) fn w4b45_pitched(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        (d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some())
            && mode.extra.is_some()
            && !mode.flashback
    }

    // ----- Bolas's Citadel beside another permission for the same card: its owner chooses -----

    /// Whether `c` is being cast for life (`Some(true)`) or for its own cost; `None`: not said.
    fn w4b45_way(&self, c: ObjId) -> Option<bool> {
        let said = self.w4b45.life?;
        ((said.0, said.1) == (c, self.obj(c).zcc)).then_some(said.2)
    }

    pub(super) fn w4b45_life_chosen(&self, c: ObjId) -> bool {
        self.w4b45_way(c) == Some(true)
    }

    /// Someone gets priority: no cast is under way.
    pub(super) fn w4b45_life_done(&mut self) {
        self.w4b45.life = None;
    }

    /// The top card of `p`'s library, if Bolas's Citadel and another ability both let them cast it as the same
    /// half or face.
    fn w4b45_two_costs(&self, p: PlayerId) -> Option<ObjId> {
        if !self.w4b45.top {
            return None;
        }
        let c = *self.players[p].library.last()?;
        let life = self.w4b45_citadel(p, c);
        if !life.contains(&true) || self.obj(c).cast_free || self.free_casts.contains(&c) {
            return None;
        }
        let mana = self.w4b45_for_mana(p, c);
        let both = ALL_FACES
            .into_iter()
            .any(|f| life[f as usize] && mana[f as usize]);
        both.then_some(c)
    }

    /// The actions that cast `c`, the top card of `p`'s library, for life, or for its own cost.
    fn w4b45_casts(&self, p: PlayerId, c: ObjId, life: bool) -> Vec<Action> {
        let mut g = self.clone();
        g.w4b45.life = Some((c, self.obj(c).zcc, life));
        let mut v = g.priority_actions(p);
        v.retain(|a| self.w4b45_cast_as(a).is_some_and(|e| e.0 == c));
        v
    }

    /// What the action casts, and as what.
    fn w4b45_cast_as(&self, a: &Action) -> Option<(ObjId, FreeFace)> {
        match *a {
            Action::CastOmen(c) => Some((c, FreeFace::Half)),
            Action::CastModal(c, 1) if self.casts_back_face(c) => Some((c, FreeFace::Back)),
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastModal(c, _)
            | Action::CastX(c, _)
            | Action::CastAlternative(c) => Some((c, FreeFace::Front)),
            _ => None,
        }
    }

    /// The ways to cast the top card that only the Citadel's life pays for. The others are there already.
    fn w4b45_life_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        // Said already: on the copy `w4b45_casts` makes.
        if let Some(c) = self.w4b45_two_costs(p).filter(|&c| self.w4b45_way(c).is_none()) {
            for a in self.w4b45_casts(p, c, true) {
                if !v.contains(&a) {
                    v.push(a);
                }
            }
        }
    }

    /// `p`, with priority, begins the cast `a`. If it can be paid with Bolas's Citadel's life and otherwise too,
    /// asks which, and the cast waits for the answer. True if it asked.
    pub(super) fn w4b45_asks_life(&mut self, p: PlayerId, a: Action) -> bool {
        let Some((c, face)) = self.w4b45_cast_as(&a) else {
            return false;
        };
        if self.w4b45_two_costs(p) != Some(c) || self.w4b45_way(c).is_some() {
            return false; // one way only, or answered
        }
        if !self.w4b45_casts(p, c, true).contains(&a) {
            return false;
        }
        if !self.w4b45_casts(p, c, false).contains(&a) {
            self.w4b45.life = Some((c, self.obj(c).zcc, true));
            return false;
        }
        self.w4b45.asking = Some(a);
        let life = self.w4b45_face_mv(c, face) as i32;
        self.ask(p, Decision::MayPayLife { life });
        true
    }

    /// The answer `a`, if a cast waited for it: that cast then goes on, for life or for its own cost.
    pub(super) fn w4b45_life_answer(&mut self, a: Action) -> Action {
        let (Some(cast), Pending::Decide(p)) = (self.w4b45.asking.take(), self.pending) else {
            return a;
        };
        if let Some((c, _)) = self.w4b45_cast_as(&cast) {
            self.w4b45.life = Some((c, self.obj(c).zcc, a == Action::Yes));
        }
        self.decision = None;
        self.pending = Pending::Priority(p);
        cast
    }

    fn w4b45_open_window(&mut self, p: PlayerId, c: ObjId, faces: [bool; 3]) {
        self.w4fc_only(c, faces);
        self.free_casts = vec![c];
        self.free_caster = p;
        self.free_casts_one = true;
        self.lppc.must_free_cast = true;
        self.open_free_casts();
    }

    /// Whether `x`'s ability lets `p` cast `c` from the top of their library as `face` for its cost.
    fn w4b45_top_allows(&self, p: PlayerId, x: ObjId, c: ObjId, face: FreeFace) -> bool {
        let s = self.def_of(x);
        if self.top_cards_after_a_spell(p, x) {
            return true; // Fortune Teller's Talent, level 2
        }
        if !casts_from_top(s) {
            return false; // nearly every permanent
        }
        let d = self.def_of(c);
        let is = |what| self.w4fc_fits(c, face, FreeLimit::new(u32::MAX, what));
        // An Adventure, an Omen or a half of a split card has no creature type, power or keyword of the card's.
        let own = match face {
            FreeFace::Front => Some(d),
            FreeFace::Half => None,
            FreeFace::Back => d.back.as_deref(),
        };
        let creature = is(W3cECards::Creature);
        s.top_spells_min_mana_value
            .is_some_and(|m| self.w4b45_face_mv(c, face) >= m)
            || s.top_spells_subtype
                .is_some_and(|sub| own.is_some_and(|d| d.subtypes.iter().any(|t| t == sub)))
            || (creature
                && (s.top_spells_creatures
                    // Augur of Autumn's coven (game/grow9.rs)
                    || (s.lp_pb.g9_coven_top_creatures && self.g9_coven(p))
                    || (s.gr_pc.top_creatures_power_four_haste && own.is_some_and(|d| d.power >= 4))
                    // Realmwalker (game/grow13.rs)
                    || (s.lp_pb.g13_top_chosen_type
                        && match face {
                            FreeFace::Back => self.obj(x).chosen_type.as_deref().is_some_and(|t| {
                                own.is_some_and(|b| b.subtypes.iter().any(|s| s == t))
                            }),
                            _ => self.g13_top_ok(p, c),
                        })))
            || (s.zones.top_spells_artifact_or_colorless
                && (is(W3cECards::Artifact) || !self.w4fc_colors(c, face).contains(&true)))
            || (s.zones.top_spells_flash_or_flying
                && own.is_some_and(|d| d.keywords.has(Keywords::FLASH) || d.keywords.has(Keywords::FLYING)))
    }

    /// The mana value of the spell `card` cast in `mode`, with X 0: a half's own (CR 709.3b, 716.3b).
    pub(super) fn w4b45_spell_mv(&self, card: ObjId, mode: Option<u8>) -> u32 {
        let d = self.def_of(card);
        match &d.omen {
            Some(o) if mode == Some(OMEN_MODE) => o.cost.mana_value(),
            _ => d.subsystems.left_cost.unwrap_or(d.cost).mana_value(),
        }
    }

    // ----- Foretold cards -----

    /// The foretell cost of `c`, a foretold card or a spell cast from one, cast with `mode`. A printed one is
    /// the card's, whichever half or face is cast (CR 702.143a). Dream Devourer's is the mana cost less {2} of
    /// the face being cast (Ethereal Valkyrie's ruling), and so of the half.
    pub(super) fn w4b45_foretell_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        let printed = self.defs[self.obj(c).def].mana_ext.foretell;
        match printed.filter(|_| self.foretold_cast(c)) {
            Some(f) => Some(f.with_x(mode.x)),
            None => self.lpdk_granted_foretell_cost(c, mode),
        }
    }

    /// Whether the foretell cost of `c` could have {X}. Without it, X is 0 (CR 107.3b). A granted one has the
    /// half's or face's own.
    pub(super) fn w4b45_foretell_x(&self, c: ObjId) -> bool {
        let printed = self.defs[self.obj(c).def].mana_ext.foretell;
        printed.is_none_or(|f| f.x > 0)
    }
}
