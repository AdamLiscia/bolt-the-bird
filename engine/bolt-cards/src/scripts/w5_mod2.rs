//! Cards push 5, lane mod2: the Modern meta cards core lane mod2's pieces unlock (bolt-core
//! game/w5c_mod2.rs): library-search locks and records, nonbasic lands becoming Islands, domain and
//! "could produce {C}" counts, a lord over several creature types, and the lane's effects. Some
//! cards here only needed pieces earlier push 5 lanes built. Card text: assets/CMD_oracle.json and
//! assets/CMD_oracle_ext.json. Tests: tests/w5_mod2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAStat, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCount};
use bolt_core::W3cHKinds;
use bolt_core::{W5cMod2Count, W5cMod2Effect, W5cMod2Opening, W5cSmallCond};

fn lane(e: W5cMod2Effect) -> Effect {
    Effect::LaneW5cMod2(e)
}

/// "target opponent"
const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// Domain: the basic land types among lands you control.
const DOMAIN: W3cACount = W3cACount::W5cMod2(W5cMod2Count::Domain);

/// "each land your opponents control that could produce {C}"
static OPPONENT_COLORLESS_LANDS: W3cACount = W3cACount::W5cMod2(W5cMod2Count::OpponentLandsMakingColorless);

/// 1 minus the spells you've cast this turn: at least 1 exactly when you've cast none.
static ONE: W3cACount = W3cACount::Fixed(1);
static SPELLS_CAST: W3cACount = W3cACount::SpellsCast(W3cAWho::You);
static NO_SPELLS: W3cACount = W3cACount::Minus(&ONE, &SPELLS_CAST);

/// "each 1 life your opponents have lost this turn"
static OPPONENTS_LIFE_LOST: W3cACount = W3cACount::W5cMod2(W5cMod2Count::OpponentsLifeLostThisTurn);

/// "the number of cards exiled with it"
const EXILED_WITH: W3cACount = W3cACount::W5cMod2(W5cMod2Count::ExiledWithSource);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Obsidian Charmaw" => s(
            &[
                "This spell costs {1} less to cast for each land your opponents control that could produce {C}.",
                "When this creature enters, destroy target nonbasic land an opponent controls.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cMod2(&OPPONENT_COLORLESS_LANDS), 1));
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                on(d, When::Enters, vec![land], vec![Effect::Destroy(0)]);
            },
        ),
        "Harbinger of the Seas" => s(&["Nonbasic lands are Islands."], |d, _| {
            d.lp_pb.w5c_mod2.nonbasic_lands_are_islands = true;
        }),
        "Ashiok, Dream Render" => s(
            &[
                "Spells and abilities your opponents control can't cause their controller to search their library.",
                "\u{2212}1: Target player mills four cards. Then exile each opponent's graveyard.",
            ],
            |d, _| {
                d.lp_pb.w5c_mod2.opponents_cant_search_own = true;
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 4 };
                let exile = Effect::ExileGraveyard { who: Who::EachOpponent };
                loyalty(d, -1, Ability::new(vec![Filter::PLAYER], vec![mill, exile]));
            },
        ),
        "End of the Hunt" => s(
            &["Target opponent exiles a creature or planeswalker they control with the greatest mana value among creatures and planeswalkers they control."],
            |d, _| spell(d, vec![OPPONENT], vec![lane(W5cMod2Effect::OpponentExilesGreatestMv(0))]),
        ),
        // Companion is a deckbuilding choice, as Lutri's (w5_s) and Zirda's (pg_d1).
        "Kaheera, the Orphanguard" => s(
            &[
                "Companion \u{2014} Each creature card in your starting deck is a Cat, Elemental, Nightmare, Dinosaur, or Beast card.",
                "Each other creature you control that's a Cat, Elemental, Nightmare, Dinosaur, or Beast gets +1/+1 and has vigilance.",
            ],
            |d, _| {
                const KINDS: &[&str] = &["Cat", "Elemental", "Nightmare", "Dinosaur", "Beast"];
                static_on(d, Scope::W5cMod2OtherYourAnyOf(KINDS), false, Keywords::VIGILANCE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (1, 1);
            },
        ),
        "Nightpack Ambusher" => s(
            &[
                "Other Wolves and Werewolves you control get +1/+1.",
                "At the beginning of your end step, if you didn't cast a spell this turn, create a 2/2 green Wolf creature token.",
            ],
            |d, t| {
                static_on(d, Scope::W5cSmallYourEither("Wolf", "Werewolf", true), false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (1, 1);
                let none = Condition::W5cSmall(W5cSmallCond::CountAtLeast(&NO_SPELLS, 1));
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                conditional(d, When::EndStep { your_turn_only: true }, none, vec![], vec![wolf]);
            },
        ),
        "Archive Trap" => s(
            &[
                "If an opponent searched their library this turn, you may pay {0} rather than pay this spell's mana cost.",
                "Target opponent mills thirteen cards.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::default(), 0));
                d.lp_pb.w5c_mod2.alt_cost_if_opponent_searched = true;
                spell(d, vec![OPPONENT], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 13 }]);
            },
        ),
        "Shadow of Doubt" => s(&["Players can't search libraries this turn.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![lane(W5cMod2Effect::NoSearchesThisTurn), draw(1)]);
        }),
        "Nishoba Brawler" => s(
            &["Domain \u{2014} Nishoba Brawler's power is equal to the number of basic land types among lands you control."],
            |d, _| d.subsystems.w3c_a.cda = Some((Some(DOMAIN), None)),
        ),
        "Murderous Rider // Swift End" => s(
            &[
                "When this creature dies, put it on the bottom of its owner's library.",
                "Omen: Destroy target creature or planeswalker. You lose 2 life.",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![lane(W5cMod2Effect::SourceFromGraveyardToBottom)]);
                let lose = Effect::LoseLife { who: Who::You, n: 2 };
                omen(d, Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0), lose]));
                d.adventure = true;
            },
        ),
        "Elixir of Immortality" => s(
            &["{2}, {T}: You gain 5 life. Shuffle this artifact and your graveyard into their owner's library."],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 5 };
                let shuffle = lane(W5cMod2Effect::ShuffleSourceAndGraveyardIntoLibrary);
                activated(d, "{2}", true, vec![], vec![gain, shuffle]);
            },
        ),
        "Emrakul, the Aeons Torn" => s(
            &[
                "This spell can't be countered.",
                "When you cast this spell, take an extra turn after this one.",
                "Flying, protection from spells that are one or more colors, annihilator 6",
                "When Emrakul is put into a graveyard from anywhere, its owner shuffles their graveyard into their library.",
            ],
            |d, _| {
                d.uncounterable = true;
                on(d, When::CastThisSpell, vec![], vec![Effect::ExtraTurn]);
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.lp_pb.w5c_mod2.protection_from_colored_spells = true;
                // Annihilator 6: the defending player (game/mp_pd.rs), as Ulamog's.
                on(d, When::Attacks, vec![], vec![Effect::SacrificePermanents { who: Who::OpponentThatPlayer, n: 6 }]);
                on(d, When::PutIntoGraveyardFromAnywhere, vec![], vec![Effect::OwnerShufflesGraveyardIntoLibrary]);
            },
        ),
        "Searing Blood" => s(
            &["Searing Blood deals 2 damage to target creature. When that creature dies this turn, Searing Blood deals 3 damage to the creature's controller."],
            |d, _| {
                let later = Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: 0 };
                spell(d, vec![CREATURE], vec![damage(2, Recipient::Target(0)), later]);
                on(d, When::Never, vec![], vec![lane(W5cMod2Effect::DamageAboutPlayer(3))]);
                d.lp_pb.w5c_mod2.delayed_dies_about_controller = true;
            },
        ),
        "Goblin Guide" => s(
            &["Whenever this creature attacks, defending player reveals the top card of their library. If it's a land card, that player puts it into their hand."],
            |d, _| on(d, When::Attacks, vec![], vec![lane(W5cMod2Effect::RevealTopLandToHand(Who::DefendingPlayer))]),
        ),
        "Undercity Informer" => s(
            &["{1}, Sacrifice a creature: Target player reveals cards from the top of their library until they reveal a land card, then puts those cards into their graveyard."],
            |d, _| {
                let reveal = lane(W5cMod2Effect::RevealUntilLandToGraveyard(Who::TargetPlayer(0)));
                let n = activated(d, "{1}", false, vec![Filter::PLAYER], vec![reveal]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Dosan the Falling Leaf" => s(&["Players can cast spells only during their own turns."], |d, _| {
            d.lp_pb.w5c_mod2.spells_only_own_turn = true;
        }),
        "Tezzeret the Seeker" => s(
            &[
                "+1: Untap up to two target artifacts.",
                "\u{2212}X: Search your library for an artifact card with mana value X or less, put it onto the battlefield, then shuffle.",
                "\u{2212}5: Artifacts you control become artifact creatures with base power and toughness 5/5 until end of turn.",
            ],
            |d, _| {
                loyalty(d, 1, up_to(vec![ARTIFACT, ARTIFACT], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]));
                let find = Effect::Search {
                    what: SearchFor::LpPaArtifactMvAtMostX,
                    to: SearchTo::Battlefield { tapped: false },
                    n: 1,
                    kicked_n: None,
                };
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![], vec![find]));
                loyalty(d, -5, Ability::new(vec![], vec![lane(W5cMod2Effect::ArtifactsBecomeCreaturesEot(5, 5))]));
            },
        ),
        "Vengevine" => s(
            &["Whenever you cast a spell, if it's the second creature spell you cast this turn, you may return this card from your graveyard to the battlefield."],
            |d, _| {
                d.lp_pb.w5c_mod2.returns_on_second_creature_spell = true;
                may(d, When::Never, vec![], vec![lane(W5cMod2Effect::ReturnSourceFromGraveyard)]);
            },
        ),
        "Floodpits Drowner" => s(
            &[
                "When this creature enters, tap target creature an opponent controls and put a stun counter on it.",
                "{1}{U}, {T}: Shuffle this creature and target creature with a stun counter on it into their owners' libraries.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                on(d, When::Enters, vec![theirs], vec![Effect::TapAndStun(0)]);
                let stunned = Filter { w3ch_counter: Some(W3cHKinds::STUN), ..CREATURE };
                activated(d, "{1}{U}", true, vec![stunned], vec![lane(W5cMod2Effect::ShuffleSourceAndTargetIntoLibraries(0))]);
            },
        ),
        "Roiling Vortex" => s(
            &[
                "At the beginning of each player's upkeep, this enchantment deals 1 damage to them.",
                "Whenever a player casts a spell, if no mana was spent to cast that spell, this enchantment deals 5 damage to that player.",
                "{R}: Your opponents can't gain life this turn.",
            ],
            |d, _| {
                let hit = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::Damage(W3cATo::Players(W3cAWho::Active))).effect();
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![hit]);
                on(d, When::Never, vec![], vec![lane(W5cMod2Effect::DamageAboutPlayer(5))]);
                d.lp_pb.w5c_mod2.punishes_free_spells = true;
                activated(d, "{R}", false, vec![], vec![lane(W5cMod2Effect::OpponentsCantGainLifeThisTurn)]);
            },
        ),
        "Mistcaller" => s(
            &["Sacrifice this creature: Until end of turn, if a nontoken creature would enter and it wasn't cast, exile it instead."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![lane(W5cMod2Effect::ExileUncastCreaturesThisTurn)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Unlicensed Hearse" => s(
            &[
                "{T}: Exile up to two target cards from a single graveyard.",
                "Unlicensed Hearse's power and toughness are each equal to the number of cards exiled with it.",
                "Crew 2",
            ],
            |d, _| {
                let f = graveyard_cards(false, Controller::Any);
                let mut ability = up_to(vec![f, f], vec![Effect::ExileCardWithSource(0), Effect::ExileCardWithSource(1)]);
                ability.same_graveyard = true;
                let n = activated(d, "", true, vec![], vec![]);
                d.activated[n].ability = ability;
                d.subsystems.w3c_a.cda = Some((Some(EXILED_WITH), Some(EXILED_WITH)));
                let crew = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[crew].crew = 2;
            },
        ),
        "Static Prison" => s(
            &[
                "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield. You get {E}{E} .",
                "At the beginning of your first main phase, sacrifice this enchantment unless you pay {E}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0), Effect::Energy(2)]);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![lane(W5cMod2Effect::SacrificeSourceUnlessPayEnergy(1))]);
            },
        ),
        "Molten Collapse" => s(
            &[
                "Choose one. If you descended this turn, you may choose both instead.",
                "\u{2022} Destroy target creature or planeswalker.",
                "\u{2022} Destroy target noncreature, nonland permanent with mana value 1 or less.",
            ],
            |d, _| {
                // The third mode is both, offered only if you descended this turn (See Double's shape).
                let small = Filter {
                    controller: Controller::Any,
                    noncreature: true,
                    max_mana_value: Some(1),
                    ..OPP_NONLAND
                };
                d.modes = vec![
                    Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]),
                    Ability::new(vec![small], vec![Effect::Destroy(0)]),
                    Ability::new(vec![CREATURE_OR_PLANESWALKER, small], vec![Effect::Destroy(0), Effect::Destroy(1)]),
                ];
                d.lp_pb.w5c_mod2.last_mode_needs_descended = true;
            },
        ),
        "Sorin, Imperious Bloodlord" => s(
            &[
                "+1: Target creature you control gains deathtouch and lifelink until end of turn. If it's a Vampire, put a +1/+1 counter on it.",
                "+1: You may sacrifice a Vampire. When you do, Sorin deals 3 damage to any target and you gain 3 life.",
                "\u{2212}3: You may put a Vampire creature card from your hand onto the battlefield.",
            ],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH.with(Keywords::LIFELINK) };
                let counter = Effect::CountersSlotMoreIfSubtype { slot: 0, n: 0, subtype: "Vampire", subtype_n: 1 };
                loyalty(d, 1, Ability::new(vec![YOUR_CREATURE], vec![grant, counter]));
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                on(d, When::Never, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), gain]);
                let then = W5cMod2Effect::MaySacrificeSubtypeThen { subtype: "Vampire", trigger: d.triggers.len() - 1 };
                loyalty(d, 1, Ability::new(vec![], vec![lane(then)]));
                loyalty(d, -3, Ability::new(vec![], vec![lane(W5cMod2Effect::MayPutSubtypeCreatureFromHand("Vampire"))]));
            },
        ),
        // Burn Together's second target is "any other target" (`Filter::w5c_mod2_other_than_first`).
        "Callous Sell-Sword // Burn Together" => s(
            &[
                "This creature enters with a +1/+1 counter on it for each creature that died under your control this turn.",
                "Omen: Target creature you control deals damage equal to its power to any other target. Then sacrifice it.",
            ],
            |d, _| {
                d.subsystems.w3c_a.counts_deaths = true;
                d.subsystems.w3c_a.enters_counters = Some(W3cACount::CreaturesDied(W3cAWho::You, false));
                let other = Filter { w5c_mod2_other_than_first: true, ..Filter::ANY };
                let burn = lane(W5cMod2Effect::SlotDamagesTargetThenSacrificeIt { from: 0, to: 1 });
                omen(d, Ability::new(vec![YOUR_CREATURE, other], vec![burn]));
                d.adventure = true;
            },
        ),
        "Thief of Existence" => s(
            &[
                "Devoid",
                "When you cast this spell, exile up to one target noncreature, nonland permanent an opponent controls with mana value 4 or less. If you do, Thief of Existence gains \"When this creature leaves the battlefield, target opponent draws a card.\"",
            ],
            |d, _| {
                // Devoid: the card's colors are already none (CR 702.114a).
                d.colors = [false; 5];
                on(d, When::Never, vec![OPPONENT], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }]);
                let gains = W5cMod2Effect::GainLeaveTriggerIfExiled { slot: 0, trigger: d.triggers.len() - 1 };
                let small = Filter { noncreature: true, max_mana_value: Some(4), ..OPP_NONLAND };
                d.triggers.push(Trigger { when: When::CastThisSpell, ability: up_to(vec![small], vec![Effect::Exile(0), lane(gains)]) });
            },
        ),
        "Chancellor of the Tangle" => s(
            &["You may reveal this card from your opening hand. If you do, at the beginning of your first main phase of the game, add {G}."],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::AddMana { color: Color::Green, n: 1 }]);
                d.lp_pb.w5c_mod2.opening_hand_reveal = Some(((d.triggers.len() - 1) as u8, W5cMod2Opening::YourFirstMainPhase));
            },
        ),
        "Chancellor of the Dross" => s(
            &["You may reveal this card from your opening hand. If you do, at the beginning of the first upkeep, each opponent loses 3 life, then you gain life equal to the life lost this way."],
            |d, _| {
                // As Kokusho's: the engine has no life-loss replacement effects (game/mp_pa.rs).
                let gain = bolt_core::MpPaEffect::GainLifeLostByEachOpponent(3);
                on(d, When::Never, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, Effect::LaneMpPa(gain)]);
                d.lp_pb.w5c_mod2.opening_hand_reveal = Some(((d.triggers.len() - 1) as u8, W5cMod2Opening::GameFirstUpkeep));
            },
        ),
        "Dredger's Insight" => s(
            &[
                "Whenever one or more artifact and/or creature cards leave your graveyard, you gain 1 life.",
                "When this enchantment enters, mill four cards. You may put an artifact, creature, or land card from among the milled cards into your hand.",
            ],
            |d, _| {
                d.lp_pb.w5c_mod2.artifact_or_creature_cards_leave_graveyard = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                on(d, When::Enters, vec![], vec![lane(W5cMod2Effect::MillMayTakeArtifactCreatureOrLand(4))]);
            },
        ),
        // Its play permission is core lane E's (`W3cEEffect::ExileTop`, game/w3c_e.rs).
        "Bloodsoaked Insight // Sanguine Morass" => s(
            &[
                "This spell costs {1} less to cast for each 1 life your opponents have lost this turn.",
                "Target opponent exiles the top three cards of their library. Until the end of your next turn, you may play those cards. If you cast a spell this way, mana of any type can be spent to cast it.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {B} or {R}.",
            ],
            |d, _| {
                use bolt_core::game::w3c_e::{W3cEEffect, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWho};
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cMod2(&OPPONENTS_LIFE_LOST), 1));
                let play = W3cEPlay::play(W3cEUntil::YourNextTurn).mana(W3cEMana::AnyType);
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::TargetPlayer(0)),
                    n: W3cEN::Fixed(3),
                    play: Some(play),
                    link: false,
                    face_down: false,
                });
                spell(d, vec![OPPONENT], vec![exile]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Sanguine Morass");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
            },
        ),
        "Ghost Vacuum" => s(
            &[
                "{T}: Exile target card from a graveyard.",
                "{6}, {T}, Sacrifice this artifact: Put each creature card exiled with this artifact onto the battlefield under your control with a flying counter on it. Each of them is a 1/1 Spirit in addition to its other types. Activate only as a sorcery.",
            ],
            |d, _| {
                activated(d, "", true, vec![graveyard_cards(false, Controller::Any)], vec![Effect::ExileCardWithSource(0)]);
                let back = lane(W5cMod2Effect::ExiledWithSacrificedSourceReturnAsSpirits);
                let n = activated(d, "{6}", true, vec![], vec![back]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W5_MOD2_SCRIPTED: &[&str] = &[
    "Obsidian Charmaw",
    "Harbinger of the Seas",
    "Ashiok, Dream Render",
    "End of the Hunt",
    "Kaheera, the Orphanguard",
    "Nightpack Ambusher",
    "Archive Trap",
    "Shadow of Doubt",
    "Nishoba Brawler",
    "Murderous Rider // Swift End",
    "Elixir of Immortality",
    "Emrakul, the Aeons Torn",
    "Searing Blood",
    "Goblin Guide",
    "Undercity Informer",
    "Dosan the Falling Leaf",
    "Tezzeret the Seeker",
    "Vengevine",
    "Floodpits Drowner",
    "Roiling Vortex",
    "Mistcaller",
    "Unlicensed Hearse",
    "Static Prison",
    "Molten Collapse",
    "Sorin, Imperious Bloodlord",
    "Callous Sell-Sword // Burn Together",
    "Thief of Existence",
    "Chancellor of the Tangle",
    "Chancellor of the Dross",
    "Dredger's Insight",
    "Bloodsoaked Insight // Sanguine Morass",
    "Ghost Vacuum",
];
