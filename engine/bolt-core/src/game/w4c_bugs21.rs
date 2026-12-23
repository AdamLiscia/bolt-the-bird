//! Push 4, lane bugs21: fixes in older pieces.
//! - "Until your next turn" for power and toughness (`Game::next_turn_pt`) is kept per player, not as
//!   a turn number: it ends as that player's next turn begins, whichever turns come before.
//! - An emblem's triggered ability has the emblem as its source (CR 113.7), not the planeswalker that
//!   made it: an object with that ability and no other characteristics (CR 114.3), that is no card
//!   and no permanent (CR 114.5) and belongs to the player who got it (CR 114.2).
use super::*;

/// Which object is the source of which emblem's ability.
#[derive(Clone, Debug, Default)]
pub struct W4cBugs21State {
    /// (An entry of `Game::emblems`, the object that emblem is.)
    pub emblems: Vec<((PlayerId, EmblemKind, ObjId), ObjId)>,
}

impl Game {
    /// `p`'s turn begins, or would have if they hadn't left the game (CR 800.4m): what lasts until
    /// their next turn ends.
    pub(super) fn w4c_bugs21_turn_began(&mut self, p: PlayerId) {
        self.next_turn_pt.retain(|e| e.4 != p);
    }

    /// `p` gets the emblem `kind` that `card`'s ability makes. `Game::emblems` names the card, for the
    /// view and its text. One with a triggered ability also becomes an object of its own, the source
    /// of that ability: it keeps the card's number (what the views show) and, as a form (see
    /// `W3cObj::form`), nothing of the card but its triggers. It waits in `Zone::Gone`, the list
    /// nothing looks for cards in: the command zone's list is the commanders'.
    pub(super) fn w4c_bugs21_get_emblem(&mut self, p: PlayerId, kind: EmblemKind, card: ObjId) {
        let emblem = (p, kind, card);
        // The ability of a copy: the emblem has what the copied card gives it (game/w4c_copy3.rs).
        let copied = self.w4copy3_copied_walker(card);
        let triggers = matches!(
            kind,
            EmblemKind::Triggered { .. }
                | EmblemKind::OnYourColorSpellCast { .. }
                | EmblemKind::OnAnySpellCast { .. }
        );
        let known = self.w4cbugs21.emblems.iter().any(|e| e.0 == emblem);
        if copied.is_none() && (!triggers || known) {
            self.emblems.push(emblem);
            return;
        }
        let was_copied = copied.is_some();
        let (number, triggers) =
            copied.unwrap_or_else(|| (self.obj(card).def, self.def_of(card).triggers.clone()));
        let def = CardDef {
            triggers,
            ..CardDef::default()
        };
        let id = self.w4c_bugs21_emblem_object(p, number, def);
        if was_copied {
            // `card` is or will be its own card again, and may copy another planeswalker later: the
            // entry names the emblem's object, which is its own source.
            self.emblems.push((p, kind, id));
        } else {
            self.emblems.push(emblem);
            self.w4cbugs21.emblems.push((emblem, id));
        }
    }

    /// An emblem of `p` as an object: it has `def`, and the card number `number` for the views.
    pub(super) fn w4c_bugs21_emblem_object(&mut self, p: PlayerId, number: usize, def: CardDef) -> ObjId {
        // Lane C's hooks are for its copies, which this isn't: they stay as they were.
        let on = self.w3cc.on;
        let form = self.w3cc_intern(def);
        self.w3cc.on = on;
        let id = self.add_card(p, number, Zone::Gone);
        self.obj_mut(id).w3cc.form = form;
        id
    }

    /// The source of that emblem's ability: the emblem, or its card if it was put into
    /// `Game::emblems` directly (test positions).
    pub(super) fn w4c_bugs21_emblem(&self, p: PlayerId, kind: EmblemKind, card: ObjId) -> ObjId {
        let emblem = (p, kind, card);
        let found = self.w4cbugs21.emblems.iter().find(|e| e.0 == emblem);
        found.map_or(card, |e| e.1)
    }
}
