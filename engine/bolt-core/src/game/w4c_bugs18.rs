//! Push 4, lane bugs18: permanents that leave the battlefield at the same time see each other leave
//! (CR 603.10a), in the effects older than lane mass.

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::{CardDef, Trigger};

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const WOLF: usize = 2;
    const ENTERS: usize = 3; // gains life as it enters
    const DIES: usize = 4; // gains life as it dies
    const DEVICE: usize = 5; // an artifact that does nothing
    const WATCHER: usize = 6; // gains life whenever another creature dies

    fn trigger(when: When) -> Trigger {
        Trigger {
            when,
            ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
        }
    }

    /// `n` seats at seat 0's first main phase, each with a library of lands.
    fn game(n: usize, seed: u64) -> Game {
        let k = Keywords::NONE;
        let land = CardDef::basic_land("Plains", crate::Color::White);
        let bear = CardDef::creature("Bear", "{1}{W}", 2, 2, k);
        let wolf = CardDef::creature("Wolf", "{2}{G}", 3, 2, Keywords::TRAMPLE);
        let mut enters = CardDef::creature("Enters", "{W}", 1, 1, k);
        enters.triggers.push(trigger(When::Enters));
        let mut dies = CardDef::creature("Dies", "{B}", 1, 1, k);
        dies.triggers.push(trigger(When::Dies));
        let mut device = CardDef::creature("Device", "{3}", 1, 1, k);
        device.types.creature = false;
        device.types.artifact = true;
        let mut watcher = CardDef::creature("Watcher", "{1}{B}", 1, 1, k);
        watcher.triggers.push(trigger(When::AnotherCreatureDies));
        let defs = Arc::new(vec![land, bear, wolf, enters, dies, device, watcher]);
        let deck = vec![LAND; 60];
        let decks: Vec<&[usize]> = (0..n).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..n).map(|_| &[BEAR][..]).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, seed, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            g.apply(Action::PassPriority).unwrap();
        }
        g
    }

    /// Every creature, in battlefield order: what the wipes below hit.
    fn creatures(g: &Game) -> Vec<ObjId> {
        g.battlefield
            .iter()
            .copied()
            .filter(|&c| g.types_of(c).creature)
            .collect()
    }

    /// The wipe's effect, and the loop it was before this lane.
    type Wipe = (Effect, fn(&mut Game));

    const WIPES: [Wipe; 4] = [
        (Effect::DestroyAllCreatures, |g| {
            for c in creatures(g) {
                g.destroy(c);
            }
        }),
        (Effect::DestroyAllCreaturesNoRegen, |g| {
            for c in creatures(g) {
                g.destroy_no_regen(c);
            }
        }),
        (Effect::ExileAllOfType(1), |g| {
            for c in creatures(g) {
                g.move_to(c, Zone::Exile);
            }
        }),
        (Effect::BounceAllCreatures { tokens: false }, |g| {
            for c in creatures(g) {
                g.move_to(c, Zone::Hand);
            }
        }),
    ];

    /// The same actions in both games, everything about them the same all along: the state, the
    /// events, the random numbers to come.
    fn lockstep(mut old: Game, mut new: Game, steps: usize, what: &str) {
        for step in 0..steps {
            assert_eq!(format!("{old:?}"), format!("{new:?}"), "{what}, step {step}");
            if old.is_over() {
                return;
            }
            let legal = old.legal_actions();
            assert_eq!(legal, new.legal_actions(), "{what}, step {step}");
            // Not always the first, so that the games vary.
            let a = legal[(step * 7) % legal.len()].clone();
            let (x, y) = (old.apply(a.clone()), new.apply(a));
            assert_eq!(format!("{x:?}"), format!("{y:?}"), "{what}, step {step}");
        }
    }

    #[test]
    fn without_a_watcher_a_wipe_is_byte_identical_to_the_old_loop() {
        for n in [2, 4] {
            for (w, (effect, old_loop)) in WIPES.into_iter().enumerate() {
                for seed in 0..6u64 {
                    let mut old = game(n, seed);
                    for i in 0..10usize {
                        let k = (seed as usize * 5 + i * i + w) % 5;
                        let def = [BEAR, WOLF, ENTERS, DIES, DEVICE][k];
                        old.add_card((i + k) % n, def, Zone::Battlefield);
                    }
                    let mut new = old.clone();
                    old_loop(&mut old);
                    let source = new.battlefield[0];
                    new.run_effect(&Game::casting(source, 0), &[], effect);
                    assert!(creatures(&new).is_empty());
                    lockstep(old, new, 30, &format!("{effect:?}, {n} seats, seed {seed}"));
                }
            }
        }
    }

    #[test]
    fn a_watcher_that_goes_last_changes_nothing_either() {
        for n in [2, 4] {
            for (effect, old_loop) in WIPES {
                let mut old = game(n, 7);
                for i in 0..5 {
                    old.add_card(i % n, [BEAR, DIES][i % 2], Zone::Battlefield);
                }
                old.add_card(0, WATCHER, Zone::Battlefield);
                let mut new = old.clone();
                old_loop(&mut old);
                let source = new.battlefield[0];
                new.run_effect(&Game::casting(source, 0), &[], effect);
                lockstep(old, new, 30, &format!("{effect:?}, {n} seats"));
            }
        }
    }
}
