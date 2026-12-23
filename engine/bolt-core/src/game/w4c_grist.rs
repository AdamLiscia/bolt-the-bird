//! Push 4, engine lane "grist": a card that's a creature everywhere except on the battlefield
//! (Grist, the Hunger Tide: "As long as Grist isn't on the battlefield, it's a 1/1 Insect creature
//! in addition to its other types.").
//!
//! The card's own definition is what it is everywhere else: in a deck, hand, graveyard or exile, in
//! the command zone and on the stack. `ZonesExt::grist_on_battlefield` holds what it is on the
//! battlefield, and `Game::def_of` answers with that there. So every search, target, count and
//! counterspell that asks for a creature card or spell sees one without knowing about this.
//!
//! What leaves the battlefield is seen as it last was by the triggers that look back (CR 603.10a):
//! a Grist that dies isn't a creature that died. What enters is judged as it will be there (CR
//! 614.12): Containment Priest lets it in.

use super::*;

/// What a game with such a card keeps.
#[derive(Clone, Debug, Default)]
pub struct GristState {
    /// A card with `ZonesExt::grist_on_battlefield` has been in this game.
    pub on: bool,
    /// Objects that just left the battlefield, while the triggers that look back are found.
    leaving: Vec<ObjId>,
    /// The source whose "you may sacrifice a creature" is asked with `Decision::SacrificeAnother`,
    /// which leaves the source out: this one may sacrifice itself if it has become a creature.
    may_pick_itself: Option<ObjId>,
}

/// The lane's effects ([`Effect::LaneW4cGrist`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GristEffect {
    /// "Create a [`token`], then mill a card. If an Insect card was milled this way, put a loyalty
    /// counter on [the source] and repeat this process."
    TokenMillRepeat { token: usize },
    /// The second half of `TokenMillRepeat`, once the token is there.
    MillThenRepeat { token: usize },
    /// "You may sacrifice a creature. When you do, ...": the rest only if one was sacrificed.
    MaySacrificeACreature,
}

impl CardDef {
    /// "As long as this isn't on the battlefield, it's a `power`/`toughness` `subtype` creature in
    /// addition to its other types." Written last in a script: what the card is so far is what it
    /// is on the battlefield.
    pub fn grist_creature_off_battlefield(&mut self, subtype: &str, power: i32, toughness: i32) {
        self.zones.grist_on_battlefield = Some(Box::new(self.clone()));
        self.types.creature = true;
        self.subtypes.push(subtype.to_string());
        (self.power, self.toughness) = (power, toughness);
    }
}

impl Game {
    pub(super) fn grist_note_def(&mut self, def: usize) {
        self.grist.on |= self.defs[def].zones.grist_on_battlefield.is_some();
    }

    /// `def_of` for a face-up object without exceptions, in a game with such a card.
    #[cold]
    #[inline(never)]
    pub(super) fn grist_def(&self, id: ObjId) -> &CardDef {
        self.grist_face(id, &self.defs[self.obj(id).def])
    }

    /// The face of `d`, `id`'s definition, that's `id` where it is now.
    pub(super) fn grist_face<'a>(&self, id: ObjId, d: &'a CardDef) -> &'a CardDef {
        let o = self.obj(id);
        if let Some(there) = &d.zones.grist_on_battlefield {
            if o.zone == Zone::Battlefield || self.grist.leaving.contains(&id) {
                return there;
            }
        }
        match &d.back {
            Some(back) if o.transformed => back,
            _ => d,
        }
    }

    /// What card definition `def` is as a permanent (a token copy about to be created).
    pub(super) fn grist_permanent_def(&self, def: usize) -> &CardDef {
        let d = &self.defs[def];
        d.zones.grist_on_battlefield.as_deref().unwrap_or(d)
    }

    /// Whether `id`, a creature card where it is, won't be a creature on the battlefield.
    pub(super) fn grist_enters_as_noncreature(&self, id: ObjId) -> bool {
        self.grist.on && !self.obj(id).face_down && {
            let there = &self.def_of(id).zones.grist_on_battlefield;
            there.as_ref().is_some_and(|b| !b.types.creature)
        }
    }

    /// Whether the card `id` is, whatever it was on the battlefield, is a creature card.
    pub(super) fn grist_creature_card(&self, id: ObjId) -> bool {
        self.grist.on && {
            let o = self.obj(id);
            self.defs[o.printed_def.unwrap_or(o.def)].types.creature
        }
    }

    /// From here to `grist_looked_back`, `id`, which leaves or just left the battlefield, is what it
    /// was there. Whether there's anything to end.
    pub(super) fn grist_look_back(&mut self, id: ObjId) -> bool {
        if self.grist.on {
            self.grist.leaving.push(id);
        }
        self.grist.on
    }

    pub(super) fn grist_looked_back(&mut self, started: bool) {
        if started {
            self.grist.leaving.pop();
        }
    }

    /// `Decision::SacrificeAnother`: whether `source`'s controller may sacrifice the creature `c`.
    pub(super) fn grist_may_sacrifice(&self, source: ObjId, c: ObjId) -> bool {
        if self.grist.may_pick_itself == Some(source) {
            return !self.unsacrificeable(c);
        }
        c != source
    }

    pub(super) fn grist_effect(&mut self, item: &StackItem, e: GristEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            GristEffect::TokenMillRepeat { token } => {
                let create = Effect::CreateToken {
                    who: Who::You,
                    def: token,
                    n: 1,
                };
                let mill = Effect::LaneW4cGrist(GristEffect::MillThenRepeat { token });
                let r = self.resolving.as_mut().expect("resolving");
                r.remaining.push_front(mill);
                r.remaining.push_front(create);
            }
            GristEffect::MillThenRepeat { token } => {
                let milled = self.mill(p, 1);
                if !milled.iter().any(|&c| self.has_subtype(c, "Insect")) {
                    return;
                }
                let o = self.obj(src);
                if o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    let n = self.doubling(o.controller);
                    self.obj_mut(src).loyalty += n;
                    self.counters_placed(p, n);
                }
                // The process repeats whether or not the counter could be put anywhere.
                let again = Effect::LaneW4cGrist(GristEffect::TokenMillRepeat { token });
                let r = self.resolving.as_mut().expect("resolving");
                r.remaining.push_front(again);
            }
            GristEffect::MaySacrificeACreature => {
                self.grist.may_pick_itself = Some(src);
                if self.creatures(p).any(|c| self.grist_may_sacrifice(src, c)) {
                    self.ask(p, Decision::SacrificeAnother { source: src });
                } else {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
        }
    }
}
