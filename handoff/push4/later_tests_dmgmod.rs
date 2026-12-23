// Not compiled here. Put this back into engine/bolt-cards/tests/w4_c_dmgmod.rs once core-w4-bugs3 is merged (deathtouch without marked damage, CR 704.5h).

#[test]
fn deathtouch_still_kills_under_everlasting_torment() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, n - 1, "Everlasting Torment");
        let rats = put(&mut g, 0, "Typhoid Rats");
        let angel = put(&mut g, 1, "Serra Angel");
        fight(&mut g, 1, &[rats], &[(angel, rats)], first);
        assert!(!alive(&g, angel), "{n} seats");
    }
}
