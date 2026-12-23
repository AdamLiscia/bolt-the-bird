//! The card table loads on a small stack (src/scripts/token_stack.rs). In a debug build the functions
//! that make the token definitions need nearly 2 MB for one call, more than a test thread has left.
//! The only test of this file: what is loaded is kept, so a second one in the same process would find
//! it done already.

use bolt_cards::scripts::{grown_token_def, token_defs, GROWN_TOKENS};

#[test]
fn the_card_table_loads_on_a_512_kb_stack() {
    let load = || {
        for key in GROWN_TOKENS {
            assert!(grown_token_def(key).is_some(), "{key}");
        }
        let fixed = token_defs().len();
        for code in ["FDN", "TDM", "BLC", "CMD"] {
            let n = bolt_cards::set(code).unwrap().defs.len();
            assert!(n > fixed, "{code}: {n}");
        }
    };
    let small = std::thread::Builder::new().stack_size(512 << 10);
    small.spawn(load).unwrap().join().unwrap();
}
