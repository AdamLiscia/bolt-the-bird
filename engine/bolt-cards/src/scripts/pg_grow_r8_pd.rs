//! Pool-grow round 8 (lane PD): the 51 cards of `grow_rounds.json[7]`. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r8_pd.rs. Engine pieces: bolt-core/src/game/gr_pd.rs
//! (round 3's module, grown; each behind the per-game `GrowPdState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, LpPdEffect};

fn gr(e: GrowPdEffect) -> Effect {
    Effect::GrowPd(e)
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const YOUR_CREATURE_ONLY: Filter = Filter {
    players: false,
    planeswalkers: false,
    controller: Controller::You,
    ..Filter::ANY
};

/// "Put a -1/-1 counter on this creature: Untap this creature." (Devoted Druid's)
fn untap_for_counter(d: &mut CardDef) {
    let n = activated(d, "", false, vec![], vec![Effect::UntapSelf]);
    d.activated[n].minus_counter_cost = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Activated Sleeper" => s(
            &["You may have this creature enter as a copy of any creature card in a graveyard that was put there from the battlefield this turn, except it's a Phyrexian in addition to its other types."],
            |d, _| {
                d.gr_pd.enter_as_copy_of_died_this_turn = true; // game/gr_pd.rs
                d.zones.copy_adds_subtypes = &["Phyrexian"];
            },
        ),
        "Ajani's Chosen" => s(
            &["Whenever an enchantment you control enters, create a 2/2 white Cat creature token. If that enchantment is an Aura, you may attach it to the token."],
            |d, t| {
                d.gr_pd.entering_enchantment_in_extra = true;
                let cat = Effect::CreateToken { who: Who::You, def: t.cat_2, n: 1 };
                on(d, When::EnchantmentYouControlEnters, vec![], vec![cat, gr(GrowPdEffect::MayAttachEnteredAuraToCreated)]);
            },
        ),
        "Barrenton Medic" => s(
            &["{T}: Prevent the next 1 damage that would be dealt to any target this turn.", "Put a -1/-1 counter on this creature: Untap this creature."],
            |d, _| {
                activated(d, "", true, vec![Filter::ANY], vec![gr(GrowPdEffect::PreventNextToAnyTarget { slot: 0, n: 1 })]);
                untap_for_counter(d);
            },
        ),
        "Bloodsoaked Champion" => s(
            &["This creature can't block.", "Raid \u{2014} {1}{B}: Return this card from your graveyard to the battlefield. Activate only if you attacked this turn."],
            |d, _| {
                d.cant_block = true;
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ReturnSelfFromGraveyard]);
                d.activated[n].from_graveyard = true;
                d.activated[n].min_attackers_this_turn = 1; // raid (CR 207.2c ability word)
            },
        ),
        "Bone Shards" => s(
            &["As an additional cost to cast this spell, sacrifice a creature or discard a card.", "Destroy target creature or planeswalker."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::GrPdSacrificeCreatureOrDiscard);
                spell(d, vec![Filter { players: false, ..Filter::ANY }], vec![Effect::Destroy(0)]);
            },
        ),
        "Cauldron Familiar" => s(
            &["When this creature enters, each opponent loses 1 life and you gain 1 life.", "Sacrifice a Food: Return this card from your graveyard to the battlefield."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::ReturnSelfFromGraveyard]);
                let a = &mut d.activated[n];
                a.from_graveyard = true;
                a.sacrifice_subtype = Some("Food");
                a.sacrifice_subtype_count = 1;
            },
        ),
        "Cinderhaze Wretch" => s(
            &["{T}: Target player discards a card. Activate only during your turn.", "Put a -1/-1 counter on this creature: Untap this creature."],
            |d, _| {
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]);
                d.activated[n].your_turn_only = true;
                untap_for_counter(d);
            },
        ),
        "Clock of Omens" => s(&["Tap two untapped artifacts you control: Untap target artifact."], |d, _| {
            let n = activated(d, "", false, vec![ARTIFACT], vec![Effect::UntapTarget(0)]);
            d.activated[n].tap_named_permanent = Some(Filter { controller: Controller::You, ..ARTIFACT });
            d.activated[n].tap_named_count = 2;
            d.activated[n].tap_named_includes_source = true; // the Clock is an artifact too
        }),
        "Corrupted Conviction" => s(
            &["As an additional cost to cast this spell, sacrifice a creature.", "Draw two cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Dark Confidant" => s(
            &["At the beginning of your upkeep, reveal the top card of your library and put that card into your hand. You lose life equal to its mana value."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::RevealTopToHandLoseManaValue]),
        ),
        "Dina, Soul Steeper" => s(
            &["Whenever you gain life, each opponent loses 1 life.", "{1}, Sacrifice another creature: Dina gets +X/+0 until end of turn, where X is the sacrificed creature's power."],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
                let n = activated(d, "{1}", false, vec![], vec![gr(GrowPdEffect::PumpSelfBySacrificedPower)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Doomwake Giant" => s(
            &["Constellation \u{2014} Whenever this creature or another enchantment you control enters, creatures your opponents control get -1/-1 until end of turn."],
            |d, _| on(d, When::EnchantmentYouControlEnters, vec![], vec![gr(GrowPdEffect::OpponentsCreaturesGet(-1, -1))]),
        ),
        "Duneblast" => s(&["Choose up to one creature. Destroy the rest."], |d, _| {
            spell(d, vec![], vec![gr(GrowPdEffect::KeepOneDestroyRest)]);
        }),
        "Evolutionary Leap" => s(
            &["{G}, Sacrifice a creature: Reveal cards from the top of your library until you reveal a creature card. Put that card into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                let n = activated(d, "{G}", false, vec![], vec![Effect::RevealUntilCreature]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Experimental Confectioner" => s(
            &["When this creature enters, create a Food token.", "Whenever you sacrifice a Food, create a 1/1 black Rat creature token with \"This token can't block.\""],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let rat = Effect::CreateToken { who: Who::You, def: t.rat_cant_block, n: 1 };
                on(d, When::YouSacrificeSubtype("Food"), vec![], vec![rat]);
            },
        ),
        "Gerrard's Hourglass Pendant" => s(
            &[
                "If a player would begin an extra turn, that player skips that turn instead.",
                "{4}, {T}, Exile Gerrard's Hourglass Pendant: Return to the battlefield tapped all artifact, creature, enchantment, and land cards in your graveyard that were put there from the battlefield this turn.",
            ],
            |d, _| {
                d.gr_pd.players_skip_extra_turns = true;
                let n = activated(d, "{4}", true, vec![], vec![gr(GrowPdEffect::ReturnPermanentsDiedThisTurnTapped)]);
                d.activated[n].exile_self = true;
            },
        ),
        "Ghoulish Procession" => s(
            &["Whenever one or more nontoken creatures die, create a 2/2 black Zombie creature token with decayed. This ability triggers only once each turn."],
            |d, t| {
                d.gr_pd.nontoken_creatures_die_once_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie_decayed, n: 1 }]);
            },
        ),
        "Grinding Station" => s(
            &["{T}, Sacrifice an artifact: Target player mills three cards.", "Whenever an artifact enters, you may untap this artifact."],
            |d, _| {
                let n = activated(d, "", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
                d.activated[n].sacrifice_artifact = true;
                d.gr_pd.artifact_enters_trigger = Some(d.triggers.len() as u8); // anyone's (game/gr_pd.rs)
                may(d, When::Never, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Ichor Wellspring" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        "Innocent Blood" => s(&["Each player sacrifices a creature of their choice."], |d, _| {
            spell(d, vec![], vec![
                Effect::SacrificeCreatures { who: Who::You, n: 1 },
                Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 },
            ]);
        }),
        "Into the Pit" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast spells from the top of your library by sacrificing a nonland permanent in addition to paying their other costs.",
            ],
            |d, _| d.gr_pd.top_spells_sacrificing_nonland = true, // game/gr_pd.rs; the look is open information
        ),
        "Jennifer Walters // The Sensational She-Hulk" => s(
            &[
                "Your opponents can't cast spells during your turn.",
                "{3}{G}{W}{W}: Transform Jennifer Walters. Activate only as a sorcery.",
                "Back: Your opponents can't cast spells during your turn.",
                "Back: Whenever a creature you control is dealt damage, you may have The Sensational She-Hulk deal that much damage to any target. Do this only once each turn.",
            ],
            |d, _| {
                d.opponents_cant_cast_your_turn = true;
                let n = activated(d, "{3}{G}{W}{W}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sorcery = true;
                let cost = d.cost;
                let b = d.back.as_mut().expect("The Sensational She-Hulk");
                b.cost = cost; // turned over, never cast: the front's mana value (CR 712.8e)
                b.opponents_cant_cast_your_turn = true;
                b.gr_pd.your_creature_dealt_damage_trigger = Some(b.triggers.len() as u8);
                may(b, When::Never, vec![Filter::ANY], vec![gr(GrowPdEffect::DamageAmountToTarget(0))]);
            },
        ),
        "Karn, the Great Creator" => s(
            &[
                "Activated abilities of artifacts your opponents control can't be activated.",
                "+1: Until your next turn, up to one target noncreature artifact becomes an artifact creature with power and toughness each equal to its mana value.",
                "\u{2212}2: You may reveal an artifact card you own from outside the game or choose a face-up artifact card you own in exile. Put that card into your hand.",
            ],
            |d, _| {
                d.gr_pd.opponents_artifact_abilities_stopped = true;
                let noncreature_artifact = Filter { noncreature: true, ..ARTIFACT };
                loyalty(d, 1, up_to(vec![noncreature_artifact], vec![gr(GrowPdEffect::ArtifactBecomesCreatureMv(0))]));
                loyalty(d, -2, Ability::new(vec![], vec![gr(GrowPdEffect::ExiledArtifactToHand)]));
            },
        ),
        "Lesser Masticore" => s(
            &["As an additional cost to cast this spell, discard a card.", "{4}: This creature deals 1 damage to target creature.", "Persist"],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Discard);
                activated(d, "{4}", false, vec![CREATURE], vec![damage(1, Recipient::Target(0))]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Life // Death" => s(
            &[
                "All lands you control become 1/1 creatures until end of turn. They're still lands.",
                "Split: Return target creature card from your graveyard to the battlefield. You lose life equal to its mana value.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::LandsBecomeCreaturesEot { power: 1, toughness: 1 }]);
                let card = graveyard_cards(true, Controller::You);
                omen(d, Ability::new(vec![card], vec![gr(GrowPdEffect::ReanimateLoseManaValue(0))]));
            },
        ),
        "Meren of Clan Nel Toth" => s(
            &[
                "Whenever another creature you control dies, you get an experience counter.",
                "At the beginning of your end step, choose target creature card in your graveyard. If that card's mana value is less than or equal to the number of experience counters you have, return it to the battlefield. Otherwise, put it into your hand.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlDies, vec![], vec![gr(GrowPdEffect::ExperienceCounter)]);
                let card = graveyard_cards(true, Controller::You);
                on(d, When::EndStep { your_turn_only: true }, vec![card], vec![gr(GrowPdEffect::ReanimateIfExperienceElseHand(0))]);
            },
        ),
        "Midnight Reaper" => s(
            &["Whenever a nontoken creature you control dies, this creature deals 1 damage to you and you draw a card."],
            |d, _| {
                let effects = vec![damage(1, Recipient::You), draw(1)];
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], effects.clone());
                on(d, When::Dies, vec![], effects); // itself, a nontoken creature you control
            },
        ),
        "Mindslicer" => s(&["When this creature dies, each player discards their hand."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(0)]);
        }),
        "Monumental Corruption" => s(
            &["Target player draws X cards and loses X life, where X is the number of artifacts you control."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![gr(GrowPdEffect::DrawLosePerYourArtifact(0))]),
        ),
        "Ninja Pizza" => s(
            &[
                "Foods you control have \"{T}, Sacrifice this artifact: Add one mana of any color.\"",
                "At the beginning of your second main phase, create a Food token.",
            ],
            |d, t| {
                d.gr_pd.foods_tap_any_color = true;
                on(d, When::PostcombatMainYourTurn, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
            },
        ),
        "Oswald Fiddlebender" => s(
            &["Magical Tinkering \u{2014} {W}, {T}, Sacrifice an artifact: Search your library for an artifact card with mana value equal to 1 plus the sacrificed artifact's mana value, put it onto the battlefield, then shuffle. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{W}", true, vec![], vec![gr(GrowPdEffect::SearchArtifactOneMoreThanSacrificed)]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].victim_in_extra = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Putrid Goblin" => s(&["Persist"], |d, _| on(d, When::Dies, vec![], vec![Effect::Persist])),
        "Samwise Gamgee" => s(
            &[
                "Whenever another nontoken creature you control enters, create a Food token.",
                "Sacrifice three Foods: Return target historic card from your graveyard to your hand.",
            ],
            |d, t| {
                on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let historic = Filter { grpd_historic_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "", false, vec![historic], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_subtype = Some("Food");
                d.activated[n].sacrifice_subtype_count = 3;
            },
        ),
        "Sarinth Steelseeker" => s(
            &["Whenever an artifact you control enters, look at the top card of your library. If it's a land card, you may reveal it and put it into your hand. If you don't put the card into your hand, you may put it into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 1, pick: Pick::Land, chosen_to: LookTo::Hand, rest_to: LookRest::MayGraveyard };
                on(d, When::ArtifactYouControlEnters, vec![], vec![look]);
            },
        ),
        "Seedtime" => s(
            &["Cast this spell only during your turn.", "Take an extra turn after this one if an opponent cast a blue spell this turn."],
            |d, _| {
                d.gr_pd.cast_only_your_turn = true;
                spell(d, vec![], vec![gr(GrowPdEffect::ExtraTurnIfOpponentCastBlue)]);
            },
        ),
        "Sephiroth's Intervention" => s(&["Destroy target creature. You gain 2 life."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), gain(2)]);
        }),
        "Shadowheart, Dark Justiciar" => s(
            &["{1}{B}, {T}, Sacrifice another creature: Draw X cards, where X is that creature's power.", "Choose a Background"],
            |d, _| {
                // "Choose a Background" is a deck-building rule (`commander_deck_problems_for`).
                let n = activated(d, "{1}{B}", true, vec![], vec![Effect::LaneLpPd(LpPdEffect::DrawSacrificedPower)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Sifter of Skulls" => s(
            &[
                "Devoid",
                "Whenever another nontoken creature you control dies, create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                let scion = Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![scion]);
            },
        ),
        "Solitude" => s(
            &[
                "When this creature enters, exile up to one other target creature. That creature's controller gains life equal to its power.",
                "Evoke\u{2014}Exile a white card from your hand.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::ExileControllerGainsPower(0)]) });
                d.mana_ext.pitch_with_life = Some((0, 0)); // a white card, no life
                d.mana_ext.evoke = true;
                d.mana_ext.evoke_by_pitch = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Starfield Shepherd" => s(
            &[
                "When this creature enters, search your library for a basic Plains card or a creature card with mana value 1 or less, reveal it, put it into your hand, then shuffle.",
                "Warp {1}{W}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::GrPdBasicPlainsOrCreatureMvAtMostOne, SearchTo::Hand)]);
                d.warp = ManaCost::parse("{1}{W}");
            },
        ),
        "Strength of the Harvest // Haven of the Harvest" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 for each creature and/or enchantment you control.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {G} or {W}.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::GrPdCreatureOrEnchantmentYouControl);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Haven of the Harvest");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
            },
        ),
        "Tarrian's Journal // The Tomb of Aclazotz" => s(
            &[
                "{T}, Sacrifice another artifact or creature: Draw a card. Activate only as a sorcery.",
                "{2}, {T}, Discard your hand: Transform Tarrian's Journal.",
                "Back: {T}: Add {B}.",
                "Back: {T}: You may cast a creature spell from your graveyard this turn. If you do, it enters with a finality counter on it and is a Vampire in addition to its other types.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
                d.activated[n].sorcery = true;
                let m = activated(d, "{2}", true, vec![], vec![Effect::TransformSelf]);
                d.activated[m].discard_hand = true;
                let b = d.back.as_mut().expect("The Tomb of Aclazotz");
                b.mana = Some(ManaSource::of(&[Color::Black]));
                activated(b, "", true, vec![], vec![gr(GrowPdEffect::TombCreatureFromGraveyardThisTurn)]);
            },
        ),
        "Teshar, Ancestor's Apostle" => s(
            &["Whenever you cast a historic spell, return target creature card with mana value 3 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                on(d, When::LpPcYouCastHistoric, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Tezzeret, Cruel Captain" => s(
            &[
                "Whenever an artifact you control enters, put a loyalty counter on Tezzeret.",
                "0: Untap target artifact or creature. If it's an artifact creature, put a +1/+1 counter on it.",
                "\u{2212}3: Search your library for an artifact card with mana value 1 or less, reveal it, put it into your hand, then shuffle.",
                "\u{2212}7: You get an emblem with \"At the beginning of combat on your turn, put three +1/+1 counters on target artifact you control. If it's not a creature, it becomes a 0/0 Robot artifact creature.\"",
            ],
            |d, _| {
                on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::LoyaltySelf(1)]);
                let target = Filter { players: false, planeswalkers: false, artifacts: true, ..Filter::ANY };
                loyalty(d, 0, Ability::new(vec![target], vec![gr(GrowPdEffect::UntapCounterIfArtifactCreature(0))]));
                loyalty(d, -3, Ability::new(vec![], vec![search(SearchFor::LpPaArtifactMvAtMost(1), SearchTo::Hand)]));
                let n = d.triggers.len();
                let yours = Filter { controller: Controller::You, ..ARTIFACT };
                on(d, When::Never, vec![yours], vec![gr(GrowPdEffect::ThreeCountersRobot(0))]);
                let emblem = Effect::Emblem(EmblemKind::Triggered { when: When::BeginCombatYourTurn, trigger: n });
                loyalty(d, -7, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Thran Vigil" => s(
            &["Whenever one or more artifact and/or creature cards leave your graveyard during your turn, put a +1/+1 counter on target creature you control."],
            |d, _| {
                d.gr_pd.artifact_or_creature_cards_leave_graveyard_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![YOUR_CREATURE_ONLY], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Tower of the Magistrate" => s(
            &["{T}: Add {C}.", "{1}, {T}: Target creature gains protection from artifacts until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![CREATURE], vec![Effect::ProtectionFromCardTypeEot { slot: Some(0), kind: 0 }]);
            },
        ),
        "Tragic Slip" => s(
            &["Target creature gets -1/-1 until end of turn.", "Morbid \u{2014} That creature gets -13/-13 until end of turn instead if a creature died this turn."],
            |d, _| spell(d, vec![CREATURE], vec![gr(GrowPdEffect::TragicSlip(0))]),
        ),
        "Umbral Collar Zealot" => s(&["Sacrifice another creature or artifact: Surveil 1."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::Surveil { n: 1 }]);
            d.activated[n].sacrifice_artifact_or_creature = true;
            d.activated[n].sacrifice_another = true;
        }),
        "Village Rites" => s(
            &["As an additional cost to cast this spell, sacrifice a creature.", "Draw two cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Vivien on the Hunt" => s(
            &[
                "+2: You may sacrifice a creature. If you do, search your library for a creature card with mana value equal to 1 plus the sacrificed creature's mana value, put it onto the battlefield, then shuffle.",
                "+1: Mill five cards, then put any number of creature cards milled this way into your hand.",
                "\u{2212}1: Create a 4/4 green Rhino Warrior creature token.",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![gr(GrowPdEffect::MaySacrificeCreatureSearchOneMore)]));
                loyalty(d, 1, Ability::new(vec![], vec![gr(GrowPdEffect::MillFiveCreaturesToHand)]));
                let rhino = Effect::CreateToken { who: Who::You, def: t.grown("rhino_warrior_4_4_green"), n: 1 };
                loyalty(d, -1, Ability::new(vec![], vec![rhino]));
            },
        ),
        "Yenna, Redtooth Regent" => s(
            &["{2}, {T}: Choose target enchantment you control that doesn't have the same name as another permanent you control. Create a token that's a copy of it, except it isn't legendary. If the token is an Aura, untap Yenna, then scry 2. Activate only as a sorcery."],
            |d, _| {
                let yours = Filter { controller: Controller::You, grpd_unique_name: true, ..ENCHANTMENT };
                let n = activated(d, "{2}", true, vec![yours], vec![gr(GrowPdEffect::YennaCopy(0))]);
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

/// The cards this file scripts (tests/pg_grow_r8_pd.rs checks each is supported).
pub const PG_GROW_R8_PD_SCRIPTED: &[&str] = &[
    "Activated Sleeper",
    "Ajani's Chosen",
    "Barrenton Medic",
    "Bloodsoaked Champion",
    "Bone Shards",
    "Cauldron Familiar",
    "Cinderhaze Wretch",
    "Clock of Omens",
    "Corrupted Conviction",
    "Dark Confidant",
    "Dina, Soul Steeper",
    "Doomwake Giant",
    "Duneblast",
    "Evolutionary Leap",
    "Experimental Confectioner",
    "Gerrard's Hourglass Pendant",
    "Ghoulish Procession",
    "Grinding Station",
    "Ichor Wellspring",
    "Innocent Blood",
    "Into the Pit",
    "Jennifer Walters // The Sensational She-Hulk",
    "Karn, the Great Creator",
    "Lesser Masticore",
    "Life // Death",
    "Meren of Clan Nel Toth",
    "Midnight Reaper",
    "Mindslicer",
    "Monumental Corruption",
    "Ninja Pizza",
    "Oswald Fiddlebender",
    "Putrid Goblin",
    "Samwise Gamgee",
    "Sarinth Steelseeker",
    "Seedtime",
    "Sephiroth's Intervention",
    "Shadowheart, Dark Justiciar",
    "Sifter of Skulls",
    "Solitude",
    "Starfield Shepherd",
    "Strength of the Harvest // Haven of the Harvest",
    "Tarrian's Journal // The Tomb of Aclazotz",
    "Teshar, Ancestor's Apostle",
    "Tezzeret, Cruel Captain",
    "Thran Vigil",
    "Tower of the Magistrate",
    "Tragic Slip",
    "Umbral Collar Zealot",
    "Village Rites",
    "Vivien on the Hunt",
    "Yenna, Redtooth Regent",
];
