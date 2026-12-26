//! Cards push 5, core lane mod1: Modern meta cards (main decks and sideboards) its pieces unlock
//! (bolt-core game/w5c_mod1.rs): exiled-instead by color, delirium attack requirements, same-name
//! searches, more search kinds, each player's basic land search, a keyword choice, Void Mirror's
//! cast trigger, damage by color, a hand look-and-bottom. Card text: assets/CMD_oracle.json and
//! assets/CMD_oracle_ext.json. Tests: tests/w5_mod1.rs (cards) and tests/w5_core_mod1.rs (pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w5c_small::W5cSmallKinds;
use bolt_core::{G13Effect, LpPaEffect, LpPbEffect};
use bolt_core::{W5cM4Act, W5cM4Cost, W5cM4Kind, W5cM4Need, W5cM4Way, W5cM4What};
use bolt_core::{W5cMod1Check, W5cMod1Effect, W5cMod1Search, W5cMod1When};

/// WUBRG bits.
const BLACK_RED: u8 = 0b01100;
const WHITE_BLUE: u8 = 0b00011;

fn lane(e: W5cMod1Effect) -> Effect {
    Effect::LaneW5cMod1(e)
}

/// "This creature gets +P/+T and has K as long as" `condition`.
fn static_if(d: &mut CardDef, condition: StaticCondition, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(condition),
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- exiled instead of a graveyard, by color ----
        "Sanctifier en-Vec" => s(
            &[
                "Protection from black and from red",
                "When this creature enters, exile all cards that are black or red from all graveyards.",
                "If a black or red permanent, spell, or card not on the battlefield would be put into a graveyard, exile it instead.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, true, true, false];
                on(d, When::Enters, vec![], vec![lane(W5cMod1Effect::ExileGraveyardCardsOfColors(BLACK_RED))]);
                d.lp_pb.w5c_mod1.exile_colors_instead = BLACK_RED;
            },
        ),
        // ---- same-name searches ----
        "Surgical Extraction" => s(
            &["Choose target card in a graveyard other than a basic land card. Search its owner's graveyard, hand, and library for any number of cards with the same name as that card and exile them. Then that player shuffles."],
            |d, _| {
                let card = Filter {
                    w5c_mod1: W5cMod1Check::NotBasicLandCard,
                    ..graveyard_cards(false, Controller::Any)
                };
                spell(d, vec![card], vec![lane(W5cMod1Effect::ExileSameNameFromGraveyardHandLibrary(0))]);
            },
        ),
        "Test of Talents" => s(
            &["Counter target instant or sorcery spell. Search its controller's graveyard, hand, and library for any number of cards with the same name as that spell and exile them. That player shuffles, then draws a card for each card exiled from their hand this way."],
            |d, _| {
                let target = Filter {
                    spell_instant_or_sorcery: true,
                    ..SPELL
                };
                spell(d, vec![target], vec![lane(W5cMod1Effect::CounterExileSameNameFromGraveyardHandLibrary(0))]);
            },
        ),
        // ---- delirium: attacks each combat if able ----
        "Dragon's Rage Channeler" => s(
            &[
                "Whenever you cast a noncreature spell, surveil 1.",
                "Delirium \u{2014} As long as there are four or more card types among cards in your graveyard, this creature gets +2/+2, has flying, and attacks each combat if able.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::Surveil { n: 1 }]);
                static_if(d, StaticCondition::LpPbDelirium, 2, 2, Keywords::FLYING);
                d.lp_pb.w5c_mod1.attacks_if_delirium = true;
            },
        ),
        // ---- each player searches for a basic land ----
        "Field of Ruin" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. Each player searches their library for a basic land card, puts it onto the battlefield, then shuffles.",
            ],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let mut effects = vec![Effect::Destroy(0)];
                effects.extend((0..4u8).map(|k| lane(W5cMod1Effect::EachPlayerSearchesBasicLand(k))));
                let n = activated(d, "{2}", true, vec![land], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- your choice of two keywords ----
        "Practiced Offense" => s(
            &[
                "Put a +1/+1 counter on each creature target player controls. Target creature gains your choice of double strike or lifelink until end of turn.",
                "Flashback {1}{W}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{1}{W}");
                let choice = W5cMod1Effect::KeywordChoice {
                    slot: 1,
                    a: Keywords::DOUBLE_STRIKE,
                    b: Keywords::LIFELINK,
                };
                spell(
                    d,
                    vec![Filter::PLAYER, CREATURE],
                    vec![lane(W5cMod1Effect::PlusCounterEachCreatureOfPlayer(0)), lane(choice)],
                );
            },
        ),
        // ---- searches ----
        "Waterlogged Teachings // Inundated Archive" => s(
            &[
                "Search your library for an instant card or a card with flash, reveal it, put it into your hand, then shuffle.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {U} or {B}.",
            ],
            |d, _| {
                let find = Effect::Search {
                    what: SearchFor::W5cMod1(W5cMod1Search::InstantOrFlash),
                    to: SearchTo::Hand,
                    n: 1,
                    kicked_n: None,
                };
                spell(d, vec![], vec![find]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Inundated Archive");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
            },
        ),
        "Brightglass Gearhulk" => s(
            &["When this creature enters, you may search your library for up to two artifact, creature, and/or enchantment cards with mana value 1 or less, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let kinds = W5cSmallKinds {
                    artifact: true,
                    creature: true,
                    enchantment: true,
                    ..W5cSmallKinds::default()
                };
                let find = Effect::Search {
                    what: SearchFor::W5cMod1(W5cMod1Search::KindsMvAtMost(kinds, 1)),
                    to: SearchTo::Hand,
                    n: 2,
                    kicked_n: None,
                };
                on(d, When::Enters, vec![], vec![find]);
            },
        ),
        // ---- Void Mirror ----
        "Void Mirror" => s(
            &["Whenever a player casts a spell, if no colored mana was spent to cast it, counter that spell."],
            |d, _| {
                let when = When::LaneW5cMod1(W5cMod1When::AnyPlayerCastsNoColoredMana);
                on(d, when, vec![], vec![lane(W5cMod1Effect::CounterExtraIfNoColoredMana)]);
            },
        ),
        // ---- damage by color ----
        "Lithomantic Barrage" => s(
            &[
                "This spell can't be countered.",
                "Lithomantic Barrage deals 1 damage to target creature or planeswalker. It deals 5 damage instead if that target is white and/or blue.",
            ],
            |d, _| {
                d.uncounterable = true;
                let hit = W5cMod1Effect::DamageMoreIfColors {
                    slot: 0,
                    base: 1,
                    more: 5,
                    colors: WHITE_BLUE,
                };
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![lane(hit)]);
            },
        ),
        // ---- look at a hand, bottom a card ----
        "Vendilion Clique" => s(
            &["When Vendilion Clique enters, look at target player's hand. You may choose a nonland card from it. If you do, that player reveals the chosen card, puts it on the bottom of their library, then draws a card."],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![lane(W5cMod1Effect::ChooseNonlandToBottomTheyDraw(0))]);
            },
        ),
        // ---- object costs (lane meta4) ----
        "Silvergill Mentor" => s(
            &[
                "As an additional cost to cast this spell, behold a Merfolk or pay {2}.",
                "When this creature enters, create a 1/1 white and blue Merfolk creature token.",
            ],
            |d, t| {
                d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost {
                    way: W5cM4Way::OrPay(ManaCost::parse("{2}").expect("a mana cost")),
                    what: W5cM4What::Behold(W5cM4Kind::Subtype("Merfolk")),
                    act: W5cM4Act::Reveal,
                    need: W5cM4Need::Count(1),
                });
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("merfolk_1_1_white_blue"), n: 1 }]);
            },
        ),
        "Salvage Titan" => s(
            &[
                "You may sacrifice three artifacts rather than pay this spell's mana cost.",
                "Exile three artifact cards from your graveyard: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost {
                    way: W5cM4Way::Alternative {
                        mana: ManaCost::default(),
                        your_turn: false,
                    },
                    what: W5cM4What::Permanent(W5cM4Kind::Artifact),
                    act: W5cM4Act::Sacrifice,
                    need: W5cM4Need::Count(3),
                });
                let n = activated(d, "", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_graveyard_card = true;
                d.lp_pb.w5c_meta6.exile_graveyard_n = 3;
                d.lp_pb.w5c_mod1.exile_graveyard_artifacts = true;
            },
        ),
        // ---- Moonshadow ----
        "Moonshadow" => s(
            &[
                "This creature enters with six -1/-1 counters on it.",
                "Whenever one or more permanent cards are put into your graveyard from anywhere while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 6;
                let when = When::LaneW5cMod1(W5cMod1When::PermanentCardsToYourGraveyardWhileMinusCounter);
                on(d, when, vec![], vec![Effect::LaneLpPa(LpPaEffect::RemoveMinusCounterSelf)]);
            },
        ),
        // ---- Way of the Paradox ----
        "Way of the Paradox" => s(
            &[
                "When Way of the Paradox enters, empower Jace 5.",
                "Whenever you activate a loyalty ability, you gain 1 life. You may play an additional land this turn.",
            ],
            |d, t| {
                let def = t.grown("jace_empower");
                let empower = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n: 5, def }));
                on(d, When::Enters, vec![], vec![empower]);
                let when = When::LaneW5cMod1(W5cMod1When::YouActivateLoyaltyAbility);
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, when, vec![], vec![gain, Effect::ExtraLandThisTurn]);
            },
        ),
        // ---- graveyard triggers ----
        "Ovalchase Daredevil" => s(
            &["Whenever an artifact you control enters, you may return this card from your graveyard to your hand."],
            |d, _| {
                d.gr_pc.graveyard_triggers = true;
                let when = When::LaneW5cMod1(W5cMod1When::GraveyardArtifactYouControlEnters);
                may(d, when, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Kozilek's Return" => s(
            &[
                "Devoid",
                "Kozilek's Return deals 2 damage to each creature.",
                "Whenever you cast an Eldrazi creature spell with mana value 7 or greater, you may exile this card from your graveyard. If you do, this card deals 5 damage to each creature.",
            ],
            |d, _| {
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
                d.gr_pc.graveyard_triggers = true;
                let when = When::LaneW5cMod1(W5cMod1When::GraveyardYouCastBigEldrazi);
                may(d, when, vec![], vec![lane(W5cMod1Effect::ExileSelfFromGraveyardThenDamageEachCreature(5))]);
            },
        ),
        // ---- processors ----
        "Wasteland Strangler" => s(
            &[
                "Devoid",
                "When this creature enters, you may put a card an opponent owns from exile into that player's graveyard. If you do, target creature gets -3/-3 until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![lane(W5cMod1Effect::ProcessThenShrink(0))]);
            },
        ),
        // ---- Irencrag Feat ----
        "Irencrag Feat" => s(
            &["Add seven {R}. You can cast only one more spell this turn."],
            |d, _| {
                let red = Effect::AddMana { color: Color::Red, n: 7 };
                spell(d, vec![], vec![red, lane(W5cMod1Effect::OnlyOneMoreSpellThisTurn)]);
            },
        ),
        // ---- Murktide Regent ----
        "Murktide Regent" => s(
            &[
                "Delve",
                "This creature enters with a +1/+1 counter on it for each instant and sorcery card exiled with it.",
                "Whenever an instant or sorcery card leaves your graveyard, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.mana_ext.delve = true;
                d.lp_pb.w5c_mod1.counters_per_delved_instant_sorcery = true;
                let when = When::LaneW5cMod1(W5cMod1When::InstantOrSorceryCardLeavesYourGraveyard);
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // ---- Elderscale Wurm ----
        "Elderscale Wurm" => s(
            &[
                "When this creature enters, if your life total is less than 7, your life total becomes 7.",
                "As long as you have 7 or more life, damage that would reduce your life total to less than 7 reduces it to 7 instead.",
            ],
            |d, _| {
                let below = Condition::W5cCondNot(Box::new(Condition::LifeAtLeast(7)));
                on_if(d, below, vec![], vec![lane(W5cMod1Effect::YourLifeBecomes(7))]);
                d.lp_pb.w5c_mod1.damage_floor = 7;
            },
        ),
        _ => None,
    }
}

pub const W5_MOD1_SCRIPTED: &[&str] = &[
    "Sanctifier en-Vec",
    "Surgical Extraction",
    "Test of Talents",
    "Dragon's Rage Channeler",
    "Field of Ruin",
    "Practiced Offense",
    "Waterlogged Teachings // Inundated Archive",
    "Brightglass Gearhulk",
    "Void Mirror",
    "Lithomantic Barrage",
    "Vendilion Clique",
    "Silvergill Mentor",
    "Salvage Titan",
    "Moonshadow",
    "Way of the Paradox",
    "Ovalchase Daredevil",
    "Kozilek's Return",
    "Wasteland Strangler",
    "Irencrag Feat",
    "Murktide Regent",
    "Elderscale Wurm",
];
