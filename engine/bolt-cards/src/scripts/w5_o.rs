//! Cards push 5, lane O: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_o.rs.
#![allow(unused_imports)]

use std::sync::Arc;

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    LpOEffect, LpPdEffect, MpPaEffect, W3cFEffect, W4cP2Gives, W4cP2Who, W4cP910At, W4cP910What, W4cP910When,
};

const TREASURES: N = N::Permanents(
    W::You,
    What {
        subtypes: &["Treasure"],
        ..What::ANY
    },
);

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// Exalted as a granted trigger, as Merchant of Truth's (w4_c_p2).
fn exalted() -> Arc<W4cP2Gives> {
    W4cP2Gives::trigger(When::YouAttack, vec![], vec![Effect::Exalted])
}

/// Outlast, as Ainok Bond-Kin's (w3_l6).
fn outlast(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, true, vec![], vec![Effect::CountersSelf { n: 1 }]);
    d.activated[n].sorcery = true;
}

/// Impending N, as Overlord of the Mistmoors' (w3_d6).
fn impending(d: &mut CardDef, n: u8, cost: &str) {
    d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
        mana: ManaCost::parse(cost).expect("cost"),
        ..Default::default()
    });
    d.lp_pa.impending = n;
    let tick = Effect::LaneLpPa(bolt_core::LpPaEffect::RemoveTimeCounterSelf);
    let end = When::EndStep { your_turn_only: true };
    conditional(d, end, Condition::LpPaSourceHasTimeCounter, vec![], vec![tick]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rashel, Fist of Torm" => s(&["Auras you control have exalted."], |d, _| {
            d.mana_ext.w4c_p2.grant(W4cP2Who::yours("Aura"), exalted());
        }),
        // Saryth's tapped-creature scope, with hexproof.
        "The Wandering Rescuer" => s(&["Convoke", "Other tapped creatures you control have hexproof."], |d, _| {
            d.mana_ext.convoke = true;
            static_on(d, Scope::OtherYourTappedCreatures, false, Keywords::HEXPROOF);
        }),
        "Overlord of the Floodpits" => s(
            &[
                "Impending 4\u{2014}{1}{U}{U}",
                "Whenever this permanent enters or attacks, draw two cards, then discard a card.",
            ],
            |d, _| {
                impending(d, 4, "{1}{U}{U}");
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![draw(2), discard(1)]);
                }
            },
        ),
        "Ral's Reinforcements" => s(&["Create two 1/1 blue and red Elemental creature tokens."], |d, t| {
            let def = t.grown("elemental_1_1_blue_red");
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
        }),
        // As Archetype of Aggression, with first strike.
        "Archetype of Courage" => s(
            &[
                "Creatures you control have first strike.",
                "Creatures your opponents control lose first strike and can't have or gain first strike.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::FIRST_STRIKE);
                d.lp_pb.g9_opp_lose = Keywords::FIRST_STRIKE;
            },
        ),
        // Fatehold Charm's second mode.
        "Unsubstantiate" => s(&["Return target spell or creature to its owner's hand."], |d, _| {
            let spell_or_creature = Filter {
                players: false,
                planeswalkers: false,
                spells: true,
                ..Filter::ANY
            };
            spell(d, vec![spell_or_creature], vec![Effect::BounceSpellOrPermanent(0)]);
        }),
        "Glistener Elf" => s(&["Infect"], |d, _| d.infect = true),
        "Gilded Pinions" => s(
            &[
                "When this Equipment enters, create a Treasure token.",
                "Equipped creature has flying.",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                attached(d, false, 0, 0, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        // Afterlife as Tithe Taker's.
        "Orzhov Enforcer" => s(&["Afterlife 1"], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 }]);
        }),
        "Knight of Dawn's Light" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "{1}{W}: This creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                activated(d, "{1}{W}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Mer-Ek Nightblade" => s(
            &["Outlast {B}", "Each creature you control with a +1/+1 counter on it has deathtouch."],
            |d, _| {
                outlast(d, "{B}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::DEATHTOUCH);
            },
        ),
        // Advanced Reconstruction's level-2 trigger, always on.
        "Fuming Effigy" => s(
            &["Whenever one or more cards leave your graveyard, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::CardsLeaveYourGraveyard, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        // Omnath, Locus of the Roil's count, of Mountains (any permanent with the subtype).
        "Spawn of Thraxes" => s(
            &["When this creature enters, it deals damage to any target equal to the number of Mountains you control."],
            |d, _| {
                let hit = Effect::DamagePerYouControlSubtype { subtype: "Mountain", slot: 0 };
                on(d, When::Enters, vec![Filter::ANY], vec![hit]);
            },
        ),
        // Kodama's Reach's two searches, of basic lands and/or Gates (Circuitous Route's).
        "Navigation Orb" => s(
            &["{2}, {T}, Sacrifice this artifact: Search your library for up to two basic land cards and/or Gate cards, reveal those cards, put one onto the battlefield tapped and the other into your hand, then shuffle."],
            |d, _| {
                let what = SearchFor::BasicLandOrGate;
                let effects = vec![search(what, SearchTo::Battlefield { tapped: true }), search(what, SearchTo::Hand)];
                let n = activated(d, "{2}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Entwine as Rude Awakening's: the third mode is both.
        "Journey of Discovery" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Search your library for up to two basic land cards, reveal them, put them into your hand, then shuffle.",
                "\u{2022} You may play up to two additional lands this turn.",
                "Entwine {2}{G}",
            ],
            |d, _| {
                let fetch = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 2, kicked_n: None };
                let lands = [Effect::ExtraLandThisTurn, Effect::ExtraLandThisTurn];
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![fetch]),
                        Ability::new(vec![], lands.to_vec()),
                        Ability::new(vec![], vec![fetch, lands[0], lands[1]]),
                    ],
                );
                d.entwine = ManaCost::parse("{2}{G}");
            },
        ),
        // Conjured Currency's exchange, as an activated ability; the Totem can target itself.
        "Avarice Totem" => s(&["{5}: Exchange control of this artifact and target nonland permanent."], |d, _| {
            activated(d, "{5}", false, vec![NONLAND], vec![Effect::LaneLpPd(LpPdEffect::ExchangeSourceWith(0))]);
        }),
        // Each attacker's defending player is the trigger's player (game/w4c_p910.rs).
        "Campaign of Vengeance" => s(
            &["Whenever a creature you control attacks, defending player loses 1 life and you gain 1 life."],
            |d, _| {
                let when = When::W4cP910(W4cP910When::Attacks {
                    yours: true,
                    at: W4cP910At::Anything,
                    what: W4cP910What::Any,
                    another: false,
                });
                let effects = vec![
                    Effect::LoseLife { who: Who::OpponentThatPlayer, n: 1 },
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, when, vec![], effects);
            },
        ),
        // Juggernaut's blocking restriction; survival as Kona's.
        "Cynical Loner" => s(
            &[
                "This creature can't be blocked by Glimmers.",
                "Survival \u{2014} At the beginning of your second main phase, if this creature is tapped, you may search your library for a card, put it into your graveyard, then shuffle.",
            ],
            |d, _| {
                d.not_blocked_by = Some("Glimmer");
                let entomb = search(SearchFor::Any, SearchTo::Graveyard);
                conditional(d, When::PostcombatMainYourTurn, Condition::SourceTapped, vec![], vec![entomb]);
                d.triggers.last_mut().expect("just added").ability.optional = true;
            },
        ),
        "Lieutenant Kirtar" => s(&["{1}{W}, Sacrifice Lieutenant Kirtar: Exile target attacking creature."], |d, _| {
            let attacker = Filter { attacking: true, ..CREATURE };
            let n = activated(d, "{1}{W}", false, vec![attacker], vec![Effect::Exile(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Voltaic Servant" => s(&["At the beginning of your end step, untap target artifact."], |d, _| {
            on(d, When::EndStep { your_turn_only: true }, vec![ARTIFACT], vec![Effect::UntapTarget(0)]);
        }),
        // The life loss first, so "its controller" is the last-known controller (CR 608.2h): bounce
        // first would charge a stolen permanent's owner (move_to resets controller). Known gap: the
        // permanent is still there during the loss, so its own static can change it (Platinum
        // Emperion); exact needs a core last-known controller. Transmute as Perplex's.
        "Clutch of the Undercity" => s(
            &["Return target permanent to its owner's hand. Its controller loses 3 life.", "Transmute {1}{U}{B}"],
            |d, _| {
                spell(d, vec![PERMANENT], vec![Effect::LoseLife { who: Who::ControllerOf(0), n: 3 }, Effect::Bounce(0)]);
                let n = activated(d, "{1}{U}{B}", false, vec![], vec![search(SearchFor::ManaValue(4), SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Levitation" => s(&["Creatures you control have flying."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::FLYING);
        }),
        "Vitalizing Wind" => s(&["Creatures you control get +7/+7 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 7, toughness: 7 }]);
        }),
        "Gold Pan" => s(
            &["When this Equipment enters, create a Treasure token.", "Equipped creature gets +1/+1.", "Equip {1}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                attached(d, false, 1, 1, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Chaplain's Blessing" => s(&["You gain 5 life."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
        }),
        "Vryn Wingmare" => s(&["Noncreature spells cost {1} more to cast."], |d, _| {
            d.mana_ext.noncreature_spell_tax = 1;
        }),
        "Sheltering Light" => s(&["Target creature gains indestructible until end of turn. Scry 1."], |d, _| {
            let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
            spell(d, vec![CREATURE], vec![grant, Effect::Scry { n: 1 }]);
        }),
        "Persistent Specimen" => s(&["{2}{B}: Return this card from your graveyard to the battlefield tapped."], |d, _| {
            let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
            d.activated[n].from_graveyard = true;
        }),
        // Kokusho's drain, for 3.
        "Blood Tithe" => s(&["Each opponent loses 3 life. You gain life equal to the life lost this way."], |d, _| {
            let gain = Effect::LaneMpPa(MpPaEffect::GainLifeLostByEachOpponent(3));
            spell(d, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, gain]);
        }),
        "Venomous Changeling" => s(&["Changeling"], |d, _| d.changeling = true),
        // Exploit as Sidisi, Undead Vizier's; the return as Zealous Lorecaster's.
        "Repository Skaab" => s(
            &["Exploit", "When this creature exploits a creature, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| {
                on(d, When::W3cFExploitEnters, vec![], vec![Effect::LaneW3cF(W3cFEffect::Exploit)]);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::W3cFExploits, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // Relentless Drednok's graveyard ability.
        "Faerie Dreamthief" => s(
            &["When this creature enters, surveil 1.", "{2}{B}, Exile this card from your graveyard: You draw a card and you lose 1 life."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                let n = activated(d, "{2}{B}", false, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // Fleeting Effigy's return; channel as Mnemonic Sphere's.
        "Reinforced Ronin" => s(
            &["At the beginning of your end step, return this creature to its owner's hand.", "Channel \u{2014} {1}{R}, Discard this card: Draw a card."],
            |d, _| {
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::BounceSelf]);
                let n = activated(d, "{1}{R}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Archwing Dragon" => s(&["At the beginning of the end step, return this creature to its owner's hand."], |d, _| {
            on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::BounceSelf]);
        }),
        "Marshal of Zhalfir" => s(&["Other Knights you control get +1/+1.", "{W}{U}, {T}: Tap another target creature."], |d, _| {
            lord(d, "Knight");
            activated(d, "{W}{U}", true, vec![Filter { other: true, ..CREATURE }], vec![Effect::Tap(0)]);
        }),
        // Pacifism's restriction; Redemption Arc's exile.
        "Cooped Up" => s(
            &["Enchant creature", "Enchanted creature can't attack or block.", "{2}{W}: Exile enchanted creature."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::NONE);
                d.zones.enchanted_cant_attack_or_block = true;
                activated(d, "{2}{W}", false, vec![], vec![Effect::LaneLpO(LpOEffect::ExileEnchanted)]);
            },
        ),
        "Mana Geode" => s(&["When this artifact enters, scry 1.", "{T}: Add one mana of any color."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        // Wood Elves' search, optional.
        "Silverglade Elemental" => s(
            &["When this creature enters, you may search your library for a Forest card, put that card onto the battlefield, then shuffle."],
            |d, _| {
                let forest = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
                may(d, When::Enters, vec![], vec![search(forest, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        // Merciless Executioner's.
        "Slum Reaper" => s(&["When this creature enters, each player sacrifices a creature of their choice."], |d, _| {
            let effects = vec![
                Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 1 },
                Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 1 },
            ];
            on(d, When::Enters, vec![], effects);
        }),
        // Mother of Runes' protection, then a draw.
        "Shelter" => s(
            &["Target creature you control gains protection from the color of your choice until end of turn.", "Draw a card."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0)), draw(1)]),
        ),
        "Dawntreader Elk" => s(
            &["{G}, Sacrifice this creature: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let n = activated(d, "{G}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Sautekh Immortal's.
        "Bloodcrazed Paladin" => s(&["This creature enters with a +1/+1 counter on it for each creature that died this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            d.subsystems.w3c_a.enters_counters = Some(N::CreaturesDied(W::Everyone, false));
        }),
        // Offer Immortality's.
        "Horrid Vigor" => s(&["Target creature gains deathtouch and indestructible until end of turn."], |d, _| {
            let k = Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: k }]);
        }),
        // Forbidden Alchemy's look.
        "Commune with Evil" => s(
            &["Look at the top four cards of your library. Put one of them into your hand and the rest into your graveyard. You gain 3 life."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                spell(d, vec![], vec![look, Effect::GainLife { who: Who::You, n: 3 }]);
            },
        ),
        "Defy Gravity" => s(&["Target creature gains flying until end of turn.", "Flashback {U}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
            d.flashback = ManaCost::parse("{U}");
        }),
        // Ancestors' Aid's.
        "Sudden Breakthrough" => s(
            &["Target creature gets +2/+0 and gains first strike until end of turn.", "Create a Treasure token."],
            |d, t| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                    Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Resurrection" => s(&["Return target creature card from your graveyard to the battlefield."], |d, _| {
            spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
        }),
        // Hydra Omnivore's trigger.
        "Amarant Coral" => s(
            &[
                "Amarant Coral attacks each combat if able.",
                "No Mercy \u{2014} Whenever Amarant Coral deals combat damage to an opponent, it deals that much damage to each other opponent.",
            ],
            |d, _| {
                d.must_attack = true;
                let rest = Effect::LaneMpPd(bolt_core::MpPdEffect::ThatMuchToEachOtherOpponent);
                on(d, When::MpPdDealsCombatDamageToOpponent, vec![], vec![rest]);
            },
        ),
        // Bighorner Rancher's count.
        "Flourishing Hunter" => s(
            &["When this creature enters, you gain life equal to the greatest toughness among other creatures you control."],
            |d, _| {
                let x = N::Greatest(Stat::Toughness, W::You, What::CREATURE.other());
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(x, Do::GainLife(W::You)).effect()]);
            },
        ),
        // Orcish Siegemaster's count, of the others.
        "Tuya Bearclaw" => s(
            &["Whenever Tuya Bearclaw attacks, it gets +X/+X until end of turn, where X is the greatest power among other creatures you control."],
            |d, _| {
                let x = N::Greatest(Stat::Power, W::You, What::CREATURE.other());
                let pump = Do::Pump { on: On::Source, power: 1, toughness: 1 };
                on(d, When::Attacks, vec![], vec![W3cAEffect::Run(x, pump).effect()]);
            },
        ),
        // One X, kept (W3cAEffect::Keep).
        "Minions' Murmurs" => s(
            &["You draw X cards and you lose X life, where X is the number of creatures you control."],
            |d, _| {
                let effects = vec![
                    W3cAEffect::Keep(N::Permanents(W::You, What::CREATURE)).effect(),
                    W3cAEffect::Run(N::Kept, Do::Draw(W::You)).effect(),
                    W3cAEffect::Run(N::Kept, Do::LoseLife(W::You)).effect(),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Martyr for the Cause" => s(&["When this creature dies, proliferate."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Proliferate]);
        }),
        "Courage in Crisis" => s(&["Put a +1/+1 counter on target creature, then proliferate."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::Proliferate]);
        }),
        "Temur Banner" => s(&["{T}: Add {G}, {U}, or {R}.", "{G}{U}{R}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue, Color::Red]));
            let n = activated(d, "{G}{U}{R}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Harrier Strix" => s(&["When this creature enters, tap target permanent.", "{2}{U}: Draw a card, then discard a card."], |d, _| {
            on(d, When::Enters, vec![PERMANENT], vec![Effect::Tap(0)]);
            activated(d, "{2}{U}", false, vec![], vec![draw(1), discard(1)]);
        }),
        "Network Disruptor" => s(&["When this creature enters, tap target permanent."], |d, _| {
            on(d, When::Enters, vec![PERMANENT], vec![Effect::Tap(0)]);
        }),
        "Guiding Bolt" => s(&["Destroy target creature with power 4 or greater.", "Scry 2."], |d, _| {
            let big = Filter { creature_min_power: Some(4), ..CREATURE };
            spell(d, vec![big], vec![Effect::Destroy(0), Effect::Scry { n: 2 }]);
        }),
        "Short Bow" => s(&["Equipped creature gets +1/+1 and has reach and vigilance.", "Equip {1}"], |d, _| {
            attached(d, false, 1, 1, Keywords::REACH.with(Keywords::VIGILANCE));
            equip(d, "{1}");
        }),
        // Ferocity of the Hunt's return.
        "Fungal Fortitude" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+0.",
                "When enchanted creature dies, return it to the battlefield tapped under its owner's control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 0, Keywords::NONE);
                d.lp_pa.ghostform_trigger = Some(0);
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::ReturnExtraTapped)]);
            },
        ),
        "Waterfront District" => s(
            &["This land enters tapped.", "{T}: Add {U} or {B}.", "{2}{U}{B}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
                let n = activated(d, "{2}{U}{B}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Unearth as Royal Warden's.
        "Combat Courier" => s(&["{2}, Sacrifice this creature: Draw a card.", "Unearth {U}"], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
            let n = activated(d, "{U}", false, vec![], vec![Effect::Unearth]);
            d.activated[n].from_graveyard = true;
            d.activated[n].sorcery = true;
        }),
        // Banshee of the Dread Choir's discard (the player it hit); Frostbite Pyromental's sacrifice.
        "Lightning Skelemental" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player discards two cards.",
                "At the beginning of the end step, sacrifice this creature.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 2 }]);
                d.mp_pb.that_player = true;
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Copper Tablet" => s(
            &["At the beginning of each player's upkeep, this artifact deals 1 damage to that player."],
            |d, _| {
                let hit = W3cAEffect::Run(N::Fixed(1), Do::Damage(To::Players(W::Active))).effect();
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![hit]);
            },
        ),
        "Black Market Tycoon" => s(
            &[
                "At the beginning of your upkeep, this creature deals 2 damage to you for each Treasure you control.",
                "{T}: Create a Treasure token.",
            ],
            |d, t| {
                let hit = W3cAEffect::Run(N::Times(2, &TREASURES), Do::Damage(To::Players(W::You))).effect();
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![hit]);
                activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            },
        ),
        // Naga Fleshcrafter's.
        "Clone" => s(&["You may have this creature enter as a copy of any creature on the battlefield."], |d, _| {
            d.enter_as_copy = true;
        }),
        // Mishra's Factory's, with Foundry's costs.
        "Mishra's Foundry" => s(
            &[
                "{T}: Add {C}.",
                "{2}: This land becomes a 2/2 Assembly-Worker artifact creature until end of turn. It's still a land.",
                "{1}, {T}: Target attacking Assembly-Worker gets +2/+2 until end of turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let become_ = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Assembly-Worker"],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: true,
                    all_creature_types: false,
                };
                activated(d, "{2}", false, vec![], vec![become_]);
                let worker = Filter { subtype: Some("Assembly-Worker"), attacking: true, ..CREATURE };
                activated(d, "{1}", true, vec![worker], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
            },
        ),
        "Guardian Idol" => s(
            &["This artifact enters tapped.", "{T}: Add {C}.", "{2}: This artifact becomes a 2/2 Golem artifact creature until end of turn."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let become_ = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Golem"],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: true,
                    all_creature_types: false,
                };
                activated(d, "{2}", false, vec![], vec![become_]);
            },
        ),
        // Umbra armor as Crab Umbra's.
        "Mammoth Umbra" => s(
            &["Enchant creature", "Enchanted creature gets +3/+3 and has vigilance.", "Umbra armor"],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 3, 3, Keywords::VIGILANCE);
                d.umbra_armor = true;
            },
        ),
        // Benthic Biomancer's adapt; Abzan Falconer's static.
        "Skatewing Spy" => s(
            &["{5}{U}: Adapt 2.", "Each creature you control with a +1/+1 counter on it has flying."],
            |d, _| {
                activated(d, "{5}{U}", false, vec![], vec![Effect::AdaptSelf(2)]);
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::FLYING);
            },
        ),
        // Vile Entomber's search, of a creature card, optional; unearth as Royal Warden's.
        "Corpse Connoisseur" => s(
            &[
                "When this creature enters, you may search your library for a creature card, put that card into your graveyard, then shuffle.",
                "Unearth {3}{B}",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::CreatureMvAtLeast(0), SearchTo::Graveyard)]);
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Buyback as Searing Touch's.
        "Mystic Speculation" => s(&["Buyback {2}", "Scry 3."], |d, _| {
            d.kicker = ManaCost::parse("{2}");
            d.zones.buyback_mana = true;
            spell(d, vec![], vec![Effect::Scry { n: 3 }]);
        }),
        "Runic Shot" => s(&["Kicker {U}", "Destroy target tapped creature. If this spell was kicked, scry 2."], |d, _| {
            let tapped = Filter { tapped_only: true, ..CREATURE };
            d.kicker = ManaCost::parse("{U}");
            spell(d, vec![tapped], vec![Effect::Destroy(0)]);
            d.kicked_spell = Some(Ability::new(vec![tapped], vec![Effect::Destroy(0), Effect::Scry { n: 2 }]));
        }),
        // Flickering Hound's blink, on attack.
        "Photon, Lady of Light" => s(
            &["Whenever Photon attacks, exile up to one other target creature you control, then return that card to the battlefield under its owner's control."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![other], vec![Effect::BlinkSlotToOwner(0)]) });
            },
        ),
        // Nephalia Smuggler's blink, of a land.
        "Ruin Ghost" => s(
            &["{W}, {T}: Exile target land you control, then return it to the battlefield under your control."],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                activated(d, "{W}", true, vec![land], vec![Effect::BlinkSlot(0)]);
            },
        ),
        "Downwind Ambusher" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Target creature an opponent controls gets -1/-1 until end of turn.",
                "\u{2022} Destroy target creature an opponent controls that was dealt damage this turn.",
            ],
            |d, _| {
                let hurt = Filter { was_dealt_damage: true, ..OPP_CREATURE };
                let modes = vec![
                    Ability::new(vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }]),
                    Ability::new(vec![hurt], vec![Effect::Destroy(0)]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        // Bottomless Pool's trigger, always on.
        "Spider-Man 2099, Miguel O'Hara" => s(
            &[
                "When Spider-Man 2099 enters, return up to one target creature to its owner's hand.",
                "Whenever one or more creatures you control deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::Bounce(0)]) });
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // Embodiment of Insight's, with trample.
        "Embodiment of Fury" => s(
            &[
                "Land creatures you control have trample.",
                "Landfall \u{2014} Whenever a land you control enters, you may have target land you control become a 3/3 Elemental creature with haste until end of turn. It's still a land.",
            ],
            |d, _| {
                static_on(d, Scope::YourLandCreatures, false, Keywords::TRAMPLE);
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                let become_ = Effect::SlotBecomesCreatureUntilEot { slot: 0, power: 3, toughness: 3, subtype: "Elemental", keywords: Keywords::HASTE };
                may(d, When::LandYouControlEnters, vec![land], vec![become_]);
            },
        ),
        "Marching Duodrone" => s(&["Whenever this creature attacks, each player creates a Treasure token."], |d, t| {
            let effects = vec![
                Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 },
                Effect::CreateToken { who: Who::EachOpponent, def: t.treasure, n: 1 },
            ];
            on(d, When::Attacks, vec![], effects);
        }),
        // W3cA's destroy, then a count of what it destroyed.
        "Overwhelming Forces" => s(
            &["Destroy all creatures target opponent controls. Draw a card for each creature destroyed this way."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let effects = vec![
                    W3cAEffect::Destroy(On::Each(W::Slot(0), What::CREATURE)).effect(),
                    W3cAEffect::Run(N::ThisWay(W::Everyone, What::CREATURE), Do::Draw(W::You)).effect(),
                ];
                spell(d, vec![opp], effects);
            },
        ),
        // Laser Screwdriver's goad, on attack.
        "Taunting Kobold" => s(&["Whenever this creature attacks, goad target creature an opponent controls."], |d, _| {
            on(d, When::Attacks, vec![OPP_CREATURE], vec![Effect::Goad(0)]);
        }),
        "Blunt the Assault" => s(
            &["You gain 1 life for each creature on the battlefield. Prevent all combat damage that would be dealt this turn."],
            |d, _| {
                let gain = W3cAEffect::Run(N::Permanents(W::Everyone, What::CREATURE), Do::GainLife(W::You)).effect();
                spell(d, vec![], vec![gain, Effect::PreventAllCombatDamageThisTurn]);
            },
        ),
        // The tapped creature's power, as it is on resolution (W3cA's Slot).
        "Brightmare" => s(
            &["When this creature enters, tap up to one target creature. You gain life equal to that creature's power."],
            |d, _| {
                let gain = W3cAEffect::Run(N::Slot(0, Stat::Power), Do::GainLife(W::You)).effect();
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::Tap(0), gain]) });
            },
        ),
        "Sadistic Hypnotist" => s(
            &["Sacrifice a creature: Target player discards two cards. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "", false, vec![Filter::PLAYER], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Starfighter Pilot's trigger, scrying.
        "Attentive Sunscribe" => s(&["Whenever this creature becomes tapped, scry 1."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        // Temporal Trespass's turn; awaken as Scatter to the Winds'.
        "Part the Waterveil" => s(&["Take an extra turn after this one. Exile Part the Waterveil.", "Awaken 6\u{2014}{6}{U}{U}{U}"], |d, _| {
            spell(d, vec![], vec![Effect::ExtraTurn, Effect::ExileSourceSpell]);
            // Awaken is cast as a {2}{U} kicker on {4}{U}{U}: the same total, {6}{U}{U}{U}.
            d.kicker = ManaCost::parse("{2}{U}");
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
            d.kicked_spell = Some(Ability::new(vec![land], vec![Effect::ExtraTurn, Effect::Awaken { slot: 0, n: 6 }, Effect::ExileSourceSpell]));
        }),
        // Ninjutsu as Ninja of the Deep Hours'; Curious Altisaur's trigger, of Ninjas.
        "Ingenious Infiltrator" => s(
            &["Ninjutsu {U}{B}", "Whenever a Ninja you control deals combat damage to a player, draw a card."],
            |d, _| {
                let n = activated(d, "{U}{B}", false, vec![], vec![Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                on(d, When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Ninja"]), vec![], vec![draw(1)]);
            },
        ),
        // Kellan, the Fae-Blooded's scale, on itself.
        "Champion of the Flame" => s(&["This creature gets +2/+2 for each Aura and Equipment attached to it."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness, st.scale) = (2, 2, Some(Scale::LpFAuraOrEquipmentAttachedToThis));
        }),
        // Collective Drone's power.
        "Shambling Suit" => s(&["Shambling Suit's power is equal to the number of artifacts and/or enchantments you control."], |d, _| {
            let n = N::Permanents(W::You, What { artifact: true, enchantment: true, ..What::ANY });
            d.subsystems.w3c_a.cda = Some((Some(n), None));
        }),
        // Bruenor Battlehammer's scale, on the equipped creature.
        "Golem-Skin Gauntlets" => s(&["Equipped creature gets +1/+0 for each Equipment attached to it.", "Equip {2}"], |d, _| {
            attached(d, false, 1, 0, Keywords::NONE);
            d.statics.last_mut().expect("just added").scale = Some(Scale::LpFEquipmentAttachedToIt);
            equip(d, "{2}");
        }),
        // Brallin's trigger, onto a Spider.
        "Lady Spider, Maybelle Reilly" => s(&["Whenever you discard a card, put a +1/+1 counter on target Spider you control."], |d, _| {
            let spider = Filter { subtype: Some("Spider"), ..YOUR_CREATURE };
            on(d, When::YouDiscard, vec![spider], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        // W3cA's destroy, then each controller's count of what it destroyed (as Overwhelming Forces).
        "Rampage of the Clans" => s(
            &["Destroy all artifacts and enchantments. For each permanent destroyed this way, its controller creates a 3/3 green Centaur creature token."],
            |d, t| {
                let ae = What { artifact: true, enchantment: true, ..What::ANY };
                let centaur = t.grown("centaur_3_3_green");
                let effects = vec![
                    W3cAEffect::Destroy(On::Each(W::Everyone, ae)).effect(),
                    W3cAEffect::Run(N::ThisWay(W::Each, ae), Do::Tokens { who: W::Everyone, def: centaur }).effect(),
                ];
                spell(d, vec![], effects);
            },
        ),
        // A spell and a permanent can't be the same target.
        "Trap Essence" => s(&["Counter target creature spell. Put two +1/+1 counters on up to one target creature."], |d, _| {
            let creature_spell = Filter { spell_creature: Some(true), ..SPELL };
            let mut a = Ability::new(vec![creature_spell, CREATURE], vec![Effect::Counter(0), Effect::Counters { slot: 1, n: 2 }]);
            a.min_targets = Some(1);
            d.spell = Some(a);
        }),
        // Terrain Generator's put.
        "Elvish Pioneer" => s(&["When this creature enters, you may put a basic land card from your hand onto the battlefield tapped."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::BasicLandFromHandTapped]);
        }),
        // Skirge Familiar's discard cost.
        "Bog Witch" => s(&["{B}, {T}, Discard a card: Add {B}{B}{B}."], |d, _| {
            let n = activated(d, "{B}", true, vec![], vec![Effect::AddMana { color: Color::Black, n: 3 }]);
            d.activated[n].discard_cost = true;
        }),
        "Soothing of Sméagol" => s(&["Return target nontoken creature to its owner's hand. The Ring tempts you."], |d, _| {
            let nontoken = Filter { nontoken: true, ..CREATURE };
            spell(d, vec![nontoken], vec![Effect::Bounce(0), Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
        }),
        // Relentless Drednok's graveyard ability.
        "Gollum's Bite" => s(
            &[
                "Target creature gets -2/-2 until end of turn.",
                "{3}{B}, Exile this card from your graveyard: The Ring tempts you. Activate only as a sorcery.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Cryogen Relic's two triggers.
        "Bilbo, Retired Burglar" => s(
            &[
                "When Bilbo enters or leaves the battlefield, the Ring tempts you.",
                "Whenever Bilbo deals combat damage to a player, create a Treasure token.",
            ],
            |d, t| {
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                on(d, When::Enters, vec![], vec![tempts]);
                on(d, When::LeavesBattlefield, vec![], vec![tempts]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            },
        ),
        // Barad-dûr's "only if a creature died this turn".
        "Undercity Scrounger" => s(&["{T}: Create a Treasure token. Activate only if a creature died this turn."], |d, t| {
            let n = activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            d.activated[n].lpa_only_if = Some(Condition::CreatureDiedThisTurn);
        }),
        // The cost and draw as BLC's Treasure version; the Map token is grown.
        "Fanatical Offering" => s(
            &["As an additional cost to cast this spell, sacrifice an artifact or creature.", "Draw two cards and create a Map token."],
            |d, t| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                spell(d, vec![], vec![draw(2), Effect::CreateToken { who: Who::You, def: t.grown("map"), n: 1 }]);
            },
        ),
        // Protection Magic's shield counter.
        "Boon of Safety" => s(&["Put a shield counter on target creature.", "Scry 1."], |d, _| {
            let shield = Effect::LaneW3cK(bolt_core::effect::W3cKEffect::ShieldCounterOnSlot(0));
            spell(d, vec![CREATURE], vec![shield, Effect::Scry { n: 1 }]);
        }),
        // Amass as pre_sb's.
        "Swarming of Moria" => s(&["Create a Treasure token.", "Amass Orcs 2."], |d, t| {
            let amass = Effect::Amass { subtype: "Orc", n: 2, def: t.orc_army };
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }, amass]);
        }),
        "Dunland Crebain" => s(&["When this creature enters, amass Orcs 2."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Amass { subtype: "Orc", n: 2, def: t.orc_army }]);
        }),
        // Skirge Familiar's discard cost, with the sacrifice.
        "Overeager Apprentice" => s(&["Discard a card, Sacrifice this creature: Add {B}{B}{B}."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Black, n: 3 }]);
            d.activated[n].discard_cost = true;
            d.activated[n].sacrifice_self = true;
        }),
        // Earthbend as Sandbenders' Storm's; Kami of Whispered Hopes' replacement.
        "Solid Ground" => s(
            &[
                "When this enchantment enters, earthbend 3.",
                "If one or more +1/+1 counters would be put on a permanent you control, that many plus one +1/+1 counters are put on it instead.",
            ],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                on(d, When::Enters, vec![land], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::Earthbend { slot: 0, n: 3 })]);
                d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::ReturnExtraTapped)]);
                d.counters_plus_one = true;
            },
        ),
        // Umbral Mantle's granted pump.
        "Dragon Mantle" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature has \"{R}: This creature gets +1/+0 until end of turn.\""],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                let n = activated(d, "{R}", false, vec![], vec![Effect::PumpAttached { power: 1, toughness: 0 }]);
                d.activated[n].granted_to_attached = true;
            },
        ),
        _ => None,
    }
}

pub const W5_O_SCRIPTED: &[&str] = &[
    "Rashel, Fist of Torm",
    "The Wandering Rescuer",
    "Overlord of the Floodpits",
    "Ral's Reinforcements",
    "Archetype of Courage",
    "Unsubstantiate",
    "Glistener Elf",
    "Gilded Pinions",
    "Orzhov Enforcer",
    "Knight of Dawn's Light",
    "Mer-Ek Nightblade",
    "Fuming Effigy",
    "Spawn of Thraxes",
    "Navigation Orb",
    "Journey of Discovery",
    "Avarice Totem",
    "Campaign of Vengeance",
    "Cynical Loner",
    "Lieutenant Kirtar",
    "Voltaic Servant",
    "Clutch of the Undercity",
    "Levitation",
    "Vitalizing Wind",
    "Gold Pan",
    "Chaplain's Blessing",
    "Vryn Wingmare",
    "Sheltering Light",
    "Persistent Specimen",
    "Blood Tithe",
    "Venomous Changeling",
    "Repository Skaab",
    "Faerie Dreamthief",
    "Reinforced Ronin",
    "Archwing Dragon",
    "Marshal of Zhalfir",
    "Cooped Up",
    "Mana Geode",
    "Silverglade Elemental",
    "Slum Reaper",
    "Shelter",
    "Dawntreader Elk",
    "Bloodcrazed Paladin",
    "Horrid Vigor",
    "Commune with Evil",
    "Defy Gravity",
    "Sudden Breakthrough",
    "Resurrection",
    "Amarant Coral",
    "Flourishing Hunter",
    "Tuya Bearclaw",
    "Minions' Murmurs",
    "Martyr for the Cause",
    "Courage in Crisis",
    "Temur Banner",
    "Harrier Strix",
    "Network Disruptor",
    "Guiding Bolt",
    "Short Bow",
    "Fungal Fortitude",
    "Waterfront District",
    "Combat Courier",
    "Lightning Skelemental",
    "Copper Tablet",
    "Black Market Tycoon",
    "Clone",
    "Mishra's Foundry",
    "Guardian Idol",
    "Mammoth Umbra",
    "Skatewing Spy",
    "Corpse Connoisseur",
    "Mystic Speculation",
    "Runic Shot",
    "Photon, Lady of Light",
    "Ruin Ghost",
    "Downwind Ambusher",
    "Spider-Man 2099, Miguel O'Hara",
    "Embodiment of Fury",
    "Marching Duodrone",
    "Overwhelming Forces",
    "Taunting Kobold",
    "Blunt the Assault",
    "Brightmare",
    "Sadistic Hypnotist",
    "Attentive Sunscribe",
    "Part the Waterveil",
    "Ingenious Infiltrator",
    "Champion of the Flame",
    "Shambling Suit",
    "Golem-Skin Gauntlets",
    "Lady Spider, Maybelle Reilly",
    "Rampage of the Clans",
    "Trap Essence",
    "Elvish Pioneer",
    "Bog Witch",
    "Soothing of Sméagol",
    "Gollum's Bite",
    "Bilbo, Retired Burglar",
    "Undercity Scrounger",
    "Fanatical Offering",
    "Boon of Safety",
    "Swarming of Moria",
    "Dunland Crebain",
    "Overeager Apprentice",
    "Solid Ground",
    "Dragon Mantle",
];
