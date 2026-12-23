//! Playgroup decks, Mac lane U: The Ur-Dragon (NL 100), Adam's Dragons. Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_u.rs. Engine pieces:
//! bolt-core/src/game/lp_u.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpUEffect;

/// A static that also sets power, toughness and a condition (as lane J's lieutenants).
fn anthem(
    d: &mut CardDef,
    scope: Scope,
    power: i32,
    toughness: i32,
    keywords: Keywords,
    condition: Option<StaticCondition>,
) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
    st.condition = condition;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bladewing the Risen" => s(
            &[
                "When Bladewing enters, you may return target Dragon permanent card from your graveyard to the battlefield.",
                "{B}{R}: Dragon creatures get +1/+1 until end of turn.",
            ],
            |d, _| {
                let dragon = Filter {
                    permanent_cards: true,
                    subtype: Some("Dragon"),
                    ..graveyard_cards(false, Controller::You)
                };
                may(d, When::Enters, vec![dragon], vec![Effect::Reanimate(0)]);
                let pump = LpUEffect::PumpAllSubtypeEot { sub: "Dragon", power: 1, toughness: 1 };
                activated(d, "{B}{R}", false, vec![], vec![Effect::LaneLpU(pump)]);
            },
        ),
        "Dragon's Hoard" => s(
            &[
                "Whenever a Dragon you control enters, put a gold counter on this artifact.",
                "{T}, Remove a gold counter from this artifact: Draw a card.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                // Gold counters are the artifact's own kind (`kind_counters`).
                on(d, When::SubtypeYouControlEnters("Dragon"), vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 1;
                d.mana = Some(ManaSource { colorless: false, colors: [true; 5] });
            },
        ),
        "Dragonlord Dromoka" => s(
            &["This spell can't be countered.", "Your opponents can't cast spells during your turn."],
            |d, _| {
                d.uncounterable = true;
                d.opponents_cant_cast_your_turn = true;
            },
        ),
        "Dragonspeaker Shaman" => s(&["Dragon spells you cast cost {2} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Dragon", 2));
        }),
        "Dromoka, the Eternal" => s(&["Whenever a Dragon you control attacks, bolster 2."], |d, _| {
            on(d, When::SubtypeYouControlAttacks("Dragon"), vec![], vec![Effect::LaneLpU(LpUEffect::Bolster(2))]);
        }),
        "Elemental Bond" => s(
            &["Whenever a creature you control with power 3 or greater enters, draw a card."],
            |d, _| on(d, When::YourCreatureEntersWithPowerAtLeast(3), vec![], vec![draw(1)]),
        ),
        "Fervor" => s(&["Creatures you control have haste."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
        }),
        "Hellkite Charger" => s(
            &["Whenever this creature attacks, you may pay {5}{R}{R}. If you do, untap all attacking creatures and after this phase, there is an additional combat phase."],
            |d, _| {
                let effects = vec![
                    Effect::MayPay(ManaCost::parse("{5}{R}{R}").expect("cost")),
                    Effect::UntapAttackersAndGrant(Keywords::NONE),
                    Effect::AdditionalCombatAfterThisPhase,
                ];
                on(d, When::Attacks, vec![], effects);
            },
        ),
        "Ryusei, the Falling Star" => s(&["When Ryusei dies, it deals 5 damage to each creature without flying."], |d, _| {
            on(d, When::Dies, vec![], vec![damage(5, Recipient::EachCreature { without_flying: true })]);
        }),
        "Silumgar, the Drifting Death" => s(
            &["Whenever a Dragon you control attacks, creatures defending player controls get -1/-1 until end of turn."],
            |d, _| {
                // Two players: the defending player is the one opponent.
                let shrink = Effect::PumpAll { who: Who::OpponentThatPlayer, power: -1, toughness: -1 };
                on(d, When::SubtypeYouControlAttacks("Dragon"), vec![], vec![shrink]);
            },
        ),
        "Temur Ascendancy" => s(
            &[
                "Creatures you control have haste.",
                "Whenever a creature you control with power 4 or greater enters, you may draw a card.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                may(d, When::YourCreatureEntersWithPowerAtLeast(4), vec![], vec![draw(1)]);
            },
        ),
        "Tyrant's Familiar" => s(
            &["Lieutenant \u{2014} As long as you control your commander, this creature gets +2/+2 and has \"Whenever this creature attacks, it deals 7 damage to target creature defending player controls.\""],
            |d, _| {
                anthem(d, Scope::This, 2, 2, Keywords::NONE, Some(StaticCondition::LpJControlCommander));
                // The granted trigger exists only while you control your commander: checked as it
                // triggers and as it resolves. Two players: the defending player is the opponent.
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE }; // the defending player's (game/mp_pd.rs)
                conditional(d, When::Attacks, Condition::ControlCommander, vec![theirs], vec![damage(7, Recipient::Target(0))]);
            },
        ),
        "Carnelian Orb of Dragonkind" => s(
            &["{T}: Add {R}. If that mana is spent on a Dragon creature spell, it gains haste until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.lp_u.dragon_spell_haste = true;
            },
        ),
        "Finale of Eternity" => s(
            &["Destroy up to three target creatures with toughness X or less. If X is 10 or more, return all creature cards from your graveyard to the battlefield."],
            |d, _| {
                d.mana_ext.w4c_bugs18.leaves_at_once = true;
                let small = Filter { lpu_toughness_at_most_x: true, ..CREATURE };
                let effects = vec![
                    Effect::Destroy(0),
                    Effect::Destroy(1),
                    Effect::Destroy(2),
                    Effect::LaneLpU(LpUEffect::ReanimateAllIfXAtLeast(10)),
                ];
                d.spell = Some(up_to(vec![small; 3], effects));
            },
        ),
        "Herald's Horn" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Creature spells you cast of the chosen type cost {1} less to cast.",
                "At the beginning of your upkeep, look at the top card of your library. If it's a creature card of the chosen type, you may reveal it and put it into your hand.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.mana_ext.chosen_type_creature_discount = 1;
                let look = vec![
                    Effect::LaneLpU(LpUEffect::StopUnlessTopIsCreatureOfChosenType),
                    Effect::MayContinue,
                    Effect::LaneLpU(LpUEffect::TopCardToHand),
                ];
                on(d, When::Upkeep { your_turn_only: true }, vec![], look);
            },
        ),
        "Kindred Discovery" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Whenever a creature you control of the chosen type enters or attacks, draw a card.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                on(d, When::LpUYourCreatureOfChosenTypeEntersOrAttacks, vec![], vec![draw(1)]);
            },
        ),
        "Mirror of the Forebears" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "{1}: Until end of turn, this artifact becomes a copy of target creature you control of the chosen type, except it's an artifact in addition to its other types.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                let target = Filter { of_source_chosen_type: true, ..YOUR_CREATURE };
                let copy = Effect::LaneLpU(LpUEffect::BecomeCopyOfSlotUntilEotArtifact(0));
                activated(d, "{1}", false, vec![target], vec![copy]);
            },
        ),
        "Morophon, the Boundless" => s(
            &[
                "Changeling",
                "As Morophon enters, choose a creature type.",
                "Spells of the chosen type you cast cost {W}{U}{B}{R}{G} less to cast. This effect reduces only the amount of colored mana you pay.",
                "Other creatures you control of the chosen type get +1/+1.",
            ],
            |d, _| {
                d.changeling = true;
                d.choose_creature_type = true;
                d.lp_u.chosen_type_wubrg_discount = true;
                anthem(d, Scope::LpUOtherYourCreaturesOfChosenType, 1, 1, Keywords::NONE, None);
            },
        ),
        "O-Kagachi, Vengeful Kami" => s(
            &["Whenever O-Kagachi deals combat damage to a player, if that player attacked you during their last turn, exile target nonland permanent that player controls."],
            |d, _| {
                // Two players: "that player" is the opponent. The trigger fires only when the "if"
                // holds, and that can't change before it resolves (their last turn is over).
                let when = When::LpUDealsCombatDamageToPlayerWhoAttackedYouLastTurn;
                let theirs = Filter { mp_that_player: true, ..OPP_NONLAND }; // that player's (game/mp_pd.rs)
                on(d, when, vec![theirs], vec![Effect::Exile(0)]);
            },
        ),
        "Ramos, Dragon Engine" => s(
            &[
                "Whenever you cast a spell, put a +1/+1 counter on Ramos for each of that spell's colors.",
                "Remove five +1/+1 counters from Ramos: Add {W}{W}{U}{U}{B}{B}{R}{R}{G}{G}. Activate only once each turn.",
            ],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::LaneLpU(LpUEffect::CountersSelfPerExtraColors)]);
                let mana = [Color::White, Color::Blue, Color::Black, Color::Red, Color::Green]
                    .into_iter()
                    .map(|color| Effect::AddMana { color, n: 2 })
                    .collect();
                let n = activated(d, "", false, vec![], mana);
                d.activated[n].remove_plus_counters = 5;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Scalelord Reckoner" => s(
            &["Whenever a Dragon you control becomes the target of a spell or ability an opponent controls, destroy target nonland permanent that player controls."],
            |d, _| {
                // Two players: "that player" is the opponent.
                let when = When::LpUSubtypeYouControlTargetedByOpponent("Dragon");
                let theirs = Filter { mp_that_player: true, ..OPP_NONLAND }; // that player's (game/mp_pd.rs)
                on(d, when, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        "Scion of the Ur-Dragon" => s(
            &["{2}: Search your library for a Dragon permanent card and put it into your graveyard. If you do, Scion of the Ur-Dragon becomes a copy of that card until end of turn. Then shuffle."],
            |d, _| {
                activated(d, "{2}", false, vec![], vec![Effect::LaneLpU(LpUEffect::ScionSearch)]);
            },
        ),
        "The Ur-Dragon" => s(
            &[
                "Eminence \u{2014} As long as The Ur-Dragon is in the command zone or on the battlefield, other Dragon spells you cast cost {1} less to cast.",
                "Whenever one or more Dragons you control attack, draw that many cards, then you may put a permanent card from your hand onto the battlefield.",
            ],
            |d, _| {
                d.lp_u.eminence_subtype_discount = Some(("Dragon", 1));
                let effects = vec![Effect::DrawAmount, Effect::PermanentsFromHandUpTo(1)];
                on(d, When::LpUYourSubtypeAttackCount("Dragon"), vec![], effects);
            },
        ),
        "Tiamat" => s(
            &["When Tiamat enters, if you cast it, search your library for up to five Dragon cards not named Tiamat that each have different names, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                // A singleton deck: no other Tiamat, and its Dragon cards all have different names.
                let what = SearchFor::Subtype("Dragon");
                on_if(d, Condition::CastIt, vec![], vec![Effect::Search { what, to: SearchTo::Hand, n: 5, kicked_n: None }]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_U_SCRIPTED: &[&str] = &[
    "Bladewing the Risen",
    "Carnelian Orb of Dragonkind",
    "Finale of Eternity",
    "Herald's Horn",
    "Kindred Discovery",
    "Mirror of the Forebears",
    "Morophon, the Boundless",
    "O-Kagachi, Vengeful Kami",
    "Ramos, Dragon Engine",
    "Scalelord Reckoner",
    "Scion of the Ur-Dragon",
    "The Ur-Dragon",
    "Tiamat",
    "Dragon's Hoard",
    "Dragonlord Dromoka",
    "Dragonspeaker Shaman",
    "Dromoka, the Eternal",
    "Elemental Bond",
    "Fervor",
    "Hellkite Charger",
    "Ryusei, the Falling Star",
    "Silumgar, the Drifting Death",
    "Temur Ascendancy",
    "Tyrant's Familiar",
];
