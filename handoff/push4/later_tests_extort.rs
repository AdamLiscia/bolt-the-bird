// Not compiled here. Put this back into engine/bolt-cards/tests/w4_c_extort.rs once w4c_bugs11b_declined clears the rest for MayPay.

/// CR 800.4f: "If an object requires a player who has left the game to pay a cost or choose whether to pay
/// a cost, that cost is not paid."
#[test]
fn a_player_who_leaves_instead_of_paying_for_extort_hasnt_paid() {
    for name in EXTORT {
        let mut g = game(4);
        ask_to_pay(&mut g, &[name]);
        assert_eq!(g.pending, Pending::Decide(0));
        g.concede(0);
        to_payment(&mut g);
        assert_eq!(lives(&g)[1..], [40, 40, 40], "{name}");
    }
}
