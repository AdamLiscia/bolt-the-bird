//! Cards push 4, core lane actcost2: more cards with unusual activation costs (bolt-core
//! game/w4c_actcost.rs and game/w4c_actcost2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_actcost2.rs.

use super::*;
use bolt_core::effect::{
    W3cCEffect, W3cHCount, W3cHEffect, W3cHKinds, W3cObjs, W3cRider, W3cTokens, W3cWhen, W3cWhich,
};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat, W3cAWho as W,
};
use bolt_core::game::w3c_c::{w3c_also, w3c_only_color, w3c_only_creature_type, w3c_set_pt};
use bolt_core::{
    w4c_actcost2_x, LpPaEffect, W4cActcost2From, W4cActcost2X, W4cActcostEffect as Op,
    W4cActcostPart as Part, W4cActcostVerb as Verb, W4cActcostWhat as What,
};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cActcost(e)
}

const fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// `activated`, with these objects in the cost.
fn costing(
    d: &mut CardDef,
    cost: &str,
    tap: bool,
    parts: &'static [Part],
    targets: Vec<Filter>,
    effects: Vec<Effect>,
) -> usize {
    let n = activated(d, cost, tap, targets, effects);
    d.activated[n].w4c_actcost.parts = parts;
    n
}

/// The cost's X is how many of its objects are paid.
const OBJECTS: Option<W4cActcost2X> = Some(W4cActcost2X {
    least: 0,
    objects: true,
});

/// "Remove a counter from [one of these]", of any kind, in the cost of ability `n`.
fn takes_counter(d: &mut CardDef, n: usize, what: What, this: bool) {
    d.lp_pb.w3c_h.on = true;
    let c = &mut d.activated[n].w3c_h;
    c.from_any_permanent = true;
    c.w4c_from = Some(W4cActcost2From { what, this });
}

/// Reconfigure (CR 702.151a) for {2} or {E}{E}{E}: each of its two abilities once for each way to pay.
fn reconfigure_ripper(d: &mut CardDef) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    for (mana, energy) in [("{2}", 0), ("", 3)] {
        let attach = Effect::LaneLpPa(LpPaEffect::ReconfigureAttach(0));
        let n = activated(d, mana, false, vec![another], vec![attach]);
        (d.activated[n].sorcery, d.activated[n].lppa_energy) = (true, energy);
        let n = activated(
            d,
            mana,
            false,
            vec![],
            vec![Effect::LaneLpPa(LpPaEffect::ReconfigureUnattach)],
        );
        (d.activated[n].sorcery, d.activated[n].lppa_energy) = (true, energy);
        d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
    }
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Except it's a 4/4 black Zombie."
fn black_zombie(d: &mut CardDef) {
    w3c_set_pt(d, 4, 4);
    w3c_only_color(d, Color::Black);
    w3c_only_creature_type(d, "Zombie");
}

/// "Except its name is Olag, Ludevic's Hubris, it's 4/4, and it's a legendary blue and black Zombie in
/// addition to its other colors and types."
fn olag(d: &mut CardDef) {
    d.name = "Olag, Ludevic's Hubris".to_string();
    w3c_set_pt(d, 4, 4);
    d.types.legendary = true;
    d.colors[Color::Blue as usize] = true;
    d.colors[Color::Black as usize] = true;
    w3c_also(d, &["Zombie"]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- objects ----
        "Hostile Desert" => s(
            &[
                "{T}: Add {C}.",
                "{2}, Exile a land card from your graveyard: This land becomes a 3/4 Elemental creature until end of turn. It's still a land.",
            ],
            |d, _| {
                colorless(d);
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::ExileFromGraveyard, What::LAND)] }];
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 4,
                    subtypes: &["Elemental"],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                costing(d, "{2}", false, PARTS, vec![], vec![animate]);
            },
        ),
        "Knight of the Last Breath" => s(
            &[
                "{3}, Sacrifice another nontoken creature: Create a 1/1 white and black Spirit creature token with flying.",
                "Afterlife 3",
            ],
            |d, t| {
                const OTHER: What = What { other: true, nontoken: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, OTHER)] }];
                let spirits = |n| Effect::CreateToken { who: Who::You, def: t.spirit_wb, n };
                costing(d, "{3}", false, PARTS, vec![], vec![spirits(1)]);
                on(d, When::Dies, vec![], vec![spirits(3)]);
            },
        ),
        "Spark Reaper" => s(
            &["{3}, Sacrifice a creature or planeswalker: You gain 1 life and draw a card."],
            |d, _| {
                const WHAT: What = What { planeswalker: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, WHAT)] }];
                costing(d, "{3}", false, PARTS, vec![], vec![gain(1), draw(1)]);
            },
        ),
        "Reclamation Specialist" => s(&["{1}, Sacrifice an artifact creature: Draw a card."], |d, _| {
            const WHAT: What = What { artifact: true, all_types: true, ..What::CREATURE };
            const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, WHAT)] }];
            costing(d, "{1}", false, PARTS, vec![], vec![draw(1)]);
        }),
        "Lys Alana Scarblade" => s(
            &["{T}, Discard an Elf card: Target creature gets -X/-X until end of turn, where X is the number of Elves you control."],
            |d, _| {
                const ELF: What = What { subtypes: &["Elf"], ..What::ANY };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Discard, ELF)] }];
                let shrink = Do::Pump { on: On::Slot(0), power: -1, toughness: -1 };
                let elves = N::Permanents(W::You, W3cAWhat::sub(&["Elf"]));
                costing(d, "", true, PARTS, vec![CREATURE], vec![run(elves, shrink)]);
            },
        ),
        "Night Soil" => s(
            &["{1}, Exile two creature cards from a single graveyard: Create a 1/1 green Saproling creature token."],
            |d, t| {
                const PARTS: &[Part] =
                    &[Part { n: 2, more: 0, ways: &[(Verb::ExileFromOneGraveyard, What::CREATURE)] }];
                let saproling = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                costing(d, "{1}", false, PARTS, vec![], vec![saproling]);
            },
        ),
        "Ensign Harry Kim, Operations" => s(
            &[
                "Whenever another creature you control enters, if it has greater power than Ensign Kim, put a +1/+1 counter on Ensign Kim.",
                "{2}, Remove two +1/+1 counters from among creatures you control: Draw a card.",
            ],
            |d, _| {
                let stronger =
                    W3cWhich { other: true, yours: Some(true), w4c_stronger: true, ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::Enters(stronger)), vec![], vec![op(Op::CounterIfWeaker)]);
                const PARTS: &[Part] =
                    &[Part { n: 2, more: 0, ways: &[(Verb::TakePlusCounter, What::CREATURE)] }];
                costing(d, "{2}", false, PARTS, vec![], vec![draw(1)]);
            },
        ),
        "Ion Storm" => s(
            &["{1}{R}, Remove a +1/+1 counter or a charge counter from a permanent you control: This enchantment deals 2 damage to any target."],
            |d, _| {
                let n = activated(d, "{1}{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].w3c_h.from_any_permanent = true;
                d.activated[n].w3c_h.w4c_plus_or_charge = true;
                d.lp_pb.w3c_h.on = true;
            },
        ),
        // ---- X ----
        "Lazotep Quarry" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Sacrifice a creature: Add one mana of any color.",
                "{X}{2}, {T}, Sacrifice a Desert: Exile target creature card with mana value X from your graveyard. Create a token that's a copy of it, except it's a 4/4 black Zombie. Activate only as a sorcery.",
            ],
            |d, _| {
                colorless(d);
                const FOOD: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, What::CREATURE)] }];
                costing(d, "", true, FOOD, vec![], vec![Effect::AddManaAnyColor]);
                const DESERT: What = What { subtypes: &["Desert"], ..What::ANY };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, DESERT)] }];
                let card = Filter { mana_value_is_x: true, ..graveyard_cards(true, Controller::You) };
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slots, stop: true });
                let copy = W3cTokens { rider: Some(W3cRider(black_zombie)), ..W3cTokens::of(W3cObjs::Found) };
                let n = costing(d, "{X}{2}", true, PARTS, vec![card], vec![exile, copy.effect()]);
                d.activated[n].w4c_actcost2.x = Some(W4cActcost2X { least: 0, objects: false });
                d.activated[n].sorcery = true;
            },
        ),
        "Aryel, Knight of Windgrace" => s(
            &[
                "{2}{W}, {T}: Create a 2/2 white Knight creature token with vigilance.",
                "{B}, {T}, Tap X untapped Knights you control: Destroy target creature with power X or less.",
            ],
            |d, t| {
                let knight = t.grown("knight_2_2_white_vigilance");
                activated(d, "{2}{W}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: knight, n: 1 }]);
                const KNIGHT: What = What { subtypes: &["Knight"], ..What::ANY };
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::Tap, KNIGHT)]);
                let small = Filter { grow_power_at_most_x: true, ..CREATURE };
                let n = costing(d, "{B}", true, PARTS, vec![small], vec![Effect::Destroy(0)]);
                d.activated[n].w4c_actcost2.x = OBJECTS;
            },
        ),
        "Champion of Stray Souls" => s(
            &[
                "{3}{B}{B}, {T}, Sacrifice X other creatures: Return X target creature cards from your graveyard to the battlefield.",
                "{5}{B}{B}: Put this card from your graveyard on top of your library.",
            ],
            |d, _| {
                const OTHER: What = What { other: true, ..What::CREATURE };
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::Sacrifice, OTHER)]);
                // A target slot for each creature that could be sacrificed.
                let slots = vec![graveyard_cards(true, Controller::You); PARTS.len()];
                let back = (0..PARTS.len() as u8).map(Effect::Reanimate).collect();
                let n = costing(d, "{3}{B}{B}", true, PARTS, slots, back);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].ability.targets_exactly_x = true;
                d.activated[n].w4c_actcost2.x = OBJECTS;
                let n = activated(d, "{5}{B}{B}", false, vec![], vec![op(Op::PutSelfOnTopOfLibrary)]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Springjack Pasture" => s(
            &[
                "{T}: Add {C}.",
                "{4}, {T}: Create a 0/1 white Goat creature token.",
                "{T}, Sacrifice X Goats: Add X mana of any one color. You gain X life.",
            ],
            |d, t| {
                colorless(d);
                activated(d, "{4}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goat, n: 1 }]);
                const GOAT: What = What { subtypes: &["Goat"], ..What::ANY };
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::Sacrifice, GOAT)]);
                let mana = W3cAEffect::Mana(N::X, W3cAMana::OneColor).effect();
                let n = costing(d, "", true, PARTS, vec![], vec![mana, run(N::X, Do::GainLife(W::You))]);
                d.activated[n].w4c_actcost2.x = OBJECTS;
            },
        ),
        "Ludevic, Necrogenius" => s(
            &[
                "Whenever Ludevic enters or attacks, mill a card.",
                "{X}{U}{U}{B}{B}, Exile X creature cards from your graveyard: Transform Ludevic. X can't be 0. Activate only as a sorcery.",
                "Back: As this creature transforms into Olag, Ludevic's Hubris, it becomes a copy of a creature card exiled with it, except its name is Olag, Ludevic's Hubris, it's 4/4, and it's a legendary blue and black Zombie in addition to its other colors and types. Put a number of +1/+1 counters on Olag equal to the number of creature cards exiled with it.",
            ],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
                }
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::ExileFromGraveyard, What::CREATURE)]);
                let transform = op(Op::TransformCopyingExiled(W3cRider(olag)));
                let n = costing(d, "{X}{U}{U}{B}{B}", false, PARTS, vec![], vec![transform]);
                d.activated[n].w4c_actcost2.x = Some(W4cActcost2X { least: 1, objects: true });
                d.activated[n].w4c_actcost2.link_exiled = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- {Q} and boast ----
        "Order of Whiteclay" => s(
            &["{1}{W}{W}, {Q}: Return target creature card with mana value 3 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                let n = activated(d, "{1}{W}{W}", false, vec![card], vec![Effect::Reanimate(0)]);
                d.activated[n].w4c_actcost2.untap_self = true;
            },
        ),
        "Broadside Bombardiers" => s(
            &["Boast \u{2014} Sacrifice another creature or artifact: This creature deals damage equal to 2 plus the sacrificed permanent's mana value to any target."],
            |d, _| {
                const OTHER: What = What { artifact: true, other: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, OTHER)] }];
                const TWO_MORE: N = N::Sum(&[N::Fixed(2), N::Extra(Stat::ManaValue)]);
                let hit = run(TWO_MORE, Do::Damage(To::Slot(0)));
                let n = costing(d, "", false, PARTS, vec![Filter::ANY], vec![hit]);
                d.activated[n].w4c_actcost2.boast = true;
                d.activated[n].w4c_actcost2.paid_in_extra = true;
            },
        ),
        // ---- the first lane's, waiting for push 3's counts ----
        "Multani, Yavimaya's Avatar" => s(
            &[
                "Multani gets +1/+1 for each land you control and each land card in your graveyard.",
                "{1}{G}, Return two lands you control to their owner's hand: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
                const LANDS: N =
                    N::Sum(&[N::Permanents(W::You, W3cAWhat::LAND), N::Cards(W::You, W3cAWhat::LAND)]);
                st.scale = Some(LANDS.scale());
                const PARTS: &[Part] = &[Part { n: 2, more: 0, ways: &[(Verb::ReturnToHand, What::LAND)] }];
                let n = costing(d, "{1}{G}", false, PARTS, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Towering Titan" => s(
            &[
                "This creature enters with X +1/+1 counters on it, where X is the total toughness of other creatures you control.",
                "Sacrifice a creature with defender: All creatures gain trample until end of turn.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters =
                    Some(N::Total(Stat::Toughness, W::You, W3cAWhat::CREATURE.other()));
                const WALL: What = What { keyword: Some(Keywords::DEFENDER), ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, WALL)] }];
                let all = [Who::You, Who::EachOpponent]
                    .map(|who| Effect::GrantAll { who, keywords: Keywords::TRAMPLE });
                costing(d, "", false, PARTS, vec![], all.to_vec());
            },
        ),
        // ---- parked by the preconstructed-deck lanes ----
        "Sophia, Dogged Detective" => s(
            &[
                "When Sophia enters, create Tiny, a legendary 2/2 green Dog Detective creature token with trample.",
                "{1}, Sacrifice an artifact token: Put a +1/+1 counter on each Dog you control.",
                "Whenever a Dog you control deals combat damage to a player, create a Food token, then investigate.",
            ],
            |d, t| {
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                on(d, When::Enters, vec![], vec![make(t.grown("tiny"))]);
                const TOKEN: What = What { token: true, ..What::ARTIFACT };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, TOKEN)] }];
                let dogs = On::Each(W::You, W3cAWhat::sub(&["Dog"]));
                costing(d, "{1}", false, PARTS, vec![], vec![run(N::Fixed(1), Do::Counters(dogs))]);
                let dog =
                    W3cWhich { creature: false, yours: Some(true), subtype: Some("Dog"), ..W3cWhich::CREATURE };
                let found = vec![make(t.food), Effect::Investigate { def: t.clue, n: 1 }];
                on(d, When::W3cC(W3cWhen::HitsAPlayer(dog)), vec![], found);
            },
        ),
        "O'aka, Traveling Merchant" => s(
            &["{T}, Remove a counter from a nonland permanent you control: Draw a card."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                takes_counter(d, n, What { nonland: true, ..What::ANY }, false);
            },
        ),
        "Fain, the Broker" => s(
            &[
                "{T}, Sacrifice a creature: Put two +1/+1 counters on target creature.",
                "{T}, Remove a counter from a creature you control: Create a Treasure token.",
                "{T}, Sacrifice an artifact: Create a 2/1 white and black Inkling creature token with flying.",
                "{3}{B}: Untap Fain.",
            ],
            |d, t| {
                const FOOD: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, What::CREATURE)] }];
                costing(d, "", true, FOOD, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                let n = activated(d, "", true, vec![], vec![make(t.treasure)]);
                takes_counter(d, n, What::CREATURE, false);
                const ROCK: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, What::ARTIFACT)] }];
                costing(d, "", true, ROCK, vec![], vec![make(t.inkling)]);
                activated(d, "{3}{B}", false, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Duchess, Wayward Tavernkeep" => s(
            &[
                "Hunters for Hire \u{2014} Whenever a creature you control deals combat damage to a player, put a quest counter on it.",
                "{1}, Remove a quest counter from a permanent you control: Create a Junk token.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                let yours = W3cWhich { yours: Some(true), ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::HitsAPlayer(yours)), vec![], vec![op(Op::QuestCounterOnThat)]);
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::TakeQuestCounter, What::ANY)] }];
                let junk = Effect::CreateToken { who: Who::You, def: t.grown("junk"), n: 1 };
                costing(d, "{1}", false, PARTS, vec![], vec![junk]);
            },
        ),
        "Gavel of the Righteous" => s(
            &[
                "At the beginning of combat on your turn, put a charge counter on this Equipment.",
                "Equipped creature gets +1/+1 for each counter on this Equipment.",
                "As long as this Equipment has four or more counters on it, equipped creature has double strike.",
                "Equip\u{2014}Pay {3} or remove a counter from this Equipment.",
            ],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::KindCounterSelf(1)]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(N::Source(Stat::AnyCounters).scale());
                attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
                d.statics.last_mut().expect("just added").condition =
                    Some(StaticCondition::W4cActcost2CountersAtLeast(4));
                // One equip ability with two ways to pay: each way is its own entry here.
                equip(d, "{3}");
                equip(d, "");
                let n = d.activated.len() - 1;
                takes_counter(d, n, What::ANY, true);
            },
        ),
        "Oft-Nabbed Goat" => s(
            &[
                "{1}: Draw a card. Gain control of this creature and put a -1/-1 counter on it. Only your opponents may activate this ability and only as a sorcery.",
                "When this creature dies, if it had one or more -1/-1 counters on it, its owner draws that many cards and each other player loses that much life.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true; // its counters are remembered as it dies
                d.lp_pb.g13_any_player_activates = true;
                let shrink = run(N::Fixed(1), Do::MinusCounters(On::Source));
                let n = activated(d, "{1}", false, vec![], vec![draw(1), op(Op::GainControlOfSource), shrink]);
                d.activated[n].sorcery = true;
                d.activated[n].w4c_actcost2.only_opponents = true;
                let had = Condition::W3cHAtLeast(W3cHCount::OnSource(W3cHKinds::MINUS), 1);
                let split = op(Op::OwnerDrawsOthersLosePerMinusCounter);
                conditional(d, When::Dies, had, vec![], vec![split]);
            },
        ),
        "Coin of Fate" => s(
            &[
                "When this artifact enters, surveil 1.",
                "{3}{W}, {T}, Exile two creature cards from your graveyard, Sacrifice this artifact: An opponent chooses one of the exiled cards. You put that card on the bottom of your library and return the other to the battlefield tapped. You become the monarch.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                const PARTS: &[Part] =
                    &[Part { n: 2, more: 0, ways: &[(Verb::ExileFromGraveyard, What::CREATURE)] }];
                let effects = vec![op(Op::OpponentSendsOneToBottom), Effect::BecomeMonarch];
                let n = costing(d, "{3}{W}", true, PARTS, vec![], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].w4c_actcost2.link_exiled = true;
            },
        ),
        "Razorfield Ripper" => s(
            &[
                "Whenever this creature or equipped creature attacks, you get {E} , then it gets +X/+X until end of turn, where X is the amount of {E} you have.",
                "Reconfigure\u{2014}Pay {2} or {E}{E}{E}.",
            ],
            |d, _| {
                const BIGGER: Effect = Effect::LaneW3cH(W3cHEffect::With {
                    count: W3cHCount::Energy,
                    e: &Effect::PumpSelf { power: 1, toughness: 1 },
                });
                on(d, When::Attacks, vec![], vec![Effect::Energy(1), BIGGER]);
                on(d, When::EquippedAttacks, vec![], vec![Effect::Energy(1), op(Op::PumpBearerPerEnergy)]);
                d.lp_pb.w4c_actcost2.equipped_attacks = true;
                reconfigure_ripper(d);
            },
        ),
        _ => None,
    }
}

pub const W4_C_ACTCOST2_SCRIPTED: &[&str] = &[
    "Aryel, Knight of Windgrace",
    "Broadside Bombardiers",
    "Champion of Stray Souls",
    "Coin of Fate",
    "Duchess, Wayward Tavernkeep",
    "Ensign Harry Kim, Operations",
    "Fain, the Broker",
    "Gavel of the Righteous",
    "Hostile Desert",
    "Ion Storm",
    "Knight of the Last Breath",
    "Lazotep Quarry",
    "Ludevic, Necrogenius",
    "Lys Alana Scarblade",
    "Multani, Yavimaya's Avatar",
    "Night Soil",
    "O'aka, Traveling Merchant",
    "Oft-Nabbed Goat",
    "Order of Whiteclay",
    "Razorfield Ripper",
    "Reclamation Specialist",
    "Sophia, Dogged Detective",
    "Spark Reaper",
    "Springjack Pasture",
    "Towering Titan",
];
