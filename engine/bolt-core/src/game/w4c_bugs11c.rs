//! Push 4, lane bugs11c: an opponent who was to choose left the game (CR 800.4g): the controller of
//! the spell or ability chooses another opponent (`Decision::ChooseOpponent`, unasked when only one
//! is left), who makes the whole choice from the start. Called from
//! `Game::w4c_bugs11b_passed_over`, so never in a two-player game.
//!
//! Only for a choice an opponent makes for the controller's effect: piles (Steam Augury), found
//! cards (Gifts Ungiven, Intuition), a card in the controller's graveyard (Dawnbreak Reclaimer).
//! "Each player chooses" goes on without the player who left, and a cost isn't paid (CR 800.4f).
use super::*;

impl Game {
    /// Nobody answers `d`: another opponent of its controller does, if it's such a choice.
    pub(super) fn w4c_bugs11c_another_chooses(&mut self, mut d: Decision) {
        let you = match &mut d {
            Decision::ChoosePile { owner, .. } => *owner,
            Decision::OpponentShufflesOne { caster, .. } => *caster,
            Decision::LpAReclaimerYours { controller, .. } => *controller,
            Decision::LpHAppreciationOpponentChooses { caster, chosen, .. }
            | Decision::LpGRealmsOpponentChooses { caster, chosen, .. } => {
                chosen.clear();
                *caster
            }
            Decision::SplitFoundCards {
                owner, chosen, left, ..
            } => {
                *left += chosen.len() as u8;
                chosen.clear();
                *owner
            }
            _ => return,
        };
        if !self.has_left(you) {
            self.opponent_then(you, AfterChoice::Ask(Box::new(d)));
        }
    }

    /// The same for Intuition, whose choice is in lane PB's state (`G5PickKind::IntuitionGive`).
    pub(super) fn w4c_bugs11c_intuition_again(&mut self) {
        let you = self.lppb.g5.pick.as_ref().map(|k| k.controller);
        if let Some(you) = you.filter(|&p| !self.has_left(p)) {
            self.opponent_then(you, AfterChoice::W4cBugs11cIntuition);
        }
    }

    /// `q` is the opponent who chooses for Intuition now.
    pub(super) fn w4c_bugs11c_intuition(&mut self, q: PlayerId) {
        if let Some(k) = self.lppb.g5.pick.as_mut() {
            k.player = q;
            k.chosen.clear();
        }
        self.g5_pick_next();
    }

    /// Whether `id` would enter under the control of a player who has left the game: it stays where
    /// it is (CR 800.4b). Never in a two-player game.
    pub(super) fn w4c_bugs11c_nobodys(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone != Zone::Stack // a spell resolving; theirs left the stack with them (CR 800.4a)
            && (self.has_left(self.enter_under.unwrap_or(o.controller)) || self.has_left(o.owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAINS: usize = 0;
    const BEAR: usize = 1;
    const LEGEND: usize = 2;

    /// Four seats, no cards but libraries of lands, player 0's turn 3; seat 2 has left if `left`.
    fn game(left: bool) -> Game {
        let k = Keywords::NONE;
        let mut legend = CardDef::creature("Legend", "{1}{W}", 2, 2, k);
        legend.types.legendary = true;
        let defs = Arc::new(vec![
            CardDef::basic_land("Plains", crate::Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, k),
            legend,
        ]);
        let deck = [PLAINS; 40];
        let decks: Vec<&[usize]> = vec![&deck; 4];
        let cmd: Vec<&[usize]> = vec![&[LEGEND]; 4];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 1, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        if left {
            g.concede(2);
        }
        g
    }

    /// CR 800.4b: "If a token would be created under the control of a player who has left the game, no
    /// token is created": a new one, a copy, a copy put into the attack.
    #[test]
    fn no_token_is_created_for_a_player_who_left() {
        for left in [false, true] {
            let made = usize::from(!left);
            for way in 0..5 {
                let mut g = game(left);
                let bear = g.add_card(0, BEAR, Zone::Battlefield);
                g.last_created = vec![bear]; // an older effect's
                let item = Game::casting(bear, 2);
                match way {
                    0 => g.create_token(2, BEAR),
                    1 => g.last_created = g.token_copy_of(2, bear).into_iter().collect(),
                    2 => g.run_effect(&item, &[], Effect::OffspringCopy),
                    _ => {
                        g.multi_combat = way == 4;
                        g.combat = Some(Combat::default());
                        let card = g.add_card(0, BEAR, Zone::Exile);
                        let zcc = g.obj(bear).zcc;
                        g.links.push((bear, zcc, card));
                        g.run_effect(&item, &[], Effect::CopyLinkedExileAttacking);
                    }
                }
                let n = if way == 4 { 3 * made } else { made }; // one attacking each opponent
                assert_eq!(g.permanents(2).count(), n, "left: {left}, way {way}");
                assert_eq!(
                    g.players[2].hand.len(),
                    if left {
                        0
                    } else {
                        game(false).players[2].hand.len()
                    }
                );
                if way < 3 {
                    assert_eq!(g.last_created.len(), made, "left: {left}, way {way}");
                    assert!(!g.last_created.contains(&bear));
                } else {
                    let attackers = g.combat.as_ref().map_or(0, |c| c.attackers.len());
                    assert_eq!(attackers, n, "left: {left}, way {way}");
                }
            }
        }
    }

    /// CR 800.4b: "If an object would be put onto the battlefield ... under the control of a player who
    /// has left the game, that object remains in its current zone."
    #[test]
    fn a_card_stays_where_it_is_when_its_new_controller_left() {
        for left in [false, true] {
            let mut g = game(left);
            let card = g.add_card(0, BEAR, Zone::Graveyard);
            g.move_to_under(card, 2);
            let (to, n) = if left {
                (Zone::Graveyard, 0)
            } else {
                (Zone::Battlefield, 1)
            };
            assert_eq!((g.obj(card).zone, g.permanents(2).count()), (to, n));
            // The next card isn't affected.
            let next = g.add_card(0, BEAR, Zone::Graveyard);
            g.move_to(next, Zone::Battlefield);
            assert_eq!((g.obj(next).zone, g.obj(next).controller), (Zone::Battlefield, 0));
        }
    }
}
