//! Push 5 core, lane scope: static scopes and keyword forms that parked cards across the pool
//! (Commander precons, post-rotation Standard, the demand list) asked for. Nothing here is read by
//! a card that doesn't opt in, so no existing card or game changes; no choice is made for a player.
//!
//! - **Composable static scope** (`Scope::W5cScope`, a list of [`W5cScopeOf`], a permanent in any
//!   of them is affected once): whose (yours, anyone's, your opponents'), creatures or permanents
//!   (any of artifact / enchantment / land), any of several colors, multicolored, any of several
//!   subtypes (printed, changelings included, as the tribal lords read them), none of several
//!   subtypes, "other", token / nontoken, legendary, commander, tapped, attacking. With it:
//!   - lords over anyone's creatures by color or subtype, the source included or not ("Black
//!     creatures get +1/+1.", "Other Zombie creatures get +1/+1.", "Other white creatures get
//!     +1/+1.");
//!   - "other [color] creatures you control" (the Lieges);
//!   - unions counted once ("Skeletons you control and other Zombies you control");
//!   - "(other) nontoken creatures you control", "commander creatures you control", "commanders
//!     you control", "attacking Vampires you control", "other tapped legendary creatures you
//!     control", "other multicolored creatures you control".
//! - **Landwalk with no keyword** ([`W5cScopeExt::landwalk`]): "[scope] have mountainwalk" (Goblin
//!   King): an attacker in the scope can't be blocked as long as the defending player (the
//!   blocker's controller) controls a land with that subtype (CR 702.14c).
//! - **Flash for a kind of spell** ([`W5cScopeExt::flash`]): "You may cast artifact / historic /
//!   sorcery / [subtype] spells as though they had flash." `flash_any_player`: "Any player may
//!   cast ..." (Quick Sliver). It covers the front face, an Omen/Adventure half (a sorcery half for
//!   the sorcery grant) and a modal double-faced card's back face.
//! - **Can't be blocked by creatures with greater power** ([`W5cScopeExt::not_blocked_by_greater_power`];
//!   skulk, CR 702.118), checked as blockers are declared (CR 509.1b); [`W5cScopeExt::skulk`]
//!   grants it to a scope ("Creatures you control have skulk.").
//! - **Untap [scope] you control during each other player's untap step**
//!   ([`W5cScopeExt::untap_on_others`], Murkfiend Liege), as Unwinding Clock does it.
//! - **Monstrosity N** ([`W5cScopeEffect::Monstrosity`], CR 701.37) with a fixed N or a lane-A
//!   count taken as it resolves; it shares lane H's monstrous record and its "When this creature
//!   becomes monstrous" trigger (`When::LpHBecomesMonstrous`, amount N), and
//!   `StaticCondition::W5cScopeMonstrous` ("As long as this creature is monstrous").
//! - **Destroy target creature if it's tapped** ([`W5cScopeEffect::DestroyTappedSlot`]), checked
//!   as it resolves.
//!
//! Caps: the scope's subtype test reads printed subtypes and changeling (as `Scope::OtherYourSubtype`
//! does), not subtypes another static grants (reading those inside a static would be circular).

use super::*;
use crate::game::w3c_a::W3cACount;

/// Whose permanents a [`W5cScopeOf`] takes, relative to the static's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cWhose {
    You,
    Anyone,
    Opponents,
}

/// One part of a `Scope::W5cScope`: every condition set must hold. Built from
/// [`W5cScopeOf::CREATURES`] or [`W5cScopeOf::YOUR_CREATURES`] with struct update syntax.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W5cScopeOf {
    pub whose: W5cWhose,
    /// Permanents of any card type (narrowed by `artifact` / `enchantment` / `land`, any of);
    /// otherwise creatures only.
    pub permanents: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub land: bool,
    /// Any of these colors, WUBRG bits (0: any color or none).
    pub colors: u8,
    /// Two or more colors.
    pub multicolored: bool,
    /// Any of these subtypes (none listed: any).
    pub subtypes: &'static [&'static str],
    /// None of these subtypes.
    pub not_subtypes: &'static [&'static str],
    /// Not the source.
    pub other: bool,
    pub token: bool,
    pub nontoken: bool,
    pub legendary: bool,
    /// A commander (CR 903.3).
    pub commander: bool,
    pub tapped: bool,
    pub attacking: bool,
}

impl W5cScopeOf {
    /// Every creature, anyone's.
    pub const CREATURES: W5cScopeOf = W5cScopeOf {
        whose: W5cWhose::Anyone,
        permanents: false,
        artifact: false,
        enchantment: false,
        land: false,
        colors: 0,
        multicolored: false,
        subtypes: &[],
        not_subtypes: &[],
        other: false,
        token: false,
        nontoken: false,
        legendary: false,
        commander: false,
        tapped: false,
        attacking: false,
    };
    /// Creatures you control.
    pub const YOUR_CREATURES: W5cScopeOf = W5cScopeOf {
        whose: W5cWhose::You,
        ..W5cScopeOf::CREATURES
    };
}

/// What kind of spell [`W5cScopeExt::flash`] lets be cast as though it had flash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cFlashFor {
    Artifact,
    /// Artifact, legendary or Saga (CR 700.6).
    Historic,
    Sorcery,
    /// A card with this creature type (a changeling card has every one, CR 702.73a).
    Subtype(&'static str),
}

/// The lane's text on a card (`LpPbExt::w5c_scope`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W5cScopeExt {
    /// "[scope] have [land type]walk" for a land type with no keyword ("Other Goblins ... have
    /// mountainwalk").
    pub landwalk: Option<(&'static [W5cScopeOf], &'static str)>,
    /// "You may cast [kind] spells as though they had flash."
    pub flash: Option<W5cFlashFor>,
    /// The flash grant is "Any player may cast ..." (Quick Sliver).
    pub flash_any_player: bool,
    /// "This creature can't be blocked by creatures with greater power." (skulk, CR 702.118).
    pub not_blocked_by_greater_power: bool,
    /// "[scope] have skulk." (Behind the Scenes).
    pub skulk: Option<&'static [W5cScopeOf]>,
    /// "Untap all [scope] you control during each other player's untap step."
    pub untap_on_others: Option<&'static [W5cScopeOf]>,
}

impl W5cScopeExt {
    fn any(&self) -> bool {
        *self != W5cScopeExt::default()
    }
}

/// The lane's effects ([`Effect::LaneW5cScope`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cScopeEffect {
    /// "Monstrosity N." (CR 701.37): if the source isn't monstrous, put N +1/+1 counters on it and
    /// it becomes monstrous. N is `n`, or `count` (taken as it resolves) when set.
    Monstrosity {
        n: u8,
        count: Option<&'static W3cACount>,
    },
    /// "Destroy target creature if it's tapped." (Deathbringer Liege): the target in this slot,
    /// if it's still legal and tapped as this resolves.
    DestroyTappedSlot(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cScopeState {
    /// A card with `W5cScopeExt` text is in the game (the flash, blocking and untap hooks).
    pub on: bool,
}

impl Game {
    pub(super) fn w5csc_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5csc.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_scope.any());
    }

    /// Whether the permanent `id` is in `of` for a static of `src` (`Scope::W5cScope`).
    pub(super) fn w5csc_in_scope(&self, src: ObjId, id: ObjId, of: &[W5cScopeOf]) -> bool {
        of.iter().any(|s| self.w5csc_is(src, id, s))
    }

    fn w5csc_is(&self, src: ObjId, id: ObjId, s: &W5cScopeOf) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        let mine = self.obj(src).controller == o.controller;
        let whose = match s.whose {
            W5cWhose::You => mine,
            W5cWhose::Anyone => true,
            W5cWhose::Opponents => !mine,
        };
        if !whose || (s.other && src == id) {
            return false;
        }
        let t = self.types_of(id);
        let kind = if s.permanents {
            !(s.artifact || s.enchantment || s.land)
                || (s.artifact && t.artifact)
                || (s.enchantment && t.enchantment)
                || (s.land && t.land)
        } else {
            t.creature
        };
        if !kind {
            return false;
        }
        let colors = self.colors_of(id);
        let n_colors = colors.iter().filter(|&&c| c).count();
        (s.colors == 0 || (0..5).any(|c| s.colors & (1 << c) != 0 && colors[c]))
            && (!s.multicolored || n_colors >= 2)
            && (s.subtypes.is_empty() || s.subtypes.iter().any(|x| self.w3ck_lord_subtype(id, x)))
            && !s.not_subtypes.iter().any(|x| self.w3ck_lord_subtype(id, x))
            && (!s.token || self.is_token(id))
            && !(s.nontoken && self.is_token(id))
            && (!s.legendary || t.legendary)
            && (!s.commander || self.is_commander(id))
            && (!s.tapped || o.tapped)
            && (!s.attacking || self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id)))
    }

    /// The lane's sources on the battlefield, with their text, that still have their abilities.
    fn w5csc_sources(&self) -> impl Iterator<Item = (ObjId, W5cScopeExt)> + '_ {
        self.battlefield
            .iter()
            .map(|&x| (x, self.def_of(x).lp_pb.w5c_scope))
            .filter(|(_, e)| e.any())
            .filter(|&(x, _)| !self.lost_abilities(x))
    }

    /// Whether this lane's texts stop `blocker` from blocking `attacker` (behind `on`).
    pub(super) fn w5csc_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let a = self.def_of(attacker).lp_pb.w5c_scope;
        let bigger = self.power(blocker) > self.power(attacker);
        if bigger && a.not_blocked_by_greater_power && !self.lost_abilities(attacker) {
            return true;
        }
        let defending = self.obj(blocker).controller;
        self.w5csc_sources().any(|(src, e)| {
            let walk = e.landwalk.is_some_and(|(of, land)| {
                self.w5csc_in_scope(src, attacker, of)
                    && self
                        .permanents(defending)
                        .any(|x| self.types_of(x).land && self.has_subtype(x, land))
            });
            walk || (bigger && e.skulk.is_some_and(|of| self.w5csc_in_scope(src, attacker, of)))
        })
    }

    fn w5csc_flash_kind(f: W5cFlashFor, d: &CardDef) -> bool {
        match f {
            W5cFlashFor::Artifact => d.types.artifact,
            W5cFlashFor::Historic => {
                d.types.artifact || d.types.legendary || d.subtypes.iter().any(|s| s == "Saga")
            }
            W5cFlashFor::Sorcery => d.types.sorcery,
            W5cFlashFor::Subtype(sub) => d.subtypes.iter().any(|s| s == sub) || d.changeling,
        }
    }

    /// A permanent's flash grant lets `p` cast a spell with characteristics `d` ("as though it had
    /// flash"); behind `on`.
    fn w5csc_flash_by(&self, p: PlayerId, ok: impl Fn(W5cFlashFor) -> bool) -> bool {
        self.w5csc_sources().any(|(x, e)| {
            e.flash
                .is_some_and(|f| (self.obj(x).controller == p || e.flash_any_player) && ok(f))
        })
    }

    /// `p` may cast `c`'s front face as though it had flash.
    pub(super) fn w5csc_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        self.w5csc_flash_by(p, |f| Game::w5csc_flash_kind(f, d))
    }

    /// `p` may cast `c`'s Omen/Adventure half as though it had flash: only a sorcery grant reaches
    /// it (the half is an instant or sorcery with none of the card's other characteristics).
    pub(super) fn w5csc_flash_half(&self, p: PlayerId, half_is_instant: bool) -> bool {
        !half_is_instant && self.w5csc_flash_by(p, |f| f == W5cFlashFor::Sorcery)
    }

    /// `p` may cast `c`'s modal back face as though it had flash.
    pub(super) fn w5csc_flash_back(&self, p: PlayerId, c: ObjId) -> bool {
        let Some(b) = self.def_of(c).back.as_deref() else {
            return false;
        };
        self.w5csc_flash_by(p, |f| Game::w5csc_flash_kind(f, b))
    }

    /// During another player's untap step: `o` (not the active player) untaps the permanents in
    /// the scope of each of their `untap_on_others` permanents. A stun counter is removed instead
    /// (CR 122.1d); "doesn't untap during its controller's untap step" doesn't apply (this isn't
    /// its controller's untap step). Behind `on`.
    ///
    /// Beside Seedborn Muse, Drumbellower or Unwinding Clock it never untaps a permanent twice:
    /// they run first, and only permanents still tapped are touched here. Each is its own untap
    /// instruction, so a stunned permanent loses its counter to the first and untaps to the
    /// second (CR 122.1d), as two separate untaps would.
    pub(super) fn w5csc_untap_on_others(&mut self, o: PlayerId) {
        let sources: Vec<(ObjId, &'static [W5cScopeOf])> = self
            .w5csc_sources()
            .filter(|&(x, _)| self.obj(x).controller == o)
            .filter_map(|(x, e)| e.untap_on_others.map(|of| (x, of)))
            .collect();
        if sources.is_empty() {
            return;
        }
        let tapped: Vec<ObjId> = self
            .permanents(o)
            .filter(|&x| self.obj(x).tapped && sources.iter().any(|&(s, of)| self.w5csc_in_scope(s, x, of)))
            .collect();
        for id in tapped {
            if self.obj(id).stun > 0 {
                self.obj_mut(id).stun -= 1;
            } else {
                self.obj_mut(id).tapped = false;
                self.became_untapped(id);
            }
        }
    }

    /// `StaticCondition::W5cScopeMonstrous`: the source is monstrous.
    pub(super) fn w5csc_monstrous(&self, src: ObjId) -> bool {
        self.lph.monstrous.contains(&(src, self.obj(src).zcc))
    }

    pub(super) fn w5csc_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cScopeEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W5cScopeEffect::Monstrosity { n, count } => {
                let zcc = self.obj(src).zcc;
                let same = item.source_zcc.is_none_or(|z| z == zcc);
                if self.obj(src).zone != Zone::Battlefield
                    || !same
                    || self.lph.monstrous.contains(&(src, zcc))
                {
                    return;
                }
                let x = match count {
                    Some(c) => self.w3ca_count_now(c, p, src),
                    None => n as i32,
                };
                if x > 0 {
                    self.add_counters(src, x);
                }
                self.lph.monstrous.push((src, zcc));
                let before = self.triggered.len();
                self.fire_source(src, When::LpHBecomesMonstrous);
                for t in &mut self.triggered[before..] {
                    t.amount = x;
                }
            }
            W5cScopeEffect::DestroyTappedSlot(n) => {
                if let Some(id) = Game::slot_object(item, legal, n) {
                    if self.obj(id).tapped {
                        self.destroy(id);
                    }
                }
            }
        }
    }
}
