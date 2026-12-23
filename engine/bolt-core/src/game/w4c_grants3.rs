//! Push 4 core, lane grants3: permanents turned or put face down (CR 708), and pieces of cards that
//! give abilities to groups (game/w4c_p2.rs has the giving itself).
//!
//! **Face down.** Built on `Object::face_down` and lane facedown (game/w4c_facedown.rs), which has
//! manifest, morph and "turned face up". Added here:
//!
//! - "a 2/2 Cyberman artifact creature": what a face-down permanent is when the effect lists it
//!   (CR 708.2a), [`face_down_cyberman_def`];
//! - turning a permanent already on the battlefield face down ([`Game::w4g3_turn_down`]);
//! - putting cards onto the battlefield face down without manifesting them ([`Game::w4g3_put_down`]).
//!
//! Neither of those manifests or cloaks, so only a morph or disguise cost turns such a permanent face
//! up (CR 702.37e, 708.7), not its mana cost. One that everybody saw before it was turned or put face
//! down is known to everybody, so `Game::hidden_face_down` leaves it out.
//!
//! What a copy effect made of a permanent is under its face-down status (CR 613.2b, 707.2): its copy
//! exceptions are put away while it's face down ([`Down::was`]). An effect that made it something else
//! goes on applying to it (`Game::w4g3_stages`), a triggered ability it gave included
//! ([`face_down_keeping`]).
//!
//! Every hook is behind [`W4cGrants3State::on`], set only by a card with [`W4cGrants3Ext::card`].

use super::w3c_c::Flags;
use super::*;
use crate::effect::Trigger;

/// What a card of this lane has besides its triggers and effects (`ManaExt::w4c_grants3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cGrants3Ext {
    /// Set on every card that needs this lane's hooks.
    pub card: bool,
    /// "As this creature enters, turn all other nontoken creatures face down." (Ixidron)
    pub turns_others_face_down: bool,
    /// "As long as this Equipment is attached to a creature, you may cast creature spells from the top
    /// of your library." (Summoning Materia)
    pub top_creatures_while_attached: bool,
    /// "As long as a creature card with flying is in a graveyard, this creature has flying. The same is
    /// true for ..." (Cairn Wanderer)
    pub keywords_from_graveyards: bool,
    /// "If a creature card with flying was exiled with this creature's delve ability, this creature has
    /// flying. The same is true for ..." (Soulflayer)
    pub keywords_from_delved: bool,
    /// "Wraiths you control have protection from Ring-bearers." (Lord of the Nazgul)
    pub wraiths_protected_from_ring_bearers: bool,
    /// "Other Dogs you control have unleash. Creatures you control with counters on them have haste."
    /// (Tesak, Judith's Hellhound)
    pub other_dogs_unleash: bool,
    /// "As this Equipment becomes attached to a creature, choose a color. Equipped creature has
    /// protection from the last chosen color." (Sanctuary Blade)
    pub color_as_attached: bool,
    /// "As this creature enters, secretly choose an opponent." (Guardian Archon)
    pub chooses_opponent: bool,
}

/// This lane's trigger conditions ([`When::W4cGrants3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGrants3When {
    /// "Whenever you cast a colorless creature spell".
    YouCastColorlessCreature,
    /// "Whenever you attack with creatures with total power N or greater".
    YouAttackWithTotalPower(i32),
    /// "At end of combat, if [this] and at least two other creatures attacked this combat".
    EndOfCombatAttackedWithTwoOthers,
}

/// This lane's effects ([`Effect::LaneW4cGrants3`]). "Cyberman": face down, a 2/2 Cyberman artifact
/// creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGrants3Effect {
    /// Turn the creature in this slot face down. It's a Cyberman.
    SlotToCyberman(u8),
    /// Each opponent mills X cards. Put all creature cards milled this way onto the battlefield as
    /// Cybermen under your control. X is the source's (CR 107.3m).
    OpponentsMillXToCybermen,
    /// Put the top N cards of the damaged player's library onto the battlefield as Cybermen under your
    /// control.
    DamagedPlayersTopToCybermen(usize),
    /// Return the card in the first target slot (the one that died) to the battlefield under your
    /// control, a tapped Cyberman.
    ThatCardToTappedCyberman,
    /// Return the source from the graveyard to the battlefield face down under your control.
    ReturnSourceFaceDown,
    /// Turn the source face down.
    TurnSourceFaceDown,
    /// The player in this slot exiles their graveyard, with the source.
    ExileGraveyardWithSource(u8),
    /// Put all creature cards exiled with the source onto the battlefield as Cybermen under your
    /// control.
    ExiledWithSourceToCybermen,
    /// Exile each target. For each permanent exiled this way, its controller cloaks the top card of
    /// their library.
    ExileTargetsControllersCloak,
    /// Each opponent faces a villainous choice (CR 701.55a): each artifact creature you control deals 1
    /// damage to that opponent, or you draw a card and chaos ensues.
    VillainousArtifactCreaturesOrDraw,
    /// You may turn a face-down creature you control face up.
    MayTurnCreatureFaceUp,
    /// You may play the card exiled for this ability's cost this turn.
    MayPlayExiledForCost,
    /// Put a +1/+1 counter on each [subtype] you control.
    CounterOnEachYour(&'static str),
    /// Destroy each creature you don't control that was dealt damage this turn.
    DestroyDamagedYouDontControl,
    /// The source deals N damage to each attacking creature without flying.
    DamageAttackersWithoutFlying(i32),
    /// You may return an instant or sorcery card exiled with the source to its owner's hand.
    ReturnDelvedInstantOrSorcery,
    /// If you control `n` or more [sub]s, they have base power and toughness `pt`/`pt` until end of
    /// turn.
    IfManyBasePt { sub: &'static str, n: usize, pt: i32 },
    /// You and the permanent in this slot each gain protection from the player the source chose until
    /// end of turn.
    ProtectFromChosen(u8),
}

/// What a `LpPbWhy::W4cGrants3` choice is. Every player may see it, so it names nothing hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGrants3Ask {
    /// Missy, asked of each opponent: `Yes`, each artifact creature `you` control deals 1 damage to
    /// them; `No`, `you` draw a card.
    Villainous { you: PlayerId },
    /// Ugin's Mastery: `Pick` the face-down creature to turn face up, or `No`.
    TurnFaceUp,
    /// Ethereal Forager (it, its zone-change count): `Pick` the card to return, or `No`.
    ReturnDelved { source: ObjId, zcc: u32 },
}

/// A permanent that was turned or put face down without being manifested, cloaked or cast that way.
#[derive(Clone, Debug)]
struct Down {
    id: ObjId,
    zcc: u32,
    /// What it is face down, if not the usual 2/2 creature.
    def: Option<&'static CardDef>,
    /// Everybody saw what it is.
    seen: bool,
    /// Its copy exceptions, back when it's turned face up: its definition then, what other lanes keep of
    /// them, and its subtypes.
    was: Option<(usize, Flags, Vec<&'static str>, Option<&'static str>)>,
}

/// Lane grants3's state. Untouched (and `on` false) in a game without its cards.
#[derive(Clone, Debug, Default)]
pub struct W4cGrants3State {
    pub on: bool,
    down: Vec<Down>,
    /// The X each of this lane's permanents entered with: (it, its zone-change count, X).
    entered_x: Vec<(ObjId, u32, u8)>,
    /// The creatures dealt damage: (creature, its zone-change count, the turn).
    damaged: Vec<(ObjId, u32, u32)>,
    /// The cards exiled face up for an ability's cost, with their zone-change counts in exile.
    exiled_for_cost: Vec<(ObjId, u32)>,
    /// The opponents still to face the villainous choice.
    villains: Vec<PlayerId>,
    /// The keywords of the creature cards delved for a creature: (it, its zone-change count on the
    /// battlefield, keywords). They stay when those cards leave exile.
    delved: Vec<(ObjId, u32, Keywords)>,
    /// A card with [`W4cGrants3Ext::other_dogs_unleash`] is in the game.
    tesak: bool,
    /// A card with [`W4cGrants3Ext::wraiths_protected_from_ring_bearers`] is in the game.
    lord: bool,
    /// Creatures that entered with unleash still to be decided, once per instance.
    unleash: Vec<(ObjId, u32)>,
    /// What each Sanctuary Blade was attached to when its color was last asked.
    blades: Vec<(ObjId, u32, Option<(ObjId, u32)>)>,
    /// Permanents that entered with their opponent still to be chosen.
    to_choose: Vec<(ObjId, u32)>,
    /// The opponent each permanent chose, secretly.
    chose: Vec<(ObjId, u32, PlayerId)>,
    /// Players and permanents with protection from a player: (who, from whom, the turn it ends with).
    guarded: Vec<(Chosen, PlayerId, u32)>,
    /// The creatures declared as attackers this combat.
    attacked: Vec<(ObjId, u32)>,
    /// Who controlled each permanent that left the battlefield as it last existed there: (it, its
    /// zone-change count just after, that player). The last time only.
    left: Vec<(ObjId, u32, PlayerId)>,
}

/// The keywords a Cairn Wanderer takes from creature cards in graveyards (protection is
/// [`Game::w4g3_protection`] and [`def_protects`]).
const WANDERER: [Keywords; 14] = [
    Keywords::FLYING,
    Keywords::FEAR,
    Keywords::FIRST_STRIKE,
    Keywords::DOUBLE_STRIKE,
    Keywords::DEATHTOUCH,
    Keywords::HASTE,
    Keywords::ISLANDWALK,
    Keywords::FORESTWALK,
    Keywords::SWAMPWALK,
    Keywords::LIFELINK,
    Keywords::REACH,
    Keywords::TRAMPLE,
    Keywords::SHROUD,
    Keywords::VIGILANCE,
];

/// The keywords a Soulflayer takes from the creature cards exiled with its delve ability.
const SOULFLAYER: [Keywords; 11] = [
    Keywords::FLYING,
    Keywords::FIRST_STRIKE,
    Keywords::DOUBLE_STRIKE,
    Keywords::DEATHTOUCH,
    Keywords::HASTE,
    Keywords::HEXPROOF,
    Keywords::INDESTRUCTIBLE,
    Keywords::LIFELINK,
    Keywords::REACH,
    Keywords::TRAMPLE,
    Keywords::VIGILANCE,
];

/// Those of `list` that `k` has.
fn shared(list: &[Keywords], k: Keywords) -> Keywords {
    list.iter()
        .filter(|&&w| k.has(w))
        .fold(Keywords::NONE, |all, &w| all.with(w))
}

/// "It's a 2/2 Cyberman artifact creature": no name, mana cost, color or abilities (CR 708.2a).
fn face_down_cyberman_def() -> &'static CardDef {
    static D: std::sync::OnceLock<CardDef> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let mut d = face_down_def().clone();
        d.types.artifact = true;
        d.subtypes = vec!["Cyberman".to_string()];
        d
    })
}

/// What a permanent that was `d` is once it's turned face down; `None`: the usual 2/2 creature. Its
/// own abilities are gone (CR 708.2a), but a triggered ability an effect gave it as it became
/// something else stays (CR 611.2a). Such an ability is in `d` with `Condition::StageAtLeast`, which
/// is still checked as it would trigger (Kellan, Planar Trailblazer).
fn face_down_keeping(d: &CardDef, cyberman: bool) -> Option<&'static CardDef> {
    static ALL: std::sync::Mutex<Vec<&'static CardDef>> = std::sync::Mutex::new(Vec::new());
    let given = |t: &&Trigger| matches!(t.ability.condition, Some(Condition::StageAtLeast(_)));
    let kept: Vec<Trigger> = d.triggers.iter().filter(given).cloned().collect();
    if kept.is_empty() {
        return cyberman.then(face_down_cyberman_def);
    }
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&f) = all
        .iter()
        .find(|f| f.types.artifact == cyberman && f.triggers == kept)
    {
        return Some(f);
    }
    let mut f = if cyberman {
        face_down_cyberman_def().clone()
    } else {
        face_down_def().clone()
    };
    f.triggers = kept;
    let f: &'static CardDef = Box::leak(Box::new(f)); // one for each such card
    all.push(f);
    Some(f)
}

impl Game {
    /// Card `def` is in the game (`note_def_gates`).
    pub(super) fn w4g3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let ext = d.mana_ext.w4c_grants3;
        self.w4g3.on |= ext.card || d.back.as_ref().is_some_and(|b| b.mana_ext.w4c_grants3.card);
        self.w4g3.tesak |= ext.other_dogs_unleash;
        self.w4g3.lord |= ext.wraiths_protected_from_ring_bearers;
    }

    // ---------------------------------------------------------------- face down

    fn w4g3_down(&self, id: ObjId) -> Option<&Down> {
        let o = self.obj(id);
        self.w4g3
            .down
            .iter()
            .find(|e| e.id == id && e.zcc == o.zcc && o.face_down)
    }

    /// What `id` is face down, if this lane says so (`Game::face_down_def_of`).
    pub(super) fn w4g3_face_down_def(&self, id: ObjId) -> Option<&'static CardDef> {
        self.w4g3_down(id).and_then(|e| e.def)
    }

    /// Whether `id` was turned or put face down by this lane: not manifested, cloaked or cast face down,
    /// so its mana cost doesn't turn it face up, and disguise gives it no ward (CR 702.37e, 708.2a).
    pub(super) fn w4g3_only_morph(&self, id: ObjId) -> bool {
        self.w4g3.on && self.w4g3_down(id).is_some()
    }

    /// `hidden_face_down`: nothing for one everybody saw, else it may be any card.
    pub(super) fn w4g3_slot(&self, id: ObjId, slot: FaceDownSlot) -> Option<FaceDownSlot> {
        match self.w4g3_down(id) {
            Some(e) if e.seen => None,
            Some(_) => Some(FaceDownSlot::Any),
            None => Some(slot),
        }
    }

    fn w4g3_note_down(&mut self, e: Down) {
        let objects = &self.objects;
        self.w4g3.down.retain(|d| {
            let o = &objects[d.id.0 as usize];
            d.id != e.id && o.zcc == d.zcc && o.face_down
        });
        self.w4g3.down.push(e);
    }

    /// Turns `id` face down where it is (CR 708.2b: a face-down permanent stays as it is, and so does a
    /// double-faced one, CR 712.13).
    fn w4g3_turn_down(&mut self, id: ObjId, cyberman: bool) {
        let o = self.obj(id);
        let card = if self.is_token(id) {
            o.def
        } else {
            o.printed_def.unwrap_or(o.def)
        };
        let d = &self.defs[card];
        let double_faced = d.back.is_some();
        if o.zone != Zone::Battlefield || o.face_down || double_faced {
            return;
        }
        let copied = self.is_token(id) || o.printed_def.is_some();
        let (def, zcc) = (o.def, o.zcc);
        let face_down = face_down_keeping(self.def_of(id), cyberman);
        let was = copied.then(|| {
            let o = self.obj_mut(id);
            let flags = Flags::of(o);
            let soulbond = o.lost_soulbond; // not a copy's: it stays
            Flags::default().put(o);
            o.lost_soulbond = soulbond;
            let subtypes = std::mem::take(&mut o.extra_subtypes);
            (def, flags, subtypes, o.subtype_override.take())
        });
        self.w4g3_note_down(Down {
            id,
            zcc,
            def: face_down,
            seen: true,
            was,
        });
        // One that was manifested or cloaked and turned face up since isn't any more.
        self.w4cfd_forget(id);
        self.lpo.cloaked.retain(|e| e.0 != id);
        self.obj_mut(id).face_down = true;
        self.resync_static_source(id);
    }

    /// `id` is about to be turned face up: the copy it was is there again.
    pub(super) fn w4g3_turning_up(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let Some(i) = self.w4g3.down.iter().position(|e| e.id == id && e.zcc == zcc) else {
            return;
        };
        let e = self.w4g3.down.remove(i);
        let Some((def, flags, mut subtypes, only)) = e.was else {
            return;
        };
        let o = self.obj_mut(id);
        if o.def != def {
            return; // that copy effect ended
        }
        flags.put(o);
        subtypes.append(&mut o.extra_subtypes);
        o.extra_subtypes = subtypes;
        o.subtype_override = only.or(o.subtype_override);
    }

    /// The stages of `id` (`Object::stage`): an effect made it what they say, so they stay when it's
    /// turned face down.
    pub(super) fn w4g3_stages(&self, id: ObjId) -> &[crate::card::Stage] {
        let o = self.obj(id);
        if o.face_down && o.stage > 0 {
            &self.defs[o.def].stages
        } else {
            &self.def_of(id).stages
        }
    }

    /// Puts `card` onto the battlefield face down under `p`'s control, not manifested. `seen`: everybody
    /// saw which card it is.
    fn w4g3_put_down(&mut self, p: PlayerId, card: ObjId, cyberman: bool, seen: bool) {
        let zcc = self.obj(card).zcc + 1; // as it enters, so its entering sees it
        self.w4g3_note_down(Down {
            id: card,
            zcc,
            def: cyberman.then(face_down_cyberman_def),
            seen,
            was: None,
        });
        self.obj_mut(card).face_down = true;
        self.move_to_under(card, p);
        if self.obj(card).zone != Zone::Battlefield {
            self.obj_mut(card).face_down = false;
        }
    }

    /// `p` cloaks the top card of their library (CR 701.58a).
    fn w4g3_cloak_top(&mut self, p: PlayerId) {
        let Some(&c) = self.players[p].library.last() else {
            return;
        };
        self.w4cfd_manifest(p, c);
        if self.obj(c).zone == Zone::Battlefield {
            let zcc = self.obj(c).zcc;
            self.lpo.cloaked.push((c, zcc));
        }
    }

    // ---------------------------------------------------------------- events

    /// `id` entered the battlefield, or just became what it entered as a copy of (CR 614.12, 707.5).
    /// One that has no abilities as it enters (Dress Down) does none of it.
    pub(super) fn w4g3_entered(&mut self, id: ObjId) {
        let lost = self.lost_abilities(id);
        if !lost && self.obj(id).zone == Zone::Battlefield && self.types_of(id).creature {
            let zcc = self.obj(id).zcc;
            let n = usize::from(self.def_of(id).unleash) + self.w4g3_unleash_given(id);
            self.w4g3.unleash.retain(|e| e.0 != id);
            self.w4g3.unleash.extend(std::iter::repeat_n((id, zcc), n));
        }
        let ext = self.def_of(id).mana_ext.w4c_grants3;
        let o = self.obj(id);
        if !ext.card || o.zone != Zone::Battlefield {
            return;
        }
        let entry = (id, o.zcc, o.x);
        self.w4g3.entered_x.retain(|e| e.0 != id);
        self.w4g3.entered_x.push(entry);
        if lost {
            return;
        }
        if ext.chooses_opponent {
            self.w4g3.to_choose.retain(|e| e.0 != id);
            self.w4g3.to_choose.push((id, entry.1));
        }
        if ext.turns_others_face_down {
            let others: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| x != id && !self.is_token(x) && self.types_of(x).creature)
                .collect();
            for x in others {
                self.w4g3_turn_down(x, false);
            }
        }
    }

    /// `id` left the battlefield, where `last` controlled it.
    pub(super) fn w4g3_left(&mut self, id: ObjId, last: PlayerId) {
        let entry = (id, self.obj(id).zcc, last);
        self.w4g3.left.retain(|e| e.0 != id);
        self.w4g3.left.push(entry);
    }

    /// Who controls `source` for what is happening now. If the object meant has left the battlefield,
    /// whoever controlled it last (CR 608.2h): the card is back with its owner.
    pub(super) fn w4g3_source_controller(&self, source: ObjId) -> PlayerId {
        let o = self.obj(source);
        let Some(item) = self.resolving.as_ref().map(|r| &r.item) else {
            return o.controller;
        };
        let last = self.w4g3.left.iter().find(|e| e.0 == source);
        if item.source != source {
            // Another card's effect has it do something ("that creature deals damage").
            return match last {
                Some(e) if !matches!(o.zone, Zone::Battlefield | Zone::Stack) => e.2,
                _ => o.controller,
            };
        }
        if matches!(item.kind, StackKind::Spell | StackKind::SpellCopy) {
            return item.controller;
        }
        if o.zone == Zone::Battlefield && self.still_same_source(item) {
            return o.controller;
        }
        match last {
            // The ability was on the stack before its source left.
            Some(e) if item.source_zcc.is_some_and(|z| z + 1 == e.1) => e.2,
            // It triggered as its source left, its cost was the source, or it's from another zone.
            _ => item.controller,
        }
    }

    /// Whether `x` has protection from player `from` (CR 702.16k).
    pub(super) fn w4g3_guarded(&self, x: Chosen, from: PlayerId) -> bool {
        self.w4g3.guarded.iter().any(|g| *g == (x, from, self.turn))
    }

    /// Damage was dealt to the permanent `id`.
    pub(super) fn w4g3_dealt_damage(&mut self, id: ObjId) {
        let entry = (id, self.obj(id).zcc, self.turn);
        self.w4g3.damaged.retain(|e| e.2 == entry.2 && *e != entry);
        self.w4g3.damaged.push(entry);
    }

    /// `p` cast the creature spell `card`.
    pub(super) fn w4g3_creature_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.colors_of(card) == [false; 5] {
            self.fire(
                p,
                When::W4cGrants3(W4cGrants3When::YouCastColorlessCreature),
                None,
            );
        }
    }

    /// Attackers were declared.
    pub(super) fn w4g3_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        self.w4g3.attacked = attackers.iter().map(|&a| (a, self.obj(a).zcc)).collect();
        if attackers.is_empty() {
            return;
        }
        let total: i64 = attackers.iter().map(|&a| i64::from(self.power(a))).sum();
        let p = self.active;
        let mut whens: Vec<When> = Vec::new();
        for x in self.permanents(p) {
            for t in &self.def_of(x).triggers {
                if let When::W4cGrants3(W4cGrants3When::YouAttackWithTotalPower(n)) = t.when {
                    if total >= i64::from(n) && !whens.contains(&t.when) {
                        whens.push(t.when);
                    }
                }
            }
        }
        for w in whens {
            self.fire(p, w, None);
        }
    }

    /// `card` was exiled from the battlefield, face up, for an ability's cost.
    pub(super) fn w4g3_exiled_for_cost(&mut self, card: ObjId) {
        let o = self.obj(card);
        let entry = (card, o.zcc);
        let exiled = o.zone == Zone::Exile;
        self.w4g3.exiled_for_cost.retain(|e| e.0 != card);
        if exiled && !self.is_token(card) {
            self.w4g3.exiled_for_cost.push(entry);
        }
    }

    /// A combat phase begins. The last one may have ended without its end of combat step (Time Stop).
    pub(super) fn w4g3_combat_begins(&mut self) {
        self.w4g3.attacked.clear();
    }

    /// The end of combat step begins (CR 511.2).
    pub(super) fn w4g3_end_of_combat(&mut self) {
        let attacked = std::mem::take(&mut self.w4g3.attacked);
        if attacked.len() < 3 {
            return;
        }
        for (x, zcc) in attacked {
            let o = self.obj(x);
            if o.zcc != zcc || o.zone != Zone::Battlefield || self.lost_abilities(x) {
                continue;
            }
            let (p, when) = (
                o.controller,
                When::W4cGrants3(W4cGrants3When::EndOfCombatAttackedWithTwoOthers),
            );
            let triggers: Vec<usize> = (0..self.def_of(x).triggers.len())
                .filter(|&n| self.def_of(x).triggers[n].when == when)
                .collect();
            for n in triggers {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    source_zcc: Some(zcc),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// `card`, a spell, was just paid for with delve; `before` is its controller's graveyard before.
    pub(super) fn w4g3_delved(&mut self, card: ObjId, before: &[ObjId]) {
        let zcc = self.obj(card).zcc + 1; // on the battlefield
        self.w4g3.delved.retain(|e| e.0 != card);
        for &c in before {
            let o = self.obj(c);
            if o.zone != Zone::Exile {
                continue;
            }
            let entry = (card, zcc, c, o.zcc);
            if self.types_of(c).creature {
                let k = shared(&SOULFLAYER, self.def_of(c).keywords);
                self.w4g3.delved.push((card, zcc, k));
            }
            self.exiled_with.push(entry);
        }
    }

    // ---------------------------------------------------------------- "as this enters", "as this becomes attached"

    /// Before a player gets priority: asks what is chosen as a permanent enters or becomes attached
    /// (CR 614.12a). True if a decision is now pending.
    pub(super) fn w4g3_before_priority(&mut self, p: PlayerId) -> bool {
        while !self.w4g3.to_choose.is_empty() {
            let (x, zcc) = self.w4g3.to_choose.remove(0);
            let o = self.obj(x);
            if o.zcc != zcc || o.zone != Zone::Battlefield {
                continue;
            }
            let you = o.controller;
            let opponents: Vec<PlayerId> = self.opponents(you).collect();
            if let [q] = opponents[..] {
                self.w4g3_chose(x, zcc, q);
                continue;
            }
            self.mpmd_open(x, vec![you]); // the others only see that a choice is made (game/mp_md.rs)
            self.after_choice = Some((AfterChoice::W4cGrants3(x, zcc), p));
            let purpose = PlayerPurpose::Opponent;
            self.ask(you, Decision::ChooseOpponent { purpose });
            if self.decision.is_some() {
                return true;
            }
            self.after_choice = None;
            self.mpmd_close();
        }
        while !self.w4g3.unleash.is_empty() {
            let (x, zcc) = self.w4g3.unleash.remove(0);
            let (o, you) = (self.obj(x), self.obj(x).controller);
            if o.zcc == zcc && o.zone == Zone::Battlefield {
                self.lppd.enter_then = Some(p);
                self.ask(you, Decision::Unleash { card: x });
                if self.decision.is_some() {
                    return true;
                }
                self.lppd.enter_then = None;
            }
        }
        let blades: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).mana_ext.w4c_grants3.color_as_attached)
            .collect();
        for x in blades {
            let (zcc, you) = (self.obj(x).zcc, self.obj(x).controller);
            let host = self.obj(x).attached_to.filter(|&(h, z)| {
                let o = self.obj(h);
                o.zcc == z && o.zone == Zone::Battlefield && self.types_of(h).creature
            });
            let last = self.w4g3.blades.iter().position(|e| (e.0, e.1) == (x, zcc));
            let last = last.map(|i| self.w4g3.blades.remove(i)).and_then(|e| e.2);
            self.w4g3.blades.push((x, zcc, host));
            if host.is_some() && host != last && !self.lost_abilities(x) {
                self.lppd.enter_then = Some(p);
                self.ask(you, Decision::ChooseColor { card: x });
                if self.decision.is_some() {
                    return true;
                }
                self.lppd.enter_then = None;
            }
        }
        false
    }

    /// The permanent `id` chose the opponent `q`, and nobody else is told.
    pub(super) fn w4g3_chose(&mut self, id: ObjId, zcc: u32, q: PlayerId) {
        if self.mpmd_is_open(id) {
            self.mpmd_close();
        }
        self.w4g3.chose.retain(|e| e.0 != id);
        self.w4g3.chose.push((id, zcc, q));
    }

    /// The opponent `id` chose, if it did.
    pub(super) fn w4g3_chosen(&self, id: ObjId) -> Option<PlayerId> {
        let zcc = self.obj(id).zcc;
        self.w4g3
            .chose
            .iter()
            .find(|e| (e.0, e.1) == (id, zcc))
            .map(|e| e.2)
    }

    /// `p` reveals the player `id` chose, as a cost.
    pub(super) fn w4g3_reveal(&mut self, p: PlayerId, id: ObjId) {
        if let Some(q) = self.w4g3_chosen(id) {
            self.mpmd_reveal_one(id, p, SecretChoice::Player(q));
        }
    }

    // ---------------------------------------------------------------- abilities other cards give

    /// `p`'s permanents whose card has this piece, and that haven't lost their abilities.
    fn w4g3_sources(
        &self,
        p: PlayerId,
        piece: impl Fn(&W4cGrants3Ext) -> bool,
    ) -> impl Iterator<Item = ObjId> + '_ {
        let has: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| piece(&self.def_of(x).mana_ext.w4c_grants3))
            .collect();
        has.into_iter().filter(move |&x| !self.lost_abilities(x))
    }

    /// How many instances of unleash other permanents give the creature `id`.
    fn w4g3_unleash_given(&self, id: ObjId) -> usize {
        if !self.w4g3.tesak || !self.has_subtype(id, "Dog") {
            return 0;
        }
        self.w4g3_sources(self.obj(id).controller, |e| e.other_dogs_unleash)
            .filter(|&x| x != id)
            .count()
    }

    /// The creature cards in all graveyards.
    fn w4g3_dead_creatures(&self) -> impl Iterator<Item = &CardDef> {
        self.players
            .iter()
            .flat_map(|p| p.graveyard.iter())
            .map(move |&c| self.def_of(c))
            .filter(|d| d.types.creature)
    }

    /// Whether `id` is a permanent that takes keywords from graveyards.
    fn w4g3_wanders(&self, id: ObjId) -> bool {
        self.def_of(id).mana_ext.w4c_grants3.keywords_from_graveyards
            && self.obj(id).zone == Zone::Battlefield
            && !self.lost_abilities(id)
    }

    /// `k`, `id`'s own keywords, with the ones this lane's cards give it.
    pub(super) fn w4g3_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return k;
        }
        let mut k = k;
        if self.w4g3_wanders(id) {
            for d in self.w4g3_dead_creatures() {
                k = k.with(shared(&WANDERER, d.keywords));
            }
        }
        if self.def_of(id).mana_ext.w4c_grants3.keywords_from_delved && !self.lost_abilities(id) {
            for e in self.w4g3.delved.iter().filter(|e| (e.0, e.1) == (id, o.zcc)) {
                k = k.with(e.2);
            }
        }
        if self.w4g3.tesak && self.types_of(id).creature {
            let given = self
                .w4g3_sources(o.controller, |e| e.other_dogs_unleash)
                .next()
                .is_some();
            if given && !self.w3ch_counters(id).is_empty() {
                k = k.with(Keywords::HASTE);
            }
            // CR 702.98a: it can't block as long as it has a +1/+1 counter on it.
            if o.counters > 0 && !self.lost_abilities(id) && self.w4g3_unleash_given(id) > 0 {
                k = k.with(Keywords::CANT_BLOCK);
            }
        }
        k
    }

    /// The colors this lane's cards give `id` protection from (`Game::protection`).
    pub(super) fn w4g3_protection(&self, id: ObjId) -> [bool; 5] {
        let mut p = [false; 5];
        if self.w4g3_wanders(id) {
            for s in self.w4g3_dead_creatures().flat_map(|d| &d.statics) {
                if s.scope == Scope::This && s.condition.is_none() && !s.your_turn_only {
                    for (has, c) in p.iter_mut().zip(s.protection) {
                        *has |= c;
                    }
                }
            }
        }
        if self.obj(id).zone == Zone::Battlefield {
            let zcc = self.obj(id).zcc;
            for &(x, z, _) in &self.w4g3.blades {
                let o = self.obj(x);
                if o.zcc == z
                    && o.zone == Zone::Battlefield
                    && o.attached_to == Some((id, zcc))
                    && self.def_of(x).mana_ext.w4c_grants3.color_as_attached
                    && !self.lost_abilities(x)
                {
                    if let Some(c) = o.chosen_color {
                        p[c as usize] = true;
                    }
                }
            }
        }
        p
    }

    /// Whether `id` has protection from `source` through this lane's cards, other than from a color
    /// (`Game::protected_from`).
    pub(super) fn w4g3_protected_from(&self, id: ObjId, source: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        if !self.w4g3.guarded.is_empty() {
            let from = self.w4g3_source_controller(source);
            if self.w4g3_guarded(Chosen::Object(id, o.zcc), from) {
                return true; // CR 702.16k: from each object that player controls
            }
        }
        if self.w4g3.lord
            && self.is_ring_bearer(source)
            && self.has_subtype(id, "Wraith")
            && self
                .w4g3_sources(o.controller, |e| e.wraiths_protected_from_ring_bearers)
                .next()
                .is_some()
        {
            return true;
        }
        self.w4g3_wanders(id)
            && self
                .w4g3_dead_creatures()
                .any(|d| self.w4g3_def_protects(d, source))
    }

    /// Whether `d`'s own protection abilities, those from a color aside, cover `source`.
    fn w4g3_def_protects(&self, d: &CardDef, source: ObjId) -> bool {
        let (s, t) = (self.obj(source), self.types_of(source));
        d.protection_from_everything
            || (d.mana_ext.pa_protection_from_instants && t.instant)
            || (d.mana_ext.protection_from_spells_and_cast_this_turn
                && (s.zone == Zone::Stack
                    || (s.zone == Zone::Battlefield && s.was_cast && s.since_turn == self.turn)))
            || d.protection_from_planeswalkers_and
                .is_some_and(|sub| t.planeswalker || self.has_subtype(source, sub))
            || d.protection_from_subtype
                .is_some_and(|sub| self.has_subtype(source, sub))
    }

    /// Whether player `q` has protection from player `from` (CR 702.16k).
    pub(super) fn w4g3_player_protected(&self, q: PlayerId, from: PlayerId) -> bool {
        self.w4g3_guarded(Chosen::Player(q), from)
    }

    /// State-based actions: an Aura attached to a player with protection from its controller goes to
    /// the graveyard (CR 702.16c, 704.5m).
    pub(super) fn w4g3_auras_on_protected_players(&self, dies: &mut Vec<ObjId>) {
        if self.w4g3.guarded.is_empty() {
            return;
        }
        for &id in &self.battlefield {
            let o = self.obj(id);
            if o.enchanted_player
                .is_some_and(|q| self.w4g3_player_protected(q, o.controller))
                && !dies.contains(&id)
            {
                dies.push(id);
            }
        }
    }

    // ---------------------------------------------------------------- effects

    /// Resolves this lane's effects (`run_effect`).
    pub(super) fn w4g3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGrants3Effect) {
        let (p, src) = (item.controller, item.source);
        let src_zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match e {
            W4cGrants3Effect::SlotToCyberman(n) => {
                if let Some(x) = Game::slot_object(item, legal, n) {
                    self.w4g3_turn_down(x, true);
                }
            }
            W4cGrants3Effect::OpponentsMillXToCybermen => {
                let entered = self.w4g3.entered_x.iter().find(|e| (e.0, e.1) == (src, src_zcc));
                let x = usize::from(entered.map_or(0, |e| e.2));
                let mut milled = Vec::new();
                for q in self.opponents(p).collect::<Vec<_>>() {
                    milled.extend(self.mill(q, x));
                }
                let zone_ok = |g: &Game, c: ObjId| matches!(g.obj(c).zone, Zone::Graveyard | Zone::Exile);
                milled.retain(|&c| zone_ok(self, c) && self.types_of(c).creature);
                for c in milled {
                    if zone_ok(self, c) {
                        self.w4g3_put_down(p, c, true, true);
                    }
                }
            }
            W4cGrants3Effect::DamagedPlayersTopToCybermen(n) => {
                let q = self.damaged_player(item);
                let top: Vec<ObjId> = self.players[q].library.iter().rev().take(n).copied().collect();
                for c in top {
                    self.w4g3_put_down(p, c, true, false);
                }
            }
            W4cGrants3Effect::ThatCardToTappedCyberman => {
                let Some(&Chosen::Object(c, zcc)) = item.targets.first() else {
                    return;
                };
                let o = self.obj(c);
                if o.zone != Zone::Graveyard || o.zcc != zcc || self.is_token(c) {
                    return;
                }
                self.w4g3_put_down(p, c, true, true);
                if self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).tapped = true;
                }
            }
            W4cGrants3Effect::ReturnSourceFaceDown => {
                let there = self.still_same_source(item) && self.obj(src).zone == Zone::Graveyard;
                if there && !self.is_token(src) {
                    self.w4g3_put_down(p, src, false, true);
                }
            }
            W4cGrants3Effect::TurnSourceFaceDown => {
                if self.obj(src).zcc == src_zcc {
                    self.w4g3_turn_down(src, false);
                }
            }
            W4cGrants3Effect::ExileGraveyardWithSource(n) => {
                let Some(&Chosen::Player(q)) = item.targets.get(n as usize).filter(|_| legal[n as usize])
                else {
                    return;
                };
                for c in self.players[q].graveyard.clone() {
                    self.move_to(c, Zone::Exile);
                    let o = self.obj(c);
                    if o.zone == Zone::Exile {
                        let entry = (src, src_zcc, c, o.zcc);
                        self.exiled_with.push(entry);
                    }
                }
            }
            W4cGrants3Effect::ExiledWithSourceToCybermen => {
                let cards: Vec<ObjId> = self
                    .exiled_with
                    .iter()
                    .filter(|e| (e.0, e.1) == (src, src_zcc))
                    .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
                    .map(|e| e.2)
                    .filter(|&c| self.types_of(c).creature)
                    .collect();
                for c in cards {
                    self.w4g3_put_down(p, c, true, true);
                }
            }
            W4cGrants3Effect::ExileTargetsControllersCloak => {
                let targets: Vec<(ObjId, PlayerId)> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .map(|x| (x, self.obj(x).controller))
                    .collect();
                let mut cloaking = Vec::new();
                for (x, q) in targets {
                    self.move_to(x, Zone::Exile);
                    let gone = self.obj(x).zone;
                    if gone == Zone::Exile || (self.is_token(x) && gone != Zone::Battlefield) {
                        cloaking.push(q);
                    }
                }
                for q in cloaking {
                    self.w4g3_cloak_top(q);
                }
            }
            W4cGrants3Effect::VillainousArtifactCreaturesOrDraw => {
                self.w4g3.villains = self.opponents(p).collect();
                self.w4g3_next_villain(src, p);
            }
            W4cGrants3Effect::MayTurnCreatureFaceUp => {
                if !self.w4g3_can_turn_up(p).is_empty() {
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::W4cGrants3(W4cGrants3Ask::TurnFaceUp),
                        },
                    );
                }
            }
            W4cGrants3Effect::MayPlayExiledForCost => {
                let paid = item.extra.and_then(|c| {
                    let exiled = &self.w4g3.exiled_for_cost;
                    exiled.iter().copied().find(|e| e.0 == c)
                });
                if let Some((c, zcc)) = paid {
                    let turn = self.turn;
                    let o = self.obj_mut(c);
                    if o.zone == Zone::Exile && o.zcc == zcc {
                        o.playable = Some((p, turn));
                    }
                }
            }
            W4cGrants3Effect::CounterOnEachYour(sub) => {
                let ids: Vec<ObjId> = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).collect();
                for x in ids {
                    self.add_counters(x, 1);
                }
            }
            W4cGrants3Effect::DestroyDamagedYouDontControl => {
                let turn = self.turn;
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).controller != p && self.types_of(x).creature)
                    .filter(|&x| self.w4g3.damaged.contains(&(x, self.obj(x).zcc, turn)))
                    .collect();
                for x in ids {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.destroy(x);
                    }
                }
            }
            W4cGrants3Effect::DamageAttackersWithoutFlying(n) => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let hit: Vec<ObjId> = attackers
                    .into_iter()
                    .filter(|&a| self.obj(a).zone == Zone::Battlefield && self.types_of(a).creature)
                    .filter(|&a| !self.keywords(a).has(Keywords::FLYING))
                    .collect();
                for a in hit {
                    self.deal_damage(src, Target::Object(a), n);
                }
            }
            W4cGrants3Effect::ReturnDelvedInstantOrSorcery => {
                if !self.w4g3_delved_spells(src, src_zcc).is_empty() {
                    let ask = W4cGrants3Ask::ReturnDelved {
                        source: src,
                        zcc: src_zcc,
                    };
                    let why = LpPbWhy::W4cGrants3(ask);
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why,
                        },
                    );
                }
            }
            W4cGrants3Effect::IfManyBasePt { sub, n, pt } => {
                let ids: Vec<ObjId> = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).collect();
                if ids.len() < n {
                    return;
                }
                for x in ids {
                    let change = TypeChange {
                        turn: self.turn,
                        base_pt: Some((pt, pt)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(x, change);
                }
            }
            W4cGrants3Effect::ProtectFromChosen(n) => {
                // The ability was activated by the object that chose: it may have left since.
                let chose = self.w4g3.chose.iter().find(|e| (e.0, e.1) == (src, src_zcc));
                let Some(q) = chose.map(|e| e.2) else {
                    return;
                };
                let turn = self.turn;
                self.w4g3.guarded.retain(|g| g.2 == turn);
                self.w4g3.guarded.push((Chosen::Player(p), q, turn));
                if let Some(x) = Game::slot_object(item, legal, n) {
                    let zcc = self.obj(x).zcc;
                    self.w4g3.guarded.push((Chosen::Object(x, zcc), q, turn));
                }
            }
        }
    }

    /// The face-down creatures `p` controls that can be turned face up (an instant or sorcery card
    /// can't: CR 701.40g, 701.58g).
    fn w4g3_can_turn_up(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p).filter(|&x| self.can_turn_face_up(x)).collect()
    }

    /// The instant and sorcery cards still in exile that were exiled with this object.
    fn w4g3_delved_spells(&self, source: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|e| (e.0, e.1) == (source, zcc))
            .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
            .filter(|&c| {
                let t = self.types_of(c);
                t.instant || t.sorcery
            })
            .collect()
    }

    /// The next opponent faces the villainous choice, each after the one before has been carried out
    /// (CR 701.55d).
    fn w4g3_next_villain(&mut self, source: ObjId, you: PlayerId) {
        while !self.w4g3.villains.is_empty() {
            let player = self.w4g3.villains.remove(0);
            if !self.players[player].lost && !self.has_left(player) {
                let why = LpPbWhy::W4cGrants3(W4cGrants3Ask::Villainous { you });
                self.ask(player, Decision::LpPbAsk { source, player, why });
                return;
            }
        }
    }

    /// `LpPbWhy::W4cGrants3`'s answers.
    pub(super) fn w4g3_legal(&self, player: PlayerId, ask: W4cGrants3Ask) -> Vec<Action> {
        match ask {
            // An option that does nothing may be chosen too (CR 701.55b).
            W4cGrants3Ask::Villainous { .. } => vec![Action::Yes, Action::No],
            W4cGrants3Ask::TurnFaceUp => {
                let ids = self.w4g3_can_turn_up(player).into_iter();
                ids.map(Action::Pick).chain(std::iter::once(Action::No)).collect()
            }
            W4cGrants3Ask::ReturnDelved { source, zcc } => {
                let ids = self.w4g3_delved_spells(source, zcc).into_iter();
                ids.map(Action::Pick).chain(std::iter::once(Action::No)).collect()
            }
        }
    }

    pub(super) fn w4g3_decide(&mut self, source: ObjId, player: PlayerId, ask: W4cGrants3Ask, a: Action) {
        match (ask, a) {
            (W4cGrants3Ask::Villainous { you }, a) => {
                if a == Action::Yes {
                    let ids: Vec<ObjId> = self
                        .creatures(you)
                        .filter(|&x| self.types_of(x).artifact)
                        .collect();
                    for x in ids {
                        self.deal_damage(x, Target::Player(player), 1);
                    }
                } else {
                    // "And chaos ensues": outside a Planechase game there's no plane it could be about
                    // (CR 901).
                    self.draw(you);
                }
                self.w4g3_next_villain(source, you);
            }
            (W4cGrants3Ask::TurnFaceUp, Action::Pick(c)) => self.w4cfd_turn_up(c, player),
            (W4cGrants3Ask::ReturnDelved { .. }, Action::Pick(c)) => self.move_to(c, Zone::Hand),
            (W4cGrants3Ask::TurnFaceUp | W4cGrants3Ask::ReturnDelved { .. }, _) => {}
        }
    }
}
