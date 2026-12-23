//! Push 4 core, lane bugs40: a copy of a spell is a target of its own.
//!
//! CR 707.10: "A copy of a spell is itself a spell, even though it has no spell card associated with
//! it." A copy's entry in `Game::items` shares the original's object, so naming that object didn't say
//! which of the two was meant. As lane bugs26 did for abilities:
//!
//! 1. "Target spell" that names an object with several entries asks which one
//!    (`Decision::W3cPStackAbility`), and a copy that's targeted is remembered in `W3cPState::abilities`.
//! 2. While what targets it resolves, the copy has an object of its own (`w4cb40_own_object`), so every
//!    effect on "target spell" acts on it and leaves the original alone. If it's still on the stack
//!    after that, it's put back as it was.

use super::w3c_p::NO_PICK;
use super::*;

/// Lane bugs40's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cB40State {
    /// Copies with an object of their own while something that targets them resolves: (it, the
    /// original's object).
    out: Vec<(ObjId, ObjId)>,
    /// The entry in `items` that `Game::counter_from` is to counter, when it isn't just the topmost.
    pub meant: Option<usize>,
    /// The entry `Decision::PayOrCountered` is about, when it isn't the spell it names.
    pub paying: Option<usize>,
    /// The entry a target being changed was: (the entry it's a target of, the slot, what it was).
    was: Option<(usize, usize, Option<usize>)>,
}

impl Game {
    /// The copies of the spell `x` on the stack, by index in `items`.
    pub(super) fn w4cb40_copies(&self, x: ObjId) -> Vec<usize> {
        let copy = |i: &StackItem| i.kind == StackKind::SpellCopy && i.source == x;
        (0..self.items.len()).filter(|&n| copy(&self.items[n])).collect()
    }

    /// Everything on the stack that `x` names and `f` takes that kind of, topmost first: its abilities,
    /// the spell, copies of it.
    pub(super) fn w4cb40_entries(&self, f: &Filter, x: ObjId) -> Vec<usize> {
        let mut all = Vec::new();
        if f.abilities {
            all.extend(self.w3cp_abilities_of(x));
        }
        if f.spells {
            all.extend(self.w4cb26_spell_entry(x));
            all.extend(self.w4cb40_copies(x));
        }
        all.sort_unstable_by(|a, b| b.cmp(a));
        all
    }

    /// Objects that aren't on the stack themselves, but copies of the spells they were are, each once.
    pub(super) fn w4cb40_lone_copies(&self, f: &Filter) -> Vec<ObjId> {
        let mut found = Vec::new();
        if !f.spells {
            return found;
        }
        for i in self.items.iter().filter(|i| i.kind == StackKind::SpellCopy) {
            let x = i.source;
            let listed = f.abilities && !self.w3cp_abilities_of(x).is_empty();
            if self.obj(x).zone != Zone::Stack && !listed && !found.contains(&x) {
                found.push(x);
            }
        }
        found
    }

    /// Makes the copy `items[n]` a spell with an object of its own, and returns that.
    pub(super) fn w4cb40_own_object(&mut self, n: usize) -> ObjId {
        let copy = self.items[n].clone();
        let src = copy.source;
        if copy.kind != StackKind::SpellCopy {
            return src; // it has one already
        }
        self.items[n].kind = StackKind::Spell;
        let o = self.obj(src);
        let shared = self.items.iter().filter(|i| i.source == src).count() > 1;
        if o.card_copy && o.zone == Zone::Stack && !shared {
            return src; // lane C's copies of permanent spells (game/w3c_c.rs)
        }
        let (mut o, p) = (o.clone(), copy.controller);
        let id = self.add_card(p, o.def, Zone::Stack);
        o.id = id;
        o.owner = p; // CR 707.10
        o.controller = p;
        o.zone = Zone::Stack;
        o.zcc = copy.source_zcc.unwrap_or(o.zcc);
        o.x = copy.x;
        o.kicked = copy.kicked;
        o.card_copy = true;
        o.copy_token = false;
        // It wasn't cast.
        o.cast_uncounterable = false;
        o.from_hand = false;
        o.graveyard_origin = false;
        o.mana_spent = 0;
        *self.obj_mut(id) = o;
        self.items[n].source = id;
        id
    }

    /// The copies `item` targets get objects of their own, which it then targets. With `legal`, only
    /// the targets that are still legal.
    fn w4cb40_bring_out(&mut self, item: &mut StackItem, legal: Option<&[bool]>) -> Vec<(ObjId, ObjId)> {
        let mut found = Vec::new();
        for s in 0..item.targets.len().min(item.division.len()) {
            if legal.is_some_and(|l| !l[s]) {
                continue;
            }
            let picked = self.w3cp_picked(item, s);
            if let Some(k) = picked.filter(|k| k.0.kind == StackKind::SpellCopy) {
                found.extend(self.w3cp_locate(k).map(|n| (s, n, k.0.source)));
            }
        }
        let mut out = Vec::new();
        for (s, n, src) in found {
            let id = self.w4cb40_own_object(n);
            item.targets[s] = Chosen::Object(id, self.obj(id).zcc);
            item.division[s] = NO_PICK;
            if !out.contains(&(id, src)) {
                out.push((id, src));
            }
        }
        out
    }

    /// `item` starts resolving, with these targets legal.
    pub(super) fn w4cb40_resolving(&mut self, item: &mut StackItem, legal: &[bool]) {
        self.w4cb40_put_back(); // (what was resolving went away with its player)
        self.w4cb40 = W4cB40State::default();
        self.w4cb40.out = self.w4cb40_bring_out(item, Some(legal));
    }

    /// What targeted them has resolved: the copies still on the stack share the original's object again.
    pub(super) fn w4cb40_put_back(&mut self) {
        for (id, src) in std::mem::take(&mut self.w4cb40.out) {
            let spell = |i: &StackItem| i.kind == StackKind::Spell && i.source == id;
            let at = self.items.iter().position(spell);
            if let Some(n) = at {
                self.items[n].kind = StackKind::SpellCopy;
            }
            if id == src {
                continue;
            }
            for i in self.items.iter_mut().chain(&mut self.pending_copies) {
                if i.source == id {
                    i.source = src; // a copy of the copy, too
                }
            }
            for t in &mut self.triggered {
                if t.extra == Some(id) {
                    t.extra = Some(src);
                }
            }
            if at.is_some() {
                // Something was made to target it meanwhile.
                let zcc = self.obj(src).zcc;
                for i in 0..self.items.len() {
                    for s in 0..self.items[i].targets.len() {
                        if matches!(self.items[i].targets[s], Chosen::Object(x, _) if x == id) {
                            self.items[i].targets[s] = Chosen::Object(src, zcc);
                            self.w4cb26_record(i, s, at);
                        }
                    }
                }
            }
            if self.obj(id).zone == Zone::Stack {
                self.move_to(id, Zone::Gone);
            }
        }
    }

    // ---- choosing ----

    /// Whether `item` can target `items[n]`, one of the things `x` names, with a slot for `f`.
    pub(super) fn w4cb40_entry_ok(&self, item: &StackItem, f: &Filter, x: ObjId, n: usize) -> bool {
        let copy = self.items[n].kind == StackKind::SpellCopy;
        let (mut g, mut it) = (self.clone(), item.clone());
        g.w4cb40_bring_out(&mut it, None);
        let t = if copy {
            g.w4cb40_own_object(n)
        } else {
            g.w3cp.viewed = Some((x, n));
            x
        };
        g.slot_ok(&it, f, Target::Object(t)) && g.target_ok(f, it.controller, Target::Object(t))
    }

    /// For `Game::slot_ok`: when copies are among what `x` names, whether any of it fits. `None`: it's
    /// `x` itself that's asked about.
    pub(super) fn w4cb40_any_fits(&self, item: &StackItem, f: &Filter, t: Target) -> Option<bool> {
        let Target::Object(x) = t else {
            return None;
        };
        if !f.spells || self.w3cp.viewed.is_some_and(|v| v.0 == x) || self.w4cb40_copies(x).is_empty() {
            return None;
        }
        let mut entries = self.w4cb40_entries(f, x).into_iter();
        Some(entries.any(|n| self.w4cb40_entry_ok(item, f, x, n)))
    }

    /// What the slot `item` chooses next can mean by `x`, with copies of it on the stack. One "target"
    /// word takes each only once (CR 115.3).
    pub(super) fn w4cb40_choices(&self, item: &StackItem, f: &Filter, x: ObjId) -> Vec<usize> {
        let slots = Game::same_word_slots(&self.ability_of(item).targets, item.targets.len());
        let taken: Vec<usize> = slots
            .into_iter()
            .filter_map(|s| self.w4cb40_target_entry(item, s))
            .collect();
        let entries = self.w4cb40_entries(f, x).into_iter();
        let legal: Vec<usize> = entries
            .filter(|n| !taken.contains(n) && self.w4cb40_entry_ok(item, f, x, *n))
            .collect();
        // Equal ones, one right above the other, are the same choice.
        let same = |n: usize| legal.contains(&(n + 1)) && self.items[n] == self.items[n + 1];
        let mut options: Vec<usize> = legal.iter().copied().filter(|&n| !same(n)).collect();
        options.truncate(u8::MAX as usize);
        options
    }

    /// `x` was already chosen for this "target" word: whether it names another spell that can be too.
    pub(super) fn w4cb40_another(&self, item: &StackItem, f: &Filter, x: ObjId) -> bool {
        f.spells && !self.w4cb40_copies(x).is_empty() && !self.w4cb40_choices(item, f, x).is_empty()
    }

    /// The entry in `items` that `item` targets with `slot`, if that's what its target is.
    pub(super) fn w4cb40_target_entry(&self, item: &StackItem, slot: usize) -> Option<usize> {
        match (self.w3cp_picked(item, slot), item.targets.get(slot)?) {
            (Some(k), _) => self.w3cp_locate(k),
            (None, &Chosen::Object(y, z)) if self.obj(y).zcc == z => self.w4cb26_spell_entry(y),
            _ => None,
        }
    }

    // ---- changed targets (CR 115.7) ----

    /// The target in `slot` of `items[item]` is about to change.
    pub(super) fn w4cb40_changing(&mut self, item: usize, slot: usize) {
        let was = self.w4cb40_target_entry(&self.items[item], slot);
        self.w4cb40.was = Some((item, slot, was));
    }

    /// What it was, if `w4cb40_changing` noted it.
    pub(super) fn w4cb40_was(&self, item: usize, slot: usize) -> Option<Option<usize>> {
        self.w4cb40
            .was
            .filter(|w| (w.0, w.1) == (item, slot))
            .map(|w| w.2)
    }

    /// Whether `it`'s target can become `x`, its own object: the spell it copies, or a copy of it. (It
    /// can't target itself, CR 115.5.)
    pub(super) fn w4cb40_not_itself(&self, it: &StackItem, f: &Filter, x: ObjId) -> bool {
        f.spells
            && !self.w4cb40_copies(x).is_empty()
            && self.w4cb26_new_target(it, f, Target::Object(x)) == Some(true)
    }

    // ---- countering ----

    /// Counters the spell `x`, not a copy of it.
    pub(super) fn w4cb40_counter(&mut self, x: ObjId) {
        self.w4cb40.meant = self.w4cb26_spell_entry(x);
        self.counter_from(x);
    }

    /// `Decision::PayOrCountered` about `x` wasn't paid.
    pub(super) fn w4cb40_unpaid(&mut self, x: ObjId) {
        let n = self.w4cb40.paying.take();
        self.w4cb40.meant = n.or_else(|| self.w4cb26_spell_entry(x));
        self.counter_from(x);
    }
}
