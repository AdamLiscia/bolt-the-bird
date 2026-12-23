//! Cards push 3, lane C_O: cards unlocked by this lane's saddle piece (bolt-core game/w3c_o.rs:
//! "attacks while saddled", effects that saddle a Mount or animate a Vehicle, riding triggers).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_o.rs.

use super::*;
use bolt_core::W3cOEffect;

/// One of this lane's effects.
fn w(e: W3cOEffect) -> Effect {
    Effect::LaneW3cO(e)
}

/// "Saddle N" (CR 702.171), as The Gitrog's; a Mount that left in response is a new object the
/// ability doesn't saddle (CR 400.7).
fn saddle(d: &mut CardDef, n: u8) {
    let effects = vec![w(W3cOEffect::StopIfThisLeft), Effect::BecomeSaddled];
    let i = activated(d, "", false, vec![], effects);
    d.activated[i].saddle = n;
    d.activated[i].sorcery = true;
    d.activated[i].victim_in_extra = true;
}

/// "Whenever this creature attacks while saddled, ..."
fn attacks_saddled(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, When::W3cOAttacksWhileSaddled, targets, effects);
}

/// `attacks_saddled` for effects on "it", the Mount itself.
fn attacks_saddled_it(d: &mut CardDef, mut effects: Vec<Effect>) {
    effects.insert(0, w(W3cOEffect::StopIfThisLeft));
    attacks_saddled(d, vec![], effects);
}

/// A permanent with one of these subtypes, a creature or not (a Vehicle).
fn permanent_with(subs: &'static [&'static str], controller: Controller) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        any_permanent: true,
        subtypes_any: subs,
        controller,
        ..Filter::ANY
    }
}

/// "that Mount or Vehicle", "it": the permanent the trigger is about, whatever it is by now.
const THAT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    triggering: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Attacks while saddled ----
        "Autarch Mammoth" => s(
            &["When this creature enters and whenever it attacks while saddled, create a 3/3 green Elephant creature token.", "Saddle 5"],
            |d, t| {
                let elephant = Effect::CreateToken { who: Who::You, def: t.grown("elephant_3_3_green"), n: 1 };
                on(d, When::Enters, vec![], vec![elephant]);
                attacks_saddled(d, vec![], vec![elephant]);
                saddle(d, 5);
            },
        ),
        // Two slots with one filter are never the same permanent.
        "Lagorin, Soul of Alacria" => s(
            &["Whenever Lagorin attacks while saddled, put a +1/+1 counter on each of up to two target Mounts and/or Vehicles.", "Saddle 1"],
            |d, _| {
                let f = permanent_with(&["Mount", "Vehicle"], Controller::Any);
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger { when: When::W3cOAttacksWhileSaddled, ability: up_to(vec![f; 2], effects) });
                saddle(d, 1);
            },
        ),
        "Brightfield Glider" => s(
            &["Whenever this creature attacks while saddled, it gets +1/+2 and gains flying until end of turn.", "Saddle 3"],
            |d, _| {
                let pump = Effect::PumpSelf { power: 1, toughness: 2 };
                attacks_saddled_it(d, vec![pump, Effect::GrantSelf { keywords: Keywords::FLYING }]);
                saddle(d, 3);
            },
        ),
        "Gilded Ghoda" => s(
            &["Whenever this creature attacks while saddled, create a Treasure token.", "Saddle 1"],
            |d, t| {
                attacks_saddled(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                saddle(d, 1);
            },
        ),
        "Brightfield Mustang" => s(
            &["Whenever this creature attacks while saddled, untap it and put a +1/+1 counter on it.", "Saddle 1"],
            |d, _| {
                attacks_saddled_it(d, vec![Effect::UntapSelf, Effect::CountersSelf { n: 1 }]);
                saddle(d, 1);
            },
        ),
        "Gloryheath Lynx" => s(
            &[
                "Whenever this creature attacks while saddled, search your library for a basic Plains card, reveal it, put it into your hand, then shuffle.",
                "Saddle 2",
            ],
            |d, _| {
                let what = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                attacks_saddled(d, vec![], vec![search(what, SearchTo::Hand)]);
                saddle(d, 2);
            },
        ),
        "Dracosaur Auxiliary" => s(
            &["Whenever this creature attacks while saddled, it deals 2 damage to any target.", "Saddle 3"],
            |d, _| {
                attacks_saddled(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                saddle(d, 3);
            },
        ),
        // The sacrifice ability as Tyrant Guard's.
        "Bulwark Ox" => s(
            &[
                "Whenever this creature attacks while saddled, put a +1/+1 counter on target creature.",
                "Sacrifice this creature: Creatures you control with counters on them gain hexproof and indestructible until end of turn.",
                "Saddle 1",
            ],
            |d, _| {
                attacks_saddled(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let n = activated(d, "", false, vec![], vec![Effect::GrantYourCreaturesWithCounters(k)]);
                d.activated[n].sacrifice_self = true;
                saddle(d, 1);
            },
        ),
        "District Mascot" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "{1}{G}, Remove two +1/+1 counters from this creature: Destroy target artifact.",
                "Whenever this creature attacks while saddled, put a +1/+1 counter on it.",
                "Saddle 1",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                let n = activated(d, "{1}{G}", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
                d.activated[n].remove_plus_counters = 2;
                attacks_saddled_it(d, vec![Effect::CountersSelf { n: 1 }]);
                saddle(d, 1);
            },
        ),
        "Guardian Sunmare" => s(
            &[
                "Ward {2}",
                "Whenever this creature attacks while saddled, search your library for a nonland permanent card with mana value 3 or less, put it onto the battlefield, then shuffle.",
                "Saddle 4",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let find = search(SearchFor::W3cONonlandPermanentMvAtMost(3), SearchTo::W3cOBattlefield);
                attacks_saddled(d, vec![], vec![find]);
                saddle(d, 4);
            },
        ),
        "Alacrian Jaguar" => s(
            &["Whenever this creature attacks while saddled, it gets +2/+2 until end of turn.", "Saddle 1"],
            |d, _| {
                attacks_saddled_it(d, vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                saddle(d, 1);
            },
        ),
        // The untap comes first here, so it still happens when the Sloth has left; nobody can act
        // or trigger between the two.
        "Unswerving Sloth" => s(
            &["Whenever this creature attacks while saddled, it gains indestructible until end of turn. Untap all creatures you control.", "Saddle 4"],
            |d, _| {
                let effects = vec![
                    Effect::UntapCreaturesYouControl,
                    w(W3cOEffect::StopIfThisLeft),
                    Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE },
                ];
                attacks_saddled(d, vec![], effects);
                saddle(d, 4);
            },
        ),
        "Venomsac Lagac" => s(
            &["Whenever this creature attacks while saddled, it gets +0/+3 until end of turn.", "Saddle 2"],
            |d, _| {
                attacks_saddled_it(d, vec![Effect::PumpSelf { power: 0, toughness: 3 }]);
                saddle(d, 2);
            },
        ),
        "Drover Grizzly" => s(
            &["Whenever this creature attacks while saddled, creatures you control gain trample until end of turn.", "Saddle 1"],
            |d, _| {
                attacks_saddled(d, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE }]);
                saddle(d, 1);
            },
        ),
        // ---- Effects that saddle a Mount or animate a Vehicle ----
        "Kolodin, Triumph Caster" => s(
            &[
                "Mounts and Vehicles you control have haste.",
                "Whenever a Mount you control enters, it becomes saddled until end of turn.",
                "Whenever a Vehicle you control enters, it becomes an artifact creature until end of turn.",
            ],
            |d, _| {
                static_on(d, Scope::W3cOYourMountsAndVehicles, false, Keywords::HASTE);
                let saddled = w(W3cOEffect::SlotBecomesSaddled { slot: 0, if_mount: false });
                on(d, When::W3cOSubtypeYouControlEnters("Mount"), vec![THAT], vec![saddled]);
                let animated = w(W3cOEffect::SlotBecomesArtifactCreature { slot: 0, if_vehicle: false });
                on(d, When::W3cOSubtypeYouControlEnters("Vehicle"), vec![THAT], vec![animated]);
            },
        ),
        "Guidelight Matrix" => s(
            &[
                "When this artifact enters, draw a card.",
                "{2}, {T}: Target Mount you control becomes saddled until end of turn. Activate only as a sorcery.",
                "{2}, {T}: Target Vehicle you control becomes an artifact creature until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let mount = permanent_with(&["Mount"], Controller::You);
                let saddled = w(W3cOEffect::SlotBecomesSaddled { slot: 0, if_mount: false });
                let n = activated(d, "{2}", true, vec![mount], vec![saddled]);
                d.activated[n].sorcery = true;
                let vehicle = permanent_with(&["Vehicle"], Controller::You);
                let animated = w(W3cOEffect::SlotBecomesArtifactCreature { slot: 0, if_vehicle: false });
                activated(d, "{2}", true, vec![vehicle], vec![animated]);
            },
        ),
        "Alacrian Armory" => s(
            &[
                "Creatures you control get +0/+1 and have vigilance.",
                "At the beginning of combat on your turn, choose up to one target Mount or Vehicle you control. Until end of turn, that permanent becomes saddled if it's a Mount and becomes an artifact creature if it's a Vehicle.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("just added").toughness = 1;
                let f = permanent_with(&["Mount", "Vehicle"], Controller::You);
                let effects = vec![
                    w(W3cOEffect::SlotBecomesSaddled { slot: 0, if_mount: true }),
                    w(W3cOEffect::SlotBecomesArtifactCreature { slot: 0, if_vehicle: true }),
                ];
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: up_to(vec![f], effects) });
            },
        ),
        // ---- Riders ----
        // "Once each turn" as Bloombrute's.
        "Interface Ace" => s(
            &[
                "This creature saddles Mounts and crews Vehicles using its toughness rather than its power.",
                "Whenever this creature becomes tapped during your turn, untap it. This ability triggers only once each turn.",
            ],
            |d, _| {
                d.mana_ext.w3c_o.rides_with_toughness = true;
                let effects = vec![Effect::OnlyOnceEachTurn, w(W3cOEffect::StopIfThisLeft), Effect::UntapSelf];
                conditional(d, When::BecomesTapped, Condition::YourTurn, vec![], effects);
            },
        ),
        "Canyon Vaulter" => s(
            &["Whenever this creature saddles a Mount or crews a Vehicle during your main phase, that Mount or Vehicle gains flying until end of turn."],
            |d, _| {
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                on(d, When::W3cORidesInMainPhase, vec![THAT], vec![fly]);
            },
        ),
        "Reckless Velocitaur" => s(
            &["Whenever this creature saddles a Mount or crews a Vehicle during your main phase, that Mount or Vehicle gets +2/+0 and gains trample until end of turn."],
            |d, _| {
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let trample = Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE };
                on(d, When::W3cORidesInMainPhase, vec![THAT], vec![pump, trample]);
            },
        ),
        // The riding bonus as the Pilot token's.
        "Cloudspire Captain" => s(
            &["Mounts and Vehicles you control get +1/+1.", "This creature saddles Mounts and crews Vehicles as though its power were 2 greater."],
            |d, _| {
                static_on(d, Scope::W3cOYourMountsAndVehicles, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                d.zones.crews_as_power_plus = 2;
            },
        ),
        _ => None,
    }
}

pub const W3_C_O_SCRIPTED: &[&str] = &[
    // Attacks while saddled
    "Autarch Mammoth",
    "Lagorin, Soul of Alacria",
    "Brightfield Glider",
    "Gilded Ghoda",
    "Brightfield Mustang",
    "Gloryheath Lynx",
    "Dracosaur Auxiliary",
    "Bulwark Ox",
    "District Mascot",
    "Guardian Sunmare",
    "Alacrian Jaguar",
    "Unswerving Sloth",
    "Venomsac Lagac",
    "Drover Grizzly",
    // Effects that saddle a Mount or animate a Vehicle
    "Kolodin, Triumph Caster",
    "Guidelight Matrix",
    "Alacrian Armory",
    // Riders
    "Interface Ace",
    "Canyon Vaulter",
    "Reckless Velocitaur",
    "Cloudspire Captain",
];
