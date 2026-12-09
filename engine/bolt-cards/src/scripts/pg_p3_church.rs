//! Lane PB: the missing cards of Spr3adsh33t's Take me to Church (NL 79, Go-Shintai of Life's
//! Origin): Gates and Shrines. Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_church.rs.
//! The Guildgates and other Gates are lane PD's (pg_p3_lands.rs). "X, where X is the number of
//! Shrines/Gates you control" is `LpPbEffect::PerSubtypeYouControl`, counted on resolution.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::ManaCount;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

/// X = the Shrines you control.
fn shrines(e: &'static Effect) -> Effect {
    lane(LpPbEffect::PerSubtypeYouControl {
        sub: "Shrine",
        mult: 1,
        e,
    })
}

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "a Gate you control" (lands only: every Gate is a land).
const YOUR_GATE: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    subtype: Some("Gate"),
    controller: Controller::You,
    ..Filter::ANY
};

const SHRINE: Filter = Filter {
    players: false,
    creatures: true,
    planeswalkers: false,
    enchantments: true,
    subtype: Some("Shrine"),
    ..Filter::ANY
};

const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

const C: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};

/// "At the beginning of your end step, you may pay {1}. When you do, ..." (CR 603.12): trigger 1
/// is the reflexive one, with `targets`.
fn go_shintai(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    let one = ManaCost::parse("{1}").expect("a mana cost");
    on(
        d,
        When::EndStep { your_turn_only: true },
        vec![],
        vec![Effect::MayPay(one), Effect::Reflexive(1)],
    );
    on(d, When::Never, targets, effects); // trigger 1: "when you do"
}

/// "This creature gets +P/+T for each Gate you control" / equipped or your creatures (scope).
fn per_gate(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    s.power = power;
    s.toughness = toughness;
    s.scale = Some(Scale::PerYouControlSubtype("Gate"));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Gates ----
        "Baldur's Gate" => s(
            &["{T}: Add {C}.", "{2}, {T}: Add X mana of any one color, where X is the number of other Gates you control."],
            |d, _| {
                d.mana = Some(C);
                // One ability per color: "any one color" (CR 106.1b), X counted as it resolves.
                for color in Color::ALL {
                    let count = ManaCount::LpPbOtherYouControlSubtype("Gate");
                    activated(d, "{2}", true, vec![], vec![Effect::AddManaPerCount { color, count }]);
                }
            },
        ),
        "Gond Gate" => s(
            &["Gates you control enter untapped.", "{T}: Add {C}.", "{T}: Add one mana of any color that a Gate you control could produce."],
            |d, _| {
                d.mana = Some(C);
                d.lp_pb.mana_gate_types = Some(false);
                d.lp_pb.gates_enter_untapped = true;
            },
        ),
        "Plaza of Harmony" => s(
            &[
                "When this land enters, if you control two or more Gates, you gain 3 life.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any type that a Gate you control could produce.",
            ],
            |d, _| {
                let gates = Condition::ControlSubtypeAtLeast("Gate", 2);
                conditional(d, When::Enters, gates, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.mana = Some(C);
                d.lp_pb.mana_gate_types = Some(true);
            },
        ),
        "Heap Gate" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{1}, {T}, Tap an untapped Gate you control: Create a Treasure token.",
            ],
            |d, t| {
                d.mana = Some(C);
                // A paid mana ability making one mana, as The Mycosynth Gardens'.
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let n = activated(d, "{1}", true, vec![], vec![treasure]);
                d.activated[n].tap_named_permanent = Some(YOUR_GATE);
            },
        ),
        "Crackling Perimeter" => s(&["Tap an untapped Gate you control: This enchantment deals 1 damage to each opponent."], |d, _| {
            let ping = Effect::Damage { amount: 1, kicked: None, to: Recipient::EachOpponent };
            let n = activated(d, "", false, vec![], vec![ping]);
            d.activated[n].tap_named_permanent = Some(YOUR_GATE);
        }),
        "District Guide" => s(
            &["When this creature enters, you may search your library for a basic land card or Gate card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLandOrGate, SearchTo::Hand)]),
        ),
        "Gatecreeper Vine" => s(
            &["When this creature enters, you may search your library for a basic land card or a Gate card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLandOrGate, SearchTo::Hand)]),
        ),
        "Gatebreaker Ram" => s(
            &["This creature gets +1/+1 for each Gate you control.", "As long as you control two or more Gates, this creature has vigilance and trample."],
            |d, _| {
                per_gate(d, Scope::This, 1, 1, Keywords::NONE);
                static_on(d, Scope::This, false, Keywords::VIGILANCE.with(Keywords::TRAMPLE));
                d.statics.last_mut().expect("just added").condition =
                    Some(StaticCondition::LpPbControlSubtypeAtLeast("Gate", 2));
            },
        ),
        "Gates Ablaze" => s(&["Gates Ablaze deals X damage to each creature, where X is the number of Gates you control."], |d, _| {
            const EACH: &Effect = &Effect::DamageX { to: Recipient::EachCreature { without_flying: false } };
            spell(d, vec![], vec![lane(LpPbEffect::PerSubtypeYouControl { sub: "Gate", mult: 1, e: EACH })]);
        }),
        "Gateway Shade" => s(
            &["{B}: This creature gets +1/+1 until end of turn.", "Tap an untapped Gate you control: This creature gets +2/+2 until end of turn."],
            |d, _| {
                activated(d, "{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                d.activated[n].tap_named_permanent = Some(YOUR_GATE);
            },
        ),
        "Glaive of the Guildpact" => s(
            &["Equipped creature gets +1/+0 for each Gate you control and has vigilance and menace.", "Equip {3}"],
            |d, _| {
                per_gate(d, Scope::Attached, 1, 0, Keywords::VIGILANCE.with(Keywords::MENACE));
                equip(d, "{3}");
            },
        ),
        "Greenside Watcher" => s(&["{T}: Untap target Gate."], |d, _| {
            let gate = Filter { controller: Controller::Any, ..YOUR_GATE };
            activated(d, "", true, vec![gate], vec![Effect::UntapTarget(0)]);
        }),
        "Hold the Gates" => s(&["Creatures you control get +0/+1 for each Gate you control and have vigilance."], |d, _| {
            per_gate(d, Scope::YourCreatures, 0, 1, Keywords::NONE);
            static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
        }),
        // ---- Shrines ----
        "Go-Shintai of Life's Origin" => s(
            &[
                "{W}{U}{B}{R}{G}, {T}: Return target enchantment card from your graveyard to the battlefield.",
                "Whenever Go-Shintai of Life's Origin or another nontoken Shrine you control enters, create a 1/1 colorless Shrine enchantment creature token.",
            ],
            |d, t| {
                let card = Filter { lppb_enchantment_cards: true, ..graveyard_cards(false, Controller::You) };
                activated(d, "{W}{U}{B}{R}{G}", true, vec![card], vec![Effect::Reanimate(0)]);
                let shrine = Effect::CreateToken { who: Who::You, def: t.shrine_enchantment, n: 1 };
                on(d, When::Enters, vec![], vec![shrine]);
                // Any nontoken Shrine permanent, creature or not (Hondens, Sanctums).
                let another = When::AnotherNontokenPermanentYouControlEntersWithSubtype("Shrine");
                on(d, another, vec![], vec![shrine]);
            },
        ),
        "Go-Shintai of Ancient Wars" => s(
            &["At the beginning of your end step, you may pay {1}. When you do, Go-Shintai of Ancient Wars deals X damage to target player or planeswalker, where X is the number of Shrines you control."],
            |d, _| go_shintai(d, vec![PLAYER_OR_PLANESWALKER], vec![shrines(&Effect::DamageX { to: Recipient::Target(0) })]),
        ),
        "Go-Shintai of Boundless Vigor" => s(
            &["At the beginning of your end step, you may pay {1}. When you do, put a +1/+1 counter on target Shrine for each Shrine you control."],
            |d, _| go_shintai(d, vec![SHRINE], vec![shrines(&Effect::Counters { slot: 0, n: 0 })]),
        ),
        "Go-Shintai of Hidden Cruelty" => s(
            &["At the beginning of your end step, you may pay {1}. When you do, destroy target creature with toughness X or less, where X is the number of Shrines you control."],
            |d, _| {
                // The toughness limit is checked as it resolves (an over-tough target is untouched).
                const DESTROY: &Effect = &Effect::LaneLpPb(LpPbEffect::DestroySlotToughnessAtMostX(0));
                go_shintai(d, vec![CREATURE], vec![shrines(DESTROY)]);
            },
        ),
        "Go-Shintai of Lost Wisdom" => s(
            &["At the beginning of your end step, you may pay {1}. When you do, target player mills X cards, where X is the number of Shrines you control."],
            |d, _| go_shintai(d, vec![Filter::PLAYER], vec![shrines(&Effect::Mill { who: Who::TargetPlayer(0), n: 0 })]),
        ),
        "Go-Shintai of Shared Purpose" => s(
            &["At the beginning of your end step, you may pay {1}. If you do, create a 1/1 colorless Spirit creature token for each Shrine you control."],
            |d, t| {
                let one = ManaCost::parse("{1}").expect("a mana cost");
                let spirits = lane(LpPbEffect::CreateTokensPerSubtype { def: t.spirit_colorless, sub: "Shrine" });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::MayPay(one), spirits]);
            },
        ),
        "Honden of Cleansing Fire" => s(&["At the beginning of your upkeep, you gain 2 life for each Shrine you control."], |d, _| {
            let gain = lane(LpPbEffect::PerSubtypeYouControl { sub: "Shrine", mult: 2, e: &Effect::GainLife { who: Who::You, n: 0 } });
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![gain]);
        }),
        "Honden of Infinite Rage" => s(
            &["At the beginning of your upkeep, Honden of Infinite Rage deals damage to any target equal to the number of Shrines you control."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![Filter::ANY], vec![shrines(&Effect::DamageX { to: Recipient::Target(0) })]),
        ),
        "Honden of Life's Web" => s(
            &["At the beginning of your upkeep, create a 1/1 colorless Spirit creature token for each Shrine you control."],
            |d, t| {
                let spirits = lane(LpPbEffect::CreateTokensPerSubtype { def: t.spirit_colorless, sub: "Shrine" });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![spirits]);
            },
        ),
        "Honden of Night's Reach" => s(
            &["At the beginning of your upkeep, target opponent discards a card for each Shrine you control."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![OPPONENT], vec![shrines(&Effect::Discard { who: Who::TargetPlayer(0), n: 0 })]),
        ),
        "Honden of Seeing Winds" => s(&["At the beginning of your upkeep, draw a card for each Shrine you control."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![shrines(&Effect::Draw { who: Who::You, n: 0 })]);
        }),
        "Sanctum of Calm Waters" => s(
            &["At the beginning of your first main phase, you may draw X cards, where X is the number of Shrines you control. If you do, discard a card."],
            |d, _| {
                let effects = vec![shrines(&Effect::Draw { who: Who::You, n: 0 }), Effect::Discard { who: Who::You, n: 1 }];
                may(d, When::FirstMainPhaseYourTurn, vec![], effects);
            },
        ),
        "Sanctum of Fruitful Harvest" => s(
            &["At the beginning of your first main phase, add X mana of any one color, where X is the number of Shrines you control."],
            |d, _| on(d, When::FirstMainPhaseYourTurn, vec![], vec![shrines(&Effect::AddManaOneColor(0))]),
        ),
        "Sanctum of Stone Fangs" => s(
            &["At the beginning of your first main phase, each opponent loses X life and you gain X life, where X is the number of Shrines you control."],
            |d, _| {
                const DRAIN: &Effect = &Effect::LaneLpPb(LpPbEffect::EachOpponentLosesXYouGainX);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![shrines(DRAIN)]);
            },
        ),
        "Sanctum of Tranquil Light" => s(
            &["{5}{W}: Tap target creature. This ability costs {1} less to activate for each Shrine you control."],
            |d, _| {
                let n = activated(d, "{5}{W}", false, vec![CREATURE], vec![Effect::Tap(0)]);
                d.activated[n].lppb_less_per_subtype = Some("Shrine");
            },
        ),
        // ---- the rest ----
        "Herald of the Pantheon" => s(
            &["Enchantment spells you cast cost {1} less to cast.", "Whenever you cast an enchantment spell, you gain 1 life."],
            |d, _| {
                d.mana_ext.enchantment_spell_discount = 1;
                on(d, When::YouCastEnchantment, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Resurgent Belief" => s(
            &["Suspend 2—{1}{W}", "Return all enchantment cards from your graveyard to the battlefield."],
            |d, _| {
                d.zones.no_mana_cost = true;
                spell(d, vec![], vec![lane(LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard)]);
                // Suspend: from your hand any time you could cast it (a sorcery), exiled as the cost.
                let n = activated(d, "{1}{W}", false, vec![], vec![Effect::SuspendSource(2)]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- parks unparked (2026-12-08, game/lp_pb.rs) ----
        "Sanctum of Shattered Heights" => s(
            &["{1}, Discard a land card or Shrine card: Sanctum of Shattered Heights deals X damage to target creature or planeswalker, where X is the number of Shrines you control."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![CREATURE_OR_PLANESWALKER], vec![shrines(&Effect::DamageX { to: Recipient::Target(0) })]);
                d.activated[n].lppb_discard_land_or_subtype = Some("Shrine");
            },
        ),
        "Sanctum of All" => s(
            &[
                "At the beginning of your upkeep, you may search your library and/or graveyard for a Shrine card and put it onto the battlefield. If you search your library this way, shuffle.",
                "If a triggered ability of another Shrine you control triggers while you control six or more Shrines, that ability triggers an additional time.",
            ],
            |d, _| {
                let find = lane(LpPbEffect::SubtypeFromLibraryOrGraveyard(&["Shrine"]));
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![find]);
                d.doubles_triggers_of = Some(bolt_core::TriggerDoubler::LpPbOtherSubtypeWhileAtLeast("Shrine", 6));
            },
        ),
        "Guild Summit" => s(
            &[
                "When this enchantment enters, you may tap any number of untapped Gates you control. Draw a card for each Gate tapped this way.",
                "Whenever a Gate you control enters, draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(LpPbEffect::TapAnyNumberOfSubtypeDraw("Gate"))]);
                // A Gate token is the only Gate this misses (none exist in the pool).
                on(d, When::AnotherNontokenPermanentYouControlEntersWithSubtype("Gate"), vec![], vec![draw(1)]);
            },
        ),
        "Maze's End" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{3}, {T}, Return this land to its owner's hand: Search your library for a Gate card, put it onto the battlefield, then shuffle. If you control ten or more Gates with different names, you win the game.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(C);
                let gate = Effect::Search { what: SearchFor::Subtype("Gate"), to: SearchTo::Battlefield { tapped: false }, n: 1, kicked_n: None };
                let win = lane(LpPbEffect::WinIfSubtypeDifferentNames("Gate", 10));
                let n = activated(d, "{3}", true, vec![], vec![gate, win]);
                d.activated[n].lppb_return_self = true;
            },
        ),
        "Dance of the Manse" => s(
            &["Return up to X target artifact and/or non-Aura enchantment cards each with mana value X or less from your graveyard to the battlefield. If X is 6 or more, those permanents are 4/4 creatures in addition to their other types."],
            |d, _| {
                // "Up to X" (as Pest Infestation): twelve slots, no more than X of them filled.
                const UP_TO: usize = 12;
                let what = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    graveyard: Some(false),
                    controller: Controller::You,
                    mana_value_at_most_x: true,
                    up_to_x: true,
                    lppb_artifact_or_nonaura_enchantment_cards: true,
                    ..Filter::ANY
                };
                let mut a = Ability::new(vec![what; UP_TO], vec![lane(LpPbEffect::ReturnTargetsAnimatedIfX { min_x: 6 })]);
                a.min_targets = Some(0);
                d.spell = Some(a);
            },
        ),
        "Nine-Fingers Keene" => s(
            &[
                "Ward—Pay 9 life.",
                "Whenever Nine-Fingers Keene deals combat damage to a player, look at the top nine cards of your library. You may put a Gate card from among them onto the battlefield. Then if you control nine or more Gates, put the rest into your hand. Otherwise, put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.ward_life = Some(9);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(LpPbEffect::KeeneLook)]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_CHURCH_SCRIPTED: &[&str] = &[
    "Sanctum of Shattered Heights",
    "Sanctum of All",
    "Guild Summit",
    "Maze's End",
    "Nine-Fingers Keene",
    "Dance of the Manse",
    "Baldur's Gate",
    "Gond Gate",
    "Plaza of Harmony",
    "Heap Gate",
    "Crackling Perimeter",
    "District Guide",
    "Gatecreeper Vine",
    "Gatebreaker Ram",
    "Gates Ablaze",
    "Gateway Shade",
    "Glaive of the Guildpact",
    "Greenside Watcher",
    "Hold the Gates",
    "Go-Shintai of Life's Origin",
    "Go-Shintai of Ancient Wars",
    "Go-Shintai of Boundless Vigor",
    "Go-Shintai of Hidden Cruelty",
    "Go-Shintai of Lost Wisdom",
    "Go-Shintai of Shared Purpose",
    "Honden of Cleansing Fire",
    "Honden of Infinite Rage",
    "Honden of Life's Web",
    "Honden of Night's Reach",
    "Honden of Seeing Winds",
    "Sanctum of Calm Waters",
    "Sanctum of Fruitful Harvest",
    "Sanctum of Stone Fangs",
    "Sanctum of Tranquil Light",
    "Herald of the Pantheon",
    "Resurgent Belief",
];
