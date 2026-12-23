//! The token definitions, made on a thread with a large stack. Please keep that thread: in a debug
//! build `token_defs_inner` and `grown_token_def_inner` each hold every definition they can make in one
//! stack frame of about 1.8 MB, and every token and every `CardDef` field makes it bigger. A test
//! thread has 2 MB in all, so whichever test loaded the card table first died with "has overflowed its
//! stack" (12-23). The results are kept, so each function's work is done once.

use std::sync::OnceLock;

use super::{grown_token_def_inner, token_defs_inner, CardDef, GROWN_TOKENS};

/// Reserved, not used up front.
const STACK_BYTES: usize = 64 << 20;

/// `f` on a thread with room for it. A panic in it goes on here, as if `f` had been called here.
fn with_room<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .name("bolt-cardset-load".into())
        .stack_size(STACK_BYTES)
        .spawn(f)
        .expect("the bolt-cardset-load thread starts")
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// Token definitions, appended after the 286 cards. Indices are [`Tokens`](super::Tokens) fields.
pub fn token_defs() -> Vec<CardDef> {
    static DEFS: OnceLock<Vec<CardDef>> = OnceLock::new();
    DEFS.get_or_init(|| with_room(token_defs_inner)).clone()
}

/// The definition of the grown token `key` (see [`GROWN_TOKENS`]).
pub fn grown_token_def(key: &str) -> Option<CardDef> {
    static DEFS: OnceLock<Vec<Option<CardDef>>> = OnceLock::new();
    let Some(i) = GROWN_TOKENS.iter().position(|&k| k == key) else {
        // Not listed: asked for all the same.
        let key = key.to_string();
        return with_room(move || grown_token_def_inner(&key));
    };
    let all = || GROWN_TOKENS.iter().map(|&k| grown_token_def_inner(k)).collect();
    DEFS.get_or_init(|| with_room(all))[i].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_comes_out_unchanged() {
        let caught = std::panic::catch_unwind(|| with_room::<()>(|| panic!("no such token")));
        let what = caught.expect_err("it panicked");
        assert_eq!(what.downcast_ref::<&str>(), Some(&"no such token"));
    }

    #[test]
    fn the_same_definitions_as_without_the_thread() {
        let inner = with_room(|| {
            let grown: Vec<_> = GROWN_TOKENS.iter().map(|k| grown_token_def_inner(k)).collect();
            (token_defs_inner(), grown)
        });
        assert!(token_defs() == inner.0);
        let grown: Vec<_> = GROWN_TOKENS.iter().map(|k| grown_token_def(k)).collect();
        assert!(grown == inner.1);
        assert!(grown_token_def("no such token").is_none());
    }
}
