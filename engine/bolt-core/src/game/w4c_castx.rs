//! Push 4, lane castx: X in a permanent's own "when this enters" abilities (CR 107.3m): the X paid
//! for the spell that became the permanent, 0 if it wasn't cast. For a multikicker permanent without
//! {X} the number is the times it was kicked, as in `Object::x` and `Game::times_kicked`.
//!
//! The trigger carries it (`StackItem::x`), so effects, counts and target filters that read an
//! ability's own X work in it as they do in a spell, also once the permanent has left. It carries
//! whether the permanent was kicked, too (`StackItem::kicked`).
//!
//! A copy of a permanent spell has the choices made as the spell was cast (CR 707.10), so the token
//! it becomes has its X, and was kicked or cast for any other cost (evoke, prowl, offspring, impending,
//! bestow, prototype, dash, blitz, warp) as it was. It has the same face up (CR 712.10).
use super::*;

impl Game {
    /// The X of `id`'s own enters triggers, as they trigger. A permanent that entered as a copy keeps
    /// the X of the spell it was; the times a copy's own multikicker was paid are another number, so
    /// neither is taken for the other.
    pub(super) fn castx_entered_x(&self, id: ObjId) -> u8 {
        let kicks = |d: &CardDef| d.mana_ext.multikicker.is_some() && d.cost.x == 0;
        let o = self.obj(id);
        let cast_as = &self.defs[o.printed_def.unwrap_or(o.def)];
        if kicks(cast_as) == kicks(self.def_of(id)) {
            o.x
        } else {
            0
        }
    }

    /// A copy of a permanent spell is about to become the token `id` (CR 707.10, 707.10f), with the
    /// choices that were copied with the spell.
    pub(super) fn castx_copy_resolves(&mut self, id: ObjId, copy: &StackItem) {
        self.castx_copy = Some((id, copy.x, copy.kicked));
        self.castx_copy_choices(copy.source, id);
        if self.castx_backs.contains(&copy.source) {
            self.obj_mut(id).transformed = true;
        }
        if copy.alt {
            self.lppa_impending_cast(id);
        }
        // Without a legal target it's a creature (CR 702.103e: `resolve` took the target away).
        self.obj_mut(id).bestowed = self.castx_bestowed(copy) && !copy.targets.is_empty();
    }

    /// The spell `id`, its back face up, leaves the stack without resolving, and is its front again. A
    /// copy of it still there has no face of its own to look at, so it's noted.
    pub(super) fn castx_back_leaves(&mut self, id: ObjId) {
        let copied = |x: ObjId| {
            let mut items = self.items.iter();
            items.any(|i| i.kind == StackKind::SpellCopy && i.source == x)
        };
        let mut backs = self.castx_backs.clone();
        backs.push(id);
        backs.retain(|&x| copied(x));
        self.castx_backs = backs;
    }

    /// Whether `item`, a permanent spell or a copy of one, was cast bestowed (CR 702.103b, 702.103c).
    pub(super) fn castx_bestowed(&self, item: &StackItem) -> bool {
        item.alt && self.def_of(item.source).mana_ext.bestow
    }

    /// Whether `id` is the token a copy of a permanent spell is becoming.
    pub(super) fn castx_copy_is(&self, id: ObjId) -> bool {
        self.obj(id).copy_token && self.obj(id).bestowed
    }

    /// `id` is what the spell `item` became, or its copy: what the alternative cost it was cast for does
    /// to a permanent (CR 707.10). (Evoke and prowl: `castx_copy_choices`; impending is for the way in.)
    pub(super) fn castx_paid_costs_entered(&mut self, id: ObjId, item: &StackItem) {
        if item.alt && self.defs[self.obj(id).def].mana_ext.prototype.is_some() {
            self.obj_mut(id).prototyped = true; // prototype: its smaller size and color
        }
        if item.alt && self.defs[self.obj(id).def].warp.is_some() {
            self.obj_mut(id).warped = true;
        }
        if item.alt && self.lppb.g5.warp_casts.contains(&id) {
            self.lppb.g5.warp_casts.retain(|&x| x != id);
            self.obj_mut(id).warped = true; // Tannuk's granted warp (game/grow5.rs)
        }
        // Bestow (CR 702.103b): it enters attached to its target.
        if self.obj(id).bestowed {
            if let Some(&Chosen::Object(t, z)) = item.targets.first() {
                self.obj_mut(id).attached_to = Some((t, z));
            }
        }
        // Dash: haste, and back to its owner's hand at the beginning of the next end step.
        if item.alt && self.def_of(id).mana_ext.dash && self.obj(id).zone == Zone::Battlefield {
            let zcc = self.obj(id).zcc;
            self.until_eot.push(Modifier {
                obj: id,
                zcc,
                power: 0,
                toughness: 0,
                keywords: Keywords::HASTE,
                dies: None,
            });
            self.return_to_hand_at_end.push((id, zcc));
        }
        // Blitz: haste, "When this creature dies, draw a card", sacrificed at the next end step.
        if let (true, Some(n)) = (item.alt, self.def_of(id).blitz) {
            if self.obj(id).zone == Zone::Battlefield {
                let zcc = self.obj(id).zcc;
                self.until_eot.push(Modifier {
                    obj: id,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HASTE,
                    dies: Some((id, n, item.controller)),
                });
                self.obj_mut(id).sacrifice_at_end = true;
            }
        }
    }

    /// The Aura `id`, which the spell `item` or its copy became, enters attached (CR 303.4f).
    pub(super) fn castx_aura_entered(&mut self, id: ObjId, item: &StackItem) {
        // "Enchant player": attached to the chosen player (Paradox Haze).
        if let Some(&Chosen::Player(q)) = item.targets.first() {
            self.obj_mut(id).enchanted_player = Some(q);
        }
        if let Some(&Chosen::Object(t, z)) = item.targets.first() {
            self.obj_mut(id).attached_to = Some((t, z));
            if self.def_of(id).reanimating_aura {
                self.reanimate_attach(id, t, item.controller);
            }
        }
    }

    /// `to`, on its way onto the battlefield, is or becomes a copy of the spell `from`: the costs paid
    /// for that spell which a permanent's enters abilities ask about. (Offspring only if it's the
    /// card's own: a copy isn't cast, so nothing grants it offspring.)
    pub(super) fn castx_copy_choices(&mut self, from: ObjId, to: ObjId) {
        // Both lists have the number the object has once on the battlefield, one more than on the stack;
        // a spell that was countered meanwhile has that number too.
        let (left, enters) = (self.obj(from).zcc, self.obj(to).zcc + 1);
        let paid = |list: &[(ObjId, u32)]| {
            list.iter()
                .any(|&(c, z)| c == from && (z == left || z == left + 1))
        };
        if paid(&self.evoked) {
            self.evoked.push((to, enters));
        }
        if paid(&self.lp_d.prowled) {
            self.lp_d.prowled.push((to, enters));
        }
        if self.lppb.g5.warp_casts.contains(&from) {
            self.lppb.g5.warp_casts.push(to); // a granted warp (Tannuk, Leyline of Mutation)
        }
        // The same face up, and an Aura as the spell is one (CR 712.10, 702.103c).
        let (transformed, bestowed) = (self.obj(from).transformed, self.obj(from).bestowed);
        let o = self.obj_mut(to);
        (o.transformed, o.bestowed) = (transformed, bestowed);
        if self.obj(from).offspring_paid && self.def_of(from).offspring.is_some() {
            self.obj_mut(to).offspring_paid = true;
        }
    }

    /// The token `id` a copy became has entered under `p`'s control: its offspring (CR 702.175a).
    pub(super) fn castx_copy_entered(&mut self, id: ObjId, p: PlayerId) {
        self.castx_copy = None;
        if std::mem::take(&mut self.obj_mut(id).offspring_paid) {
            self.triggered.push(StackItem {
                kind: StackKind::Offspring,
                ..Game::casting(id, p)
            });
        }
    }

    /// `id` is on the battlefield, and nothing has read its X or its kicker yet.
    pub(super) fn castx_copy_enters(&mut self, id: ObjId) {
        if let Some((_, x, kicked)) = self.castx_copy.take_if(|c| c.0 == id) {
            let o = self.obj_mut(id);
            (o.x, o.kicked) = (x, kicked);
        }
    }

    /// `condition_holds` for `item`'s source, where "if X is N or more" and "if it was kicked" are
    /// about what `item` has once its source is no longer the object it came from (CR 608.2h).
    pub(super) fn castx_condition_holds(&self, ability: &Ability, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        let there = matches!(o.zone, Zone::Battlefield | Zone::Stack) && self.still_same_source(item);
        // (Both `item`'s and the object's: one that left and came back before its trigger was put on
        // the stack.)
        match ability.condition {
            Some(Condition::XAtLeast(n)) => item.x >= n || (there && o.x >= n),
            Some(Condition::Kicked) => item.kicked || (there && o.kicked),
            _ => self.condition_holds(ability, item.controller, item.source),
        }
    }
}
