// Not compiled here. Put this back into engine/bolt-cards/tests/w4_c_rest2.rs once core-w4-bugs59 is merged.

/// "Whenever a creature you control enters, if that creature's power is greater ...": no trigger at
/// all for a smaller one (CR 603.4, 702.100a).
#[test]
fn tyranid_primes_evolve_doesnt_trigger_for_a_smaller_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Tyranid Prime"); // 0/4
        put(&mut g, 0, "Grizzly Bears");
        let small = hand(&mut g, 0, "Kirri, Talented Sprout"); // 0/3
        act(&mut g, Action::Cast(small));
        while zone(&g, small) == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        // Its toughness is greater than the Bears' 2, so they evolve; the Prime doesn't.
        assert_eq!(g.items.len(), 1, "{n} seats");
    }
}
