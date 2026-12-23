//! Push 4, lane castx: X in a permanent's own "when this enters" abilities (CR 107.3m): the X paid
//! for the spell that became the permanent, 0 if it wasn't cast. For a multikicker permanent without
//! {X} the number is the times it was kicked, as in `Object::x` and `Game::times_kicked`.
//!
//! The trigger carries it (`StackItem::x`), so effects, counts and target filters that read an
//! ability's own X work in it as they do in a spell, also once the permanent has left. It carries
//! whether the permanent was kicked, too (`StackItem::kicked`).
//!
//! A copy of a permanent spell has the choices made as the spell was cast (CR 707.10), so the token
//! it becomes has its X, and was kicked, evoked, or cast for its prowl or offspring cost, as it was.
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
