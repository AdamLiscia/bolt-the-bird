//! Lane PA (~/bolt-handoff/merger/phase2/brief_pa.md, Part 2): the pieces Grande's Maralen, Fae
//! Ascendant (NL 553) and DonSpider's Lasagna Fritters (NL 343) need. Each is reached only through
//! its own effect, condition or `CardDef::lp_pa` flag, so every other card plays as before.
//!
//! - Blight Rot's four -1/-1 counters as one event ([`LpPaEffect::MinusCounters`], CR 122.1a).
//! - "Then if there is an Elf card in your graveyard" (Dawnhand Eulogist, Trystan): the rest of
//!   the effects stop unless there is one (CR 608.2c); Elf cards include changelings (CR 702.73a).
//! - Creakwood Safewright's intervening "if" (CR 603.4, `Condition::LpPaElfCardAndSourceMinusCounter`).
//! - Aurora Awakener's vivid reveal: `Decision::PutFromAmong` over the revealed cards (only the
//!   permanent cards can be picked); the rest go to the bottom in a random order.
//! - Harmonized Crescendo: the type is chosen as it resolves (`Decision::ChooseCreatureType` on
//!   the spell, CR 608.2d), then a card for each permanent you control of that type.
//! - Lluwen: "you may put a creature or land card from among the milled cards on top of your
//!   library" (`Decision::LookPick`, `LookTo::Top` from the graveyard).
//! - Maralen, Fae Ascendant: the cards exiled with it this turn; "once each turn, you may cast a
//!   spell with mana value less than or equal to the number of Elves and Faeries you control from
//!   among them without paying its mana cost" (CR 601.2, 118.9), while Maralen is on the
//!   battlefield as the same object (CR 400.7).
//! - DonSpider's pieces: until-end-of-turn "becomes an artifact" (Liquimetal Coating and Torque,
//!   a `TypeChange` for this turn), Canoptek Scarab Swarm's graveyard exile, Thornbite Staff's
//!   granted damage from the equipped creature, Gloomshrieker's "if this creature would die,
//!   exile it instead" (CR 614.1a), Kaya's Ghostform and Not Dead After All (leaves-the-battlefield
//!   triggers, CR 603.10a), Rendmaw's "play a card with two or more card types" and its tokens
//!   goaded for the rest of the game (CR 701.15), Sting's "blocking or blocked by a Goblin or Orc".
//! - Eclipsed Realms: one of eight creature types as it's played, and mana of any color for any
//!   spell or source of that type (`LpPaExt::chosen_type_any_spell_or_source`).
//! - Trystan, Penitent Culler's "you may exile an Elf card from your graveyard"
//!   (`Decision::ExileFromGraveyard`, narrowed to Elf cards while its trigger resolves).

use super::*;
use crate::effect::{LpPaCount, LpPaEffect};

/// Ria Ivor's shield: (creature, its zone-change count, Ria's controller, Mite token def, turn,
/// combat of the turn, the combat damage step it was used in).
pub type RiaShield = (ObjId, u32, PlayerId, usize, u32, u8, Option<Step>);

/// Lane PA's playgroup state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpPaState {
    /// Expand the Sphere's look, while its `Decision::PutFromAmong` is open: (lands put so far,
    /// up to how many). Only land cards may be put, tapped; at the end, proliferate once per land
    /// short of the most (`Game::lppa_expand_done`).
    pub expand_sphere: Option<(u8, u8)>,
    /// (card, Maralen, Maralen's zone-change count, turn): a card exiled with Maralen that turn.
    pub maralen: Vec<(ObjId, ObjId, u32, u32)>,
    /// (Maralen, its zone-change count, turn): a spell was cast with that Maralen's permission
    /// that turn ("once each turn").
    pub maralen_used: Vec<(ObjId, u32, u32)>,
    /// (Champions of the Perfect, the card exiled to cast it, that card's zone-change count in
    /// exile).
    pub beheld: Vec<(ObjId, ObjId, u32)>,
    /// (creature, its zone-change count, turn, Not Dead After All): "until end of turn, target
    /// creature you control gains 'When this creature dies, ...'".
    pub not_dead: Vec<(ObjId, u32, u32, ObjId)>,
    /// Impending spells cast for their impending cost, about to enter.
    pub impending_cast: Vec<ObjId>,
    /// (permanent, its zone-change count): entered with its impending cost paid.
    pub impending: Vec<(ObjId, u32)>,
    /// Face-down Forest lands (Yedora), while they're on the battlefield.
    pub forests: Vec<ObjId>,
    /// Dina's Guidance: the card its search found (`SearchTo::LpPaHold`), still in the library.
    pub found: Option<ObjId>,
    /// Dina's Guidance: the card whose destination `Decision::May` is asking about.
    pub choosing: Option<ObjId>,
    /// Obeka: `Decision::May` is asking the active player whether to end the turn.
    pub may_end_turn: bool,
    /// Sower of Temptation: (creature, its zcc, source, source zcc, new controller, old
    /// controller), for as long as the source remains on the battlefield.
    pub control_while_on_battlefield: Vec<(ObjId, u32, ObjId, u32, PlayerId, PlayerId)>,
    /// (turn, player, subtype): a creature with that subtype died under that player's control
    /// (Brimaz; only subtypes a condition on the battlefield asked about, this turn's only).
    pub subtype_deaths: Vec<(u32, PlayerId, &'static str)>,
    /// Mirri's attack trigger: (its controller, turn): that player's opponents can't block with
    /// more than one creature this combat.
    pub one_blocker: Vec<(PlayerId, u32)>,
    /// The permanents on the battlefield with a lane PA per-call hook (Baeloth, Quasit, Gahiji,
    /// Mirri, Kutzil, Brimaz, Norn's Inquisitor, attached toxic), kept as they enter and leave, so
    /// each hook costs one `is_empty` check while none is in play.
    pub watch: Vec<ObjId>,
    /// The Biotransferences on the battlefield, so `Game::types_of` costs one `is_empty` check
    /// while there's none.
    pub biotrans: Vec<ObjId>,
    /// Odric, Master Tactician: (its controller, turn, combat of the turn) when "you choose which
    /// creatures block this combat and how those creatures block".
    pub block_chooser: Option<(PlayerId, u32, u8)>,
    /// While Odric's controller declares blockers (`Pending::DeclareBlockers(chooser)`): the
    /// defending player whose creatures block. Reset each time a declaration is handed out.
    pub declaring_for: Option<PlayerId>,
    /// Black Sun's Twilight: the next `Decision::PickOneOf` answer enters tapped.
    pub pick_one_tapped: bool,
    /// Marchesa: (dying creature, Marchesa, trigger, its controller), noted as the creature dies and
    /// pushed once it's in the graveyard (`lppa_creature_died`).
    pub counter_deaths: Vec<(ObjId, ObjId, usize, PlayerId)>,
    /// Marchesa: (card, its zone-change count, who gets it, the first turn it may return):
    /// returned at the beginning of the next end step.
    pub end_returns: Vec<(ObjId, u32, PlayerId, u32)>,
    /// The turn each player last cast a non-Phyrexian spell (Phyrexian Censor). Kept for every
    /// spell, since spells cast before a Censor arrived count.
    pub nonphyrexian_cast_turn: Seats<u32>,
    /// Ria Ivor's shields: (creature, its zone-change count, Ria's controller, Mite token def,
    /// turn, combat of the turn, the combat damage step it was used in).
    pub ria_shields: Vec<RiaShield>,
    /// Lively Dirge, while its `Decision::ReanimateTotalManaValue` is asked: (its controller, the
    /// cards still to choose, the cards chosen so far).
    pub dirge: Option<(PlayerId, u8, Vec<ObjId>)>,
    /// Brudiclad: `Decision::May` is asking whether to choose a token.
    pub copy_tokens_ask: bool,
    /// Brudiclad: `Decision::PickOneOf` names the token the others become copies of.
    pub copy_tokens_pick: bool,
    /// Ripples of Potential: (its controller, the permanents they control that got counters from
    /// its proliferate) while it resolves.
    pub proliferated: Option<(PlayerId, Vec<ObjId>)>,
    /// Ripples of Potential: `Decision::Proliferate` is asking which of those phase out.
    pub phase_out_choosing: bool,
    /// Earthbent lands: (land, its zone-change count, the source whose `earthbend_return_trigger`
    /// returns it, that source's controller).
    pub earthbent: Vec<(ObjId, u32, ObjId, PlayerId)>,
    /// Gift of Immortality: (Aura card, its zone-change count, creature, its zone-change count, the
    /// first turn it may return) returned attached at the beginning of the next end step.
    pub end_attach: Vec<(ObjId, u32, ObjId, u32, u32)>,
    /// Tevesh Szat: `Decision::MaySacrificeArtifactOrCreature` offers other creatures and
    /// planeswalkers (the source in the decision).
    pub sac_creature_or_walker: bool,
    /// Tevesh Szat: the permanent sacrificed was a commander.
    pub sacrificed_commander: bool,
    /// Gathering Stone: the top card `Decision::May` asks about, and whether the question is the
    /// hand (`true`) or the graveyard.
    pub top_look: Option<(ObjId, bool)>,
    /// Mycosynth Lattices on the battlefield (not phased out), so `Game::types_of` and
    /// `Game::colors_of` cost one `is_empty` check while there's none.
    pub lattices: Vec<ObjId>,
    /// Thrumming Stone: the spell whose ripple `Decision::May` is asking about, and N.
    pub ripple: Option<(ObjId, u8)>,
    /// Tamiyo, Field Researcher's +1: (creature, its zcc, source, trigger, you) until your next
    /// turn's untap step.
    pub combat_damage_draws: Vec<(ObjId, u32, ObjId, usize, PlayerId)>,
    /// Players with Tamiyo's emblem.
    pub cast_from_hand_free: Seats<bool>,
    /// Tamiyo's emblems for the view: (its owner, the Tamiyo that made it).
    pub cast_from_hand_free_emblems: Vec<(PlayerId, ObjId)>,
    /// pool-grow: (player, turn): that player may cast spells that turn as though they had flash
    /// (Alchemist's Refuge).
    pub flash_turns: Vec<(PlayerId, u32)>,
    /// pool-grow (Aether Vial): while `Decision::MayCreatureFromHand` is asked for it, the mana value
    /// the creature card must have.
    pub vial_mv: Option<u32>,
    /// pool-grow (Kess, Dissident Mage): the turn each player last cast a spell with Kess's
    /// permission.
    pub kess_turn: Seats<u32>,
    /// pool-grow (Kess): spells cast with Kess's permission, exiled instead of going to the
    /// graveyard.
    pub kess_cast: Vec<ObjId>,
    /// pool-grow round 4 (Spit Flame): cards with `graveyard_subtype_enters_trigger` put into a
    /// graveyard this game (dropped once they've left it).
    pub graveyard_triggers: Vec<ObjId>,
    /// pool-grow round 4 (Perplex): while `Decision::May` is asked of its controller, the spell
    /// that's countered unless they discard their hand.
    pub perplex: Option<ObjId>,
    /// pool-grow round 4 (Victimize): `Decision::SacrificeAnother` is a required sacrifice (no
    /// `Action::No`).
    pub forced_sacrifice: bool,
    /// pool-grow round 4 (Rith): (the controller of a creature dealt excess damage, the turn), while a
    /// watched permanent tracks it.
    pub excess: Vec<(PlayerId, u32)>,
    /// pool-grow round 4 (Legion's Initiative): (card, its zcc in exile) to return at the beginning
    /// of the next combat.
    pub legion: Vec<(ObjId, u32)>,
    /// pool-grow round 4 (Rivaz of the Claw): the turn each player last cast a spell with its
    /// permission.
    pub rivaz_turn: Seats<u32>,
    /// Rivaz: (the spell, its zcc on the stack, the Rivaz): when that creature dies, exile it.
    pub rivaz_cast: Vec<(ObjId, u32, ObjId)>,
    /// pool-grow round 10 (Banishing Knack): (creature, its zcc, turn) with the granted bounce ability.
    pub knack: Vec<(ObjId, u32, u32)>,
    /// pool-grow round 10 (Ral, Crackling Wit's emblem): (player, the Ral whose storm trigger it uses).
    pub storm_emblems: Vec<(PlayerId, ObjId)>,
    /// pool-grow round 10 (Veyran): ranges of `Game::triggered` caused by player `p` casting or
    /// copying an instant or sorcery: (from, to, p). Cleared as triggers go on the stack.
    pub veyran: Vec<(usize, usize, PlayerId)>,
    /// pool-grow round 10 (Phyrexian Revoker): the Revoker asking for its name.
    pub revoker_pick: Option<ObjId>,
    /// Phyrexian Revoker: (Revoker, its zcc, the chosen name).
    pub revoked: Vec<(ObjId, u32, String)>,
}

/// Yedora's face-down permanent: "a Forest land. (It has no other types or abilities.)" Its
/// Forest type gives it "{T}: Add {G}" (CR 305.6).
pub fn face_down_forest_def() -> &'static CardDef {
    static D: std::sync::OnceLock<CardDef> = std::sync::OnceLock::new();
    D.get_or_init(|| CardDef {
        types: Types {
            land: true,
            ..Types::default()
        },
        subtypes: vec!["Forest".to_string()],
        mana: Some(ManaSource::of(&[crate::Color::Green])),
        ..CardDef::default()
    })
}

/// Banishing Knack's granted "{T}: Return target nonland permanent to its owner's hand."
fn knack_ability() -> &'static Activated {
    static A: std::sync::OnceLock<Activated> = std::sync::OnceLock::new();
    A.get_or_init(|| Activated {
        tap: true,
        ability: Ability::new(
            vec![Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                nonland_permanents: true,
                ..Filter::ANY
            }],
            vec![Effect::Bounce(0)],
        ),
        ..Activated::default()
    })
}

impl Game {
    /// Whether `p` may cast spells as though they had flash: a permanent that says so (Vedalken
    /// Orrery), or an ability that did this turn (Alchemist's Refuge).
    pub(super) fn flash_all(&self, p: PlayerId) -> bool {
        self.permanents(p).any(|x| self.def_of(x).grants_flash)
            || (!self.lppa.flash_turns.is_empty() && self.lppa.flash_turns.contains(&(p, self.turn)))
    }

    /// pool-grow (Necklace of Girion): `land` entered under `p`'s control; if it's a Forest, `p`'s
    /// "Whenever a Forest you control enters" triggers.
    pub(super) fn lppa_land_entered(&mut self, p: PlayerId, land: ObjId) {
        if self.has_subtype(land, "Forest") {
            self.fire(p, When::LpPaForestYouControlEnters, None);
        }
    }

    /// pool-grow (Magda, Brazen Outlaw): `id` became tapped; each watched permanent its controller
    /// controls with "Whenever a [subtype] you control becomes tapped" triggers if `id` has it.
    pub(super) fn lppa_became_tapped(&mut self, id: ObjId) {
        self.lppa_verity(id);
        let p = self.obj(id).controller;
        let hits: Vec<(ObjId, usize)> = self
            .lppa
            .watch
            .iter()
            .filter(|&&x| self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == p)
            .filter(|&&x| !self.lost_abilities(x))
            .filter_map(|&x| {
                let (sub, n) = self.def_of(x).lp_pa.subtype_tapped_trigger?;
                self.has_subtype(id, sub).then_some((x, n))
            })
            .collect();
        for (x, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                ..Game::casting(x, p)
            });
        }
    }

    /// Leader's Talent: drop the `When::CreatureYouControlLeavesBattlefield` triggers (from `before`
    /// on) of sources with `leaves_if_had_counter` when `id` left with no counters on it.
    pub(super) fn lppa_drop_counterless_leaves(&mut self, before: usize, id: ObjId) {
        let (plus, stun, kw) = self.obj(id).last_counters;
        if plus != 0 || stun != 0 || kw != Keywords::NONE {
            return;
        }
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            let drop =
                matches!(t.kind, StackKind::Trigger(_)) && self.def_of(t.source).lp_pa.leaves_if_had_counter;
            if drop {
                self.triggered.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Krang: each triggered ability (from `before` on) that a draw caused, of a permanent controlled
    /// by a player with Krang, triggers an additional time per Krang.
    pub(super) fn lppa_draw_triggers_again(&mut self, before: usize) {
        let mut extra = Vec::new();
        for t in &self.triggered[before..] {
            if self.obj(t.source).zone != Zone::Battlefield || !matches!(t.kind, StackKind::Trigger(_)) {
                continue;
            }
            let q = self.obj(t.source).controller;
            let krangs = self
                .lppa
                .watch
                .iter()
                .filter(|&&x| {
                    self.obj(x).zone == Zone::Battlefield
                        && self.obj(x).controller == q
                        && self.def_of(x).lp_pa.draw_triggers_twice
                        && !self.lost_abilities(x)
                })
                .count();
            for _ in 0..krangs {
                extra.push(t.clone());
            }
        }
        self.triggered.extend(extra);
    }

    /// Whether `p` may still cast a spell with Kess's permission this turn.
    pub(super) fn lppa_kess_open(&self, p: PlayerId) -> bool {
        p == self.active
            && self.lppa.kess_turn[p] != self.turn
            && self.lppa.watch.iter().any(|&x| {
                self.obj(x).zone == Zone::Battlefield
                    && self.obj(x).controller == p
                    && self.def_of(x).lp_pa.kess
                    && !self.lost_abilities(x)
            })
    }

    /// Whether `p` may still cast a spell with Rivaz's permission this turn.
    pub(super) fn lppa_rivaz_open(&self, p: PlayerId) -> bool {
        p == self.active && self.lppa.rivaz_turn[p] != self.turn && self.lppa_rivaz_of(p).is_some()
    }

    /// Kess: the instant and sorcery cards `p` may cast from their graveyard now
    /// (`Action::CastFromGraveyardAs(card, KESS_CAST)`).
    pub(super) fn lppa_kess_actions(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        if !self.lppa_kess_open(p) {
            return;
        }
        let flash_all = self.flash_all(p);
        for &c in &self.players[p].graveyard {
            let def = self.def_of(c);
            let timing =
                sorcery_timing || flash_all || def.types.instant || def.keywords.has(Keywords::FLASH);
            if (def.types.instant || def.types.sorcery) && !def.modes.is_empty() && timing {
                self.w4bugs_modal_graveyard_actions(p, c, v);
            }
            if (def.types.instant || def.types.sorcery)
                && def.modes.is_empty()
                && timing
                && self.w4b35_affordable(p, c)
                && def
                    .spell
                    .as_ref()
                    .is_none_or(|a| self.trigger_can_target(&Game::casting(c, p), a))
            {
                v.push(Action::CastFromGraveyardAs(c, KESS_CAST));
            }
        }
    }

    /// Rivaz of the Claw: the Dragon creature cards `p` may cast from their graveyard now
    /// (`Action::CastFromGraveyardAs(card, RIVAZ_CAST)`), once during each of their turns.
    pub(super) fn lppa_rivaz_actions(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        if self.lppa.watch.is_empty() || p != self.active || self.lppa.rivaz_turn[p] == self.turn {
            return;
        }
        if self.lppa_rivaz_of(p).is_none() {
            return;
        }
        let flash_all = self.flash_all(p);
        for &c in &self.players[p].graveyard {
            let def = self.def_of(c);
            let timing = sorcery_timing || flash_all || def.keywords.has(Keywords::FLASH);
            if def.types.creature
                && def.subtypes.iter().any(|s| s == "Dragon")
                && timing
                && self.w4b35_affordable(p, c)
            {
                v.push(Action::CastFromGraveyardAs(c, RIVAZ_CAST));
            }
        }
    }

    /// A Rivaz of the Claw `p` controls (with its abilities).
    fn lppa_rivaz_of(&self, p: PlayerId) -> Option<ObjId> {
        self.lppa.watch.iter().copied().find(|&x| {
            self.obj(x).zone == Zone::Battlefield
                && self.obj(x).controller == p
                && self.def_of(x).lp_pa.rivaz.is_some()
                && !self.lost_abilities(x)
        })
    }

    /// Rivaz: cast `c` from `p`'s graveyard with its permission; the creature it becomes gains
    /// "When this creature dies, exile it."
    pub(super) fn lppa_rivaz_cast(&mut self, p: PlayerId, c: ObjId) {
        self.lppa.rivaz_turn[p] = self.turn;
        self.w4b35_cast(p, c, RIVAZ_CAST, CastMode::default()); // then `lppa_rivaz_note`
    }

    /// The spell `c` cast with Rivaz's permission is on the stack.
    pub(super) fn lppa_rivaz_note(&mut self, p: PlayerId, c: ObjId) {
        if let Some(r) = self.lppa_rivaz_of(p) {
            let zcc = self.obj(c).zcc;
            self.lppa.rivaz_cast.push((c, zcc, r));
        }
    }

    /// Kess: cast `c` from `p`'s graveyard with its permission.
    pub(super) fn lppa_kess_cast(&mut self, p: PlayerId, c: ObjId) {
        self.lppa.kess_turn[p] = self.turn;
        self.lppa.kess_cast.push(c);
        self.w4b35_cast(p, c, KESS_CAST, CastMode::default());
    }

    /// Rivaz: a creature cast with its permission left the battlefield; if it died, its granted
    /// "When this creature dies, exile it." triggers (Rivaz's trigger, the card as `extra`).
    fn lppa_rivaz_left(&mut self, id: ObjId, left_zcc: u32, to: Zone, now_zcc: u32) {
        let Some(i) = self
            .lppa
            .rivaz_cast
            .iter()
            .position(|&(c, z, _)| c == id && z + 1 == left_zcc)
        else {
            return;
        };
        let (_, _, r) = self.lppa.rivaz_cast.swap_remove(i);
        if to != Zone::Graveyard || !self.def_of(id).types.creature {
            return;
        }
        if let Some(n) = self.def_of(r).lp_pa.rivaz {
            let controller = self.obj(id).owner;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                amount: now_zcc as i32,
                ..Game::casting(r, controller)
            });
        }
    }

    /// Kess: a spell cast with its permission that would go to the graveyard is exiled instead.
    pub(super) fn lppa_kess_exiled_instead(&mut self, id: ObjId, from: Zone) -> bool {
        match self.lppa.kess_cast.iter().position(|&x| x == id) {
            Some(i) if from == Zone::Stack => {
                self.lppa.kess_cast.swap_remove(i);
                true
            }
            Some(i) if from != Zone::Graveyard => {
                self.lppa.kess_cast.swap_remove(i); // it left the stack some other way
                false
            }
            _ => false,
        }
    }

    /// Expand the Sphere's look is over: proliferate once per land short, next in the resolution.
    pub(super) fn lppa_expand_done(&mut self) {
        if let Some((put, up_to)) = self.lppa.expand_sphere.take() {
            if let Some(r) = self.resolving.as_mut() {
                for _ in put..up_to {
                    r.remaining.push_front(Effect::Proliferate);
                }
            }
        }
    }

    /// Trailblazer's Boots: `id` is equipped by a permanent granting nonbasic landwalk.
    pub(super) fn lppa_nonbasic_landwalk(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.battlefield.iter().any(|&a| {
                self.def_of(a).lp_pa.equipped_nonbasic_landwalk
                    && self.obj(a).attached_to == Some((id, o.zcc))
                    && !self.lost_abilities(a)
            })
    }

    /// Destroys every creature (they may regenerate); the number that left the battlefield.
    fn lppa_destroy_all_creatures(&mut self) -> i32 {
        let all: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&c| self.types_of(c).creature)
            .collect();
        let mut n = 0;
        for c in all {
            self.destroy(c);
            if self.obj(c).zone != Zone::Battlefield {
                n += 1;
            }
        }
        n
    }

    /// Phyrexian Vindicator: damage that would be dealt to `id` is prevented; "When damage is
    /// prevented this way, this creature deals that much damage to any other target" (CR 603.12).
    pub(super) fn lppa_vindicator_prevents(&mut self, id: ObjId, amount: i32) -> bool {
        if self.obj(id).zone != Zone::Battlefield
            || !self.def_of(id).lp_pa.prevent_damage_redirect
            || self.lost_abilities(id)
        {
            return false;
        }
        let p = self.obj(id).controller;
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(0),
            amount,
            ..Game::casting(id, p)
        });
        true
    }

    pub(super) fn lppa_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPaEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpPaEffect::MinusCounters { slot, n } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let n = self.minus_counters_for(id, n as i32); // Vizier of Remedies
                        self.obj_mut(id).counters -= n;
                        self.counters_placed(p, n);
                    }
                }
            }
            LpPaEffect::StopUnlessElfCardInYourGraveyard => {
                if !self.lppa_elf_card_in_graveyard(p) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            LpPaEffect::RemoveMinusCounterSelf => {
                if self.obj(src).zone == Zone::Battlefield && self.obj(src).counters < 0 {
                    self.obj_mut(src).counters += 1;
                }
            }
            LpPaEffect::VividRevealPermanents => {
                let mut colors = [false; 5];
                for x in self.permanents(p).collect::<Vec<_>>() {
                    for (c, has) in self.colors_of(x).into_iter().enumerate() {
                        colors[c] |= has;
                    }
                }
                let x = colors.iter().filter(|&&b| b).count();
                let mut cards = Vec::new();
                let mut permanents = 0;
                for &c in self.players[p].library.iter().rev() {
                    if permanents >= x {
                        break;
                    }
                    cards.push(c);
                    if self.def_of(c).types.is_permanent() {
                        permanents += 1;
                    }
                }
                if !cards.is_empty() {
                    // The revealed cards stay in the library while the player chooses; the rest
                    // (and every nonpermanent card) go to the bottom in a random order.
                    self.ask(
                        p,
                        Decision::PutFromAmong {
                            cards,
                            left: u8::MAX,
                            noncreature_nonland: false,
                            max_mv: None,
                            rest_to_hand: false,
                        },
                    );
                }
            }
            LpPaEffect::ChooseTypeDrawPerPermanent => {
                let mut options = self.creature_types_known_to(p);
                let mine: Vec<String> = self
                    .permanents(p)
                    .flat_map(|c| self.def_of(c).subtypes.clone())
                    .filter(|s| !NONCREATURE_SUBTYPES.contains(&s.as_str()))
                    .collect();
                options.extend(mine);
                options.sort();
                options.dedup();
                options.truncate(64);
                if !options.is_empty() {
                    self.ask(p, Decision::ChooseCreatureType { card: src, options });
                }
            }
            LpPaEffect::MillMayTopCreatureOrLand(n) => {
                let milled: Vec<ObjId> = self
                    .mill(p, n as usize)
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                if milled.iter().any(|&c| self.picks(c, Pick::CreatureOrLand)) {
                    self.ask(
                        p,
                        Decision::LookPick {
                            cards: milled,
                            pick: Pick::CreatureOrLand,
                            to: LookTo::Top,
                            rest: None,
                        },
                    );
                }
            }
            LpPaEffect::TokensPerLandCardInYourGraveyard(def) => {
                let n = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.land)
                    .count();
                self.lppa_tokens(item, legal, def, n);
            }
            LpPaEffect::TokensPerSubtypeCardInYourGraveyard(sub, def) => {
                let n = self.players[p]
                    .graveyard
                    .clone()
                    .into_iter()
                    .filter(|&c| self.has_subtype(c, sub))
                    .count();
                self.lppa_tokens(item, legal, def, n);
            }
            LpPaEffect::MaralenExileTopTwo { slot } => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let top: Vec<ObjId> = self.players[q].library.iter().rev().take(2).copied().collect();
                let (turn, zcc) = (self.turn, self.obj(src).zcc);
                self.lppa.maralen.retain(|e| e.3 == turn);
                for c in top {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone != Zone::Exile {
                        continue;
                    }
                    self.w4fc_allow(&[c], FreeLimit::ANY); // its mana value: `lppa_maralen_cap`
                    let o = self.obj_mut(c);
                    o.playable = Some((p, turn));
                    o.playable_cast_only = true; // "cast a spell": not a land
                    o.cast_free = true;
                    self.lppa.maralen.retain(|e| e.0 != c);
                    self.lppa.maralen.push((c, src, zcc, turn));
                }
            }
            LpPaEffect::ReturnBeheldCardToHand => {
                // The source card is the same card object from cast to battlefield (only its zcc
                // changes); the record is the cast that put it there.
                let Some(i) = self.lppa.beheld.iter().rposition(|e| e.0 == src) else {
                    return;
                };
                let (_, x, zcc) = self.lppa.beheld.remove(i);
                if self.obj(x).zone == Zone::Exile && self.obj(x).zcc == zcc {
                    self.move_to(x, Zone::Hand);
                }
            }
            LpPaEffect::SlotBecomesArtifactEot(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let change = TypeChange {
                        turn: self.turn,
                        artifact: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
            LpPaEffect::ExileGraveyardTokensPerArtifactOrLand { slot, def } => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let cards = self.players[q].graveyard.clone();
                let mut n = 0;
                for c in cards {
                    self.move_to(c, Zone::Exile);
                    let t = self.def_of(c).types;
                    if self.obj(c).zone == Zone::Exile && (t.artifact || t.land) {
                        n += 1;
                    }
                }
                self.lppa_tokens(item, legal, def, n);
            }
            LpPaEffect::ExtraDealsDamageToSlot { slot, n } => {
                let (Some(c), true) = (item.extra, legal.get(slot as usize).copied().unwrap_or(false)) else {
                    return;
                };
                if self.obj(c).zone != Zone::Battlefield {
                    return; // CR 608.2h: it left; no damage from a creature that isn't there
                }
                let to = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) => Target::Player(q),
                    Some(&Chosen::Object(id, _)) => Target::Object(id),
                    None => return,
                };
                self.deal_damage(c, to, n);
            }
            LpPaEffect::ReturnExtraUnderYourControl => {
                let Some((c, zcc)) = item.extra.map(|c| (c, item.amount as u32)) else {
                    return;
                };
                if matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) && self.obj(c).zcc == zcc {
                    self.move_to_under(c, p);
                }
            }
            LpPaEffect::GrantReturnWithWickedRole(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn) = (self.obj(c).zcc, self.turn);
                    self.lppa.not_dead.retain(|e| e.2 == turn);
                    self.lppa.not_dead.push((c, zcc, turn, src));
                }
            }
            LpPaEffect::ReturnExtraTappedWithRole(def) => {
                let Some((c, zcc)) = item.extra.map(|c| (c, item.amount as u32)) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard || self.obj(c).zcc != zcc {
                    return;
                }
                let owner = self.obj(c).owner;
                self.move_to_under(c, owner);
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                self.obj_mut(c).tapped = true;
                let role = StackItem {
                    targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                    ..item.clone()
                };
                self.run_effect(&role, &[true], Effect::CreateRoleAttached { def, slot: 0 });
            }
            LpPaEffect::EachPlayerTappedTokenGoadedForever(def) => {
                let players: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
                for q in players {
                    self.last_created.clear();
                    self.create_token(q, def);
                    for t in self.last_created.clone() {
                        if self.obj(t).zone == Zone::Battlefield {
                            self.obj_mut(t).tapped = true;
                            let zcc = self.obj(t).zcc;
                            self.goaded.push((t, zcc, u32::MAX, p)); // for the rest of the game
                        }
                    }
                }
            }
            LpPaEffect::RemoveTimeCounterSelf => {
                if self.obj(src).zone == Zone::Battlefield && self.obj(src).time_counters > 0 {
                    self.obj_mut(src).time_counters -= 1;
                }
            }
            LpPaEffect::TokenTapped(def) => {
                self.last_created.clear();
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    if self.obj(t).zone == Zone::Battlefield {
                        self.obj_mut(t).tapped = true;
                    }
                }
            }
            LpPaEffect::ReturnSlotFaceDownForest(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                let owner = self.obj(c).owner;
                self.obj_mut(c).face_down = true;
                self.lppa.forests.push(c);
                self.move_to_under(c, owner);
                if self.obj(c).zone != Zone::Battlefield {
                    self.obj_mut(c).face_down = false;
                    self.lppa.forests.retain(|&x| x != c);
                }
            }
            LpPaEffect::AddManaIfSpellMastery(color, n) => {
                let spells = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.instant || self.def_of(c).types.sorcery)
                    .count();
                if spells >= 2 {
                    self.run_effect(item, legal, Effect::AddMana { color, n });
                }
            }
            LpPaEffect::SearchAnyToHandTwoIfFlashback => {
                let n = if item.flashback { 2 } else { 1 };
                self.lppa_search(item, legal, SearchFor::Any, SearchTo::Hand, n);
            }
            LpPaEffect::FoundToHandOrGraveyard => {
                let Some(c) = self.lppa.found.take() else {
                    return;
                };
                if self.obj(c).zone == Zone::Library {
                    self.lppa.choosing = Some(c);
                    self.ask(p, Decision::May);
                }
            }
            LpPaEffect::BasicsTappedPerCount(count) => {
                let n = self.lppa_count(p, count);
                if n > 0 {
                    let n = n.min(u8::MAX as usize) as u8;
                    self.lppa_search(
                        item,
                        legal,
                        SearchFor::BasicLand,
                        SearchTo::Battlefield { tapped: true },
                        n,
                    );
                }
            }
            LpPaEffect::ScryIfBasicLandTypes { types, scry } => {
                const NAMES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
                let lands: Vec<ObjId> = self.permanents(p).filter(|&x| self.types_of(x).land).collect();
                let k = NAMES
                    .iter()
                    .filter(|n| lands.iter().any(|&l| self.has_subtype(l, n)))
                    .count();
                if k >= types as usize {
                    self.run_effect(item, legal, Effect::Scry { n: scry });
                }
            }
            LpPaEffect::Reflexive(n) => {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(src, p)
                });
            }
            LpPaEffect::BasicOrDeliriumCreatureOrLandToHand => {
                let what = if self.graveyard_card_types(p) >= 4 {
                    SearchFor::CreatureOrLand
                } else {
                    SearchFor::BasicLand
                };
                self.lppa_search(item, legal, what, SearchTo::Hand, 1);
            }
            LpPaEffect::BasicTappedThresholdThree => {
                let n = if self.players[p].graveyard.len() >= 7 {
                    3
                } else {
                    1
                };
                self.lppa_search(
                    item,
                    legal,
                    SearchFor::BasicLand,
                    SearchTo::Battlefield { tapped: true },
                    n,
                );
            }
            LpPaEffect::TokensIfControlSubtype {
                sub,
                at_least,
                def,
                n,
            } => {
                if self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count() >= at_least as usize {
                    for _ in 0..n {
                        self.create_token(p, def);
                    }
                }
            }
            LpPaEffect::TokenIfLandsOrSubtype { sub, at_least, def } => {
                let k = self
                    .permanents(p)
                    .filter(|&x| self.types_of(x).land || self.has_subtype(x, sub))
                    .count();
                if k >= at_least as usize {
                    self.create_token(p, def);
                }
            }
            LpPaEffect::ExileSlotSearchSameName(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to(c, Zone::Exile);
                let n = self.players[p].library.len().min(u8::MAX as usize) as u8;
                if n > 0 {
                    self.lppa_search(item, legal, SearchFor::LpPaSameNameAs(c), SearchTo::Hand, n);
                }
            }
            LpPaEffect::DamageSlotPerNonbasicLands(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let n = self
                    .permanents(q)
                    .filter(|&x| self.types_of(x).land && !self.types_of(x).basic)
                    .count() as i32;
                if n > 0 {
                    self.deal_damage(src, Target::Player(q), n);
                }
            }
            LpPaEffect::ReanimateHasteSacrificeAtEnd(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard || !self.def_of(c).types.creature {
                    return;
                }
                self.move_to_under(c, p);
                if self.obj(c).zone == Zone::Battlefield {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(Keywords::HASTE);
                    o.sacrifice_at_end = true;
                }
            }
            LpPaEffect::DamageSlotGreatestSharedType(slot) => {
                let n = self.lppa_greatest_shared_type(p);
                self.lppa_damage_slot(item, legal, src, slot, n);
            }
            LpPaEffect::EachPlayerLosesThirdRoundedUp => {
                for q in self.apnap() {
                    let life = self.players[q].life;
                    if life > 0 {
                        self.lose_life(q, (life + 2) / 3);
                    }
                }
            }
            LpPaEffect::DamageSlotPerSubtypeYouControl { slot, sub } => {
                let n = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count() as i32;
                self.lppa_damage_slot(item, legal, src, slot, n);
            }
            LpPaEffect::StopUnlessControlSubtype { sub, n } => {
                if self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count() < n as usize {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            LpPaEffect::CopyTokenHasteExileAtEnd(slot) => self.copies_exile_at_end(item, legal, slot, 1),
            LpPaEffect::ActivePlayerMayEndTurn => {
                self.lppa.may_end_turn = true;
                let active = self.active;
                self.ask(active, Decision::May);
                if self.decision.is_none() {
                    self.lppa.may_end_turn = false; // the active player left the game
                }
            }
            LpPaEffect::TapAllCreaturesOfSlotPlayer(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                for c in self.creatures(q).collect::<Vec<_>>() {
                    self.become_tapped(c);
                }
            }
            LpPaEffect::HideawayToHand => {
                if let Some(c) = self.obj(src).hideaway {
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).face_down = false;
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            LpPaEffect::GainControlWhileSourceOnBattlefield(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let before = self.obj(c).controller;
                if self.obj(src).zone == Zone::Battlefield && before != p {
                    let entry = (c, self.obj(c).zcc, src, self.obj(src).zcc, p, before);
                    self.lppa.control_while_on_battlefield.push(entry);
                    let turn = self.turn;
                    let o = self.obj_mut(c);
                    o.controller = p;
                    o.since_turn = turn; // CR 302.6
                }
            }
            LpPaEffect::GoadAllOfSlotPlayer(_) | LpPaEffect::GoadAllOfDamagedPlayer => {
                let who = match e {
                    LpPaEffect::GoadAllOfSlotPlayer(slot) => Who::TargetPlayer(slot),
                    _ => Who::DefendingPlayer,
                };
                let Some(q) = self.players_for(item, legal, who).into_iter().next() else {
                    return;
                };
                let until = self.next_turn_of(p);
                for c in self.creatures(q).collect::<Vec<_>>() {
                    let zcc = self.obj(c).zcc;
                    self.goaded.push((c, zcc, until, p));
                }
            }
            LpPaEffect::ReconfigureAttach(slot) => {
                // CR 701.3: attach the source if it's still on the battlefield.
                let src = item.source;
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if id != src && self.obj(src).zone == Zone::Battlefield {
                        let zcc = self.obj(id).zcc;
                        self.obj_mut(src).attached_to = Some((id, zcc));
                    }
                }
            }
            LpPaEffect::YouChooseBlocksThisCombat => {
                let (turn, k) = (self.turn, self.combats_this_turn);
                self.lppa.block_chooser = Some((p, turn, k));
            }
            LpPaEffect::GainControl(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    // One controller setter for every lane (game/lp_pd.rs, CR 108.4, 302.6, 506.4).
                    self.lppd_give_control(id, p);
                }
            }
            LpPaEffect::ExchangeControl(a, b) => {
                // CR 701.12b: both must still be legal targets.
                if let (Some(x), Some(y)) = (
                    Game::slot_object(item, legal, a),
                    Game::slot_object(item, legal, b),
                ) {
                    // One exchange for every lane (game/lp_pd.rs, CR 701.12b).
                    self.lppd_exchange_control(x, y);
                }
            }
            LpPaEffect::ReturnCreatureMvAtMostXTappedIfXAtLeast(n) => {
                if item.x < n {
                    return;
                }
                let x = item.x as u32;
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && self.def_of(c).cost.mana_value() <= x)
                    .collect();
                if !cards.is_empty() {
                    self.lppa.pick_one_tapped = true;
                    self.ask(
                        p,
                        Decision::PickOneOf {
                            cards,
                            to_hand: false,
                        },
                    );
                }
            }
            LpPaEffect::ReturnAtNextEndStepUnderYou(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let o = self.obj(c);
                    if o.zone == Zone::Graveyard && !self.is_token(c) {
                        // During an end step, "the next end step" is next turn's.
                        let from = if matches!(self.step, Step::End | Step::Cleanup) {
                            self.turn + 1
                        } else {
                            self.turn
                        };
                        self.lppa.end_returns.push((c, o.zcc, p, from));
                    }
                }
            }
            LpPaEffect::ReselectAttack(slot) => {
                if let Some(a) = Game::slot_object(item, legal, slot) {
                    if self.lppa_reselect_actions(a).len() > 2 {
                        // More than one place to attack, besides `No`.
                        self.ask(p, Decision::LpPaReselectAttack { attacker: a });
                    }
                }
            }
            LpPaEffect::BattleCry => {
                let attackers = self
                    .combat
                    .as_ref()
                    .map(|c| c.attackers.clone())
                    .unwrap_or_default();
                for a in attackers.into_iter().filter(|&a| a != src) {
                    let zcc = self.obj(a).zcc;
                    self.until_eot.push(Modifier {
                        obj: a,
                        zcc,
                        power: 1,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpPaEffect::PreventNextCombatDamageToPlayersForTokens { slot, mite } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn, k) = (self.obj(c).zcc, self.turn, self.combats_this_turn);
                    self.lppa.ria_shields.retain(|e| e.4 == turn);
                    self.lppa.ria_shields.push((c, zcc, p, mite, turn, k, None));
                }
            }
            LpPaEffect::ReturnUpToCreaturesTotalMv { n, mv } => {
                self.lppa.dirge = Some((p, n, Vec::new()));
                self.lppa_dirge_next(mv);
            }
            LpPaEffect::OtherTokensMayBecomeCopyOfChosen => {
                if self.permanents(p).filter(|&x| self.is_token(x)).count() >= 2 {
                    self.lppa.copy_tokens_ask = true;
                    self.ask(p, Decision::May);
                    if self.decision.is_none() {
                        self.lppa.copy_tokens_ask = false; // the player left the game
                    }
                }
            }
            LpPaEffect::BecomeCopyOfSlotUntilEotKeepName(slot) => {
                if let Some(card) = Game::slot_object(item, legal, slot) {
                    if self.obj(src).zone == Zone::Battlefield && self.obj(card).zone == Zone::Battlefield {
                        let (zcc, before, of) = (self.obj(src).zcc, self.obj(src).def, self.obj(card).def);
                        self.copy_until_eot.push((src, zcc, before));
                        self.become_copy(src, of);
                        self.obj_mut(src).copy_exceptions = true; // its name, and legendary
                    }
                }
            }
            LpPaEffect::ExchangeControlWithSpell => self.lppa_exchange_with_spell(item),
            LpPaEffect::Earthbend { slot, n } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield && self.types_of(id).land {
                        self.obj_mut(id).eot_creature = Some((u32::MAX, 0, 0, "", Keywords::HASTE));
                        self.add_counters(id, n as i32);
                        if self.def_of(src).lp_pa.earthbend_return_trigger.is_some()
                            && self.obj(id).zone == Zone::Battlefield
                        {
                            let zcc = self.obj(id).zcc;
                            self.lppa.earthbent.push((id, zcc, src, p));
                        }
                    }
                }
            }
            LpPaEffect::ReturnExtraTapped => {
                if let Some(c) = item.extra {
                    if matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) {
                        let owner = self.obj(c).owner;
                        self.move_to_under(c, owner);
                        if self.obj(c).zone == Zone::Battlefield {
                            self.obj_mut(c).tapped = true;
                        }
                    }
                }
            }
            LpPaEffect::ReturnExtraThenAuraAtEndStep => {
                let Some((c, zcc)) = item.extra.map(|c| (c, item.amount as u32)) else {
                    return;
                };
                if !(matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) && self.obj(c).zcc == zcc) {
                    return;
                }
                let owner = self.obj(c).owner;
                self.move_to_under(c, owner);
                if self.obj(c).zone == Zone::Battlefield && self.obj(src).zone == Zone::Graveyard {
                    let from = if matches!(self.step, Step::End | Step::Cleanup) {
                        self.turn + 1
                    } else {
                        self.turn
                    };
                    let (az, cz) = (self.obj(src).zcc, self.obj(c).zcc);
                    self.lppa.end_attach.push((src, az, c, cz, from));
                }
            }
            LpPaEffect::ReturnWithAttachments => self.lppa_return_with_attachments(item, legal),
            LpPaEffect::ExileFoundMayCastIfBargained { mv } => {
                let Some(c) = self.lppa.found.take() else {
                    return;
                };
                if self.obj(c).zone != Zone::Library {
                    return;
                }
                self.move_to(c, Zone::Exile);
                self.w4bugs_exiled_face_down(c, Some(p), None);
                self.shuffle_library(p);
                let limit = FreeLimit::new(mv, w3c_e::W3cECards::Any);
                let castable = item.extra.is_some() && self.w4fc_any(c, limit);
                if castable {
                    self.obj_mut(c).cast_free = true;
                    self.w4fc_allow(&[c], limit);
                    self.free_casts.push(c);
                    self.free_caster = p;
                    self.free_casts_to_hand = true; // "Put the exiled card into your hand if it wasn't cast"
                } else {
                    self.move_to(c, Zone::Hand);
                }
            }
            LpPaEffect::MaySacrificeAnotherCreatureOrPlaneswalker => {
                self.lppa.sacrificed_commander = false;
                if self.lppa_creature_or_walker_options(p, src).is_empty() {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                    return;
                }
                self.lppa.sac_creature_or_walker = true;
                self.ask(p, Decision::MaySacrificeArtifactOrCreature { source: src });
                if self.decision.is_none() {
                    self.lppa.sac_creature_or_walker = false;
                }
            }
            LpPaEffect::DrawIfSacrificedCommander => {
                if std::mem::take(&mut self.lppa.sacrificed_commander) {
                    self.draw(p);
                }
            }
            LpPaEffect::GainAllCommanders => {
                let on: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.is_commander(x))
                    .collect();
                for x in on {
                    self.lppd_give_control(x, p); // the one control setter (game/lp_pd.rs)
                }
                let waiting: Vec<ObjId> = self
                    .command
                    .iter()
                    .copied()
                    .filter(|&x| self.is_commander(x) && self.def_of(x).types.is_permanent())
                    .collect();
                for x in waiting {
                    self.move_to_under(x, p);
                }
            }
            LpPaEffect::LookTopChosenTypeToHandElseGraveyard => {
                let Some(&c) = self.players[p].library.last() else {
                    return;
                };
                let of_type = self
                    .obj(src)
                    .chosen_type
                    .clone()
                    .is_some_and(|t| self.has_subtype(c, &t));
                self.lppa.top_look = Some((c, of_type));
                self.ask(p, Decision::May);
                if self.decision.is_none() {
                    self.lppa.top_look = None;
                }
            }
            LpPaEffect::Ripple(n) => {
                if let Some(spell) = item.extra {
                    if !self.players[p].library.is_empty() {
                        self.lppa.ripple = Some((spell, n));
                        self.ask(p, Decision::May);
                        if self.decision.is_none() {
                            self.lppa.ripple = None;
                        }
                    }
                }
            }
            LpPaEffect::WatchCombatDamage { trigger } => {
                for slot in 0..item.targets.len() as u8 {
                    if let Some(c) = Game::slot_object(item, legal, slot) {
                        let zcc = self.obj(c).zcc;
                        self.lppa.combat_damage_draws.push((c, zcc, src, trigger, p));
                    }
                }
            }
            LpPaEffect::EmblemCastFromHandFree => {
                self.lppa.cast_from_hand_free[p] = true;
                self.lppa.cast_from_hand_free_emblems.push((p, src));
            }
            LpPaEffect::RollDieDraw(sides) => {
                let n = self.roll_die(sides);
                self.draws_with_dredge(vec![(p, n)], false);
            }
            LpPaEffect::ConvergeDrawLose => {
                let x = self.lppa_converge(src);
                if x > 0 {
                    self.draws_with_dredge(vec![(p, x)], false);
                    self.lose_life(p, x as i32);
                }
            }
            LpPaEffect::DoublePowerOfYourSubtype(sub) => {
                let mine: Vec<ObjId> = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).collect();
                for x in mine {
                    let (power, zcc) = (self.power(x), self.obj(x).zcc);
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpPaEffect::OtherCreaturesGetUntilEot(power, toughness) => {
                let others: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| x != src && self.types_of(x).creature)
                    .collect();
                for x in others {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power,
                        toughness,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpPaEffect::ExtraDealsAmountToSlot(slot) => {
                let target = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => Some(Target::Player(q)),
                    Some(&Chosen::Object(id, _)) if legal[slot as usize] => Some(Target::Object(id)),
                    _ => None,
                };
                if let (Some(t), Some(it), true) = (target, item.extra, item.amount > 0) {
                    self.deal_damage(it, t, item.amount); // last known information if it's gone
                }
            }
            LpPaEffect::ReturnSlotToHandAtNextEnd(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        let zcc = self.obj(c).zcc;
                        self.return_to_hand_at_end.push((c, zcc));
                    }
                }
            }
            LpPaEffect::CounterUnlessControllerDiscardsHand(slot) => {
                if let Some(spell) = Game::slot_object(item, legal, slot) {
                    let on_stack = self
                        .items
                        .iter()
                        .any(|i| i.kind == StackKind::Spell && i.source == spell);
                    if on_stack && !self.uncounterable(spell) {
                        let q = self.obj(spell).controller;
                        self.lppa.perplex = Some(spell);
                        self.ask(q, Decision::May);
                        if self.decision.is_none() {
                            self.lppa.perplex = None; // the player left the game
                        }
                    }
                }
            }
            LpPaEffect::SacrificeCreatureIfYouDo => {
                if self.creatures(p).any(|c| c != src) {
                    self.lppa.forced_sacrifice = true;
                    self.ask(p, Decision::SacrificeAnother { source: src });
                    if self.decision.is_none() {
                        self.lppa.forced_sacrifice = false;
                    }
                } else {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            LpPaEffect::EachOpponentWithEmptyHandLoses(n) => {
                for q in self.opponents(p).collect::<Vec<_>>() {
                    if self.players[q].hand.is_empty() {
                        self.lose_life(q, n);
                    }
                }
            }
            LpPaEffect::SacrificeSourceUnlessPay(cost) => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.ask(p, Decision::PayUpkeep { cost, source: src });
                }
            }
            LpPaEffect::RandomEncounter => {
                self.shuffle_library(p);
                let milled = self.mill(p, 4);
                let creatures: Vec<ObjId> = milled
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.creature)
                    .collect();
                for c in creatures {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords: Keywords::HASTE,
                            dies: None,
                        });
                        self.return_to_hand_at_end.push((c, zcc));
                    }
                }
            }
            LpPaEffect::SearchSubtypeAnyNumberToBattlefield(sub) => {
                let n = self.players[p]
                    .library
                    .iter()
                    .filter(|&&c| self.def_of(c).subtypes.iter().any(|s| s == sub))
                    .count();
                if let Some(r) = self.resolving.as_mut() {
                    for _ in 0..n {
                        r.remaining.push_front(Effect::Search {
                            what: SearchFor::Subtype(sub),
                            to: SearchTo::Battlefield { tapped: false },
                            n: 1,
                            kicked_n: None,
                        });
                    }
                }
            }
            LpPaEffect::DamageEqualToBeheldPower(slot) => {
                let n = item.extra.map_or(3, |x| {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.power(x)
                    } else {
                        self.def_of(x).power
                    }
                });
                if let Some(t) = Game::slot_object(item, legal, slot) {
                    if n > 0 {
                        self.deal_damage(src, Target::Object(t), n);
                    }
                }
            }
            LpPaEffect::BecomePrepared => self.become_prepared(src),
            LpPaEffect::GrantBounceAbilityEot(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(c).zcc;
                    self.lppa.knack.push((c, zcc, self.turn));
                }
            }
            LpPaEffect::StormCopyExtra => {
                for _ in 0..item.amount.max(0) {
                    self.run_effect(item, legal, Effect::CopyExtraSpell);
                }
            }
            LpPaEffect::StormEmblem => self.lppa.storm_emblems.push((p, src)),
            LpPaEffect::DrawUpToOpponentsHand => {
                let Some(q) = self.effect_opponent(p, Effect::LaneLpPa(e)) else {
                    return; // asked: this runs again with the answer
                };
                let (theirs, mine) = (self.players[q].hand.len(), self.players[p].hand.len());
                for _ in mine..theirs {
                    self.draw(p);
                }
            }
            LpPaEffect::FiveXDamageToEachTarget => {
                let amount = 5 * item.x as i32;
                for slot in 0..item.targets.len() as u8 {
                    if item.targets[..slot as usize].contains(&item.targets[slot as usize]) {
                        continue; // each target once
                    }
                    self.run_effect(
                        item,
                        legal,
                        Effect::Damage {
                            amount,
                            kicked: None,
                            to: Recipient::Target(slot),
                        },
                    );
                }
            }
            LpPaEffect::CreateTokenXxX { def } => {
                let x = item.x as i32;
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).copy_base_pt = Some((x, x));
                }
            }
            LpPaEffect::SpellUncounterable(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Stack {
                        self.obj_mut(c).cast_uncounterable = true;
                    }
                }
            }
            LpPaEffect::DamageWhatExtraAttacks(n) => {
                if let Some(a) = item.extra {
                    if let Some(t) = self.lppa_attacked_by(a).or_else(|| self.w4bugs_was_attacking(a)) {
                        self.deal_damage(src, t, n);
                    }
                }
            }
            LpPaEffect::InstantsSorceriesGainFlashback => {
                for c in self.players[p].graveyard.clone() {
                    let t = self.def_of(c).types;
                    if t.instant || t.sorcery {
                        self.obj_mut(c).flashback_eot = true;
                    }
                }
            }
            LpPaEffect::SearchTappedPerSlotsDestroyed { slots, what } => {
                let n = (0..slots as usize)
                    .filter(|&k| match item.targets.get(k) {
                        Some(&Chosen::Object(id, zcc)) if legal.get(k).copied().unwrap_or(false) => {
                            self.obj(id).zcc != zcc || self.obj(id).zone != Zone::Battlefield
                        }
                        _ => false,
                    })
                    .count() as u8;
                if n > 0 {
                    self.ask(
                        item.controller,
                        Decision::Search {
                            what,
                            to: SearchTo::Battlefield { tapped: true },
                            left: n,
                        },
                    );
                }
            }
            LpPaEffect::BecomeCreatureForm {
                slot,
                subtype,
                pt,
                colors,
            } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let change = TypeChange {
                            turn: u32::MAX,
                            base_pt: Some(pt),
                            colors: Some(colors),
                            lose_abilities: true,
                            creature: true,
                            creature_form: Some(subtype),
                            ..TypeChange::default()
                        };
                        self.add_type_change(id, change);
                    }
                }
            }
            LpPaEffect::DestroyEachMvAtMostX { nonland } => {
                let x = item.x as u32;
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.types_of(c);
                        let kind = if nonland {
                            !t.land
                        } else {
                            t.artifact || t.creature || t.enchantment
                        };
                        kind && self.def_of(c).cost.mana_value() <= x
                    })
                    .collect();
                for c in doomed {
                    self.destroy(c);
                }
            }
            LpPaEffect::DestroyAllCreaturesGainPerDestroyed => {
                let n = self.lppa_destroy_all_creatures();
                if n > 0 {
                    self.gain_life(p, n);
                }
            }
            LpPaEffect::DestroyAllCreaturesThenTokenXxX { def } => {
                let n = self.lppa_destroy_all_creatures();
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).copy_base_pt = Some((n, n));
                }
            }
            LpPaEffect::EachPoisonedOpponentLoses { poison, n } => {
                for q in self.opponents(p) {
                    if self.players[q].poison >= poison as i32 {
                        self.lose_life(q, n as i32);
                    }
                }
            }
            LpPaEffect::TokensManaSpentXxXPerPoisonedOpponent { def, poison } => {
                let x = self.obj(src).mana_spent as i32;
                let extra = self
                    .opponents(p)
                    .into_iter()
                    .filter(|&q| self.players[q].poison >= poison as i32)
                    .count();
                for _ in 0..1 + extra {
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).copy_base_pt = Some((x, x));
                    }
                }
            }
            LpPaEffect::TopLandsTappedProliferateShort { n, up_to } => {
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .rev()
                    .take(n as usize)
                    .copied()
                    .collect();
                self.lppa.expand_sphere = Some((0, up_to));
                if up_to > 0 && cards.iter().any(|&c| self.def_of(c).types.land) {
                    self.ask(
                        p,
                        Decision::PutFromAmong {
                            cards,
                            left: up_to,
                            noncreature_nonland: false,
                            max_mv: None,
                            rest_to_hand: false,
                        },
                    );
                } else {
                    self.put_among_rest(p, cards, false);
                    self.lppa_expand_done();
                }
            }
            LpPaEffect::RevokerChooseName => {
                let mut seen: Vec<String> = Vec::new();
                let mut cards = Vec::new();
                let commanders: Vec<ObjId> = self.command.clone();
                for c in self.battlefield.clone().into_iter().chain(commanders) {
                    let name = self.def_of(c).name.clone();
                    if !self.def_of(c).types.land && !self.is_token(c) && !seen.contains(&name) {
                        seen.push(name);
                        cards.push(c);
                    }
                }
                if !cards.is_empty() {
                    self.lppa.revoker_pick = Some(src);
                    self.ask(
                        p,
                        Decision::PickOneOf {
                            cards,
                            to_hand: false,
                        },
                    );
                }
            }
            LpPaEffect::GrantIfControlPowerAtLeast {
                slot,
                power,
                keywords,
            } => {
                if self.creatures(p).any(|c| self.power(c) >= power) {
                    self.run_effect(item, legal, Effect::Grant { slot, keywords });
                }
            }
            LpPaEffect::TokensWithHasteEot { def, n } => {
                self.run_effect(
                    item,
                    legal,
                    Effect::CreateToken {
                        who: Who::You,
                        def,
                        n,
                    },
                );
                for c in self.last_created.clone() {
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords: Keywords::HASTE,
                            dies: None,
                        });
                    }
                }
            }
            LpPaEffect::HandAwayDrawThatMany { shuffle, each } => {
                let players: Vec<PlayerId> = if each {
                    std::iter::once(p).chain(self.opponents(p)).collect()
                } else {
                    vec![p]
                };
                let mut counts = Vec::new();
                for &q in &players {
                    let hand = self.players[q].hand.clone();
                    counts.push(hand.len());
                    for c in hand {
                        self.move_to(c, if shuffle { Zone::Library } else { Zone::Graveyard });
                    }
                    if shuffle {
                        self.shuffle_library(q);
                    }
                }
                for (&q, n) in players.iter().zip(counts) {
                    for _ in 0..n {
                        self.draw(q);
                    }
                }
            }
            LpPaEffect::ExileExtraFromGraveyard => {
                if let Some(c) = item.extra {
                    if self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            LpPaEffect::ExileYourCreaturesUntilNextCombat => {
                for c in self.creatures(p).collect::<Vec<_>>() {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let zcc = self.obj(c).zcc;
                        self.lppa.legion.push((c, zcc));
                    }
                }
            }
            LpPaEffect::FlashThisTurn => {
                let turn = self.turn;
                self.lppa.flash_turns.retain(|&(_, t)| t == turn);
                if !self.lppa.flash_turns.contains(&(p, turn)) {
                    self.lppa.flash_turns.push((p, turn));
                }
            }
            LpPaEffect::TokensPerOpponentArtifactOrEnchantment(def) => {
                let n = self
                    .opponents_permanents(p)
                    .filter(|&x| {
                        let t = self.types_of(x);
                        t.artifact || t.enchantment
                    })
                    .count();
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            LpPaEffect::DestroySlotControllerDrawsIfDestroyed(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let (q, zcc) = (self.obj(c).controller, self.obj(c).zcc);
                    self.run_effect(item, legal, Effect::Destroy(slot));
                    if self.obj(c).zcc != zcc || self.obj(c).zone != Zone::Battlefield {
                        self.draws_with_dredge(vec![(q, 1)], false);
                    }
                }
            }
            LpPaEffect::DamageSourcePowerAnyTarget(slot) => {
                let power = if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                let target = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => Some(Target::Player(q)),
                    Some(&Chosen::Object(id, _)) if legal[slot as usize] => Some(Target::Object(id)),
                    _ => None,
                };
                if let (Some(t), true) = (target, power > 0) {
                    self.deal_damage(src, t, power);
                }
            }
            LpPaEffect::SlotPowerToEachOtherCreatureAndOpponent(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let power = self.power(c);
                    if power > 0 {
                        let others: Vec<ObjId> = self
                            .seats()
                            .flat_map(|q| self.creatures(q).collect::<Vec<_>>())
                            .filter(|&x| x != c)
                            .collect();
                        for x in others {
                            self.deal_damage(c, Target::Object(x), power);
                        }
                        for q in self.opponents(p) {
                            self.deal_damage(c, Target::Player(q), power);
                        }
                    }
                }
            }
            LpPaEffect::MayPutCreatureFromHandMvChargeCounters => {
                let mv = self.obj(src).kind_counters.max(0) as u32;
                let fits = |x: ObjId| self.def_of(x).types.creature && self.def_of(x).cost.mana_value() == mv;
                if self.players[p].hand.iter().any(|&x| fits(x)) {
                    self.lppa.vial_mv = Some(mv);
                    self.ask(p, Decision::MayCreatureFromHand);
                    if self.decision.is_none() {
                        self.lppa.vial_mv = None; // the player left the game
                    }
                }
            }
            LpPaEffect::SlotControllerDrawsX(slot) => {
                // Read while the creature is still on the battlefield (its damage was dealt first;
                // state-based actions haven't been checked).
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(c).controller;
                    if item.x > 0 {
                        self.draws_with_dredge(vec![(q, item.x as u32)], false);
                    }
                }
            }
            LpPaEffect::NoteProliferated => self.lppa.proliferated = Some((p, Vec::new())),
            LpPaEffect::PhaseOutChosenProliferated => {
                if self.lppa_phase_out_options(&[]).is_empty() {
                    self.lppa.proliferated = None;
                    return;
                }
                self.lppa.phase_out_choosing = true;
                let d = Decision::Proliferate {
                    picked: Vec::new(),
                    players: [false; MAX_SEATS],
                    rounds: 0,
                };
                self.ask(p, d);
                if self.decision.is_none() {
                    self.lppa.phase_out_choosing = false; // the player left the game
                    self.lppa.proliferated = None;
                }
            }
            LpPaEffect::ChargeCounter(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.obj_mut(c).kind_counters += 1;
                }
            }
            LpPaEffect::TransformYourIncubators => {
                let incubators: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.is_token(x) && self.has_subtype(x, "Incubator"))
                    .collect();
                for c in incubators {
                    let mut it = item.clone();
                    it.source = c;
                    self.run_effect(&it, legal, Effect::TransformSelf);
                }
            }
            LpPaEffect::DestroyOthersExceptArtifactsLandsPhyrexians => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| x != src)
                    .filter(|&x| {
                        let t = self.types_of(x);
                        !t.artifact && !t.land && !self.has_subtype(x, "Phyrexian")
                    })
                    .collect();
                for x in doomed {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.destroy(x);
                    }
                }
            }
            LpPaEffect::ReconfigureUnattach => {
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield {
                    self.obj_mut(src).attached_to = None; // a creature again (CR 702.151b)
                }
            }
            LpPaEffect::OpponentsBlockWithOneThisCombat => {
                let turn = self.turn;
                self.lppa.one_blocker.retain(|e| e.1 == turn);
                self.lppa.one_blocker.push((p, turn));
            }
            LpPaEffect::StopUnlessAmountAtLeast(n) => {
                if item.amount < n {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            LpPaEffect::IncubateN { def, n } => self.lppa_incubate(p, def, n),
            LpPaEffect::IncubateCreatureCardsInGraveyard(def) => {
                let n = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.creature)
                    .count() as i32;
                self.lppa_incubate(p, def, n);
            }
            LpPaEffect::IncubateSourcePower(def) => {
                let o = self.obj(src);
                let n = if o.zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    o.last_power
                };
                self.lppa_incubate(p, def, n.max(0));
            }
            LpPaEffect::IncubateNXTimes { def, n } => {
                for _ in 0..self.obj(src).x {
                    self.lppa_incubate(p, def, n);
                }
            }
            LpPaEffect::TransformSlot(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let mut it = item.clone();
                    it.source = c;
                    self.run_effect(&it, legal, Effect::TransformSelf);
                }
            }
            LpPaEffect::CreateTokenPerOpponent(def) => {
                for _ in 0..self.opponents(p).len() {
                    self.run_effect(
                        item,
                        legal,
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n: 1,
                        },
                    );
                }
            }
            LpPaEffect::GainLifeX => {
                self.gain_life(p, item.x as i32);
            }
            LpPaEffect::ExileAllCreaturesIncubate(def) => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature)
                    .collect();
                let mut n = 0;
                for x in all {
                    self.move_to(x, Zone::Exile);
                    if self.obj(x).zone == Zone::Exile || self.is_token(x) {
                        n += 1;
                    }
                }
                self.lppa_incubate(p, def, n);
            }
            LpPaEffect::MayExileElfCardFromYourGraveyard => {
                if self.lppa_elf_card_in_graveyard(p) {
                    self.ask(
                        p,
                        Decision::ExileFromGraveyard {
                            left: 1,
                            creature_only: false,
                            started: false,
                        },
                    );
                } else if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear(); // "If you do": nothing to exile
                }
            }
        }
    }

    /// `n` tokens `def` for the controller, as `Effect::CreateToken` makes them (replacements and
    /// "whenever a token enters" included).
    fn lppa_tokens(&mut self, item: &StackItem, legal: &[bool], def: usize, n: usize) {
        if n > 0 {
            let n = n.min(255) as u8;
            self.run_effect(
                item,
                legal,
                Effect::CreateToken {
                    who: Who::You,
                    def,
                    n,
                },
            );
        }
    }

    /// An Elf card (changelings included) in `p`'s graveyard.
    fn lppa_elf_card_in_graveyard(&self, p: PlayerId) -> bool {
        self.players[p]
            .graveyard
            .iter()
            .any(|&c| self.has_subtype(c, "Elf"))
    }

    /// Creakwood Safewright: "if there is an Elf card in your graveyard and this creature has a
    /// -1/-1 counter on it" (checked as it triggers and as it resolves, CR 603.4).
    pub(super) fn lppa_elf_and_minus_counter(&self, source: ObjId, controller: PlayerId) -> bool {
        self.lppa_elf_card_in_graveyard(controller)
            && self.obj(source).zone == Zone::Battlefield
            && self.obj(source).counters < 0
    }

    /// Harmonized Crescendo's type, chosen as `card` resolves: draws a card for each permanent its
    /// controller controls of that type. False for any other "choose a creature type".
    pub(super) fn lppa_crescendo_type_chosen(&mut self, card: ObjId, t: &str) -> bool {
        let resolving = self.resolving.as_ref().is_some_and(|r| r.item.source == card);
        if !resolving || !self.def_of(card).lp_pa.draw_per_chosen_type {
            return false;
        }
        let p = self.resolving.as_ref().expect("resolving").item.controller;
        let n = self.permanents(p).filter(|&x| self.has_subtype(x, t)).count();
        for _ in 0..n {
            self.draw(p);
        }
        true
    }

    /// `Decision::ExileFromGraveyard`'s picks: only Elf cards while Trystan, Penitent Culler's
    /// trigger resolves; any card otherwise (unchanged).
    pub(super) fn lppa_graveyard_exile_ok(&self, c: ObjId) -> bool {
        let trystan = self
            .resolving
            .as_ref()
            .is_some_and(|r| self.def_of(r.item.source).lp_pa.exile_elf_card);
        !trystan || self.has_subtype(c, "Elf")
    }

    /// Champions of the Perfect's cast options: one `CastWith` for each `sub` permanent `p` controls
    /// and each `sub` card in `p`'s hand other than the spell itself.
    pub(super) fn lppa_behold_options(&self, p: PlayerId, c: ObjId, sub: &str) -> Vec<(Action, CastMode)> {
        let mine = self.permanents(p).filter(|&x| self.has_subtype(x, sub));
        let in_hand = self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&x| x != c && self.has_subtype(x, sub));
        mine.chain(in_hand)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|x| (Action::CastWith(c, x), CastMode::with(x)))
            .collect()
    }

    /// As Champions of the Perfect's costs are paid: exiles the beheld card `x` and remembers it.
    /// False (nothing done) for any other spell.
    pub(super) fn lppa_behold_exile(&mut self, card: ObjId, x: Option<ObjId>) -> bool {
        if let Some(ExtraCost::LpPaMayBehold(_)) = &self.def_of(card).extra_cost {
            return true; // Dragon's Fire: only revealed or chosen
        }
        let (Some(ExtraCost::LpPaBeholdAndExile(_)), Some(x)) = (&self.def_of(card).extra_cost, x) else {
            return false;
        };
        if matches!(self.obj(x).zone, Zone::Battlefield | Zone::Hand) {
            self.move_to(x, Zone::Exile);
            if self.obj(x).zone == Zone::Exile {
                let zcc = self.obj(x).zcc;
                self.lppa.beheld.push((card, x, zcc));
            }
        }
        true
    }

    /// Permanent `id` left the battlefield (it was object `left_zcc`): Kaya's Ghostform's "when
    /// enchanted permanent dies or is put into exile" and Not Dead After All's granted "when this
    /// creature dies" (leaves-the-battlefield abilities look back, CR 603.10a).
    pub(super) fn lppa_left_battlefield(&mut self, id: ObjId, left_zcc: u32) {
        let to = self.obj(id).zone;
        let now_zcc = self.obj(id).zcc;
        // A face-down Forest is turned face up as it leaves (CR 708.9); it's a card again.
        if !self.lppa.forests.is_empty() {
            self.lppa.forests.retain(|&x| x != id);
        }
        if matches!(to, Zone::Graveyard | Zone::Exile) {
            let auras: Vec<(ObjId, usize)> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&a| self.obj(a).attached_to == Some((id, left_zcc)) && !self.lost_abilities(a))
                .filter(|&a| {
                    // Necrogen Communion: only "when enchanted creature dies".
                    !self.def_of(a).lp_pa.ghostform_dies_only
                        || (to == Zone::Graveyard && self.def_of(id).types.creature)
                })
                .filter_map(|a| self.def_of(a).lp_pa.ghostform_trigger.map(|n| (a, n)))
                .collect();
            for (a, n) in auras {
                let controller = self.obj(a).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    amount: now_zcc as i32,
                    ..Game::casting(a, controller)
                });
            }
        }
        if !self.lppa.rivaz_cast.is_empty() {
            self.lppa_rivaz_left(id, left_zcc, to, now_zcc);
        }
        let turn = self.turn;
        let dies = to == Zone::Graveyard && self.def_of(id).types.creature;
        let granted: Vec<ObjId> = self
            .lppa
            .not_dead
            .iter()
            .filter(|e| dies && e.0 == id && e.1 == left_zcc && e.2 == turn)
            .map(|e| e.3)
            .collect();
        for src in granted {
            let Some(n) = self.def_of(src).lp_pa.not_dead_trigger else {
                continue;
            };
            // The creature's own ability: its controller as it died controls the trigger.
            let controller = self.obj(id).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                amount: now_zcc as i32,
                ..Game::casting(src, controller)
            });
        }
    }

    /// `p` played card `c` (cast it, or played it as a land): Rendmaw's "whenever you play a card
    /// with two or more card types" (CR 205.2a; Kindred counts).
    pub(super) fn lppa_card_played(&mut self, p: PlayerId, c: ObjId) {
        let t = self.def_of(c).types;
        let kinds = [
            t.land,
            t.creature,
            t.artifact,
            t.enchantment,
            t.instant,
            t.sorcery,
            t.planeswalker,
            t.battle,
            self.def_of(c).lp_pa.kindred,
        ];
        if kinds.iter().filter(|&&b| b).count() < 2 {
            return;
        }
        let rendmaws: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).lp_pa.play_two_types_trigger.map(|n| (x, n)))
            .collect();
        for (x, n) in rendmaws {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, p)
            });
        }
    }

    /// Sting: the creature `src` is attached to is blocking, or blocked by, a creature with one of
    /// `subs` (CR 509.1h, 506.4).
    pub(super) fn lppa_attached_fights_subtype(&self, src: ObjId, subs: &[&str]) -> bool {
        let Some((c, z)) = self.obj(src).attached_to else {
            return false;
        };
        if self.obj(c).zcc != z {
            return false;
        }
        let of = |x: ObjId| subs.iter().any(|s| self.has_subtype(x, s));
        self.combat.as_ref().is_some_and(|k| {
            k.blocks
                .iter()
                .any(|&(b, a)| k.w4bugs_blocks_now(b, a) && ((b == c && of(a)) || (a == c && of(b))))
        })
    }

    /// An impending spell `card` cast for its impending cost, about to enter (CR 702.176a).
    pub(super) fn lppa_impending_cast(&mut self, card: ObjId) {
        if self.def_of(card).lp_pa.impending > 0 {
            self.lppa.impending_cast.push(card);
        }
    }

    /// `id` is entering: if its impending cost was paid, it enters with its time counters.
    pub(super) fn lppa_impending_enters(&mut self, id: ObjId, controller: PlayerId) {
        let Some(i) = self.lppa.impending_cast.iter().position(|&x| x == id) else {
            return;
        };
        self.lppa.impending_cast.remove(i);
        let n = self.def_of(id).lp_pa.impending as i32;
        let n = self.vorinclex_scale(controller, n).clamp(0, 255) as u8;
        self.obj_mut(id).time_counters = n;
        self.counters_placed(controller, n as i32);
        let zcc = self.obj(id).zcc;
        let live: Vec<(ObjId, u32)> = self
            .lppa
            .impending
            .iter()
            .copied()
            .filter(|e| self.obj(e.0).zcc == e.1)
            .collect();
        self.lppa.impending = live;
        self.lppa.impending.push((id, zcc));
    }

    /// Impending: its cost was paid and it still has a time counter, so it isn't a creature.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_impending_now(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield && o.time_counters > 0 && self.lppa.impending.contains(&(id, o.zcc))
    }

    /// Runs `Effect::Search` for up to `n` `what` cards to `to`.
    fn lppa_search(&mut self, item: &StackItem, legal: &[bool], what: SearchFor, to: SearchTo, n: u8) {
        let search = Effect::Search {
            what,
            to,
            n,
            kicked_n: None,
        };
        self.run_effect(item, legal, search);
    }

    /// The N of `LpPaEffect::BasicsTappedPerCount` for `p`.
    fn lppa_count(&self, p: PlayerId, count: LpPaCount) -> usize {
        match count {
            LpPaCount::TappedCreatures => self.creatures(p).filter(|&x| self.obj(x).tapped).count(),
            LpPaCount::GreatestPower => {
                self.creatures(p).map(|x| self.power(x)).max().unwrap_or(0).max(0) as usize
            }
            LpPaCount::DifferentPowers => {
                let mut powers: Vec<i32> = self.creatures(p).map(|x| self.power(x)).collect();
                powers.sort_unstable();
                powers.dedup();
                powers.len()
            }
            LpPaCount::Lands => self.permanents(p).filter(|&x| self.types_of(x).land).count(),
        }
    }

    /// Damage `n` from `src` to the target in `slot`, if it's still legal.
    fn lppa_damage_slot(&mut self, item: &StackItem, legal: &[bool], src: ObjId, slot: u8, n: i32) {
        if n <= 0 || !legal.get(slot as usize).copied().unwrap_or(false) {
            return;
        }
        let to = match item.targets.get(slot as usize) {
            Some(&Chosen::Player(q)) => Target::Player(q),
            Some(&Chosen::Object(id, _)) => Target::Object(id),
            None => return,
        };
        self.deal_damage(src, to, n);
    }

    /// Basalt Ravager: the greatest number of creatures `p` controls that share a creature type.
    fn lppa_greatest_shared_type(&self, p: PlayerId) -> i32 {
        let creatures: Vec<ObjId> = self.creatures(p).collect();
        let mut types: Vec<String> = Vec::new();
        for &c in &creatures {
            for t in &self.def_of(c).subtypes {
                if !types.contains(t) {
                    types.push(t.clone());
                }
            }
        }
        let best = types
            .iter()
            .map(|t| creatures.iter().filter(|&&c| self.has_subtype(c, t)).count())
            .max()
            .unwrap_or(0);
        // Changelings share every type with each other (CR 702.73a).
        let changelings = creatures.iter().filter(|&&c| self.def_of(c).changeling).count();
        best.max(changelings) as i32
    }

    /// Academy Elite: +1/+1 counters it enters with (the instant and sorcery cards in all
    /// graveyards).
    pub(super) fn lppa_enter_bonus(&self, id: ObjId) -> i32 {
        let chef = if self.lppa.watch.is_empty() {
            0
        } else {
            self.lppa_master_chef_bonus(id)
        };
        if !self.def_of(id).lp_pa.enters_counters_per_graveyard_spells {
            return chef;
        }
        chef + self.lppa_graveyard_spells_bonus()
    }

    /// Master Chef: the extra +1/+1 counters `id` enters with. Each Master Chef gives the commander
    /// creatures its controller owns both abilities: a commander creature entering gets one, and
    /// each other creature entering gets one per such commander its controller controls.
    fn lppa_master_chef_bonus(&self, id: ObjId) -> i32 {
        if !self.types_of(id).creature {
            return 0;
        }
        let controller = self.obj(id).controller;
        let mut n = 0;
        for &x in &self.lppa.watch {
            if self.obj(x).zone != Zone::Battlefield
                || x == id
                || !self.def_of(x).lp_pa.commanders_enter_counters
                || self.lost_abilities(x)
            {
                continue;
            }
            let you = self.obj(x).controller;
            if self.is_commander(id) && self.obj(id).owner == you {
                n += 1;
            }
            n += self
                .creatures(controller)
                .filter(|&k| k != id && self.is_commander(k) && self.obj(k).owner == you)
                .count() as i32;
        }
        n
    }

    fn lppa_graveyard_spells_bonus(&self) -> i32 {
        self.seats()
            .flat_map(|q| self.players[q].graveyard.iter())
            .filter(|&&c| self.def_of(c).types.instant || self.def_of(c).types.sorcery)
            .count() as i32
    }

    /// Flame of Anor: its two-mode combinations only with a Wizard as you cast it.
    pub(super) fn lppa_mode_ok(&self, p: PlayerId, def: &CardDef, m: usize) -> bool {
        match def.lp_pa.modes_from_need_subtype {
            Some((from, sub)) if m >= from => self.permanents(p).any(|x| self.has_subtype(x, sub)),
            _ => true,
        }
    }

    /// Creature `id` entered under `p`'s control: Inalla's eminence, from the command zone or the
    /// battlefield ("another nontoken Wizard you control").
    pub(super) fn lppa_creature_entered(&mut self, p: PlayerId, id: ObjId) {
        if self.is_token(id) || !self.has_subtype(id, "Wizard") {
            return;
        }
        let sources: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .chain(
                self.command
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).owner == p && self.obj(x).zone == Zone::Command),
            )
            .filter(|&x| x != id)
            .filter_map(|x| {
                self.def_of(x)
                    .lp_pa
                    .eminence_wizard_enters_trigger
                    .map(|n| (x, n))
            })
            .collect();
        let zcc = self.obj(id).zcc;
        for (x, n) in sources {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: vec![Chosen::Object(id, zcc)],
                ..Game::casting(x, p)
            });
        }
    }

    /// Puts permanent `id` on the bottom of its owner's library (a cost).
    pub(super) fn lppa_to_library_bottom(&mut self, id: ObjId) {
        let owner = self.obj(id).owner;
        self.move_to(id, Zone::Library);
        let lib = &mut self.players[owner].library;
        if lib.last() == Some(&id) {
            lib.pop();
            lib.insert(0, id);
        }
    }

    /// Sower of Temptation: control lasts while the source remains on the battlefield.
    pub(super) fn lppa_control_while(&mut self) {
        let mut keep = Vec::new();
        for e in std::mem::take(&mut self.lppa.control_while_on_battlefield) {
            let (id, zcc, src, src_zcc, _, before) = e;
            let o = self.obj(id);
            if o.zcc != zcc || o.zone != Zone::Battlefield {
                continue; // it left: the effect ends
            }
            let s = self.obj(src);
            if s.zcc == src_zcc && s.zone == Zone::Battlefield {
                keep.push(e);
            } else {
                let turn = self.turn;
                let o = self.obj_mut(id);
                o.controller = before;
                o.since_turn = turn;
            }
        }
        self.lppa.control_while_on_battlefield = keep;
    }

    /// Ringsight: the colors of the legendary creatures `p` controls.
    pub(super) fn lppa_legendary_colors(&self, p: PlayerId) -> SearchFor {
        let mut cs = [false; 5];
        for x in self.creatures(p) {
            if self.types_of(x).legendary {
                for (c, has) in cs.iter_mut().zip(self.colors_of(x)) {
                    *c |= has;
                }
            }
        }
        SearchFor::LpPaColors(cs)
    }

    /// Eclipsed Realms: "Spend this mana only to cast a spell of the chosen type or activate an
    /// ability of a source of the chosen type" (CR 106.6, 205.3).
    pub(super) fn lppa_chosen_type_mana_ok(&self, spell: PayFor, t: &str) -> bool {
        match spell {
            PayFor::Spell(c) => self.has_subtype(c, t),
            PayFor::Ability(src) => self.has_subtype(src, t),
            PayFor::Other | PayFor::OmenSpell(_) => false,
        }
    }

    /// Maralen's permission for exiled card `c` (true for a card it didn't exile): `p` controls
    /// that Maralen, it's still the same object, no spell was cast with it this turn, and `c`'s
    /// mana value is at most the Elves and Faeries `p` controls.
    pub(super) fn lppa_maralen_allows(&self, p: PlayerId, c: ObjId) -> bool {
        let turn = self.turn;
        let Some(&(_, m, zcc, t)) = self.lppa.maralen.iter().find(|e| e.0 == c) else {
            return true;
        };
        if t != turn || !self.obj(c).cast_free {
            // An older entry, or a card cast as an Adventure and exiled again: its own permission.
            return true;
        }
        let o = self.obj(m);
        if o.zone != Zone::Battlefield || o.zcc != zcc || o.controller != p || self.lost_abilities(m) {
            return false;
        }
        if self
            .lppa
            .maralen_used
            .iter()
            .any(|&(x, z, u)| x == m && z == zcc && u == turn)
        {
            return false;
        }
        let limit = FreeLimit::new(self.lppa_maralen_kin(p), w3c_e::W3cECards::Any);
        self.w4fc_any(c, limit) // a spell: any half or face of it
    }

    /// The Elves and Faeries `p` controls.
    fn lppa_maralen_kin(&self, p: PlayerId) -> u32 {
        self.creatures(p)
            .filter(|&x| self.has_subtype(x, "Elf") || self.has_subtype(x, "Faerie"))
            .count() as u32
    }

    /// The greatest mana value of a spell cast from `c`, if a Maralen exiled it this turn.
    pub(super) fn lppa_maralen_cap(&self, c: ObjId) -> Option<u32> {
        let exiled = self.lppa.maralen.iter().any(|e| e.0 == c && e.3 == self.turn);
        let (p, _) = self.obj(c).playable.filter(|_| exiled)?;
        Some(self.lppa_maralen_kin(p))
    }

    /// A spell `card` cast by `p`: if it was exiled with a Maralen this turn, that Maralen's "once
    /// each turn" is used. `half`: it was cast as its Adventure or Omen, without the card's subtypes.
    pub(super) fn lppa_spell_cast(&mut self, p: PlayerId, card: ObjId, half: bool) {
        if half || !self.has_subtype(card, "Phyrexian") {
            self.lppa.nonphyrexian_cast_turn[p] = self.turn; // Phyrexian Censor
        }
        self.lppa_card_played(p, card); // Rendmaw
                                        // Reflections of Littjara: "whenever you cast a spell of the chosen type, copy that spell".
        let reflections: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .filter(|&x| {
                self.obj(x)
                    .chosen_type
                    .as_ref()
                    .is_some_and(|t| self.has_subtype(card, t))
            })
            .filter_map(|x| {
                self.def_of(x)
                    .lp_pa
                    .copy_chosen_type_spell_trigger
                    .map(|n| (x, n))
            })
            .collect();
        for (x, n) in reflections {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                ..Game::casting(x, p)
            });
        }
        // Brimaz: "whenever you cast a Phyrexian creature spell".
        if !self.lppa.watch.is_empty() {
            self.lppa_cast_triggers(p, card); // The Lord of Pain, Lozhan (pool-grow round 4)
        }
        if !self.lppa.watch.is_empty() && self.types_of(card).creature {
            let brimaz: Vec<(ObjId, usize)> = self
                .lppa
                .watch
                .clone()
                .into_iter()
                .filter(|&x| self.obj(x).controller == p)
                .filter(|&x| !self.lost_abilities(x))
                .filter_map(|x| {
                    let (n, sub) = self.def_of(x).lp_pa.cast_subtype_creature_trigger?;
                    self.has_subtype(card, sub).then_some((x, n))
                })
                .collect();
            for (x, n) in brimaz {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    ..Game::casting(x, p)
                });
            }
        }
        let turn = self.turn;
        let Some(&(_, m, zcc, _)) = self
            .lppa
            .maralen
            .iter()
            .find(|e| e.0 == card && e.3 == turn && self.obj(card).from_exile)
        else {
            return;
        };
        self.lppa.maralen.retain(|e| e.0 != card);
        self.lppa.maralen_used.retain(|e| e.2 == turn);
        self.lppa.maralen_used.push((m, zcc, turn));
    }

    /// Incubate `n` (CR 701.53): `p` creates the Incubator token `def` with `n` +1/+1 counters.
    fn lppa_incubate(&mut self, p: PlayerId, def: usize, n: i32) {
        self.create_token(p, def);
        for t in self.last_created.clone() {
            if n > 0 && self.obj(t).zone == Zone::Battlefield {
                self.add_counters(t, n);
            }
        }
    }

    /// Toxic granted to `id` by attached Equipment and Auras (Prosthetic Injector, Necrogen
    /// Communion), added in `Game::toxic_of`.
    pub(super) fn lppa_attached_toxic(&self, id: ObjId) -> i32 {
        let zcc = self.obj(id).zcc;
        self.lppa
            .watch
            .iter()
            .filter(|&&a| self.obj(a).attached_to == Some((id, zcc)))
            .filter(|&&a| self.def_of(a).lp_pa.attached_toxic > 0 && !self.lost_abilities(a))
            .map(|&a| self.def_of(a).lp_pa.attached_toxic as i32)
            .sum()
    }

    /// A creature `id` died under `p`'s control, with subtypes `last` (as it last existed, the
    /// ones a `Condition::LpPaSubtypeDiedUnderYouThisTurn` asked about): Brimaz.
    pub(super) fn lppa_creature_died(&mut self, id: ObjId, p: PlayerId, last: &[&'static str]) {
        if !self.lppa.counter_deaths.is_empty() {
            // Marchesa: "return that card", the card now in the graveyard.
            let zcc = self.obj(id).zcc;
            for (c, m, n, k) in std::mem::take(&mut self.lppa.counter_deaths) {
                if c == id && self.obj(id).zone == Zone::Graveyard {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        targets: vec![Chosen::Object(id, zcc)],
                        ..Game::casting(m, k)
                    });
                }
            }
        }
        if last.is_empty() {
            return;
        }
        let turn = self.turn;
        self.lppa.subtype_deaths.retain(|e| e.0 == turn);
        for &sub in last {
            self.lppa.subtype_deaths.push((turn, p, sub));
        }
    }

    /// Whether a creature with subtype `sub` died under `p`'s control this turn.
    pub(super) fn lppa_subtype_died(&self, p: PlayerId, sub: &str) -> bool {
        self.lppa
            .subtype_deaths
            .iter()
            .any(|e| e.0 == self.turn && e.1 == p && e.2 == sub)
    }

    /// `id` just transformed: Norn's Inquisitor's "whenever a permanent you control transforms into
    /// a Phyrexian, put a +1/+1 counter on it".
    pub(super) fn lppa_transformed(&mut self, id: ObjId) {
        if self.lppa.watch.is_empty()
            || self.obj(id).zone != Zone::Battlefield
            || !self.has_subtype(id, "Phyrexian")
        {
            return;
        }
        let p = self.obj(id).controller;
        let zcc = self.obj(id).zcc;
        let hits: Vec<(ObjId, usize)> = self
            .lppa
            .watch
            .clone()
            .into_iter()
            .filter(|&x| self.obj(x).controller == p)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| {
                self.def_of(x)
                    .lp_pa
                    .transforms_into_phyrexian_trigger
                    .map(|n| (x, n))
            })
            .collect();
        for (x, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: vec![Chosen::Object(id, zcc)],
                ..Game::casting(x, p)
            });
        }
    }

    /// Whether a Baeloth goads `id`, out of line for `is_goaded` (hot); called only with a watched
    /// card in play.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_goaded(&self, id: ObjId) -> bool {
        self.lppa_goaders(id).next().is_some()
    }

    /// The Baeloths goading `id`: each Baeloth Barrityl's controller, when `id` is a creature an
    /// opponent of theirs controls with less power than that Baeloth.
    pub(super) fn lppa_goaders(&self, id: ObjId) -> impl Iterator<Item = PlayerId> + '_ {
        let o = self.obj(id);
        let live = o.zone == Zone::Battlefield;
        self.lppa
            .watch
            .iter()
            .copied()
            .filter(move |_| live)
            .filter(|&b| self.def_of(b).lp_pa.goads_lesser_power_opponents && !self.lost_abilities(b))
            .filter(move |&b| {
                let k = self.obj(b).controller;
                k != self.obj(id).controller && self.types_of(id).creature && self.power(id) < self.power(b)
            })
            .map(|b| self.obj(b).controller)
    }

    /// `id` is about to die: Baeloth's "whenever a goaded attacking or blocking creature dies,
    /// you create a Treasure token" (checked as it last existed on the battlefield).
    pub(super) fn lppa_dying(&mut self, id: ObjId) {
        if self.lppa.watch.is_empty() {
            return;
        }
        self.lppa.counter_deaths.clear();
        if self.obj(id).counters > 0 && self.types_of(id).creature {
            // Marchesa: "a creature you control with a +1/+1 counter on it dies" (as it last
            // existed: Marchesa dying at the same time sees it).
            let k = self.obj(id).controller;
            for m in self.lppa.watch.clone() {
                if self.obj(m).controller != k || self.lost_abilities(m) {
                    continue;
                }
                if let Some(n) = self.def_of(m).lp_pa.counter_creature_dies_trigger {
                    self.lppa.counter_deaths.push((id, m, n, k));
                }
            }
        }
        let baeloths: Vec<(ObjId, usize)> = self
            .lppa
            .watch
            .iter()
            .copied()
            .filter(|&b| !self.lost_abilities(b))
            .filter_map(|b| self.def_of(b).lp_pa.goaded_combat_dies_trigger.map(|n| (b, n)))
            .collect();
        if baeloths.is_empty() || !self.types_of(id).creature {
            return;
        }
        let in_combat = self
            .combat
            .as_ref()
            .is_some_and(|c| c.attackers.contains(&id) || c.is_blocking(id));
        if !in_combat || !self.is_goaded(id) {
            return;
        }
        for (b, n) in baeloths {
            let k = self.obj(b).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(b, k)
            });
        }
    }

    /// Whether `blocker` can't block `attacker` for lane PA: Bothersome Quasit ("goaded creatures
    /// your opponents control can't block") and Mirri's "can't block with more than one creature
    /// this combat" (no second blocker, so no block of a menace attacker either).
    /// Out of line (`can_block` is hot); called only with a Mirri or a watched card in play.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let q = self.obj(blocker).controller;
        if !self.lppa.one_blocker.is_empty() {
            let turn = self.turn;
            if self.lppa.one_blocker.iter().any(|&(m, t)| t == turn && m != q) {
                let another = self.combat.as_ref().is_some_and(|c| {
                    c.blocks
                        .iter()
                        .any(|&(b, _)| b != blocker && self.obj(b).controller == q)
                });
                if another || self.min_blockers(attacker) > 1 {
                    return true;
                }
            }
        }
        !self.lppa.watch.is_empty()
            && self.lppa.watch.iter().any(|&x| {
                self.def_of(x).lp_pa.goaded_opponents_cant_block
                    && !self.lost_abilities(x)
                    && self.obj(x).controller != q
            })
            && self.is_goaded(blocker)
    }

    /// Mirri: whether the defending player controls a tapped Mirri and a creature is already
    /// declared attacking them (`declared`: this combat's attackers so far).
    pub(super) fn lppa_attack_capped(&self, declared: &[ObjId]) -> bool {
        if declared.is_empty() || self.lppa.watch.is_empty() {
            return false;
        }
        let q = self.defender();
        let mirri = self.lppa.watch.iter().any(|&x| {
            self.obj(x).controller == q
                && self.def_of(x).lp_pa.one_attacker_at_you_while_tapped
                && self.obj(x).tapped
                && !self.lost_abilities(x)
        });
        if !mirri {
            return false;
        }
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        let at_walker = |a: ObjId| c.at_planeswalker.iter().any(|w| w.0 == a);
        if self.multi_combat_now() {
            c.attacked.iter().any(|&(a, p)| p == q && !at_walker(a))
        } else {
            declared.iter().any(|&a| !at_walker(a))
        }
    }

    /// Attackers were just declared: Gahiji's "whenever a creature attacks one of your opponents
    /// or a planeswalker an opponent controls, that creature gets +2/+0 until end of turn", once
    /// for each such attacker.
    pub(super) fn lppa_attacks_declared(&mut self) {
        if self.lppa.watch.is_empty() {
            return;
        }
        // Odric, Master Tactician: "Whenever Odric and at least three other creatures attack".
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        if attackers.len() >= 4 {
            for x in self.lppa.watch.clone() {
                let Some(n) = self.def_of(x).lp_pa.chooses_blocks_trigger else {
                    continue;
                };
                if attackers.contains(&x) && !self.lost_abilities(x) {
                    let k = self.obj(x).controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, k)
                    });
                }
            }
        }
        self.lppa_dethrone(&attackers);
        self.lppa_small_attackers(&attackers); // Cavalcade of Calamity
        let gahijis: Vec<(ObjId, usize)> = self
            .lppa
            .watch
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| {
                self.def_of(x)
                    .lp_pa
                    .creature_attacks_your_opponent_trigger
                    .map(|n| (x, n))
            })
            .collect();
        if gahijis.is_empty() {
            return;
        }
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let attacks: Vec<(ObjId, PlayerId)> = if self.multi_combat_now() {
            c.attacked.clone()
        } else {
            let q = self.defender();
            c.attackers.iter().map(|&a| (a, q)).collect()
        };
        for (g, n) in gahijis {
            let k = self.obj(g).controller;
            for &(a, q) in &attacks {
                if q != k {
                    let zcc = self.obj(a).zcc;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        targets: vec![Chosen::Object(a, zcc)],
                        ..Game::casting(g, k)
                    });
                }
            }
        }
    }

    /// Combat damage was dealt to players (`hit`: each attacker and the damage): Kutzil's "whenever one
    /// or more creatures you control each with power greater than its base power deals combat
    /// damage to a player, draw a card", once for each player so hit.
    pub(super) fn lppa_combat_hits(&mut self, hit: &[(ObjId, i32)]) {
        let kutzils: Vec<(ObjId, usize)> = self
            .lppa
            .watch
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).lp_pa.pumped_creatures_hit_trigger.map(|n| (x, n)))
            .collect();
        for (x, n) in kutzils {
            let k = self.obj(x).controller;
            let mut players: Vec<PlayerId> = hit
                .iter()
                .filter(|&&(a, _)| self.obj(a).controller == k && self.power(a) > self.lppa_base_power(a))
                .map(|e| self.defending_player(e.0))
                .collect();
            players.sort_unstable();
            players.dedup();
            for q in players {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: (self.n_players() > 2).then_some(q),
                    ..Game::casting(x, k)
                });
            }
        }
    }

    /// `id`'s base power (CR 208.2): printed, or as set by an effect.
    fn lppa_base_power(&self, id: ObjId) -> i32 {
        self.ability_loss(id)
            .filter(|_| !self.loses_abilities_only(id))
            .map_or(self.base_pt(id).0, |pt| pt.0)
    }

    /// `id` just arrived on the battlefield: watched if it has one of lane PA's per-call hooks.
    pub(super) fn lppa_watch_enter(&mut self, id: ObjId) {
        if !self.lppa.graveyard_triggers.is_empty() {
            self.lppa_graveyard_enter_triggers(id); // Spit Flame
        }
        let watched = |d: &CardDef| {
            let e = &d.lp_pa;
            e.goads_lesser_power_opponents
                || e.goaded_combat_dies_trigger.is_some()
                || e.goaded_opponents_cant_block
                || e.creature_attacks_your_opponent_trigger.is_some()
                || e.one_attacker_at_you_while_tapped
                || e.pumped_creatures_hit_trigger.is_some()
                || e.cast_subtype_creature_trigger.is_some()
                || e.transforms_into_phyrexian_trigger.is_some()
                || e.attached_toxic > 0
                || e.chooses_blocks_trigger.is_some()
                || e.grants_dethrone_trigger.is_some()
                || e.counter_creature_dies_trigger.is_some()
                || e.nonphyrexian_creatures_enter_tapped
                || e.opp_source_damage_trigger.is_some()
                || e.opp_tax_your_turn > 0
                || e.melira
                || e.subtype_tapped_trigger.is_some()
                || e.leaves_if_had_counter
                || e.commanders_enter_counters
                || e.draw_triggers_twice
                || e.kess
                || e.prevent_combat_damage_to_your_attackers
                || e.prevent_damage_to_you_from_others
                || e.card_to_your_graveyard_trigger.is_some()
                || e.red_damage_plus_two
                || e.first_spell_each_turn_trigger.is_some()
                || e.cast_adventure_or_subtype_trigger.is_some()
                || e.subtype_dealt_damage_trigger.is_some()
                || e.flash_subtype_and_artifacts.is_some()
                || e.players_skip_untap
                || e.others_subtype_ward.is_some()
                || e.tracks_excess_damage
                || e.lands_any_color_with_six_lands
                || e.color_keywords
                || e.untap_one_land_while_untapped
                || e.wubrg_rather_than_mana_cost
                || e.rivaz.is_some()
                || e.counters_a_spell_trigger.is_some()
                || e.grants_storm_trigger.is_some()
                || e.instants_sorceries_split_second
                || e.enchanted_damages_player_trigger.is_some()
                || e.opponent_creature_tapped_trigger.is_some()
                || e.counters_on_others_trigger.is_some()
                || e.small_attacker_trigger.is_some()
                || e.revoker
                || e.veyran
        };
        let d = &self.defs[self.obj(id).def];
        let hit = watched(d) || d.back.as_deref().is_some_and(watched) || watched(self.def_of(id));
        if hit && !self.lppa.watch.contains(&id) {
            self.lppa.watch.push(id);
        }
        if self.def_of(id).lp_pa.mycosynth && !self.lppa.lattices.contains(&id) {
            self.lppa.lattices.push(id); // Mycosynth Lattice
        }
        let bio = |d: &CardDef| d.lp_pa.creatures_are_artifacts;
        let bio = bio(d) || d.back.as_deref().is_some_and(bio) || bio(self.def_of(id));
        if bio && !self.lppa.biotrans.contains(&id) {
            self.lppa.biotrans.push(id);
        }
    }

    /// `id` left the battlefield (or phased out): no longer watched.
    pub(super) fn lppa_watch_leave(&mut self, id: ObjId) {
        if !self.lppa.watch.is_empty() {
            self.lppa.watch.retain(|&x| x != id);
        }
        if !self.lppa.biotrans.is_empty() {
            self.lppa.biotrans.retain(|&x| x != id);
        }
        if !self.lppa.lattices.is_empty() {
            self.lppa.lattices.retain(|&x| x != id);
        }
    }

    /// Biotransference: whether a Biotransference makes `id` (a creature) an artifact: a creature
    /// or creature spell its controller controls, or a creature card elsewhere its owner owns.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_biotransferred(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let who = match o.zone {
            Zone::Battlefield | Zone::Stack => o.controller,
            _ => o.owner,
        };
        self.lppa.biotrans.iter().any(|&b| {
            let ob = self.obj(b);
            ob.zone == Zone::Battlefield && ob.controller == who && !self.lost_abilities(b)
        })
    }

    /// Whether `cost` on `source` is Baba Lysaga's "sacrifice up to N": `Yes` pays with what's
    /// picked.
    pub(super) fn lppa_up_to_cost(&self, source: ObjId, cost: s16::ObjectsCost) -> bool {
        matches!(cost, s16::ObjectsCost::Activate(n)
            if self.activated_of(source, n).lppa_sacrifice_up_to > 0)
    }

    /// For `Decision::PayWithObjects` on Baba Lysaga's ability: the permanents `p` could sacrifice
    /// next (not one already chosen). `None` for any other ability.
    pub(super) fn lppa_cost_objects(
        &self,
        p: PlayerId,
        source: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        if self.activated_of(source, n).lppa_sacrifice_up_to == 0 {
            return None;
        }
        Some(
            self.permanents(p)
                .filter(|&c| !chosen.contains(&c) && !self.cant_be_sacrificed(c))
                .collect(),
        )
    }

    /// The number of card types (CR 205.2a) among `victim` and the others picked
    /// (`S16State::cost_extra`), as they are on the battlefield before they're sacrificed.
    pub(super) fn lppa_card_types_among(&self, victim: Option<ObjId>) -> i32 {
        let mut seen = [false; 8];
        for c in victim.into_iter().chain(self.s16.cost_extra.iter().copied()) {
            let t = self.types_of(c);
            let kindred = self.def_of(c).lp_pa.kindred;
            for (k, has) in [
                t.land,
                t.creature,
                t.artifact,
                t.enchantment,
                t.planeswalker,
                t.battle,
                kindred,
                t.instant || t.sorcery,
            ]
            .into_iter()
            .enumerate()
            {
                seen[k] |= has;
            }
        }
        seen.iter().filter(|&&b| b).count() as i32
    }

    /// Pays Baba Lysaga's "Sacrifice up to three permanents": `victim` and the others picked.
    pub(super) fn lppa_pay_sacrifices(&mut self, p: PlayerId, victim: Option<ObjId>) {
        let extra = std::mem::take(&mut self.s16.cost_extra);
        for c in victim.into_iter().chain(extra) {
            if self.obj(c).zone == Zone::Battlefield {
                self.move_to(c, Zone::Graveyard); // CR 701.21a
                self.sacrificed(c, p);
            }
        }
    }
}

impl Game {
    /// Reconfigure (CR 702.151b): an attached creature `id` with reconfigure isn't a creature. Out
    /// of line, so `types_of` stays small; reached only for an attached creature.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_reconfigured(&self, id: ObjId) -> bool {
        self.def_of(id).lp_pa.reconfigure
    }

    /// Who declares defending player `d`'s blockers (CR 509.1): `d`, or Odric's controller this
    /// combat ("you choose which creatures block this combat and how those creatures block").
    /// Every `Pending::DeclareBlockers` is handed out through here.
    pub(super) fn lppa_block_declarer(&mut self, d: PlayerId) -> PlayerId {
        self.lppa.declaring_for = None;
        let Some((c, turn, k)) = self.lppa.block_chooser else {
            return d;
        };
        if turn != self.turn || k != self.combats_this_turn || c == d || self.has_left(c) {
            return d;
        }
        self.lppa.declaring_for = Some(d);
        c
    }

    /// For `Pending::DeclareBlockers(p)`: the defending player whose creatures block. `p` itself,
    /// unless Odric's controller `p` declares for them.
    pub fn block_side(&self, p: PlayerId) -> PlayerId {
        self.lppa.declaring_for.unwrap_or(p)
    }
}

impl Game {
    /// `Filter::lppa_power_at_most_your_creatures` / `lppa_power_at_most_first_target`.
    pub(super) fn lppa_power_cap_ok(&self, f: &Filter, item: &StackItem, x: ObjId) -> bool {
        if f.lppa_power_at_most_your_creatures
            && self.power(x) > self.creatures(item.controller).count() as i32
        {
            return false;
        }
        if f.lppa_power_at_most_first_target {
            if let Some(Chosen::Object(c, _)) = item.targets.first() {
                if *c != x && self.power(x) > self.power(*c) {
                    return false;
                }
            }
        }
        true
    }

    /// Marchesa: a dethrone trigger (CR 702.105a) on each attacking creature of a Marchesa's
    /// controller that attacks the player with the most life or tied for most life (a player, not
    /// a planeswalker or battle).
    fn lppa_dethrone(&mut self, attackers: &[ObjId]) {
        let marchesas: Vec<(ObjId, usize)> = self
            .lppa
            .watch
            .iter()
            .copied()
            .filter(|&m| !self.lost_abilities(m))
            .filter_map(|m| self.def_of(m).lp_pa.grants_dethrone_trigger.map(|n| (m, n)))
            .collect();
        if marchesas.is_empty() {
            return;
        }
        let most = self.seats().map(|q| self.players[q].life).max().unwrap_or(0);
        for &a in attackers {
            let at_walker = self
                .combat
                .as_ref()
                .is_some_and(|c| c.at_planeswalker.iter().any(|&(x, _)| x == a));
            let q = self.defending_player(a);
            if at_walker || self.players[q].life < most {
                continue;
            }
            let k = self.obj(a).controller;
            let zcc = self.obj(a).zcc;
            for &(m, n) in &marchesas {
                if self.obj(m).controller == k {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        targets: vec![Chosen::Object(a, zcc)],
                        ..Game::casting(m, k)
                    });
                }
            }
        }
    }

    /// Marchesa: the cards due back at the beginning of this end step.
    pub(super) fn lppa_end_step_returns(&mut self) {
        let turn = self.turn;
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lppa.end_returns)
            .into_iter()
            .partition(|e| e.3 <= turn);
        self.lppa.end_returns = later;
        for (c, zcc, p, _) in due {
            let o = self.obj(c);
            if o.zcc == zcc && o.zone == Zone::Graveyard {
                self.move_to_under(c, p);
            }
        }
        if !self.lppa.end_attach.is_empty() {
            // Gift of Immortality: the Aura card returns attached (it stays if it can't, CR 303.4g).
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lppa.end_attach)
                .into_iter()
                .partition(|e| e.4 <= turn);
            self.lppa.end_attach = later;
            for (aura, az, c, cz, _) in due {
                let (a, o) = (self.obj(aura), self.obj(c));
                if a.zcc == az && a.zone == Zone::Graveyard && o.zcc == cz && o.zone == Zone::Battlefield {
                    let owner = a.owner;
                    self.put_aura_attached(aura, c, cz, owner);
                }
            }
        }
    }

    /// Portal Mage: where `a` could attack instead (its controller's opponents under multi_combat,
    /// else the one defending player; their planeswalkers; battles its controller doesn't
    /// protect), then `No`. Empty when `a` no longer attacks.
    pub(super) fn lppa_reselect_actions(&self, a: ObjId) -> Vec<Action> {
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        if !c.attackers.contains(&a) || self.obj(a).zone != Zone::Battlefield {
            return Vec::new();
        }
        let k = self.obj(a).controller;
        let players: Vec<PlayerId> = if self.multi_combat_now() {
            self.opponents(k).collect()
        } else {
            vec![self.defender()]
        };
        let mut v: Vec<Action> = players.iter().map(|&q| Action::ChoosePlayer(q)).collect();
        for &q in &players {
            v.extend(
                self.permanents(q)
                    .filter(|&w| self.types_of(w).planeswalker && !self.lpcl_cant_be_attacked(w))
                    .map(Action::Pick),
            );
        }
        v.extend(
            self.battlefield
                .iter()
                .copied()
                .filter(|&b| {
                    self.battle_protector(b)
                        .is_some_and(|q| q != k && players.contains(&q))
                })
                .map(Action::Pick),
        );
        v.push(Action::No);
        v
    }

    /// Portal Mage's answer: `a` now attacks the player or the planeswalker or battle chosen. It
    /// isn't declared again, so no "attacks" trigger.
    pub(super) fn lppa_reselect(&mut self, a: ObjId, act: Action) {
        let (q, w) = match act {
            Action::ChoosePlayer(q) => (q, None),
            Action::Pick(w) => (self.attacked_through(w), Some(w)),
            _ => return,
        };
        let multi = self.multi_combat_now();
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        c.at_planeswalker.retain(|e| e.0 != a);
        if let Some(w) = w {
            c.at_planeswalker.push((a, w));
        }
        if multi {
            c.attacked.retain(|e| e.0 != a);
            c.attacked.push((a, q));
        }
    }
}

impl Game {
    /// Phyrexian Censor: whether `c`, a non-Phyrexian spell, can't be cast (its caster already cast
    /// one this turn, checked by the caller) while a Censor is on the battlefield.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_nonphyrexian_locked(&self, c: ObjId) -> bool {
        self.turn > 0
            && !self.has_subtype(c, "Phyrexian")
            && self
                .lppa
                .watch
                .iter()
                .any(|&x| self.def_of(x).lp_pa.nonphyrexian_spell_limit && !self.lost_abilities(x))
    }

    /// Phyrexian Censor: "Non-Phyrexian creatures enter tapped" (`id` is entering).
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_censor_taps(&self, id: ObjId) -> bool {
        self.types_of(id).creature
            && !self.has_subtype(id, "Phyrexian")
            && self.lppa.watch.iter().any(|&x| {
                x != id && self.def_of(x).lp_pa.nonphyrexian_creatures_enter_tapped && !self.lost_abilities(x)
            })
    }

    /// Ria Ivor: whether a shield prevents `source`'s combat damage to a player now; if so, its
    /// Mites are created ("that many") and the shield is used up after this damage step.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_ria_prevents(&mut self, source: ObjId, amount: i32) -> bool {
        let (zcc, turn, k, step) = (self.obj(source).zcc, self.turn, self.combats_this_turn, self.step);
        let Some(e) = self.lppa.ria_shields.iter_mut().find(|e| {
            e.0 == source && e.1 == zcc && e.4 == turn && e.5 == k && e.6.is_none_or(|s| s == step)
        }) else {
            return false;
        };
        e.6 = Some(step);
        let (owner, mite) = (e.2, e.3);
        for _ in 0..amount {
            self.create_token(owner, mite);
        }
        true
    }

    /// Elesh Norn: `source` dealt damage to `target`. For each Norn whose controller is an
    /// opponent of the source's controller and was dealt it (or controls the permanent), a trigger
    /// about the source's controller, once per source in a damage event (its triggers not yet on
    /// the stack).
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_damage_dealt(&mut self, source: ObjId, target: Target) {
        let c = self.obj(source).controller;
        let hurt = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if hurt == c {
            return;
        }
        for norn in self.lppa.watch.clone() {
            let Some(n) = self.def_of(norn).lp_pa.opp_source_damage_trigger else {
                continue;
            };
            let k = self.obj(norn).controller;
            if k != hurt || self.lost_abilities(norn) || !self.opponents(k).any(|q| q == c) {
                continue;
            }
            let pending = self
                .triggered
                .iter()
                .any(|t| t.source == norn && t.kind == StackKind::Trigger(n) && t.extra == Some(source));
            if !pending {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(source),
                    about: Some(c),
                    ..Game::casting(norn, k)
                });
            }
        }
    }

    /// `No` while choosing targets: for an ability with two "any number of target" words
    /// (`LpPaExt::target_word_break`) still on its first word, fill that word's unused slots with
    /// placeholders (its controller, never legal for an object word) and go on to the second.
    pub(super) fn lppa_next_target_word(&mut self) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let StackKind::Trigger(t) = c.item.kind else {
            return false;
        };
        let Some((n, k)) = self.def_of(c.item.source).lp_pa.target_word_break else {
            return false;
        };
        if n != t || c.item.targets.len() >= k as usize {
            return false;
        }
        let c = self.choosing.as_mut().expect("choosing targets");
        let p = c.item.controller;
        while c.item.targets.len() < k as usize {
            c.item.targets.push(Chosen::Player(p));
        }
        true
    }
}

impl Game {
    /// Lively Dirge's choices: creature cards in its controller's graveyard with mana value `left`
    /// or less, not yet chosen.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_dirge_options(&self, left: u32) -> Vec<ObjId> {
        let Some((p, _, chosen)) = &self.lppa.dirge else {
            return Vec::new();
        };
        self.players[*p]
            .graveyard
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c))
            .filter(|&c| self.def_of(c).types.creature && self.def_of(c).cost.mana_value() <= left)
            .collect()
    }

    /// Asks Lively Dirge's controller for another card while one may still be chosen and fits in
    /// `left`; otherwise the chosen ones return.
    fn lppa_dirge_next(&mut self, left: u32) {
        let Some((p, n, _)) = self.lppa.dirge.clone() else {
            return;
        };
        if n > 0 && !self.lppa_dirge_options(left).is_empty() {
            self.ask(p, Decision::ReanimateTotalManaValue { left });
            if self.decision.is_some() || self.lppa.dirge.is_none() {
                return; // asked (or stashed: asked later)
            }
            if self.has_left(p) {
                self.lppa_dirge_finish();
            }
            return;
        }
        self.lppa_dirge_finish();
    }

    /// Answers Lively Dirge's `Decision::ReanimateTotalManaValue`: `Pick` adds a card, `No` stops.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_dirge_answer(&mut self, left: u32, a: Action) {
        let Action::Pick(c) = a else {
            self.lppa_dirge_finish();
            return;
        };
        let mv = self.def_of(c).cost.mana_value();
        if let Some((_, n, chosen)) = self.lppa.dirge.as_mut() {
            *n = n.saturating_sub(1);
            chosen.push(c);
        }
        self.lppa_dirge_next(left.saturating_sub(mv));
    }

    /// The chosen cards still in the graveyard enter the battlefield together under the Dirge's
    /// controller.
    fn lppa_dirge_finish(&mut self) {
        let Some((p, _, chosen)) = self.lppa.dirge.take() else {
            return;
        };
        let back: Vec<ObjId> = chosen
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Graveyard)
            .collect();
        for &c in &back {
            self.move_to_under(c, p);
        }
        self.entered_together(&back);
    }
}

impl Game {
    /// Reshape's `Action::CastX` options: each X from `min` to `max` for which some artifact `p`
    /// could sacrifice leaves the spell affordable (CR 601.2b, 601.2f-h).
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_x_sacrifice_modes(
        &self,
        p: PlayerId,
        c: ObjId,
        min: u8,
        max: u8,
    ) -> Vec<(Action, CastMode)> {
        (min..=max)
            .filter(|&x| !self.lppa_x_sacrifice_options(p, c, x).is_empty())
            .map(|x| {
                (
                    Action::CastX(c, x),
                    CastMode {
                        x,
                        ..CastMode::default()
                    },
                )
            })
            .collect()
    }

    /// The artifacts `p` could sacrifice to cast Reshape `c` with X `x`: any artifact they control
    /// that can be sacrificed, as long as the spell stays affordable with it as the cost.
    pub(super) fn lppa_x_sacrifice_options(&self, p: PlayerId, c: ObjId, x: u8) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&a| self.types_of(a).artifact && !self.cant_be_sacrificed(a))
            .filter(|&a| {
                let mode = CastMode {
                    x,
                    ..CastMode::with(a)
                };
                self.mode_affordable_now(p, c, mode)
            })
            .collect()
    }

    /// Reshape: the artifact picked, it's cast with X `x` and that artifact as its additional cost
    /// (sacrificed as the cost is paid, after the mana).
    pub(super) fn lppa_cast_x_with(&mut self, p: PlayerId, c: ObjId, x: u8, artifact: ObjId) {
        let mode = CastMode {
            x,
            ..CastMode::with(artifact)
        };
        self.cast(p, c, mode);
    }

    /// Tomb of Urami: "Sacrifice all lands you control", paid after the mana.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_sacrifice_all_lands(&mut self, p: PlayerId) {
        let lands: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land && !self.cant_be_sacrificed(x))
            .collect();
        for c in lands {
            if self.obj(c).zone == Zone::Battlefield {
                self.move_to(c, Zone::Graveyard); // CR 701.21a
                self.sacrificed(c, p);
            }
        }
    }

    /// Tomb of Urami: its tap damage is dealt only if its controller doesn't control an Ogre.
    pub(super) fn lppa_tap_damage_spared(&self, id: ObjId) -> bool {
        let Some(sub) = self.def_of(id).lp_pa.tap_damage_unless_subtype else {
            return false;
        };
        let p = self.obj(id).controller;
        self.permanents(p).any(|x| self.has_subtype(x, sub))
    }
}

impl Game {
    /// Answers Brudiclad's `Decision::May`: `Yes` asks which token (`Decision::PickOneOf`).
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_copy_tokens_may(&mut self, p: PlayerId, a: Action) {
        self.lppa.copy_tokens_ask = false;
        if a != Action::Yes {
            return;
        }
        let cards: Vec<ObjId> = self.permanents(p).filter(|&x| self.is_token(x)).collect();
        if cards.is_empty() {
            return;
        }
        self.lppa.copy_tokens_pick = true;
        self.ask(
            p,
            Decision::PickOneOf {
                cards,
                to_hand: false,
            },
        );
        if self.decision.is_none() {
            self.lppa.copy_tokens_pick = false;
        }
    }

    /// Brudiclad: each other token `p` controls becomes a copy of `chosen` (its copiable values,
    /// CR 707.2), for good.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_tokens_become_copy(&mut self, p: PlayerId, chosen: ObjId) {
        self.lppa.copy_tokens_pick = false;
        if self.obj(chosen).zone != Zone::Battlefield {
            return;
        }
        let of = self.obj(chosen).def;
        let others: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| x != chosen && self.is_token(x))
            .collect();
        for id in others {
            self.become_copy(id, of);
            self.obj_mut(id).copy_exceptions = false; // the newer copy effect wins (CR 707.2)
        }
    }

    /// Perplexing Chimera: exchange control of the source and the spell in `extra` (both still
    /// there, controlled by different players; CR 701.12a-b), then its new controller may choose
    /// new targets for the spell.
    fn lppa_exchange_with_spell(&mut self, item: &StackItem) {
        let (src, me) = (item.source, item.controller);
        let Some(spell) = item.extra else {
            return;
        };
        if self.obj(src).zone != Zone::Battlefield || self.obj(src).controller != me {
            return;
        }
        let Some(k) = self
            .items
            .iter()
            .position(|i| i.source == spell && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
        else {
            return;
        };
        let them = self.items[k].controller;
        if them == me {
            return;
        }
        self.items[k].controller = me;
        self.obj_mut(spell).controller = me;
        self.lppd_give_control(src, them); // the one control setter (game/lp_pd.rs)
        self.ask_new_target(me, k, 0);
    }
}

impl Game {
    /// Ripples of Potential: `x` got counters from its proliferate.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_note_proliferated(&mut self, x: ObjId) {
        let controller = self.obj(x).controller;
        if let Some((p, v)) = self.lppa.proliferated.as_mut() {
            if *p == controller && !v.contains(&x) {
                v.push(x);
            }
        }
    }

    /// Ripples of Potential: the noted permanents still on the battlefield under its controller,
    /// not yet picked.
    pub(super) fn lppa_phase_out_options(&self, picked: &[ObjId]) -> Vec<ObjId> {
        let Some((p, v)) = &self.lppa.proliferated else {
            return Vec::new();
        };
        v.iter()
            .copied()
            .filter(|x| !picked.contains(x))
            .filter(|&x| self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == *p)
            .filter(|x| self.battlefield.contains(x)) // not already phased out
            .collect()
    }

    /// Ripples of Potential: the picked permanents phase out (CR 702.26) until their controller's
    /// next untap step.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_phase_out_picked(&mut self, picked: Vec<ObjId>) {
        self.lppa.phase_out_choosing = false;
        let ok = self.lppa_phase_out_options(&[]);
        self.lppa.proliferated = None;
        for x in picked {
            if ok.contains(&x) && self.battlefield.contains(&x) {
                let q = self.obj(x).controller;
                self.phase_out(x, q);
            }
        }
    }
}

impl Game {
    /// Tithe Taker: the {N} more `p`'s spells and non-mana abilities cost during an opponent's turn
    /// while that opponent controls Tithe Takers.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_opponent_tax(&self, p: PlayerId) -> u8 {
        let active = self.active;
        if active == p {
            return 0;
        }
        let n: u32 = self
            .lppa
            .watch
            .iter()
            .filter(|&&x| self.obj(x).controller == active && !self.lost_abilities(x))
            .map(|&x| self.def_of(x).lp_pa.opp_tax_your_turn as u32)
            .sum();
        n.min(255) as u8
    }
}

impl Game {
    /// An earthbent land `id` (zone-change count `zcc`) is leaving the battlefield for `to`: if it
    /// dies or is exiled, its return trigger waits for the stack.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_earthbent_leaves(&mut self, id: ObjId, zcc: u32, to: Zone) {
        let Some(k) = self.lppa.earthbent.iter().position(|e| e.0 == id && e.1 == zcc) else {
            return;
        };
        let (_, _, src, p) = self.lppa.earthbent.remove(k);
        if !matches!(to, Zone::Graveyard | Zone::Exile) {
            return;
        }
        if let Some(n) = self.def_of(src).lp_pa.earthbend_return_trigger {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                ..Game::casting(src, p)
            });
        }
    }

    /// Melira: whether a Melira `p` controls keeps poison counters off them.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_poison_immune(&self, p: PlayerId) -> bool {
        self.lppa
            .watch
            .iter()
            .any(|&x| self.obj(x).controller == p && self.def_of(x).lp_pa.melira && !self.lost_abilities(x))
    }

    /// Melira: whether creature `id`'s controller controls a Melira (no -1/-1 counters on it).
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_no_minus_counters(&self, id: ObjId) -> bool {
        self.lppa_poison_immune(self.obj(id).controller)
    }

    /// Melira: whether `id` loses infect (an opponent of its controller controls a Melira).
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_infect_stripped(&self, id: ObjId) -> bool {
        if !self.types_of(id).creature {
            return false;
        }
        let q = self.obj(id).controller;
        self.lppa
            .watch
            .iter()
            .any(|&x| self.obj(x).controller != q && self.def_of(x).lp_pa.melira && !self.lost_abilities(x))
    }
}

impl Game {
    /// Unfinished Business: the creature card in slot 0 returns under your control, then the Aura
    /// and Equipment cards in the other slots return attached to it.
    fn lppa_return_with_attachments(&mut self, item: &StackItem, legal: &[bool]) {
        let p = item.controller;
        let creature = Game::slot_object(item, legal, 0).filter(|&c| self.obj(c).zone == Zone::Graveyard);
        if let Some(c) = creature {
            self.move_to_under(c, p);
        }
        let host = creature.filter(|&c| self.obj(c).zone == Zone::Battlefield);
        for slot in 1..item.targets.len() as u8 {
            let Some(a) = Game::slot_object(item, legal, slot) else {
                continue;
            };
            if self.obj(a).zone != Zone::Graveyard {
                continue;
            }
            if self.def_of(a).aura {
                if let Some(h) = host {
                    let zcc = self.obj(h).zcc;
                    self.put_aura_attached(a, h, zcc, p); // stays if it can't enchant it
                }
            } else {
                self.move_to_under(a, p);
                if let (Some(h), Zone::Battlefield) = (host, self.obj(a).zone) {
                    // An Equipment that can't be attached enters unattached (CR 301.5c).
                    if self.types_of(h).creature && !self.protected_from(h, a) {
                        let zcc = self.obj(h).zcc;
                        self.obj_mut(a).attached_to = Some((h, zcc));
                    }
                }
            }
        }
    }

    /// Tevesh Szat's +1: the other creatures and planeswalkers `p` could sacrifice.
    pub(super) fn lppa_creature_or_walker_options(&self, p: PlayerId, source: ObjId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != source && !self.cant_be_sacrificed(x))
            .filter(|&x| {
                let t = self.types_of(x);
                t.creature || t.planeswalker
            })
            .collect()
    }

    /// Tevesh Szat's +1 answered: `Pick` sacrifices it (noting a commander), `No` skips the rest.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_sacrifice_creature_or_walker(&mut self, p: PlayerId, a: Action) {
        self.lppa.sac_creature_or_walker = false;
        if let Action::Pick(c) = a {
            self.lppa.sacrificed_commander = self.is_commander(c);
            self.move_to(c, Zone::Graveyard);
            self.sacrificed(c, p);
        } else if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    /// Gathering Stone's `Decision::May`: to the hand (a card of the chosen type), else to the
    /// graveyard.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_top_look_answer(&mut self, p: PlayerId, a: Action) {
        let Some((c, hand)) = self.lppa.top_look.take() else {
            return;
        };
        if self.obj(c).zone != Zone::Library {
            return;
        }
        if hand && a == Action::Yes {
            self.move_to(c, Zone::Hand);
        } else if hand {
            self.lppa.top_look = Some((c, false));
            self.ask(p, Decision::May);
            if self.decision.is_none() {
                self.lppa.top_look = None;
            }
        } else if a == Action::Yes {
            self.move_to(c, Zone::Graveyard);
        }
    }
}

impl Game {
    /// Thrumming Stone's ripple `Decision::May` answered: reveal the top N; those with the spell's
    /// name may be cast free (CR 702.60a), the rest go to the bottom in a random order.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_ripple_answer(&mut self, p: PlayerId, a: Action) {
        let Some((spell, n)) = self.lppa.ripple.take() else {
            return;
        };
        if a != Action::Yes {
            return;
        }
        let name = self.def_of(spell).name.clone();
        let k = self.players[p].library.len().min(n as usize);
        let top: Vec<ObjId> = self.players[p].library.iter().rev().take(k).copied().collect();
        let (same, rest): (Vec<ObjId>, Vec<ObjId>) =
            top.into_iter().partition(|&c| self.def_of(c).name == name);
        for c in same {
            self.move_to(c, Zone::Exile); // revealed, cast from there or put on the bottom
            self.obj_mut(c).cast_free = true;
            self.w4fc_allow(&[c], FreeLimit::ANY);
            self.free_casts.push(c);
            self.free_caster = p;
            self.free_casts_to_bottom = true;
        }
        // CR 702.60a: the revealed cards not cast go on the bottom "in any order": the caster
        // chooses (`Decision::BottomOrder`). Those of the same name not cast go there as the free
        // window closes.
        self.bottom_in_order(p, rest);
    }

    /// Tamiyo, Field Researcher: the watched creatures that dealt combat damage this step
    /// (from `events_before`) trigger their draws, once per creature.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_combat_damage_draws(&mut self, events_before: usize) {
        let mut dealt: Vec<ObjId> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage { source, amount, .. } = *e {
                if amount > 0 && !dealt.contains(&source) {
                    dealt.push(source);
                }
            }
        }
        for (c, zcc, src, n, who) in self.lppa.combat_damage_draws.clone() {
            if dealt.contains(&c) && self.obj(c).zcc == zcc {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(src, who)
                });
            }
        }
    }

    /// Mycosynth Lattice: one on the battlefield that still has its abilities. Read inside
    /// `types_of` and `colors_of`, so this checks only what doesn't go through them: an Aura or
    /// effect that removes its abilities (`ability_loss`, `type_changes`). Lattice is never a land
    /// or a creature by its own text, so Blood Moon and creature-only loss (Dress Down) don't apply.
    #[cold]
    #[inline(never)]
    pub(super) fn lppa_lattice_on(&self) -> bool {
        self.lppa
            .lattices
            .iter()
            .any(|&x| self.ability_loss(x).is_none() && !self.type_changes(x).any(|c| c.lose_abilities))
    }

    // ---- pool-grow round 4 ----

    /// Converge (Painful Truths): the number of colors of mana spent to cast `card` (CR 207.2c), from
    /// the mana that actually paid (the converge lane's `Game::lppd_converge`).
    pub(super) fn lppa_converge(&self, card: ObjId) -> u32 {
        self.lppd_converge(card) as u32
    }

    /// The watched permanents with lane PA pieces on the battlefield, with their abilities.
    fn lppa_watched(&self) -> Vec<ObjId> {
        self.lppa
            .watch
            .iter()
            .copied()
            .filter(|&x| self.obj(x).zone == Zone::Battlefield && !self.lost_abilities(x))
            .collect()
    }

    /// The Lord of Pain ("another target player") and Lozhan ("any target that isn't a commander").
    pub(super) fn lppa_slot_ok(&self, item: &StackItem, f: &Filter, t: Target) -> bool {
        match t {
            Target::Player(q) => !(f.lppa_not_about && item.about == Some(q)),
            Target::Object(x) => !(f.lppa_not_commander && self.is_commander(x)),
        }
    }

    /// Renari, Merchant of Marvels: `c` is a spell `p` may cast as though it had flash.
    pub(super) fn lppa_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        self.lppa_watched().into_iter().any(|x| {
            self.obj(x).controller == p
                && self
                    .def_of(x)
                    .lp_pa
                    .flash_subtype_and_artifacts
                    .is_some_and(|sub| d.types.artifact || d.subtypes.iter().any(|s| s == sub))
        })
    }

    /// Torbran, Thane of Red Fell: plus 2 for each Torbran the red source's controller controls,
    /// when it deals damage to that player's opponent or a permanent an opponent controls.
    pub(super) fn lppa_plus_two(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        let c = self.obj(source).controller;
        let victim = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if victim == c || !self.colors_of(source)[3] {
            return amount;
        }
        let n = self
            .lppa_watched()
            .into_iter()
            .filter(|&x| self.obj(x).controller == c && self.def_of(x).lp_pa.red_damage_plus_two)
            .count() as i32;
        amount + 2 * n
    }

    /// Dolmen Gate (combat damage to an attacking creature its controller controls) and Energy
    /// Field (damage to its controller from a source they don't control).
    pub(super) fn lppa_prevents(&self, source: ObjId, target: Target) -> bool {
        let watched = self.lppa_watched();
        match target {
            Target::Player(q) => {
                self.obj(source).controller != q
                    && watched.iter().any(|&x| {
                        self.obj(x).controller == q && self.def_of(x).lp_pa.prevent_damage_to_you_from_others
                    })
            }
            Target::Object(id) => {
                let q = self.obj(id).controller;
                self.in_combat_damage
                    && self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
                    && watched.iter().any(|&x| {
                        self.obj(x).controller == q
                            && self.def_of(x).lp_pa.prevent_combat_damage_to_your_attackers
                    })
            }
        }
    }

    /// Energy Field: the card `id` was put into its owner's graveyard.
    pub(super) fn lppa_card_to_graveyard(&mut self, id: ObjId) {
        let owner = self.obj(id).owner;
        for x in self.lppa_watched() {
            if self.obj(x).controller != owner {
                continue;
            }
            if let Some(n) = self.def_of(x).lp_pa.card_to_your_graveyard_trigger {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, owner)
                });
            }
        }
    }

    /// Wrathful Red Dragon: the permanent `id` was dealt `amount` damage.
    pub(super) fn lppa_dealt_damage(&mut self, id: ObjId, amount: i32) {
        let q = self.obj(id).controller;
        // Rith: excess damage (CR 120.10), the damage beyond lethal, to a creature.
        if self.types_of(id).creature && self.obj(id).damage > self.toughness(id) && amount > 0 {
            let turn = self.turn;
            let tracked = self
                .lppa_watched()
                .iter()
                .any(|&x| self.def_of(x).lp_pa.tracks_excess_damage);
            if tracked && !self.lppa.excess.contains(&(q, turn)) {
                self.lppa.excess.retain(|e| e.1 == turn);
                self.lppa.excess.push((q, turn));
            }
        }
        for x in self.lppa_watched() {
            if self.obj(x).controller != q {
                continue;
            }
            if let Some((sub, n)) = self.def_of(x).lp_pa.subtype_dealt_damage_trigger {
                if self.has_subtype(id, sub) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        amount,
                        extra: Some(id),
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// The Lord of Pain (any player's first spell each turn) and Lozhan (its controller's Adventure
    /// or Dragon spells): `p` cast `card`.
    fn lppa_cast_triggers(&mut self, p: PlayerId, card: ObjId) {
        let item = self.items.iter().rev().find(|i| i.source == card).cloned();
        let adventure = item
            .as_ref()
            .is_some_and(|i| i.mode == Some(OMEN_MODE) && self.def_of(card).adventure);
        let mv = match (&item, &self.def_of(card).omen) {
            (Some(i), Some(o)) if adventure => o.cost.mana_value() + o.cost.x as u32 * i.x as u32,
            (Some(i), _) => {
                let cost = self.cast_mana_cost(i);
                cost.mana_value() + cost.x as u32 * i.x as u32
            }
            (None, _) => self.def_of(card).cost.mana_value(),
        } as i32;
        for x in self.lppa_watched() {
            let (c, e) = (self.obj(x).controller, &self.def_of(x).lp_pa);
            let mut hits = Vec::new();
            if let (Some(n), 1) = (e.first_spell_each_turn_trigger, self.spells_cast[p]) {
                hits.push(n);
            }
            if let Some((sub, n)) = e.cast_adventure_or_subtype_trigger {
                if c == p && (adventure || self.has_subtype(card, sub)) {
                    hits.push(n);
                }
            }
            for n in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount: mv,
                    about: Some(p),
                    ..Game::casting(x, c)
                });
            }
        }
    }

    /// Spit Flame: `id` entered; the cards in its controller's graveyard that trigger on it.
    fn lppa_graveyard_enter_triggers(&mut self, id: ObjId) {
        let q = self.obj(id).controller;
        self.lppa
            .graveyard_triggers
            .retain(|&c| self.objects[c.0 as usize].zone == Zone::Graveyard);
        let mut hits = Vec::new();
        for &c in &self.lppa.graveyard_triggers {
            if self.obj(c).owner != q {
                continue;
            }
            if let Some((sub, n)) = self.def_of(c).lp_pa.graveyard_subtype_enters_trigger {
                if self.has_subtype(id, sub) {
                    hits.push((c, n));
                }
            }
        }
        for (c, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(c, q)
            });
        }
    }

    /// Stasis: a watched permanent makes players skip their untap steps.
    pub(super) fn lppa_skip_untap(&self) -> bool {
        self.lppa_watched()
            .into_iter()
            .any(|x| self.def_of(x).lp_pa.players_skip_untap)
    }

    /// Rith: the ward costs `id` has from its controller's other permanents with "Other [subtype]s
    /// you control have ward {N}" (each instance triggers separately, CR 702.21b).
    pub(super) fn lppa_granted_ward(&self, id: ObjId) -> Vec<ManaCost> {
        let p = self.obj(id).controller;
        self.lppa_watched()
            .into_iter()
            .filter(|&x| x != id && self.obj(x).controller == p)
            .filter_map(|x| self.def_of(x).lp_pa.others_subtype_ward)
            .filter(|&(sub, _)| self.has_subtype(id, sub))
            .map(|(_, n)| ManaCost {
                generic: n,
                ..ManaCost::default()
            })
            .collect()
    }

    /// Rith: whether a creature one of `p`'s opponents controlled was dealt excess damage this turn.
    pub(super) fn lppa_excess_this_turn(&self, p: PlayerId) -> bool {
        let turn = self.turn;
        self.lppa.excess.iter().any(|&(q, t)| t == turn && q != p)
    }

    /// Perplex: `p` answered whether to discard their hand.
    pub(super) fn lppa_perplex_answer(&mut self, p: PlayerId, a: Action) {
        let Some(spell) = self.lppa.perplex.take() else {
            return;
        };
        if a == Action::Yes {
            for c in self.players[p].hand.clone() {
                self.move_to(c, Zone::Graveyard);
            }
            return;
        }
        if let Some(pos) = self
            .items
            .iter()
            .position(|i| i.kind == StackKind::Spell && i.source == spell)
        {
            let countered = self.items.remove(pos);
            self.leave_stack(spell, countered.flashback);
        }
    }

    /// Domain: the basic land types among lands `p` controls (Scion of Draco).
    pub(super) fn lppa_domain(&self, p: PlayerId) -> u8 {
        const NAMES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
        let lands: Vec<ObjId> = self.permanents(p).filter(|&x| self.types_of(x).land).collect();
        NAMES
            .iter()
            .filter(|n| lands.iter().any(|&l| self.has_subtype(l, n)))
            .count() as u8
    }

    /// Meteor Crater: one mana of any color among permanents `p` controls (none: no mana).
    pub(super) fn lppa_crater_mana(&self, p: PlayerId) -> ManaSource {
        let mut m = ManaSource::default();
        for x in self.permanents(p) {
            for (c, &has) in self.colors_of(x).iter().enumerate() {
                m.colors[c] |= has;
            }
        }
        m
    }

    /// Fist of Suns: `p` controls one, and spell `c` has no other alternative cost of its own (its
    /// `CastAlternative` mode would mean that one), so {W}{U}{B}{R}{G} may be paid rather than its
    /// mana cost.
    pub(super) fn lppa_fist_alt(&self, p: PlayerId, c: ObjId) -> bool {
        if self.lppa.watch.is_empty() {
            return false;
        }
        let d = self.def_of(c);
        let defiler = d.types.is_permanent()
            && d.colors[4]
            && d.cost.colored[4] > 0
            && self
                .permanents(p)
                .any(|x| self.def_of(x).green_permanents_pay_life_for_g && !self.lost_abilities(x));
        !d.types.land
            && d.alt_cost.is_none()
            && d.lp_pb.sneak.is_none()
            && d.lp_pb.mayhem.is_none()
            && d.mana_ext.alt_cost_ext.is_none()
            && d.mana_ext.escape.is_none()
            && d.mana_ext.madness.is_none()
            && d.lp_ns.miracle.is_none()
            && Game::phyrexian_pips(d) == 0
            && d.morph.is_none()
            && d.mana_ext.prototype.is_none()
            && d.warp.is_none()
            && d.mana_ext.freerunning.is_none()
            && d.mana_ext.cleave.is_none()
            && !self.monolith_alt(p, c)
            && !defiler
            && self
                .lppa_watched()
                .into_iter()
                .any(|x| self.obj(x).controller == p && self.def_of(x).lp_pa.wubrg_rather_than_mana_cost)
    }

    /// Legion's Initiative: the beginning of a combat returns the cards it exiled (still in exile as
    /// those objects) under their owners' control; they gain haste until end of turn.
    pub(super) fn lppa_legion_return(&mut self) {
        for (c, zcc) in std::mem::take(&mut self.lppa.legion) {
            if self.obj(c).zone != Zone::Exile || self.obj(c).zcc != zcc {
                continue;
            }
            let owner = self.obj(c).owner;
            self.move_to_under(c, owner);
            if self.obj(c).zone == Zone::Battlefield {
                let zcc = self.obj(c).zcc;
                self.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HASTE,
                    dies: None,
                });
            }
        }
    }

    /// Banishing Knack, Retraction Helix: the granted "{T}: Return target nonland permanent to its
    /// owner's hand." of a creature that has it this turn.
    pub(super) fn lppa_granted_activated(&self, id: ObjId) -> Option<&'static Activated> {
        if self.lppa.knack.is_empty() {
            return None;
        }
        let o = self.obj(id);
        let turn = self.turn;
        (o.zone == Zone::Battlefield
            && self
                .lppa
                .knack
                .iter()
                .any(|&(c, zcc, t)| c == id && zcc == o.zcc && t == turn))
        .then(knack_ability)
    }

    /// Verity Circle: `id` became tapped; each watched Circle an opponent of its controller controls
    /// triggers, unless `id` is being declared as an attacker.
    fn lppa_verity(&mut self, id: ObjId) {
        let q = self.obj(id).controller;
        if !self.types_of(id).creature || (self.step == Step::DeclareAttackers && q == self.active) {
            return;
        }
        for x in self.lppa_watched() {
            let k = self.obj(x).controller;
            if let (Some(n), true) = (self.def_of(x).lp_pa.opponent_creature_tapped_trigger, k != q) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    ..Game::casting(x, k)
                });
            }
        }
    }

    /// Cavalcade of Calamity: each attacker with power 1 or less its controller's Cavalcades see.
    fn lppa_small_attackers(&mut self, attackers: &[ObjId]) {
        for x in self.lppa_watched() {
            let Some(n) = self.def_of(x).lp_pa.small_attacker_trigger else {
                continue;
            };
            let k = self.obj(x).controller;
            for &a in attackers {
                if self.obj(a).controller == k && self.power(a) <= 1 {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(a),
                        ..Game::casting(x, k)
                    });
                    self.w4bugs_note_attacking(a);
                }
            }
        }
    }

    /// The player or planeswalker attacker `a` is attacking.
    pub(super) fn lppa_attacked_by(&self, a: ObjId) -> Option<Target> {
        let c = self.combat.as_ref()?;
        if !c.attackers.contains(&a) {
            return None;
        }
        if let Some(&(_, w)) = c.at_planeswalker.iter().find(|w| w.0 == a) {
            return Some(Target::Object(w));
        }
        if let Some(&(_, q)) = c.attacked.iter().find(|x| x.0 == a) {
            return Some(Target::Player(q));
        }
        Some(Target::Player(self.defender()))
    }

    /// Samut: an instant or sorcery spell its controller controls a Samut.
    pub(super) fn lppa_split_second(&self, i: &StackItem) -> bool {
        if self.lppa.watch.is_empty() {
            return false;
        }
        let t = self.types_of(i.source);
        (t.instant || t.sorcery)
            && self.lppa.watch.iter().any(|&x| {
                self.obj(x).zone == Zone::Battlefield
                    && self.obj(x).controller == i.controller
                    && self.def_of(x).lp_pa.instants_sorceries_split_second
                    && !self.lost_abilities(x)
            })
    }

    /// Baral: a spell or ability `p` controls countered a spell.
    pub(super) fn lppa_countered(&mut self, p: PlayerId) {
        for x in self.lppa_watched() {
            if let (Some(n), true) = (
                self.def_of(x).lp_pa.counters_a_spell_trigger,
                self.obj(x).controller == p,
            ) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Generous Patron: counters were put on creature `id`; "you" is the resolving item's controller.
    pub(super) fn lppa_counters_put(&mut self, id: ObjId) {
        let owner = self.obj(id).controller;
        let Some(p) = self.resolving.as_ref().map(|r| r.item.controller) else {
            return;
        };
        if p == owner {
            return;
        }
        for x in self.lppa_watched() {
            if let (Some(n), true) = (
                self.def_of(x).lp_pa.counters_on_others_trigger,
                self.obj(x).controller == p,
            ) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Sigil of Sleep: the creature (`source`, `zcc`) it enchants dealt damage to player `q`.
    pub(super) fn lppa_enchanted_damaged_player(&mut self, source: ObjId, zcc: u32, q: PlayerId) {
        for x in self.lppa_watched() {
            let Some(n) = self.def_of(x).lp_pa.enchanted_damages_player_trigger else {
                continue;
            };
            if self.obj(x).attached_to == Some((source, zcc)) {
                let k = self.obj(x).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: Some(q),
                    ..Game::casting(x, k)
                });
            }
        }
    }

    /// Phyrexian Revoker: its controller named the card `c`'s name.
    pub(super) fn lppa_revoker_named(&mut self, c: ObjId) {
        if let Some(r) = self.lppa.revoker_pick.take() {
            if self.obj(r).zone == Zone::Battlefield {
                let (zcc, name) = (self.obj(r).zcc, self.def_of(c).name.clone());
                self.lppa.revoked.push((r, zcc, name));
            }
        }
    }

    /// Phyrexian Revoker: `id` has a name a Revoker on the battlefield chose.
    pub(super) fn lppa_revoked(&self, id: ObjId) -> bool {
        let name = &self.def_of(id).name;
        self.lppa.revoked.iter().any(|(r, zcc, n)| {
            let o = self.obj(*r);
            o.zone == Zone::Battlefield && o.zcc == *zcc && n == name && !self.lost_abilities(*r)
        })
    }

    /// An instant or sorcery `card` was cast by `p`: Veyran's record of the triggers it caused (from
    /// `from`), and storm from Prismari, the Inspiration or Ral's emblem.
    pub(super) fn lppa_instant_sorcery_cast(&mut self, p: PlayerId, card: ObjId, from: usize) {
        if !self.lppa.watch.is_empty() {
            let to = self.triggered.len();
            self.lppa.veyran.push((from, to, p));
        }
        let earlier: i32 = self.seats().map(|q| self.spells_cast[q] as i32).sum::<i32>() - 1;
        let mut storms: Vec<(ObjId, usize)> = self
            .lppa_watched()
            .into_iter()
            .filter(|&x| self.obj(x).controller == p)
            .filter_map(|x| self.def_of(x).lp_pa.grants_storm_trigger.map(|n| (x, n)))
            .collect();
        for &(q, ral) in &self.lppa.storm_emblems {
            if let (true, Some(n)) = (q == p, self.def_of(ral).lp_pa.storm_emblem_trigger) {
                storms.push((ral, n));
            }
        }
        for (x, n) in storms {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                amount: earlier.max(0),
                ..Game::casting(x, p)
            });
        }
    }

    /// Winter Orb: an untapped one on the battlefield (read as the untap step begins).
    pub(super) fn lppa_winter_orb(&self) -> bool {
        !self.lppa.watch.is_empty()
            && self
                .lppa_watched()
                .into_iter()
                .any(|x| self.def_of(x).lp_pa.untap_one_land_while_untapped && !self.obj(x).tapped)
    }

    /// The World Tree: `p` controls one with six or more lands.
    pub(super) fn lppa_lands_any_color(&self, p: PlayerId) -> bool {
        self.lppa_watched()
            .into_iter()
            .any(|x| self.obj(x).controller == p && self.def_of(x).lp_pa.lands_any_color_with_six_lands)
            && self.permanents(p).filter(|&x| self.types_of(x).land).count() >= 6
    }

    /// Scion of Draco: a creature's keywords by its colors, while its controller controls one.
    pub(super) fn lppa_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return k;
        }
        let p = o.controller;
        let scion = self.lppa.watch.iter().any(|&x| {
            self.obj(x).zone == Zone::Battlefield
                && self.obj(x).controller == p
                && self.def_of(x).lp_pa.color_keywords
                && !self.lost_abilities(x)
        });
        if !scion {
            return k;
        }
        const BY_COLOR: [Keywords; 5] = [
            Keywords::VIGILANCE,
            Keywords::HEXPROOF,
            Keywords::LIFELINK,
            Keywords::FIRST_STRIKE,
            Keywords::TRAMPLE,
        ];
        let colors = self.colors_of(id);
        (0..5).filter(|&c| colors[c]).fold(k, |k, c| k.with(BY_COLOR[c]))
    }
}
