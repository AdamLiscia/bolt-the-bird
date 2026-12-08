//! Pool-grow round 7 (lane PC): the 49 cards of `grow_rounds.json[6]`. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r7_pc.rs. Engine pieces:
//! bolt-core/src/game/gr_pc7.rs (each hook behind the per-game `GrowPcState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpPbManaUse, MpPaEffect};

fn gr(e: GrowPcEffect) -> Effect {
    Effect::GrowPc(e)
}

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

const CREATURE_OR_ENCHANTMENT: Filter = Filter {
    players: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// A modal double-faced card's land back: "As this land enters, you may pay 3 life. If you
/// don't, it enters tapped." and "{T}: Add {color}."
fn shock_back(d: &mut CardDef, color: Color) {
    d.modal_back = true;
    let b = d.back.as_mut().expect("a land back");
    b.shock_land = true;
    b.zones.shock_life = 3;
    b.mana = Some(ManaSource::of(&[color]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Afterlife Insurance" => s(
            &["Creatures you control gain afterlife 1 until end of turn. Draw a card."],
            |d, t| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                spell(d, vec![], vec![gr(GrowPcEffect::AfterlifeYourCreaturesEot { trigger: 0 }), draw(1)]);
                // Afterlife 1 (CR 702.135a): its trigger, put on the stack by game/gr_pc7.rs.
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 }]);
            },
        ),
        "Ainok Strike Leader" => s(
            &[
                "Whenever you attack with this creature and/or your commander, for each opponent, create a 1/1 red Goblin creature token that's tapped and attacking that player.",
                "Sacrifice this creature: Creature tokens you control gain indestructible until end of turn.",
            ],
            |d, t| {
                d.gr_pc.attack_with_this_or_commander = true;
                let goblins = Effect::LaneMpPa(MpPaEffect::TokenAttackingEachOpponent(t.goblin));
                on(d, When::GrPcYouAttackWithThisOrCommander, vec![], vec![goblins]);
                let n = activated(d, "", false, vec![], vec![gr(GrowPcEffect::GrantCreatureTokensEot(Keywords::INDESTRUCTIBLE))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Altar of the Wretched // Wretched Bonemass" => s(
            &[
                "When this artifact enters, you may sacrifice a nontoken creature. If you do, draw X cards, then mill X cards, where X is that creature's power.",
                "Craft with one or more creatures {2}{B}{B}",
                "{2}{B}: Return this card from your graveyard to your hand.",
                "Back: Wretched Bonemass's power and toughness are each equal to the total power of the exiled cards used to craft it.",
                "Back: This creature has flying as long as an exiled card used to craft it has flying. The same is true for first strike, double strike, deathtouch, haste, hexproof, indestructible, lifelink, menace, protection, reach, trample, and vigilance.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![gr(GrowPcEffect::AltarSacrificeDrawMill)]);
                // Craft (CR 702.167a): exile this and the materials as the cost, as a sorcery.
                let n = activated(d, "{2}{B}{B}", false, vec![], vec![gr(GrowPcEffect::CraftReturnTransformed)]);
                d.activated[n].sorcery = true;
                d.gr_pc.craft_with_creatures = Some(n as u8);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Bloodghast" => s(
            &[
                "This creature can't block.",
                "This creature has haste as long as an opponent has 10 or less life.",
                "Landfall — Whenever a land you control enters, you may return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.cant_block = true;
                d.gr_pc.haste_while_opponent_life_at_most = 10;
                d.gr_pc.graveyard_triggers = true;
                may(d, When::GrPcGraveyardLandYouControlEnters, vec![], vec![Effect::ReturnSelfFromGraveyard]);
            },
        ),
        "Body of Research" => s(
            &["Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is the number of cards in your library."],
            |d, t| spell(d, vec![], vec![gr(GrowPcEffect::TokenWithCountersPerLibraryCard { def: t.grown("fractal") })]),
        ),
        "Boggart Trawler // Boggart Bog" => s(
            &[
                "When this creature enters, exile target player's graveyard.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {B}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]);
                shock_back(d, Color::Black);
            },
        ),
        "Call the Coppercoats" => s(
            &[
                "Strive — This spell costs {1}{W} more to cast for each target beyond the first.",
                "Choose any number of target opponents. Create X 1/1 white Human Soldier creature tokens, where X is the number of creatures those opponents control.",
            ],
            |d, t| {
                // Strive: one mode per number of opponents targeted, each {1}{W} more per extra one.
                let make = gr(GrowPcEffect::TokensPerCreatureTargetPlayersControl { def: t.human_soldier });
                d.modes = (1..=3usize).map(|k| Ability::new(vec![OPPONENT; k], vec![make])).collect();
                d.mode_costs = ["{0}", "{1}{W}", "{2}{W}{W}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
                d.lp_pb.distinct_player_targets = true;
            },
        ),
        "Cosmogrand Zenith" => s(
            &[
                "Whenever you cast your second spell each turn, choose one —",
                "• Create two 1/1 white Human Soldier creature tokens.",
                "• Put a +1/+1 counter on each creature you control.",
            ],
            |d, t| {
                let soldiers = Effect::CreateToken { who: Who::You, def: t.human_soldier, n: 2 };
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                on_modal(
                    d,
                    When::YouCastSecondSpell,
                    None,
                    vec![Ability::new(vec![], vec![soldiers]), Ability::new(vec![], vec![counters])],
                );
            },
        ),
        "Dragon's Approach" => s(
            &[
                "Dragon's Approach deals 3 damage to each opponent. You may exile this spell and four cards named Dragon's Approach from your graveyard. If you do, search your library for a Dragon creature card, put it onto the battlefield, then shuffle.",
                "A deck can have any number of cards named Dragon's Approach.",
            ],
            |d, _| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                spell(d, vec![], vec![damage(3, Recipient::EachOpponent), gr(GrowPcEffect::ExileNamesakesForDragon)]);
            },
        ),
        "Endrek Sahr, Master Breeder" => s(
            &[
                "Whenever you cast a creature spell, create X 1/1 black Thrull creature tokens, where X is that spell's mana value.",
                "When you control seven or more Thrulls, sacrifice Endrek Sahr.",
            ],
            |d, t| {
                on(d, When::YouCastCreature, vec![], vec![gr(GrowPcEffect::TokensPerSpellManaValue { def: t.grown("thrull_1_1_black") })]);
                // A state trigger (CR 603.8), put on the stack by game/gr_pc7.rs.
                d.gr_pc.sacrifice_at_seven_thrulls = true;
                on(d, When::Never, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Feign Death" => s(
            &["Until end of turn, target creature gains \"When this creature dies, return it to the battlefield tapped under its owner's control with a +1/+1 counter on it.\""],
            |d, _| {
                spell(d, vec![CREATURE], vec![Effect::GrantDiesTrigger { slot: 0, trigger: 0 }]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![gr(GrowPcEffect::ReturnTappedWithCounter(0))]);
            },
        ),
        "Gaius van Baelsar" => s(
            &[
                "When Gaius van Baelsar enters, choose one —",
                "• Each player sacrifices a creature token of their choice.",
                "• Each player sacrifices a nontoken creature of their choice.",
                "• Each player sacrifices an enchantment of their choice.",
            ],
            |d, _| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![], vec![gr(GrowPcEffect::EachPlayerSacrificesKind(1))]),
                        Ability::new(vec![], vec![Effect::EachPlayerSacrificesNontokenCreature]),
                        Ability::new(vec![], vec![gr(GrowPcEffect::EachPlayerSacrificesKind(2))]),
                    ],
                );
            },
        ),
        "Gisa, the Hellraiser" => s(
            &[
                "Ward—{2}, Pay 2 life.",
                "Skeletons and Zombies you control get +1/+1 and have menace.",
                "Whenever you commit a crime, create two tapped 2/2 blue and black Zombie Rogue creature tokens. This ability triggers only once each turn.",
            ],
            |d, t| {
                d.ward = ManaCost::parse("{2}");
                d.gr_pc.ward_also_life = 2;
                d.gr_pc.skeletons_zombies_lord = true;
                let zombies = Effect::CreateTokensTapped { def: t.grown("zombie_rogue_ub"), n: 2 };
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![zombies]);
            },
        ),
        "Gwenna, Eyes of Gaea" => s(
            &[
                "{T}: Add two mana in any combination of colors. Spend this mana only to cast creature spells or activate abilities of creature sources.",
                "Whenever you cast a creature spell with power 5 or greater, put a +1/+1 counter on Gwenna and untap it.",
            ],
            |d, _| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_amount = 2;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::CreatureSpellsOrAbilities);
                let grow = vec![Effect::CountersSelf { n: 1 }, Effect::UntapSelf];
                conditional(d, When::YouCastCreature, Condition::CastPowerBetween(5, i32::MAX), vec![], grow);
            },
        ),
        "Indoraptor, the Perfect Hybrid" => s(
            &[
                "Bloodthirst X",
                "Enrage — Whenever Indoraptor is dealt damage, choose an opponent at random. Indoraptor deals damage equal to its power to that player unless they sacrifice a nontoken creature of their choice.",
            ],
            |d, _| {
                d.gr_pc.bloodthirst_x = true;
                d.gr_pc.enrage_random_opponent = true;
                on(d, When::DealtDamage, vec![], vec![gr(GrowPcEffect::IndoraptorEnrage)]);
            },
        ),
        "Infernal Genesis" => s(
            &["At the beginning of each player's upkeep, that player mills a card. Then they create X 1/1 black Minion creature tokens, where X is the milled card's mana value."],
            |d, t| {
                let minions = gr(GrowPcEffect::MillThenTokensPerManaValue { def: t.grown("minion_1_1_black") });
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![minions]);
            },
        ),
        "Jumbo Cactuar" => s(
            &["10,000 Needles — Whenever this creature attacks, it gets +9999/+0 until end of turn."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::PumpSelf { power: 9999, toughness: 0 }]),
        ),
        "Karn's Temporal Sundering" => s(
            &["Target player takes an extra turn after this one. Return up to one target nonland permanent to its owner's hand. Exile Karn's Temporal Sundering."],
            |d, _| {
                // "Legendary sorcery" (CR 205.4e) is enforced by the cast rules.
                let mut a = Ability::new(
                    vec![Filter::PLAYER, NONLAND_PERMANENT],
                    vec![Effect::ExtraTurnFor(0), Effect::Bounce(1), Effect::ExileSourceSpell],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Knollspine Dragon" => s(
            &["When this creature enters, you may discard your hand and draw cards equal to the damage dealt to target opponent this turn."],
            |d, _| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                on(d, When::Enters, vec![OPPONENT], vec![gr(GrowPcEffect::DiscardHandDrawDamageToSlot(0))]);
            },
        ),
        "Languish" => s(&["All creatures get -4/-4 until end of turn."], |d, _| {
            spell(
                d,
                vec![],
                vec![
                    Effect::PumpAll { who: Who::You, power: -4, toughness: -4 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -4, toughness: -4 },
                ],
            )
        }),
        "Locket of Yesterdays" => s(
            &["Spells you cast cost {1} less to cast for each card with the same name as that spell in your graveyard."],
            |d, _| d.gr_pc.namesake_graveyard_discount = true,
        ),
        "Meathook Massacre II" => s(
            &[
                "When Meathook Massacre II enters, each player sacrifices X creatures of their choice.",
                "Whenever a creature you control dies, you may pay 3 life. If you do, return that card under your control with a finality counter on it.",
                "Whenever a creature an opponent controls dies, they may pay 3 life. If they don't, return that card under your control with a finality counter on it.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![gr(GrowPcEffect::EachPlayerSacrificesSourceX)]);
                // The two death triggers, put on the stack by game/gr_pc7.rs with the card as `extra`.
                d.gr_pc.meathook = true;
                on(d, When::Never, vec![], vec![gr(GrowPcEffect::MeathookYours)]);
                on(d, When::Never, vec![], vec![gr(GrowPcEffect::MeathookTheirs)]);
            },
        ),
        "Mind's Desire" => s(
            &[
                "Shuffle your library. Then exile the top card of your library. Until end of turn, you may play that card without paying its mana cost.",
                "Storm",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::ShuffleExileTopPlayFreeThisTurn]);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        "Moseo, Vein's New Dean" => s(
            &[
                "When Moseo enters, create a 1/1 black and green Pest creature token with \"Whenever this token attacks, you gain 1 life.\"",
                "Infusion — At the beginning of your end step, if you gained life this turn, return up to one target creature card with mana value X or less from your graveyard to the battlefield, where X is the amount of life you gained this turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("pest_bg_attack_life"), n: 1 }]);
                d.gr_pc.target_mv_at_most_life_gained = true;
                let mut a = up_to(
                    vec![graveyard_cards(true, Controller::You)],
                    vec![gr(GrowPcEffect::ReanimateMvAtMostLifeGained(0))],
                );
                a.condition = Some(Condition::YouGainedLifeThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability: a });
            },
        ),
        "Myrel, Shield of Argive" => s(
            &[
                "During your turn, your opponents can't cast spells or activate abilities of artifacts, creatures, or enchantments.",
                "Whenever Myrel attacks, create X 1/1 colorless Soldier artifact creature tokens, where X is the number of Soldiers you control.",
            ],
            |d, t| {
                d.opponents_cant_cast_your_turn = true;
                d.opponents_cant_activate_your_turn = true;
                on(d, When::Attacks, vec![], vec![Effect::CreateTokensPerYouControl { def: t.soldier_artifact, sub: "Soldier" }]);
            },
        ),
        "Nether Traitor" => s(
            &["Whenever another creature is put into your graveyard from the battlefield, you may pay {B}. If you do, return this card from your graveyard to the battlefield."],
            |d, _| {
                d.gr_pc.graveyard_triggers = true;
                let b = ManaCost::parse("{B}").expect("a mana cost");
                on(
                    d,
                    When::GrPcGraveyardAnotherCreatureToYourGraveyard,
                    vec![],
                    vec![Effect::MayPay(b), Effect::ReturnSelfFromGraveyard],
                );
            },
        ),
        "Omenpath Journey" => s(
            &[
                "When this enchantment enters, search your library for up to five land cards that have different names, exile them, then shuffle.",
                "At the beginning of your end step, choose a card at random exiled with this enchantment and put it onto the battlefield tapped.",
            ],
            |d, _| {
                d.gr_pc.round7_state = true;
                on(d, When::Enters, vec![], vec![gr(GrowPcEffect::OmenpathSearch)]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![gr(GrowPcEffect::OmenpathPut)]);
            },
        ),
        "Pawn of Ulamog" => s(
            &["Whenever this creature or another nontoken creature you control dies, you may create a 0/1 colorless Eldrazi Spawn creature token. It has \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 };
                may(d, When::Dies, vec![], vec![spawn]);
                may(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![spawn]);
            },
        ),
        "Priest of Forgotten Gods" => s(
            &["{T}, Sacrifice two other creatures: Any number of target players each lose 2 life and sacrifice a creature of their choice. You add {B}{B} and draw a card."],
            |d, _| {
                let mut effects = Vec::new();
                for k in 0..4u8 {
                    effects.push(Effect::LoseLife { who: Who::TargetPlayer(k), n: 2 });
                    effects.push(Effect::SacrificeCreatures { who: Who::TargetPlayer(k), n: 1 });
                }
                effects.push(Effect::AddMana { color: Color::Black, n: 2 });
                effects.push(draw(1));
                let n = activated(d, "", true, vec![], vec![]);
                d.activated[n].ability = up_to(vec![Filter::PLAYER; 4], effects);
                // "Sacrifice two other creatures": the player picks both, one at a time
                // (Decision::SacrificeCreaturesForCost, as Westvale Abbey's cost).
                d.activated[n].sacrifice_n_creatures = 2;
                d.activated[n].lppa_sacrifice_others = true;
                d.lp_pb.distinct_player_targets = true;
            },
        ),
        "River's Rebuke" => s(
            &["Return all nonland permanents target player controls to their owner's hand."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![gr(GrowPcEffect::BounceNonlandTargetPlayerControls(0))]),
        ),
        "Rupture Spire" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you pay {1}.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                on(d, When::Enters, vec![], vec![Effect::LaneLpPd(bolt_core::LpPdEffect::SacrificeUnlessPay(1))]);
            },
        ),
        "Semblance Anvil" => s(
            &[
                "Imprint — When this artifact enters, you may exile a nonland card from your hand.",
                "Spells you cast that share a card type with the exiled card cost {2} less to cast.",
            ],
            |d, _| {
                d.gr_pc.imprint_type_discount = 2;
                on(d, When::Enters, vec![], vec![Effect::ImprintNonartifactNonlandFromHand]);
            },
        ),
        "Shatterskull Smashing // Shatterskull, the Hammer Pass" => s(
            &[
                "Shatterskull Smashing deals X damage divided as you choose among up to two target creatures and/or planeswalkers. If X is 6 or more, Shatterskull Smashing deals twice X damage divided as you choose among them instead.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {R}.",
            ],
            |d, _| {
                let mut a = up_to(vec![CREATURE_OR_PLANESWALKER; 2], vec![Effect::DividedDamage]);
                a.divide = 1; // the total is X (or twice X), game/gr_pc7.rs
                d.spell = Some(a);
                d.gr_pc.divide_x_doubled_at_six = true;
                shock_back(d, Color::Red);
            },
        ),
        "Silverquill, the Disputant" => s(
            &["Each instant and sorcery spell you cast has casualty 1."],
            |d, _| {
                d.gr_pc.instants_sorceries_casualty = 1;
                // "When you do, copy the spell": the reflexive trigger, put on the stack by
                // game/gr_pc7.rs with the spell as `extra`.
                on(d, When::Never, vec![], vec![gr(GrowPcEffect::CasualtyCopy)]);
            },
        ),
        "Sulfurous Mire" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
        }),
        "Temporal Extortion" => s(
            &[
                "When you cast this spell, any player may pay half their life, rounded up. If a player does, counter Temporal Extortion.",
                "Take an extra turn after this one.",
            ],
            |d, _| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                on(d, When::YouCastThis, vec![], vec![gr(GrowPcEffect::TemporalExtortion)]);
                spell(d, vec![], vec![Effect::ExtraTurn]);
            },
        ),
        "The Masamune" => s(
            &[
                "As long as equipped creature is attacking, it has first strike and must be blocked if able.",
                "Equipped creature has \"If a creature dying causes a triggered ability of this creature or an emblem you own to trigger, that ability triggers an additional time.\"",
                "Equip {2}",
            ],
            |d, _| {
                d.gr_pc.masamune = true;
                equip(d, "{2}");
            },
        ),
        "The Skullspore Nexus" => s(
            &[
                "This spell costs {X} less to cast, where X is the greatest power among creatures you control.",
                "Whenever one or more nontoken creatures you control die, create a green Fungus Dinosaur creature token with base power and toughness each equal to the total power of those creatures.",
                "{2}, {T}: Double target creature's power until end of turn.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::GreatestPowerAmongYourCreatures);
                d.gr_pc.nontoken_deaths_total_power = true;
                let dino = Effect::CreateTokenXxAmount { def: t.grown("fungus_dinosaur_x") };
                on(d, When::GrPcNontokenCreaturesYouControlDie, vec![], vec![dino]);
                activated(d, "{2}", true, vec![CREATURE], vec![Effect::DoublePower(0)]);
            },
        ),
        "Tinybones, the Pickpocket" => s(
            &["Whenever Tinybones deals combat damage to a player, you may cast target nonland permanent card from that player's graveyard, and mana of any type can be spent to cast that spell."],
            |d, _| {
                d.gr_pc.targets_hit_players_graveyard = true;
                let card = Filter { permanent_cards: true, nonland_cards: true, ..graveyard_cards(false, Controller::Opponent) };
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![gr(GrowPcEffect::CastFromGraveyardAnyMana(0))]);
            },
        ),
        "Trumpeting Carnosaur" => s(
            &[
                "When this creature enters, discover 5.",
                "{2}{R}, Discard this card: It deals 3 damage to target creature or planeswalker.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Discover(5)]);
                let n = activated(d, "{2}{R}", false, vec![CREATURE_OR_PLANESWALKER], vec![damage(3, Recipient::Target(0))]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Valakut Awakening // Valakut Stoneforge" => s(
            &[
                "Put any number of cards from your hand on the bottom of your library, then draw that many cards plus one.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {R}.",
            ],
            |d, _| {
                d.gr_pc.round7_state = true; // turns on the game/gr_pc7.rs hooks for this game
                spell(d, vec![], vec![gr(GrowPcEffect::HandToBottomDrawPlusOne)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Valakut Stoneforge");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Red]));
            },
        ),
        "Valakut, the Molten Pinnacle" => s(
            &[
                "This land enters tapped.",
                "Whenever a Mountain you control enters, if you control at least five other Mountains, you may have this land deal 3 damage to any target.",
                "{T}: Add {R}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.gr_pc.mountain_enters_five_others = true;
                may(d, When::GrPcMountainYouControlEnters, vec![Filter::ANY], vec![gr(GrowPcEffect::ValakutCheck), damage(3, Recipient::Target(0))]);
            },
        ),
        "Veilstone Amulet" => s(
            &["Whenever you cast a spell, creatures you control can't be the targets of spells or abilities your opponents control this turn."],
            |d, _| {
                d.gr_pc.round7_state = true;
                on(d, When::YouCast, vec![], vec![gr(GrowPcEffect::VeilstoneShield)]);
            },
        ),
        "Veteran Explorer" => s(
            &["When this creature dies, each player may search their library for up to two basic land cards, put them onto the battlefield, then shuffle."],
            |d, _| {
                let each = (0..4u8).map(|k| gr(GrowPcEffect::EachPlayerSearchTwoBasics(k))).collect();
                on(d, When::Dies, vec![], each);
            },
        ),
        "Volatile Fault" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. That player may search their library for a basic land card, put it onto the battlefield, then shuffle. You create a Treasure token.",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let n = activated(d, "{1}", true, vec![land], vec![Effect::DestroyControllerMayFetchBasic(0), treasure]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Will of the Mardu" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Create a number of 1/1 red Warrior creature tokens equal to the number of creatures target player controls.",
                "• Will of the Mardu deals damage to target creature equal to the number of creatures you control.",
            ],
            |d, t| {
                let warriors = gr(GrowPcEffect::TokensPerCreatureTargetPlayersControl { def: t.warrior });
                d.modes = vec![
                    Ability::new(vec![Filter::PLAYER], vec![warriors]),
                    Ability::new(vec![CREATURE], vec![Effect::DamageEqualCreaturesYouControl(0)]),
                    Ability::new(vec![Filter::PLAYER, CREATURE], vec![warriors, Effect::DamageEqualCreaturesYouControl(1)]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Withering Torment" => s(
            &["Destroy target creature or enchantment. You lose 2 life."],
            |d, _| spell(d, vec![CREATURE_OR_ENCHANTMENT], vec![Effect::Destroy(0), Effect::LoseLife { who: Who::You, n: 2 }]),
        ),
        "Zodiark, Umbral God" => s(
            &[
                "When Zodiark enters, each player sacrifices half the non-God creatures they control of their choice, rounded down.",
                "Whenever a player sacrifices another creature, put a +1/+1 counter on Zodiark.",
            ],
            |d, _| {
                d.gr_pc.zodiark = true;
                on(d, When::Enters, vec![], vec![gr(GrowPcEffect::ZodiarkSacrificeHalf)]);
                on(d, When::GrPcPlayerSacrificesAnotherCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Zoetic Cavern" => s(&["{T}: Add {C}.", "Morph {2}"], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            d.morph = ManaCost::parse("{2}");
        }),
        _ => None,
    }
}

pub const PG_GROW_R7_PC_SCRIPTED: &[&str] = &[
    "Afterlife Insurance",
    "Ainok Strike Leader",
    "Altar of the Wretched // Wretched Bonemass",
    "Bloodghast",
    "Body of Research",
    "Boggart Trawler // Boggart Bog",
    "Call the Coppercoats",
    "Cosmogrand Zenith",
    "Dragon's Approach",
    "Endrek Sahr, Master Breeder",
    "Feign Death",
    "Gaius van Baelsar",
    "Gisa, the Hellraiser",
    "Gwenna, Eyes of Gaea",
    "Indoraptor, the Perfect Hybrid",
    "Infernal Genesis",
    "Jumbo Cactuar",
    "Karn's Temporal Sundering",
    "Knollspine Dragon",
    "Languish",
    "Locket of Yesterdays",
    "Meathook Massacre II",
    "Mind's Desire",
    "Moseo, Vein's New Dean",
    "Myrel, Shield of Argive",
    "Nether Traitor",
    "Omenpath Journey",
    "Pawn of Ulamog",
    "Priest of Forgotten Gods",
    "River's Rebuke",
    "Rupture Spire",
    "Semblance Anvil",
    "Shatterskull Smashing // Shatterskull, the Hammer Pass",
    "Silverquill, the Disputant",
    "Sulfurous Mire",
    "Temporal Extortion",
    "The Masamune",
    "The Skullspore Nexus",
    "Tinybones, the Pickpocket",
    "Trumpeting Carnosaur",
    "Valakut Awakening // Valakut Stoneforge",
    "Valakut, the Molten Pinnacle",
    "Veilstone Amulet",
    "Veteran Explorer",
    "Volatile Fault",
    "Will of the Mardu",
    "Withering Torment",
    "Zodiark, Umbral God",
    "Zoetic Cavern",
];
