//! Lane T (Mac), round 7: Patient Zero (NL 303, Adam's poison Atraxa), the poison/infect/toxic half.
//! Conventions: docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests:
//! tests/pg_t7.rs. The core pieces (granted toxic, corrupted, "whenever you proliferate", hybrid
//! Phyrexian mana, ...) are in bolt-core's game/poison.rs; 1v1, "each opponent" is the opponent.
#![allow(unused_imports)]

use super::*;

/// "target opponent"
const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "target enchantment"
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// `who` gets `n` poison counters.
fn poison(who: Who, n: i32) -> Effect {
    Effect::PoisonCounters { who, n }
}

/// "Each opponent gets a poison counter."
fn poison_each_opponent() -> Effect {
    poison(Who::EachOpponent, 1)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ajani, Sleeper Agent" => s(
            &[
                "Compleated",
                "+1: Reveal the top card of your library. If it's a creature or planeswalker card, put it into your hand. Otherwise, you may put it on the bottom of your library.",
                "\u{2212}3: Distribute three +1/+1 counters among up to three target creatures. They gain vigilance until end of turn.",
                "\u{2212}6: You get an emblem with \"Whenever you cast a creature or planeswalker spell, target opponent gets two poison counters.\"",
            ],
            |d, _| {
                // {G/W/P}: a hybrid Phyrexian pip (lib.rs parses it; `ManaExt::phyrexian_hybrid`).
                d.mana_ext.compleated = true;
                let reveal = Effect::RevealTopCreatureOrPlaneswalkerToHandElseMayBottom;
                loyalty(d, 1, Ability::new(vec![], vec![reveal]));
                let vigilance = |slot| Effect::Grant { slot, keywords: Keywords::VIGILANCE };
                let effects = vec![Effect::DividedCounters, vigilance(0), vigilance(1), vigilance(2)];
                let mut three = up_to(vec![CREATURE; 3], effects);
                three.divide = 3;
                loyalty(d, -3, three);
                let n = d.triggers.len();
                on(d, When::Never, vec![OPPONENT], vec![poison(Who::TargetPlayer(0), 2)]);
                let when = When::YouCastCreatureOrPlaneswalker;
                let emblem = Effect::Emblem(EmblemKind::Triggered { when, trigger: n });
                loyalty(d, -6, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Blighted Agent" => s(&["Infect", "This creature can't be blocked."], |d, _| {
            d.infect = true;
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Bloated Contaminator" => s(
            &["Toxic 1", "Whenever this creature deals combat damage to a player, proliferate."],
            |d, _| {
                d.toxic = 1;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Cankerbloom" => s(
            &[
                "{1}, Sacrifice this creature: Choose one \u{2014}",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Proliferate.",
            ],
            |d, _| {
                // The mode is chosen as it's activated (CR 700.2): one ability per mode, each with
                // the whole cost, so picking an ability is picking its mode.
                for (targets, effect) in [
                    (vec![ARTIFACT], Effect::Destroy(0)),
                    (vec![ENCHANTMENT], Effect::Destroy(0)),
                    (vec![], Effect::Proliferate),
                ] {
                    let n = activated(d, "{1}", false, targets, vec![effect]);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        "Contaminant Grafter" => s(
            &[
                "Trample, toxic 1",
                "Whenever one or more creatures you control deal combat damage to one or more players, proliferate.",
                "Corrupted \u{2014} At the beginning of your end step, if an opponent has three or more poison counters, draw a card, then you may put a land card from your hand onto the battlefield.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.toxic = 1;
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::Proliferate]);
                let end = When::EndStep { your_turn_only: true };
                let effects = vec![draw(1), Effect::MayPutLandFromHand];
                conditional(d, end, Condition::OpponentPoisonAtLeast(3), vec![], effects);
            },
        ),
        "Ezuri, Stalker of Spheres" => s(
            &[
                "When Ezuri enters, you may pay {3}. If you do, proliferate twice.",
                "Whenever you proliferate, draw a card.",
            ],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{3}").expect("cost"));
                on(d, When::Enters, vec![], vec![pay, Effect::Proliferate, Effect::Proliferate]);
                on(d, When::YouProliferate, vec![], vec![draw(1)]);
            },
        ),
        "Ichor Rats" => s(
            &["Infect", "When this creature enters, each player gets a poison counter."],
            |d, _| {
                d.infect = true;
                on(d, When::Enters, vec![], vec![poison(Who::You, 1), poison_each_opponent()]);
            },
        ),
        "Infectious Bite" => s(
            &["Target creature you control deals damage equal to its power to target creature you don't control. Each opponent gets a poison counter."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }, poison_each_opponent()]);
            },
        ),
        "Infectious Inquiry" => s(
            &["You draw two cards and you lose 2 life. Each opponent gets a poison counter."],
            |d, _| {
                let effects = vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }, poison_each_opponent()];
                spell(d, vec![], effects);
            },
        ),
        "Metastatic Evangel" => s(
            &["Whenever another nontoken creature you control enters, proliferate."],
            |d, _| on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![Effect::Proliferate]),
        ),
        "Norn's Decree" => s(
            &[
                "Whenever one or more creatures an opponent controls deal combat damage to you, that opponent gets a poison counter.",
                "Whenever a player attacks, if one or more players being attacked are poisoned, the attacking player draws a card.",
            ],
            |d, _| {
                // 1v1: "that opponent" is the opponent.
                on(d, When::OpponentCreaturesDealCombatDamageToYou, vec![], vec![poison_each_opponent()]);
                let draw = Effect::Draw { who: Who::ActivePlayer, n: 1 };
                conditional(d, When::PlayerAttacks, Condition::AttackedPlayerPoisoned, vec![], vec![draw]);
            },
        ),
        "Phyresis Outbreak" => s(
            &["Each opponent gets a poison counter. Then each creature your opponents control gets -1/-1 until end of turn for each poison counter its controller has."],
            |d, _| spell(d, vec![], vec![poison_each_opponent(), Effect::OpponentCreaturesMinusPerPoison]),
        ),
        "Phyrexian Swarmlord" => s(
            &[
                "Infect",
                "At the beginning of your upkeep, create a 1/1 green Phyrexian Insect creature token with infect for each poison counter your opponents have.",
            ],
            |d, t| {
                d.infect = true;
                let insects = Effect::CreateTokensPerOpponentPoison { def: t.phyrexian_insect_infect };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![insects]);
            },
        ),
        "Plague Stinger" => s(&["Infect"], |d, _| d.infect = true),
        "Prologue to Phyresis" => s(&["Each opponent gets a poison counter.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![poison_each_opponent(), draw(1)])
        }),
        "Skithiryx, the Blight Dragon" => s(
            &["Infect", "{B}: Skithiryx gains haste until end of turn.", "{B}{B}: Regenerate Skithiryx."],
            |d, _| {
                d.infect = true;
                activated(d, "{B}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HASTE }]);
                activated(d, "{B}{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Skrelv's Hive" => s(
            &[
                "At the beginning of your upkeep, you lose 1 life and create a 1/1 colorless Phyrexian Mite artifact creature token with toxic 1 and \"This token can't block.\"",
                "Corrupted \u{2014} As long as an opponent has three or more poison counters, creatures you control with toxic have lifelink.",
            ],
            |d, t| {
                let mite = Effect::CreateToken { who: Who::You, def: t.phyrexian_mite, n: 1 };
                let effects = vec![Effect::LoseLife { who: Who::You, n: 1 }, mite];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
                static_on(d, Scope::YourCreaturesWithToxic, false, Keywords::LIFELINK);
                let st = d.statics.last_mut().expect("just added");
                st.condition = Some(StaticCondition::OpponentPoisonAtLeast(3));
            },
        ),
        "Skrelv, Defector Mite" => s(
            &[
                "Toxic 1",
                "Skrelv can't block.",
                "{W/P}, {T}: Choose a color. Another target creature you control gains toxic 1 and hexproof from that color until end of turn. It can't be blocked by creatures of that color this turn.",
            ],
            |d, _| {
                d.toxic = 1;
                d.cant_block = true;
                let another = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::GrantToxicEot { slot: 0, n: 1 },
                    Effect::HexproofAndUnblockableByChosenColorEot(0),
                ];
                let n = activated(d, "{W}", true, vec![another], effects);
                d.activated[n].phyrexian = [1, 0, 0, 0, 0];
            },
        ),
        "Venerated Rotpriest" => s(
            &[
                "Toxic 1",
                "Whenever a creature you control becomes the target of a spell, target opponent gets a poison counter.",
            ],
            |d, _| {
                d.toxic = 1;
                on(d, When::YourCreatureBecomesTargetOfSpell, vec![OPPONENT], vec![poison(Who::TargetPlayer(0), 1)]);
            },
        ),
        "Viral Drake" => s(&["Infect", "{3}{U}: Proliferate."], |d, _| {
            d.infect = true;
            activated(d, "{3}{U}", false, vec![], vec![Effect::Proliferate]);
        }),
        "Viridian Corrupter" => s(
            &["Infect", "When this creature enters, destroy target artifact."],
            |d, _| {
                d.infect = true;
                on(d, When::Enters, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            },
        ),
        "Voidwing Hybrid" => s(
            &["Toxic 1", "When you proliferate, return this card from your graveyard to your hand."],
            |d, _| {
                d.toxic = 1;
                on(d, When::YouProliferateFromGraveyard, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Vraska's Fall" => s(
            &["Each opponent sacrifices a creature or planeswalker of their choice and gets a poison counter."],
            |d, _| {
                let effects = vec![poison_each_opponent(), Effect::EachOpponentSacrificesCreatureOrPlaneswalker];
                spell(d, vec![], effects);
            },
        ),
        _ => None,
    }
}

pub const PG_T7_SCRIPTED: &[&str] = &[
    "Ajani, Sleeper Agent",
    "Blighted Agent",
    "Bloated Contaminator",
    "Cankerbloom",
    "Contaminant Grafter",
    "Ezuri, Stalker of Spheres",
    "Ichor Rats",
    "Infectious Bite",
    "Infectious Inquiry",
    "Metastatic Evangel",
    "Norn's Decree",
    "Phyresis Outbreak",
    "Phyrexian Swarmlord",
    "Plague Stinger",
    "Prologue to Phyresis",
    "Skithiryx, the Blight Dragon",
    "Skrelv's Hive",
    "Skrelv, Defector Mite",
    "Venerated Rotpriest",
    "Viral Drake",
    "Viridian Corrupter",
    "Voidwing Hybrid",
    "Vraska's Fall",
];
