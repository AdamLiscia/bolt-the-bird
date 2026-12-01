//! A memo of `Game::untapped_sources` for the length of one `legal_actions` call.
//!
//! On a big board, listing the moves checks each candidate's mana payability, and every check
//! recomputed `untapped_sources(p)` from scratch, itself linear in the permanents (and quadratic in
//! places): ~177 permanents made one `legal_actions` take most of a second. `legal_actions` takes
//! `&self`, so the game can't change while it runs and the sources are the same every time it asks:
//! the first answer per player is kept and reused until the call returns.
//!
//! The memo lives in a thread-local, keyed by the game's address, rather than in `Game`: nothing in
//! the game's data changes, clones stay plain, and a different game (a clone made and asked about
//! inside the call) never reads another's answer. A `Scope` is entered by `legal_actions`; nested
//! calls on the same game share it, and it is dropped (on unwind too) when the outer call returns.

use std::cell::RefCell;

use super::{Game, ObjId, PlayerId};
use crate::mana::ManaSource;

type Sources = Vec<(ObjId, ManaSource)>;

struct Memo {
    game: usize,
    depth: u32,
    per_player: Vec<Option<Sources>>,
}

thread_local! {
    static MEMO: RefCell<Option<Memo>> = const { RefCell::new(None) };
    // Set while `without` runs: no memo is started (the equivalence tests' reference answer).
    static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn addr(g: &Game) -> usize {
    std::ptr::from_ref(g) as usize
}

/// While alive, `untapped_sources` on this game answers from the memo.
pub(super) struct Scope;

impl Scope {
    /// Starts (or joins) the memo for `g`; None when another game's memo is active, which is left be.
    pub(super) fn enter(g: &Game) -> Option<Scope> {
        if OFF.with(std::cell::Cell::get) {
            return None;
        }
        MEMO.with(|m| {
            let mut m = m.borrow_mut();
            match &mut *m {
                Some(memo) if memo.game == addr(g) => {
                    memo.depth += 1;
                    Some(Scope)
                }
                Some(_) => None,
                None => {
                    *m = Some(Memo {
                        game: addr(g),
                        depth: 1,
                        per_player: Vec::new(),
                    });
                    Some(Scope)
                }
            }
        })
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        MEMO.with(|m| {
            let mut m = m.borrow_mut();
            if let Some(memo) = &mut *m {
                memo.depth -= 1;
                if memo.depth == 0 {
                    *m = None;
                }
            }
        });
    }
}

/// `f()` with the memo off: nothing memoized is read and no memo is started (an active one, of an
/// outer call, would still answer: call this outside any `legal_actions`).
pub(super) fn without<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            OFF.with(|o| o.set(self.0));
        }
    }
    let _restore = Restore(OFF.with(|o| o.replace(true)));
    f()
}

/// `compute()` for `g` and player `p`, from the memo when one is active for `g`.
pub(super) fn sources(g: &Game, p: PlayerId, compute: impl FnOnce() -> Sources) -> Sources {
    let hit = MEMO.with(|m| match &*m.borrow() {
        Some(memo) if memo.game == addr(g) => Some(memo.per_player.get(p).cloned().flatten()),
        _ => None,
    });
    match hit {
        None => compute(), // no memo for this game
        Some(Some(v)) => v,
        Some(None) => {
            let v = compute(); // computed with no borrow held: it may ask for other sources itself
            MEMO.with(|m| {
                if let Some(memo) = &mut *m.borrow_mut() {
                    if memo.game == addr(g) {
                        if memo.per_player.len() <= p {
                            memo.per_player.resize(p + 1, None);
                        }
                        memo.per_player[p] = Some(v.clone());
                    }
                }
            });
            v
        }
    }
}

/// Whether a memo is active for `g` (tests).
#[cfg(test)]
pub(super) fn active(g: &Game) -> bool {
    MEMO.with(|m| matches!(&*m.borrow(), Some(memo) if memo.game == addr(g)))
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;
    use crate::game::Zone;
    use crate::Color;

    fn game() -> Game {
        let mut g = Game::empty(Arc::new(vec![CardDef::basic_land("Plains", Color::White)]), 1, 0);
        for p in 0..2 {
            for _ in 0..3 {
                g.add_card(p, 0, Zone::Battlefield);
            }
        }
        g
    }

    #[test]
    fn a_scope_serves_only_its_game_and_ends_with_its_outermost_call() {
        let a = game();
        let b = a.clone();
        assert!(!active(&a));
        {
            let _s = Scope::enter(&a).expect("a memo for a");
            assert!(active(&a) && !active(&b));
            assert!(Scope::enter(&b).is_none(), "another game's memo is left be");
            let first = sources(&a, 1, || vec![(ObjId(1), ManaSource::default())]);
            let again = sources(&a, 1, || panic!("computed twice"));
            assert_eq!(first, again);
            assert!(
                sources(&a, 0, Vec::new).is_empty(),
                "each player has their own entry"
            );
            let other = sources(&b, 1, || vec![(ObjId(2), ManaSource::default())]);
            assert_eq!(other[0].0, ObjId(2), "another game is never served a's answer");
            {
                let _inner = Scope::enter(&a).expect("nested calls share the memo");
                assert_eq!(sources(&a, 1, || panic!("computed twice")), first);
            }
            assert!(active(&a), "the inner call's end leaves the outer memo");
        }
        assert!(!active(&a));
        assert_eq!(sources(&a, 1, Vec::new), Vec::new(), "no memo outside a call");
    }

    #[test]
    fn a_panic_inside_a_call_ends_its_memo() {
        let a = game();
        let r = catch_unwind(AssertUnwindSafe(|| {
            let _s = Scope::enter(&a);
            sources(&a, 0, || panic!("an engine panic"))
        }));
        assert!(r.is_err());
        assert!(!active(&a));
        assert!(Scope::enter(&a).is_some());
    }

    #[test]
    fn legal_actions_memoizes_only_while_it_runs() {
        let a = game();
        assert_eq!(a.legal_actions(), a.legal_actions_without_memo());
        assert!(!active(&a));
        let off = without(|| Scope::enter(&a).is_none());
        assert!(
            off && Scope::enter(&a).is_some(),
            "without restores the memo after"
        );
    }
}
