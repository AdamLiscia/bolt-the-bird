//! Cards push 3, lane TOK: cards unlocked by this lane's piece (tokens or a fenced bolt-core theme).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_tok.rs.
#![allow(unused_imports)]

use super::*;

const YOUR_ELF: Filter = Filter {
    subtype: Some("Elf"),
    ..YOUR_CREATURE
};

fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Batch 1 ----
        "Roc Egg" => s(&["When this creature dies, create a 3/3 white Bird creature token with flying."], |d, t| {
            on(d, When::Dies, vec![], vec![make(t.grown("bird_3_3_white_flying"), 1)]);
        }),
        "Sprouting Thrinax" => s(&["When this creature dies, create three 1/1 green Saproling creature tokens."], |d, t| {
            on(d, When::Dies, vec![], vec![make(t.grown("saproling_1_1_green"), 3)]);
        }),
        "Zendikar's Roil" => s(
            &["Landfall \u{2014} Whenever a land you control enters, create a 2/2 green Elemental creature token."],
            |d, t| on(d, When::LandYouControlEnters, vec![], vec![make(t.grown("elemental_2_2_green"), 1)]),
        ),
        // Evoke as Wavesifter.
        "Walker of the Grove" => s(
            &["When this creature leaves the battlefield, create a 4/4 green Elemental creature token.", "Evoke {4}{G}"],
            |d, t| {
                on(d, When::LeavesBattlefield, vec![], vec![make(t.grown("elemental_4_4_green"), 1)]);
                d.alt_cost = Some((ManaCost::parse("{4}{G}").expect("cost"), 0));
                d.mana_ext.evoke = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Trostani's Summoner" => s(
            &["When this creature enters, create a 2/2 white Knight creature token with vigilance, a 3/3 green Centaur creature token, and a 4/4 green Rhino creature token with trample."],
            |d, t| {
                let e = vec![
                    make(t.grown("knight_2_2_white_vigilance"), 1),
                    make(t.grown("centaur_3_3_green"), 1),
                    make(t.grown("rhino_4_4_green_trample"), 1),
                ];
                on(d, When::Enters, vec![], e);
            },
        ),
        "Biogenic Ooze" => s(
            &[
                "When this creature enters, create a 2/2 green Ooze creature token.",
                "At the beginning of your end step, put a +1/+1 counter on each Ooze you control.",
                "{1}{G}{G}{G}: Create a 2/2 green Ooze creature token.",
            ],
            |d, t| {
                let ooze = t.grown("ooze_2_2_green");
                on(d, When::Enters, vec![], vec![make(ooze, 1)]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::CountersOnYourSubtype("Ooze")]);
                activated(d, "{1}{G}{G}{G}", false, vec![], vec![make(ooze, 1)]);
            },
        ),
        // Ravenous as Jacked Rabbit; the dies count from its last power (CreateTokensPower).
        "Termagant Swarm" => s(
            &["Ravenous", "Death Frenzy \u{2014} When this creature dies, create a number of 1/1 green Tyranid creature tokens equal to this creature's power."],
            |d, t| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPower { def: t.grown("tyranid_1_1_green") }]);
            },
        ),
        "Sek'Kuar, Deathkeeper" => s(
            &["Whenever another nontoken creature you control dies, create a 3/1 black and red Graveborn creature token with haste."],
            |d, t| on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![make(t.grown("graveborn_3_1_black_red_haste"), 1)]),
        ),
        // Dash as Mardu Shadowspear (week_wa).
        "Mardu Strike Leader" => s(
            &["Whenever this creature attacks, create a 2/1 black Warrior creature token.", "Dash {3}{B}"],
            |d, t| {
                on(d, When::Attacks, vec![], vec![make(t.grown("warrior_2_1_black"), 1)]);
                d.alt_cost = Some((ManaCost::parse("{3}{B}").expect("cost"), 0));
                d.mana_ext.dash = true;
            },
        ),
        // The two creatures tapped as the Cabbage Merchant's named taps (the player picks them).
        "Skirsdag High Priest" => s(
            &["Morbid \u{2014} {T}, Tap two untapped creatures you control: Create a 5/5 black Demon creature token with flying. Activate only if a creature died this turn."],
            |d, t| {
                let n = activated(d, "", true, vec![], vec![make(t.grown("demon_5_5_black_flying"), 1)]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 2;
                d.activated[n].lpa_only_if = Some(Condition::CreatureDiedThisTurn);
            },
        ),
        "Grove of the Guardian" => s(
            &[
                "{T}: Add {C}.",
                "{3}{G}{W}, {T}, Tap two untapped creatures you control, Sacrifice this land: Create an 8/8 green and white Elemental creature token with vigilance.",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{3}{G}{W}", true, vec![], vec![make(t.grown("elemental_8_8_green_white_vigilance"), 1)]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 2;
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Inalla's "Tap five untapped Wizards you control" (pg_p3_wizards): itself included.
        "Voice of the Woods" => s(
            &["Tap five untapped Elves you control: Create a 7/7 green Elemental creature token with trample."],
            |d, t| {
                let n = activated(d, "", false, vec![], vec![make(t.grown("elemental_7_7_green_trample"), 1)]);
                d.activated[n].tap_named_permanent = Some(YOUR_ELF);
                d.activated[n].tap_named_count = 5;
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        "White Glove Gourmand" => s(
            &[
                "When this creature enters, create two 1/1 white Human Soldier creature tokens.",
                "At the beginning of your end step, if another Human died under your control this turn, create a Food token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("human_soldier_1_1_white"), 2)]);
                let food = make(t.food, 1);
                conditional(d, When::EndStep { your_turn_only: true }, Condition::LpPaSubtypeDiedUnderYouThisTurn("Human"), vec![], vec![food]);
            },
        ),
        "Captain of the Watch" => s(
            &[
                "Other Soldier creatures you control get +1/+1 and have vigilance.",
                "When this creature enters, create three 1/1 white Soldier creature tokens.",
            ],
            |d, t| {
                lord(d, "Soldier");
                d.statics.last_mut().expect("the lord").keywords = Keywords::VIGILANCE;
                on(d, When::Enters, vec![], vec![make(t.grown("soldier_1_1_white"), 3)]);
            },
        ),
        "Mobilization" => s(
            &["Soldier creatures have vigilance.", "{2}{W}: Create a 1/1 white Soldier creature token."],
            |d, t| {
                static_on(d, Scope::LpJSubtypeCreatures("Soldier"), false, Keywords::VIGILANCE);
                activated(d, "{2}{W}", false, vec![], vec![make(t.grown("soldier_1_1_white"), 1)]);
            },
        ),
        "Company Commander" => s(
            &[
                "Command Section \u{2014} When this creature enters, create a number of 1/1 white Soldier creature tokens equal to the number of opponents you have.",
                "Bring it Down! \u{2014} Whenever this creature attacks, creatures you control gain deathtouch until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::CreateTokenPerOpponent(t.grown("soldier_1_1_white")))]);
                on(d, When::Attacks, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::DEATHTOUCH }]);
            },
        ),
        "Big Mother Mouser" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "Whenever this creature attacks, double the number of +1/+1 counters on it.",
                "When this creature dies, create a number of 1/1 colorless Robot artifact creature tokens equal to the number of +1/+1 counters on this creature.",
            ],
            |d, t| {
                d.enters_counters = Some((2, Condition::Always));
                on(d, When::Attacks, vec![], vec![Effect::DoubleCountersSelf]);
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPerLastCounters { def: t.grown("robot_1_1_artifact") }]);
            },
        ),
        // Energy as Chthonian Nightmare and Demon of Dark Schemes (lppa_energy).
        "Architect of the Untamed" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, you get {E} .",
                "Pay eight {E}: Create a 6/6 colorless Beast artifact creature token.",
            ],
            |d, t| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::Energy(1)]);
                let n = activated(d, "", false, vec![], vec![make(t.grown("beast_6_6_artifact"), 1)]);
                d.activated[n].lppa_energy = 8;
            },
        ),
        "Automated Assembly Line" => s(
            &[
                "Whenever one or more artifact creatures you control deal combat damage to a player, you get {E} .",
                "Pay {E}{E}{E}: Create a tapped 3/3 colorless Robot artifact creature token.",
            ],
            |d, t| {
                on(d, When::YourArtifactCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::Energy(1)]);
                let robot = Effect::CreateTokensTapped { def: t.grown("robot_3_3_artifact"), n: 1 };
                let n = activated(d, "", false, vec![], vec![robot]);
                d.activated[n].lppa_energy = 3;
            },
        ),
        "Marneus Calgar" => s(
            &[
                "Master Tactician \u{2014} Whenever one or more tokens you control enter, draw a card.",
                "Chapter Master \u{2014} {6}: Create two 2/2 white Astartes Warrior creature tokens with vigilance.",
            ],
            |d, t| {
                on(d, When::OneOrMoreTokensYouControlEnter, vec![], vec![draw(1)]);
                activated(d, "{6}", false, vec![], vec![make(t.grown("astartes_warrior_2_2_white_vigilance"), 2)]);
            },
        ),
        "Quintorius, Field Historian" => s(
            &[
                "Spirits you control get +1/+0.",
                "Whenever one or more cards leave your graveyard, create a 3/2 red and white Spirit creature token.",
            ],
            |d, t| {
                // Quintorius is an Elephant Cleric: "other" Spirits are every Spirit.
                lord(d, "Spirit");
                d.statics.last_mut().expect("the lord").toughness = 0;
                on(d, When::CardsLeaveYourGraveyard, vec![], vec![make(t.grown("spirit_3_2_red_white"), 1)]);
            },
        ),
        "Break Down" => s(&["Destroy target artifact or enchantment. Create a Junk token."], |d, t| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), make(t.grown("junk"), 1)]);
        }),
        _ => None,
    }
}

pub const W3_TOK_SCRIPTED: &[&str] = &[
    "Roc Egg",
    "Sprouting Thrinax",
    "Zendikar's Roil",
    "Walker of the Grove",
    "Trostani's Summoner",
    "Biogenic Ooze",
    "Termagant Swarm",
    "Sek'Kuar, Deathkeeper",
    "Mardu Strike Leader",
    "Skirsdag High Priest",
    "Grove of the Guardian",
    "Voice of the Woods",
    "White Glove Gourmand",
    "Captain of the Watch",
    "Mobilization",
    "Company Commander",
    "Big Mother Mouser",
    "Architect of the Untamed",
    "Automated Assembly Line",
    "Marneus Calgar",
    "Quintorius, Field Historian",
    "Break Down",
];
