//! Push 4, lane bugs18: permanents that leave the battlefield at the same time see each other leave
//! (CR 603.10a), in the effects older than lane mass. One function for all of them:
//! `Game::w4bugs18_leave_together`, around lane mass's `w4cmass_leave` (game/w4c_mass.rs).

use super::*;

/// Lane bugs18's part of a card definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBugs18Ext {
    /// "Destroy two target creatures": this card destroys, exiles or returns its targets with one
    /// instruction, written as one effect for each target. Effects of the same kind that follow each
    /// other happen at the same time (`Game::w4bugs18_one_instruction`). Not for cards that say it
    /// target by target, in modes or sentences of their own (CR 608.2c).
    pub leaves_at_once: bool,
}

/// How a set of permanents leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum W4Bugs18Leave {
    /// Destroyed: nothing saves them (see `Game::w4bugs18_destroy_all`).
    Destroyed,
    /// Put into this zone. `Library` is the bottom.
    To(Zone),
    /// Put into their owners' libraries, which the caller shuffles afterwards; with `tokens_cease`,
    /// tokens cease to exist before that.
    Shuffled { tokens_cease: bool },
}

impl Game {
    /// Destroys `set` at the same time (CR 701.8), except what is indestructible or saved by a
    /// shield counter, regeneration (with `regenerates`) or umbra armor. Returns the ones that are
    /// gone.
    pub(super) fn w4bugs18_destroy_all(&mut self, mut set: Vec<ObjId>, regenerates: bool) -> Vec<ObjId> {
        set.retain(|&x| self.obj(x).zone == Zone::Battlefield);
        let doomed = self.w4cmass_not_saved(set, regenerates, false);
        self.w4bugs18_leave_together(doomed.clone(), W4Bugs18Leave::Destroyed);
        // One that umbra armor destroyed for another of them is gone too.
        self.w4bugs18_gone(doomed)
    }

    /// Exiles `set` at the same time. Returns the ones that are gone.
    pub(super) fn w4bugs18_exile_all(&mut self, set: Vec<ObjId>) -> Vec<ObjId> {
        self.w4bugs18_leave_together(set, W4Bugs18Leave::To(Zone::Exile))
    }

    /// Returns `set` to their owners' hands at the same time. Returns the ones that are gone.
    pub(super) fn w4bugs18_return_all(&mut self, set: Vec<ObjId>) -> Vec<ObjId> {
        self.w4bugs18_leave_together(set, W4Bugs18Leave::To(Zone::Hand))
    }

    /// `e` is the next effect of `item`. If it's the first of an instruction written as one effect for
    /// each target (`W4cBugs18Ext::leaves_at_once`), does all of that instruction and returns true.
    pub(super) fn w4bugs18_one_instruction(&mut self, item: &StackItem, legal: &[bool], e: Effect) -> bool {
        if !self.def_of(item.source).mana_ext.w4c_bugs18.leaves_at_once {
            return false;
        }
        let slot = |x: Effect| match x {
            Effect::Destroy(n)
            | Effect::Exile(n)
            | Effect::Bounce(n)
            | Effect::ExileReturnNextEndStepWithCounter(n)
            | Effect::ExileSlotReturnTappedAtEnd(n) => Some(n),
            _ => None,
        };
        let Some(n) = slot(e) else { return false };
        let mut slots = vec![n];
        let same = std::mem::discriminant(&e);
        let next = &mut self.resolving.as_mut().expect("resolving").remaining;
        while let Some(n) = next
            .front()
            .filter(|x| std::mem::discriminant(*x) == same)
            .and_then(|&x| slot(x))
        {
            next.pop_front();
            slots.push(n);
        }
        let mut set: Vec<ObjId> = Vec::new();
        for x in slots
            .into_iter()
            .filter_map(|n| Game::slot_object(item, legal, n))
        {
            if !set.contains(&x) {
                set.push(x);
            }
        }
        match e {
            Effect::Destroy(_) => {
                self.w4bugs18_destroy_all(set, true);
            }
            Effect::Bounce(_) => {
                self.w4bugs18_return_all(set);
            }
            _ => {
                for x in self.w4bugs18_exile_all(set) {
                    if self.obj(x).zone != Zone::Exile || self.is_token(x) {
                        continue;
                    }
                    let card = (x, self.obj(x).zcc);
                    match e {
                        Effect::ExileReturnNextEndStepWithCounter(_) => {
                            self.delayed_returns_plus_counter.push(card)
                        }
                        Effect::ExileSlotReturnTappedAtEnd(_) => self.delayed_returns_tapped.push(card),
                        _ => {}
                    }
                }
            }
        }
        true
    }

    fn w4bugs18_gone(&self, set: Vec<ObjId>) -> Vec<ObjId> {
        set.into_iter()
            .filter(|&x| self.obj(x).zone != Zone::Battlefield)
            .collect()
    }

    /// The permanents of `set` leave the battlefield at the same time. One after another, in this
    /// order, is the same unless one that goes earlier matters for a later one: it would have seen it
    /// leave (CR 603.10a), or its static ability still applied. Then they leave the way a mass
    /// effect's permanents do (`w4cmass_leave_how`, game/w4c_mass.rs), on a copy of the game: without
    /// such a permanent the game isn't copied. Returns the ones that are gone.
    pub(super) fn w4bugs18_leave_together(&mut self, mut set: Vec<ObjId>, how: W4Bugs18Leave) -> Vec<ObjId> {
        set.retain(|&x| self.obj(x).zone == Zone::Battlefield);
        let earlier = &set[..set.len().saturating_sub(1)];
        // As they last existed: all of them still there (CR 608.2h; "power equal to the number of
        // creatures you control").
        let last: Vec<(ObjId, i32, i32)> = match set.len() {
            0 | 1 => Vec::new(),
            _ => set
                .iter()
                .map(|&x| (x, self.power(x), self.toughness(x)))
                .collect(),
        };
        let together = earlier.iter().any(|&x| self.w4bugs18_matters(x)).then(|| {
            let mut g = self.w4bugs18_copy();
            g.w4cmass_leave_how(set.clone(), how);
            g
        });
        for &x in &set {
            // It may have gone with an earlier one (an Animate Dead's creature).
            if self.obj(x).zone == Zone::Battlefield {
                self.w4cmass_leave_one(x, how);
            }
        }
        // Where both ways give the same, the order stays as it always was.
        if let Some(g) = together {
            if !self.w4bugs2_same_deaths(&g, &set) {
                *self = g;
                return self.w4bugs18_gone(set);
            }
        }
        for (x, power, toughness) in last {
            if self.obj(x).zone != Zone::Battlefield {
                let o = self.obj_mut(x);
                (o.last_power, o.last_toughness) = (power, toughness);
            }
        }
        self.w4bugs18_gone(set)
    }

    /// A copy of the game, to see what happens with permanents still there. Counted in the tests.
    pub(super) fn w4bugs18_copy(&self) -> Game {
        #[cfg(test)]
        tests::COPIES.with(|c| c.set(c.get() + 1));
        self.clone()
    }

    /// Whether `x` leaving before other permanents could matter for how they leave: false only for
    /// what surely doesn't (`w4cmass_leave_rank`, but knowing which triggers never watch, and that a
    /// land, a mana rock or a token without abilities is nothing special).
    fn w4bugs18_matters(&self, x: ObjId) -> bool {
        let d = self.def_of(x);
        let rank = self.w4cmass_leave_rank(x);
        let plain = if d.types.creature {
            rank < 2
        } else {
            rank < 3
                && d.statics.is_empty()
                && d.suppresses_triggers.is_none()
                && !d.lp_pd.teysa
                && !d.lp_pd.gandalf
                && !d.aura
                && !d.subtypes.iter().any(|s| s == "Equipment")
                && (d.types.land || d.mana.is_some() || d.token)
        };
        !plain || self.obj(x).attached_to.is_some() || self.w4bugs18_watches(x)
    }

    /// Whether a trigger of `x` could be about other permanents leaving. Only triggers that surely
    /// aren't are left out: the common ones about something else, and its own death or leaving when
    /// that asks nothing about the rest of the game.
    pub(super) fn w4bugs18_watches(&self, x: ObjId) -> bool {
        self.def_of(x).triggers.iter().any(|t| match t.when {
            When::Dies | When::LeavesBattlefield => t.ability.condition.is_some(),
            When::Enters
            | When::Attacks
            | When::Blocks
            | When::Upkeep { .. }
            | When::EndStep { .. }
            | When::DealsCombatDamageToPlayer
            | When::LandYouControlEnters
            | When::AnotherCreatureYouControlEnters
            | When::YouCast
            | When::YouCastThis
            | When::CastThisSpell
            | When::YouCastCreature
            | When::YouCastNoncreature
            | When::YouCastInstantOrSorcery
            | When::YouCastSubtype(_)
            | When::YouCycleThis
            | When::BeginCombatYourTurn
            | When::FirstMainPhaseYourTurn
            | When::YouAttack
            | When::BecomesTapped => false,
            _ => true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::w4c_p1::{W4cP1Effect, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose};
    use super::super::*;
    use crate::{CardDef, Trigger};

    const GAIN_THREE: Effect = Effect::GainLife { who: Who::You, n: 3 };

    thread_local! {
        /// How often a game was copied to let permanents leave together.
        pub(super) static COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// Runs `f`: how many copies of the game it made.
    fn copies(f: impl FnOnce()) -> usize {
        let before = COPIES.with(|c| c.get());
        f();
        COPIES.with(|c| c.get()) - before
    }

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const WOLF: usize = 2;
    const ENTERS: usize = 3; // gains life as it enters
    const DIES: usize = 4; // gains life as it dies
    const DEVICE: usize = 5; // an artifact that does nothing
    const WATCHER: usize = 6; // gains life whenever another creature dies
    const FACES: usize = 7; // a Bear with a Watcher on its back face (lane bugs73, as the ones below)
    const GRANTER: usize = 8; // its trigger is lane p1's "whenever another creature dies": gain 3 life
    const SYNTH: usize = 9; // a Synth token that gains life whenever a creature you control leaves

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
        let mut faces = CardDef::creature("Faces", "{1}{W}", 2, 2, k);
        faces.back = Some(Box::new(watcher.clone()));
        let mut granter = CardDef::creature("Granter", "{3}", 1, 1, k);
        granter.types.creature = false;
        granter.types.artifact = true;
        let another = W4cP1When::new(
            W4cP1Event::Dies,
            W4cP1Who::Another,
            W4cP1Whose::Anyone,
            &[W4cP1Was::Creature],
        );
        granter.triggers.push(Trigger {
            when: When::LaneW4cP1(another),
            ability: Ability::new(vec![], vec![GAIN_THREE]),
        });
        let mut synth = CardDef::creature("Synth", "", 1, 1, k);
        synth.token = true;
        synth.subtypes = vec!["Synth".into()];
        synth
            .triggers
            .push(trigger(When::CreatureYouControlLeavesBattlefield));
        let defs = Arc::new(vec![
            land, bear, wolf, enters, dies, device, watcher, faces, granter, synth,
        ]);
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
            let a = legal[(step * 7) % legal.len()];
            let (x, y) = (old.apply(a), new.apply(a));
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
                    let made = copies(|| new.run_effect(&Game::casting(source, 0), &[], effect));
                    assert_eq!(made, 0, "{effect:?}: nothing watches");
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
                let made = copies(|| new.run_effect(&Game::casting(source, 0), &[], effect));
                assert_eq!(made, 0, "{effect:?}: the watcher sees them all go");
                lockstep(old, new, 30, &format!("{effect:?}, {n} seats"));
            }
        }
    }

    #[test]
    fn the_game_is_copied_only_for_watchers_that_go_early() {
        // Watchers among 20 creatures, all on the battlefield before the others: one copy to let
        // them leave together, and with more than one watcher one from before, and one more for each
        // permanent that goes after the first watcher.
        for (watchers, want) in [(1, 1), (2, 3), (3, 4)] {
            let mut g = game(2, 7);
            for i in 0..20usize {
                let def = if i < watchers { WATCHER } else { BEAR };
                g.add_card(i % 2, def, Zone::Battlefield);
            }
            let source = g.battlefield[0];
            let item = Game::casting(source, 0);
            let made = copies(|| g.run_effect(&item, &[], Effect::DestroyAllCreatures));
            assert_eq!(made, want, "{watchers} watchers");
            assert_eq!(g.triggered.len(), watchers * 19);
        }
    }

    // ---- lane bugs73 ----

    /// What the waiting triggers of `x` do.
    fn waiting(g: &Game, x: ObjId) -> Vec<Vec<Effect>> {
        let its = g.triggered.iter().filter(|t| t.source == x);
        its.map(|t| g.ability_of(t).effects.clone()).collect()
    }

    fn wipe(g: &mut Game) {
        let source = g.battlefield[0];
        g.run_effect(&Game::casting(source, 0), &[], Effect::DestroyAllCreatures);
    }

    #[test]
    fn a_gained_ability_sees_what_leaves_with_it() {
        // A Watcher with lane p1's trigger too, until end of turn: the ability its card doesn't have
        // is kept in `Game::trigger_snapshots`.
        for n in [2, 4] {
            for first in [true, false] {
                let mut g = game(n, 3);
                let granter = g.add_card(0, GRANTER, Zone::Battlefield);
                let other = (!first).then(|| g.add_card(1, WATCHER, Zone::Battlefield));
                let x = g.add_card(0, WATCHER, Zone::Battlefield);
                other.unwrap_or_else(|| g.add_card(1, WATCHER, Zone::Battlefield));
                for p in [0, 1, 1] {
                    g.add_card(p, BEAR, Zone::Battlefield);
                }
                let zcc = g.obj(x).zcc;
                let item = StackItem {
                    targets: vec![Chosen::Object(x, zcc)],
                    ..Game::casting(granter, 0)
                };
                let (slot, trigger) = (0, 0);
                let (power, toughness) = (1, 0);
                g.run_effect(
                    &item,
                    &[true],
                    Effect::Pump {
                        slot,
                        power,
                        toughness,
                    },
                );
                let grant = W4cP1Effect::GrantTrigger { slot, trigger };
                g.run_effect(&item, &[true], Effect::LaneW4cP1(grant));
                wipe(&mut g);
                assert!(creatures(&g).is_empty());
                let does = waiting(&g, x);
                let threes = does.iter().filter(|e| **e == [GAIN_THREE]).count();
                assert_eq!((does.len(), threes), (8, 4), "{n} seats, first: {first}");
            }
        }
    }

    /// A Watcher that isn't one any more once it leaves: a Bear that's a copy of one, or a card with one
    /// on its back face; or a real one.
    fn put_watcher(g: &mut Game, how: usize) -> ObjId {
        let x = g.add_card(0, [WATCHER, BEAR, FACES][how], Zone::Battlefield);
        let o = g.obj_mut(x);
        match how {
            1 => (o.def, o.printed_def) = (WATCHER, Some(BEAR)),
            2 => o.transformed = true,
            _ => {}
        }
        assert_eq!(g.def_of(x).name, "Watcher");
        x
    }

    #[test]
    fn a_copy_or_a_back_face_sees_what_leaves_with_it() {
        // As a real one, and the game isn't copied more often for it.
        for n in [2, 4] {
            for first in [true, false] {
                let mut made = Vec::new();
                for how in 0..3 {
                    let what = format!("{n} seats, first: {first}, {how}");
                    let mut g = game(n, 5);
                    let other = (!first).then(|| g.add_card(1, WATCHER, Zone::Battlefield));
                    let x = put_watcher(&mut g, how);
                    let other = other.unwrap_or_else(|| g.add_card(1, WATCHER, Zone::Battlefield));
                    for p in [0, 1, 1] {
                        g.add_card(p, BEAR, Zone::Battlefield);
                    }
                    made.push(copies(|| wipe(&mut g)));
                    let gain = vec![Effect::GainLife { who: Who::You, n: 1 }];
                    assert_eq!(waiting(&g, x), vec![gain.clone(); 4], "{what}");
                    assert_eq!(waiting(&g, other), vec![gain; 4], "{what}");
                    let before = g.players[0].life;
                    let mut guard = 0;
                    while !g.triggered.is_empty() || !g.items.is_empty() {
                        guard += 1;
                        assert!(guard < 500, "stuck at {:?}", g.pending);
                        let a = g.legal_actions()[0];
                        let pass = matches!(g.pending, Pending::Priority(_));
                        g.apply(if pass { Action::PassPriority } else { a }).unwrap();
                    }
                    assert_eq!(g.players[0].life, before + 4, "{what}");
                }
                assert_eq!(made, [made[0]; 3], "{n} seats, first: {first}");
            }
        }
    }

    #[test]
    fn a_copy_that_leaves_alone_keeps_the_triggers_it_has_waiting() {
        for n in [2, 4] {
            for how in 0..3 {
                let mut g = game(n, 5);
                let x = put_watcher(&mut g, how);
                let bear = g.add_card(1, BEAR, Zone::Battlefield);
                let made = copies(|| {
                    g.move_to(bear, Zone::Graveyard);
                    g.move_to(x, Zone::Graveyard);
                });
                assert_eq!((waiting(&g, x).len(), made), (1, 0), "{n} seats, {how}");
            }
        }
    }

    #[test]
    fn lane_cs_exile_moves_its_set_at_once() {
        // Shaun, Father of Synths: "exile all Synth tokens you control".
        use crate::effect::{W3cCEffect, W3cObjs};
        for n in [2, 4] {
            let mut g = game(n, 9);
            let source = g.add_card(0, DEVICE, Zone::Battlefield);
            let synths: Vec<ObjId> = (0..3).map(|_| g.add_card(0, SYNTH, Zone::Battlefield)).collect();
            let theirs = g.add_card(1, SYNTH, Zone::Battlefield);
            let (what, stop) = (W3cObjs::YourSubtypeTokens("Synth"), false);
            let e = Effect::LaneW3cC(W3cCEffect::Exile { what, stop });
            g.run_effect(&Game::casting(source, 0), &[], e);
            assert_eq!(creatures(&g), [theirs], "{n} seats");
            for x in synths {
                assert_eq!(waiting(&g, x).len(), 3, "{n} seats: all three, itself too");
            }
        }
    }
}
