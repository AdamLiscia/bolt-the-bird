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

/// Peer Review, the prepare spell: "Create a 2/2 colorless Wizard Soldier creature token named Cadet.
/// Surveil 1." (prepare as Studious First-Year).
fn peer_review(d: &mut CardDef, t: &Tokens) {
    d.prepare.card = true;
    d.prepare.enters_prepared = true;
    d.omen = Some(bolt_core::Omen {
        name: "Peer Review".into(),
        cost: ManaCost::parse("{2}{W/U}").expect("cost"),
        instant: false,
        spell: Ability::new(vec![], vec![make(t.grown("cadet"), 1), Effect::Surveil { n: 1 }]),
    });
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
        "Vitu-Ghazi Guildmage" => s(
            &["{4}{G}{W}: Create a 3/3 green Centaur creature token.", "{2}{G}{W}: Populate."],
            |d, t| {
                activated(d, "{4}{G}{W}", false, vec![], vec![make(t.grown("centaur_3_3_green"), 1)]);
                activated(d, "{2}{G}{W}", false, vec![], vec![Effect::Populate]);
            },
        ),
        // As Whisper, Blood Liturgist's cost: the player picks both.
        "Tooth and Claw" => s(&["Sacrifice two creatures: Create a 3/1 red Beast creature token named Carnivore."], |d, t| {
            let n = activated(d, "", false, vec![], vec![make(t.grown("carnivore"), 1)]);
            d.activated[n].sacrifice_n_creatures = 2;
        }),
        // ---- Batch 2 ----
        "Stable Wormhole" => s(
            &["Whenever you attack, create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\""],
            |d, t| on(d, When::YouAttack, vec![], vec![Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 }]),
        ),
        "Subspace Anomaly" => s(
            &[
                "{T}: Add {C}.",
                "{4}{W}, {T}, Sacrifice this land: Create two 1/1 red Officer creature tokens. Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let e = vec![make(t.grown("officer_1_1_red"), 2), Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 }];
                let n = activated(d, "{4}{W}", true, vec![], e);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "David and Carol Marcus, Creators" => s(
            &["When David and Carol Marcus enter, create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\""],
            |d, t| on(d, When::Enters, vec![], vec![Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 }]),
        ),
        "Iron Hills Blacksmith" => s(
            &["When this creature enters, create a colorless Equipment artifact token named Axe with \"Equipped creature gets +1/+0\" and equip {2}."],
            |d, t| on(d, When::Enters, vec![], vec![make(t.grown("axe"), 1)]),
        ),
        "Crimson Caravaneer" => s(
            &["Whenever this creature deals combat damage to a player, create a Junk token."],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![make(t.grown("junk"), 1)]),
        ),
        "Hero of Precinct One" => s(
            &["Whenever you cast a multicolored spell, create a 1/1 white Human creature token."],
            |d, t| on(d, When::YouCastMulticolored, vec![], vec![make(t.grown("human_1_1_white"), 1)]),
        ),
        // Battle cry as Hero of Bladehold; paradox as Keeper of Secrets (LpPbYouCastNotFromHand).
        "Iraxxa, Empress of Mars" => s(
            &["Battle cry", "Paradox \u{2014} Whenever you cast a spell from anywhere other than your hand, create a 2/2 red Alien Warrior creature token."],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::BattleCry)]);
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![make(t.grown("alien_warrior_2_2_red"), 1)]);
            },
        ),
        // "This creature or another Human" as Theoden: it is a Human Soldier itself.
        "Lossarnach Captain" => s(
            &[
                "Whenever this creature or another Human you control enters, tap target creature an opponent controls.",
                "At the beginning of your upkeep, create a 1/1 white Human Soldier creature token.",
            ],
            |d, t| {
                let theirs = Filter::CREATURE.controlled_by(Controller::Opponent);
                on(d, When::SubtypeYouControlEnters("Human"), vec![theirs], vec![Effect::Tap(0)]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![make(t.grown("human_soldier_1_1_white"), 1)]);
            },
        ),
        // Recruit as Bard's Company, on the white Human Soldier.
        "Patient Instructor" => s(&["When this creature enters, recruit."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::GrowPd(bolt_core::GrowPdEffect::Recruit { def: t.grown("human_soldier_1_1_white") })]);
        }),
        "Boomer Scrapper" => s(
            &[
                "Whenever this creature enters or attacks, you lose 1 life and create a Junk token.",
                "Whenever a token you control leaves the battlefield, put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                let e = vec![Effect::LoseLife { who: Who::You, n: 1 }, make(t.grown("junk"), 1)];
                on(d, When::Enters, vec![], e.clone());
                on(d, When::Attacks, vec![], e);
                on(d, When::TokenYouControlLeaves, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // The Role as Wicked Role's makers (CreateRoleAttached); the static as Guardian's Magemark.
        "Syr Armont, the Redeemer" => s(
            &[
                "When Syr Armont enters, create a Monster Role token attached to another target creature you control.",
                "Enchanted creatures you control get +1/+1.",
            ],
            |d, t| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::Enters, vec![other], vec![Effect::CreateRoleAttached { def: t.grown("monster_role"), slot: 0 }]);
                static_on(d, Scope::YourEnchantedCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("the static");
                (st.power, st.toughness) = (1, 1);
            },
        ),
        "Charisma Bobblehead" => s(
            &[
                "{T}: Add one mana of any color.",
                "{4}, {T}: Create X 1/1 white Soldier creature tokens, where X is the number of Bobbleheads you control. Activate only as a sorcery.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let e = Effect::CreateTokensPerYouControl { def: t.grown("soldier_1_1_white"), sub: "Bobblehead" };
                let n = activated(d, "{4}", true, vec![], vec![e]);
                d.activated[n].sorcery = true;
            },
        ),
        // As Kaldra Compleat's living weapon: create, then attach to it.
        "Midnight Angel Armor" => s(
            &[
                "When this Equipment enters, create a 1/1 white Soldier creature token, then attach this Equipment to it.",
                "Equipped creature gets +3/+3 and has flying and vigilance.",
                "Equip {3}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("soldier_1_1_white"), 1), Effect::AttachToCreated]);
                attached(d, false, 3, 3, Keywords::FLYING.with(Keywords::VIGILANCE));
                equip(d, "{3}");
            },
        ),
        "Ardoz, Cobbler of War" => s(
            &[
                "Whenever Ardoz or another creature you control enters, that creature gets +2/+0 until end of turn.",
                "{3}{R}: Create a 1/1 red Goblin creature token with haste. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
                let n = activated(d, "{3}{R}", false, vec![], vec![make(t.grown("goblin_1_1_red_haste"), 1)]);
                d.activated[n].sorcery = true;
            },
        ),
        // ---- Batch 3 ----
        "Oath of Eorl" => s(
            &[
                "I \u{2014} Create two 1/1 white Human Soldier creature tokens.",
                "II \u{2014} Create two 2/2 red Human Knight creature tokens with trample and haste.",
                "III \u{2014} Put an indestructible counter on up to one target Human. You become the monarch.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![make(t.grown("human_soldier_1_1_white"), 2)]));
                chapter(d, 2, Ability::new(vec![], vec![make(t.human_knight_2_trample_haste, 2)]));
                let human = Filter { subtype: Some("Human"), ..CREATURE };
                let counter = Effect::KeywordCounter { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                chapter(d, 3, up_to(vec![human], vec![counter, Effect::BecomeMonarch]));
            },
        ),
        "Sigarda, Heron's Grace" => s(
            &["You and Humans you control have hexproof.", "{2}, Exile a card from your graveyard: Create a 1/1 white Human Soldier creature token."],
            |d, t| {
                d.player_hexproof = true;
                // Sigarda is an Angel: "other" Humans are every Human.
                static_on(d, Scope::OtherYourSubtype("Human"), false, Keywords::HEXPROOF);
                let n = activated(d, "{2}", false, vec![], vec![make(t.grown("human_soldier_1_1_white"), 1)]);
                d.activated[n].exile_graveyard_card = true;
            },
        ),
        // Morph as Zoetic Cavern; "you may" as MayContinue, "that many" the damage dealt.
        "Broodhatch Nantuko" => s(
            &["Whenever this creature is dealt damage, you may create that many 1/1 green Insect creature tokens.", "Morph {2}{G}"],
            |d, t| {
                on(d, When::DealtDamage, vec![], vec![Effect::MayContinue, Effect::CreateTokensAmount { def: t.grown("insect_1_1_green") }]);
                d.morph = ManaCost::parse("{2}{G}");
            },
        ),
        // The land as Lumbering Falls (pre_ra); its attack trigger makes a Map.
        "Restless Anchorage" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W} or {U}.",
                "{1}{W}{U}: Until end of turn, this land becomes a 2/3 white and blue Bird creature with flying. It's still a land.",
                "Whenever this land attacks, create a Map token.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 3,
                    subtypes: &["Bird"],
                    keywords: Keywords::FLYING,
                    colors: Some([true, true, false, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{W}{U}", false, vec![], vec![animate]);
                on(d, When::Attacks, vec![], vec![make(t.grown("map"), 1)]);
            },
        ),
        "Stingerquill Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Stingerquill Charm deals 3 damage to any target.",
                "\u{2022} Target creature gains first strike and deathtouch until end of turn.",
                "\u{2022} Create a 2/2 colorless Wizard Soldier creature token named Cadet. It gains haste until end of turn.",
            ],
            |d, t| {
                let cadet = Effect::LaneLpPa(bolt_core::LpPaEffect::TokensWithHasteEot { def: t.grown("cadet"), n: 1 });
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]),
                        Ability::new(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE.with(Keywords::DEATHTOUCH) }]),
                        Ability::new(vec![], vec![cadet]),
                    ],
                );
            },
        ),
        // Prepare as Studious First-Year: Peer Review cast as a copy while prepared.
        "Semester Foreseer // Peer Review" => s(&["This creature enters prepared.", "When this creature enters, surveil 1."], |d, t| {
            peer_review(d, t);
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Fatehold Chronologist // Peer Review" => s(&["This creature enters prepared."], peer_review),
        // As Midnight Tilling's mill (S13Effect::MillMayReturnPermanent).
        "Temporal Anomaly" => s(
            &[
                "{T}: Add {C}.",
                "{3}{G}, {T}, Sacrifice this land: Mill four cards. You may put a permanent card from among them into your hand. Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let e = vec![
                    Effect::LaneS13(bolt_core::S13Effect::MillMayReturnPermanent(4)),
                    Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 },
                ];
                let n = activated(d, "{3}{G}", true, vec![], e);
                d.activated[n].sacrifice_self = true;
            },
        ),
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
    "Vitu-Ghazi Guildmage",
    "Tooth and Claw",
    "Stable Wormhole",
    "Subspace Anomaly",
    "David and Carol Marcus, Creators",
    "Iron Hills Blacksmith",
    "Crimson Caravaneer",
    "Hero of Precinct One",
    "Iraxxa, Empress of Mars",
    "Lossarnach Captain",
    "Patient Instructor",
    "Boomer Scrapper",
    "Syr Armont, the Redeemer",
    "Charisma Bobblehead",
    "Midnight Angel Armor",
    "Ardoz, Cobbler of War",
    "Oath of Eorl",
    "Sigarda, Heron's Grace",
    "Broodhatch Nantuko",
    "Restless Anchorage",
    "Stingerquill Charm",
    "Semester Foreseer // Peer Review",
    "Fatehold Chronologist // Peer Review",
    "Temporal Anomaly",
];
