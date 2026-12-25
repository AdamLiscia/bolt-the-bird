//! Cards push 5, lane NP: never-parked cards in deck-demand order, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_np.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassTest, W4cMassWho};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "{1}, {T}: Add one mana of any color.", as Painted Bluffs's.
fn filter_any(d: &mut CardDef) {
    let any = ManaSource::of(&Color::ALL);
    d.paid_mana = Some((
        ManaCost::parse("{1}").expect("a mana cost"),
        [any, ManaSource::default()],
    ));
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Mother of Runes's protection, with Preordain's scry.
        "Gods Willing" => s(
            &[
                "Target creature you control gains protection from the color of your choice until end of turn.",
                "Scry 1.",
            ],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0)), Effect::Scry { n: 1 }]),
        ),
        // The mana as Painted Bluffs's.
        "Crystal Grotto" => s(
            &["When this land enters, scry 1.", "{T}: Add {C}.", "{1}, {T}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
                colorless(d);
                filter_any(d);
            },
        ),
        // As lane PE's Thopter on an artifact spell.
        "Efficient Construction" => s(
            &["Whenever you cast an artifact spell, create a 1/1 colorless Thopter artifact creature token with flying."],
            |d, t| on(d, When::YouCastArtifact, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]),
        ),
        // As lane L10's Cave land.
        "Captivating Cave" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{4}, {T}, Sacrifice this land: Put two +1/+1 counters on target creature. Activate only as a sorcery.",
            ],
            |d, _| {
                colorless(d);
                filter_any(d);
                let n = activated(d, "{4}", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Selfless Savior" => s(
            &["Sacrifice this creature: Another target creature you control gains indestructible until end of turn."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let save = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "", false, vec![another], vec![save]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Myr Retriever.
        "Workshop Assistant" => s(
            &["When this creature dies, return another target artifact card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { artifact_cards: true, other: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Mist-Cloaked Herald" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        // An enchantment: "another creature" is every creature you control (as Case of the Uneaten Feast).
        "Ajani's Welcome" => s(&["Whenever a creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
        }),
        "Lifecreed Duo" => s(&["Whenever another creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
        }),
        // As Daily Bugle Newspaper.
        "Collector's Vault" => s(&["{2}, {T}: Draw a card, then discard a card. Create a Treasure token."], |d, t| {
            let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
            activated(d, "{2}", true, vec![], vec![draw(1), discard(1), treasure]);
        }),
        // As lane SC's counter doubler.
        "Invigorating Surge" => s(
            &["Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on that creature."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]),
        ),
        // As Preordain.
        "Deliberate" => s(&["Scry 2, then draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(1)])
        }),
        // The leyline as Leyline of Sanctity's, the life as Cleric Class's, the anthem as lane LP-A's
        // `LpALifeAtLeastStartingPlus` one.
        "Leyline of Hope" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "If you would gain life, you gain that much life plus 1 instead.",
                "As long as you have at least 7 life more than your starting life total, creatures you control get +2/+2.",
            ],
            |d, _| {
                d.leyline = true;
                d.lp_a.life_gain_plus_one = true;
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 2;
                st.toughness = 2;
                st.condition = Some(StaticCondition::LpALifeAtLeastStartingPlus(7));
            },
        ),
        // As Iron Man's draw trigger (lane PF).
        "Lyla, Holographic Assistant" => s(&["Whenever you draw a card, put a +1/+1 counter on target creature."], |d, _| {
            on(d, When::YouDraw, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        // As Rank Rat.
        "Elderfang Disciple" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        // As lane D12's equipment draw.
        "Rogue's Gloves" => s(
            &["Whenever equipped creature deals combat damage to a player, you may draw a card.", "Equip {2}"],
            |d, _| {
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                equip(d, "{2}");
            },
        ),
        // As lane L's lockdown Aura, without the proliferate.
        "Charmed Sleep" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature.",
                "Enchanted creature doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.enchanted_doesnt_untap = true;
            },
        ),
        "Flame Lash" => s(&["Flame Lash deals 4 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
        }),
        // As Ground Assault.
        "Rumbling Rockslide" => s(
            &["Rumbling Rockslide deals damage to target creature equal to the number of lands you control."],
            |d, _| {
                let lands = N::Permanents(W::You, What { land: true, ..What::ANY });
                spell(d, vec![CREATURE], vec![run(lands, Do::Damage(To::Slot(0)))]);
            },
        ),
        // The return as Gravedigger's, the discount as Nylea, Keen-Eyed's.
        "Honest Rutstein" => s(
            &[
                "When Honest Rutstein enters, return target creature card from your graveyard to your hand.",
                "Creature spells you cast cost {1} less to cast.",
            ],
            |d, _| {
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.creature_spell_discount = 1;
            },
        ),
        // As Assassinate's filter.
        "Royal Assassin" => s(&["{T}: Destroy target tapped creature."], |d, _| {
            activated(d, "", true, vec![Filter { tapped_only: true, ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        // The draw trigger as blc_c's.
        "Psychic Corrosion" => s(&["Whenever you draw a card, each opponent mills two cards."], |d, _| {
            on(d, When::YouDraw, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 2 }]);
        }),
        // Lane A's mana count.
        "Songs of the Damned" => s(&["Add {B} for each creature card in your graveyard."], |d, _| {
            let n = N::Cards(W::You, What::CREATURE);
            spell(d, vec![], vec![W3cAEffect::Mana(n, W3cAMana::Color(2)).effect()]);
        }),
        // As Flow of Ideas, then the discard.
        "Flow of Knowledge" => s(&["Draw a card for each Island you control, then discard two cards."], |d, _| {
            let islands = N::Permanents(W::You, What::sub(&["Island"]));
            spell(d, vec![], vec![run(islands, Do::Draw(W::You)), discard(2)]);
        }),
        // As Spikeshot Elder's damage, with persist as Kitchen Finks's.
        "Murderous Redcap" => s(
            &["When this creature enters, it deals damage equal to its power to any target.", "Persist"],
            |d, _| {
                on(d, When::Enters, vec![Filter::ANY], vec![run(N::Source(Stat::Power), Do::Damage(To::Slot(0)))]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        // "Each nonwhite creature" as Oros, the Avenger's (lane mass).
        "Mass Calcify" => s(&["Destroy all nonwhite creatures."], |d, _| {
            let kill = Effect::LaneW4cMass(W4cMassEffect::All {
                who: W4cMassWho::Everyone,
                tests: &[
                    W4cMassTest::OneOf(&[W4cMassKind::Creature]),
                    W4cMassTest::NoneOf(&[W4cMassKind::Color(0)]),
                ],
                acts: &[W4cMassAct::Destroy],
            });
            spell(d, vec![], vec![kill]);
        }),
        // ---- Batch 2 ----
        // As Fake Your Own Death, without the Treasure.
        "Supernatural Stamina" => s(
            &["Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield tapped under its owner's control.\""],
            |d, _| {
                let effects = vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::GrantDiesTrigger { slot: 0, trigger: 0 }];
                spell(d, vec![CREATURE], effects);
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReturnTapped(0)]);
            },
        ),
        // The scale as Mantle of the Ancients's, the ward as Lavaspur Boots's.
        "Thran Power Suit" => s(
            &[
                "Equipped creature gets +1/+1 for each Aura and Equipment attached to it and has ward {2}.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerAuraOrEquipmentAttachedToIt);
                d.enchanted_ward = Some(ManaCost::parse("{2}").expect("cost"));
                equip(d, "{2}");
            },
        ),
        // The type as Spider-Suit's, the legendary equip as Blackblade Reforged's.
        "Brotherhood Regalia" => s(
            &[
                "Equipped creature has ward {2}, is an Assassin in addition to its other types, and can't be blocked.",
                "Equip legendary creature {1}",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::UNBLOCKABLE);
                d.statics.last_mut().expect("just added").subtype = Some("Assassin");
                d.enchanted_ward = Some(ManaCost::parse("{2}").expect("cost"));
                let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
                let n = activated(d, "{1}", false, vec![legendary], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{3}");
            },
        ),
        // Indestructible from its keywords; the attack trigger as an Equipment's `EquippedAttacks`.
        "Diamond Pick-Axe" => s(
            &[
                "Equipped creature gets +1/+1 and has \"Whenever this creature attacks, create a Treasure token.\"",
                "Equip {2}",
            ],
            |d, t| {
                attached(d, false, 1, 1, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                equip(d, "{2}");
            },
        ),
        // The historic trigger as lane L15's; the Treasure sacrifice as Skirk Prospector's Goblin.
        "Glóin, Dwarf Emissary" => s(
            &[
                "Whenever you cast a historic spell, create a Treasure token. This ability triggers only once each turn.",
                "{T}, Sacrifice a Treasure: Goad target creature.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::OnlyOnceEachTurn, treasure]);
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Goad(0)]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
            },
        ),
        // Two identical "other target legendary creature" slots (as the Yes/No untapper in trc_ta).
        "Ioreth of the Healing House" => s(
            &["{T}: Untap another target permanent.", "{T}: Untap two other target legendary creatures."],
            |d, _| {
                let another = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    other: true,
                    controller: Controller::Any,
                    ..Filter::ANY
                };
                activated(d, "", true, vec![another], vec![Effect::UntapTarget(0)]);
                let legend = Filter { other: true, legendary_only: true, ..CREATURE };
                activated(d, "", true, vec![legend; 2], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]);
            },
        ),
        // "Choose a Background" is deck building (as Sarevok's).
        "Ganax, Astral Hunter" => s(
            &[
                "Whenever Ganax or another Dragon you control enters, create a Treasure token.",
                "Choose a Background",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], vec![treasure]);
                on(d, When::AnotherYouControlEntersWithSubtype("Dragon"), vec![], vec![treasure]);
            },
        ),
        // The lord as Elvish Archdruid's; the pay as Mind's Eye's.
        "Leaf-Crowned Visionary" => s(
            &[
                "Other Elves you control get +1/+1.",
                "Whenever you cast an Elf spell, you may pay {G}. If you do, draw a card.",
            ],
            |d, _| {
                lord(d, "Elf");
                let pay = Effect::MayPay(ManaCost::parse("{G}").expect("cost"));
                on(d, When::YouCastSubtype("Elf"), vec![], vec![pay, draw(1)]);
            },
        ),
        // The ping as blc_b's; unearth as Perennial Behemoth's.
        "Molten Gatekeeper" => s(
            &[
                "Whenever another creature you control enters, this creature deals 1 damage to each opponent.",
                "Unearth {R}",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
                let n = activated(d, "{R}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Dusk Legion Duelist" => s(
            &["Whenever one or more +1/+1 counters are put on this creature, draw a card. This ability triggers only once each turn."],
            |d, _| on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]),
        ),
        // Devotion as lane A's `cda`; the counters as lane A's `others_enter_counters`.
        "Renata, Called to the Hunt" => s(
            &[
                "Renata's power is equal to your devotion to green.",
                "Each other creature you control enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(N::Devotion([false, false, false, false, true])), None));
                let other = What { other: true, ..What::CREATURE };
                d.subsystems.w3c_a.others_enter_counters = Some((other, N::Fixed(1)));
            },
        ),
        // Double strike from its keywords; reconfigure as Acquisition Octopus's.
        "Lizard Blades" => s(&["Equipped creature has double strike.", "Reconfigure {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
            d.lp_pa.reconfigure = true;
            let another = Filter { other: true, ..YOUR_CREATURE };
            let attach = Effect::LaneLpPa(bolt_core::LpPaEffect::ReconfigureAttach(0));
            let n = activated(d, "{2}", false, vec![another], vec![attach]);
            d.activated[n].sorcery = true;
            let unattach = Effect::LaneLpPa(bolt_core::LpPaEffect::ReconfigureUnattach);
            let n = activated(d, "{2}", false, vec![], vec![unattach]);
            d.activated[n].sorcery = true;
            d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
        }),
        // The keyword counters as Fell Stinger-style renew counters (tdm_c).
        "Gift of the Viper" => s(
            &["Put a +1/+1 counter, a reach counter, and a deathtouch counter on target creature. Untap it."],
            |d, _| {
                let k = Keywords::REACH.with(Keywords::DEATHTOUCH);
                spell(
                    d,
                    vec![CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::KeywordCounter { slot: 0, keywords: k }, Effect::UntapTarget(0)],
                );
            },
        ),
        // As Grim Harvest-style Entomb searches (pg_p3_search's two-basics split).
        "Jarad's Orders" => s(
            &["Search your library for up to two creature cards and reveal them. Put one into your hand and the other into your graveyard. Then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::CreatureMvAtLeast(0), SearchTo::Hand), search(SearchFor::CreatureMvAtLeast(0), SearchTo::Graveyard)]),
        ),
        // As Incubation's look, with the rest in any order (Muzzio's).
        "Commune with Nature" => s(
            &["Look at the top five cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let creature = Pick::CreatureManaValueAtMost(u32::MAX);
                let look = Effect::LookAtTop { n: 5, pick: creature, chosen_to: LookTo::Hand, rest_to: LookRest::LpGuBottomAnyOrder };
                spell(d, vec![], vec![look]);
            },
        ),
        // As Merrow Witsniper's cousin in lane AA (a Merfolk to the top).
        "Elvish Harbinger" => s(
            &[
                "When this creature enters, you may search your library for an Elf card, reveal it, then shuffle and put that card on top.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Elf"), SearchTo::Top)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        // As Sangromancer's discard trigger.
        "Geth's Grimoire" => s(&["Whenever an opponent discards a card, you may draw a card."], |d, _| {
            let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
            may(d, When::OpponentDiscards, vec![that], vec![draw(1)]);
        }),
        "Artificer's Assistant" => s(&["Whenever you cast a historic spell, scry 1."], |d, _| {
            on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Prized Statue" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], vec![treasure]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![treasure]);
            },
        ),
        "Traveler's Amulet" => s(
            &["{1}, Sacrifice this artifact: Search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Beetleback Chief's Goblins (t.goblin is the red 1/1); Death Cultist's drain behind Skirk
        // Prospector's Goblin sacrifice.
        "Sling-Gang Lieutenant" => s(
            &[
                "When this creature enters, create two 1/1 red Goblin creature tokens.",
                "Sacrifice a Goblin: Target player loses 1 life and you gain 1 life.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 2 }]);
                let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 };
                let n = activated(d, "", false, vec![Filter::PLAYER], vec![lose, gain(1)]);
                d.activated[n].sacrifice_subtype = Some("Goblin");
            },
        ),
        "Claim the Precious" => s(&["Destroy target creature. The Ring tempts you."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
        }),
        "Sam's Desperate Rescue" => s(&["Return target creature card from your graveyard to your hand. The Ring tempts you."], |d, _| {
            let card = graveyard_cards(true, Controller::You);
            spell(d, vec![card], vec![Effect::Bounce(0), Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
        }),
        "Inherited Envelope" => s(&["When this artifact enters, the Ring tempts you.", "{T}: Add one mana of any color."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        // Two different words (yours, an opponent's): the slots can't overlap.
        "Skulduggery" => s(
            &["Until end of turn, target creature you control gets +1/+1 and target creature an opponent controls gets -1/-1."],
            |d, _| {
                let pumps = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Pump { slot: 1, power: -1, toughness: -1 },
                ];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], pumps);
            },
        ),
        // As the toxic Ycomb creature's exile, creatures only.
        "Glass Casket" => s(
            &["When this artifact enters, exile target creature an opponent controls with mana value 3 or less until this artifact leaves the battlefield."],
            |d, _| {
                let f = Filter { max_mana_value: Some(3), ..OPP_CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        // Split second as Wipe Away's.
        "Siege Smash" => s(
            &[
                "Split second",
                "Choose one —",
                "• Destroy target artifact.",
                "• Target creature gets +3/+2 and gains trample until end of turn.",
            ],
            |d, _| {
                d.split_second = true;
                let smash = Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]);
                let pump = Ability::new(
                    vec![CREATURE],
                    vec![Effect::Pump { slot: 0, power: 3, toughness: 2 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }],
                );
                modes(d, vec![smash, pump]);
            },
        ),
        // The back as Khalni Territory's.
        "Sejiri Shelter // Sejiri Glacier" => s(
            &[
                "Target creature you control gains protection from the color of your choice until end of turn.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {W}.",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0))]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Sejiri Glacier");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        // Black Widow's "you and that player each draw two", with a target opponent.
        "Your Temple Is Under Attack" => s(
            &[
                "Choose one —",
                "• Pray for Protection — Creatures you control gain indestructible until end of turn.",
                "• Strike a Deal — You and target opponent each draw two cards.",
            ],
            |d, _| {
                let pray = Ability::new(
                    vec![],
                    vec![W3cAEffect::Grant(On::Each(W::You, What::CREATURE), Keywords::INDESTRUCTIBLE).effect()],
                );
                let deal = Ability::new(
                    vec![Filter::PLAYER.controlled_by(Controller::Opponent)],
                    vec![run(N::Fixed(2), Do::Draw(W::You)), run(N::Fixed(2), Do::Draw(W::Slot(0)))],
                );
                modes(d, vec![pray, deal]);
            },
        ),
        // As Swords to Plowshares per opponent (Mass Mutiny's per-player slots).
        "Luminate Primordial" => s(
            &["When this creature enters, for each opponent, exile up to one target creature that player controls and that player gains life equal to its power."],
            |d, _| {
                let targets = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
                let effects = per_slot(OPP_CREATURE, Effect::ExileControllerGainsPower);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(targets, effects) });
            },
        ),
        // Dredge as Shenanigans's.
        "Golgari Thug" => s(
            &["When this creature dies, put target creature card from your graveyard on top of your library.", "Dredge 4"],
            |d, _| {
                on(d, When::Dies, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
                d.zones.lpg_dredge = 4;
            },
        ),
        // ---- Batch 3 ----
        // The land count as Gond Gate-style "Activate only if" gates (`lpa_only_if`).
        "Kelpie Guide" => s(
            &[
                "{T}: Untap another target permanent you control.",
                "{T}: Tap target permanent. Activate only if you control eight or more lands.",
            ],
            |d, _| {
                let perm = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    controller: Controller::Any,
                    ..Filter::ANY
                };
                let yours = Filter { other: true, controller: Controller::You, ..perm };
                activated(d, "", true, vec![yours], vec![Effect::UntapTarget(0)]);
                let n = activated(d, "", true, vec![perm], vec![Effect::Tap(0)]);
                d.activated[n].lpa_only_if = Some(Condition::ControlLandsAtLeast(8));
            },
        ),
        // Outlast as Abzan Falconer's; the scope as lane LP-H's modified creatures.
        "Envoy of the Ancestors" => s(&["Outlast {W}", "Modified creatures you control have lifelink."], |d, _| {
            let n = activated(d, "{W}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sorcery = true;
            static_on(d, Scope::LpHModifiedYourCreatures, false, Keywords::LIFELINK);
        }),
        "Heartless Summoning" => s(
            &["Creature spells you cast cost {2} less to cast.", "Creatures you control get -1/-1."],
            |d, _| {
                d.creature_spell_discount = 2;
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = -1;
                st.toughness = -1;
            },
        ),
        "Mindwhisker" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "Threshold — As long as there are seven or more cards in your graveyard, creatures your opponents control get -1/-0.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                static_on(d, Scope::OpponentsCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = -1;
                st.condition = Some(StaticCondition::Threshold);
            },
        ),
        // Hexproof from its keywords; the color as Thriving lands' chosen color.
        "Valgavoth's Lair" => s(
            &["This land enters tapped. As it enters, choose a color.", "{T}: Add one mana of the chosen color."],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.mana_of_chosen_color = true;
            },
        ),
        // Lane A's "each ... with [stat] at most n", n the Islands you control.
        "Engulf the Shore" => s(
            &["Return to their owners' hands all creatures with toughness less than or equal to the number of Islands you control."],
            |d, _| {
                let islands = N::Permanents(W::You, What::sub(&["Island"]));
                spell(d, vec![], vec![run(islands, Do::ReturnToHandAtMost(Stat::Toughness, W::Everyone, What::CREATURE))]);
            },
        ),
        "Vraan, Executioner Thane" => s(
            &["Whenever one or more other creatures you control die, each opponent loses 2 life and you gain 2 life. This ability triggers only once each turn."],
            |d, _| {
                let drain = vec![Effect::OnlyOnceEachTurn, Effect::LoseLife { who: Who::EachOpponent, n: 2 }, gain(2)];
                on(d, When::AnotherCreatureYouControlDies, vec![], drain);
            },
        ),
        // The scale as a lane A count of artifact tokens.
        "Thorin, King of Durin's Folk" => s(
            &[
                "Whenever Thorin or another Dwarf you control enters, create a Treasure token.",
                "Other Dwarves you control get +1/+0 for each artifact token you control.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], vec![treasure]);
                on(d, When::AnotherYouControlEntersWithSubtype("Dwarf"), vec![], vec![treasure]);
                lord(d, "Dwarf");
                let st = d.statics.last_mut().expect("just added");
                st.toughness = 0;
                st.scale = Some(N::Permanents(W::You, What { artifact: true, token: true, ..What::ANY }).scale());
            },
        ),
        // Overload as Vandalblast's: an optional {3}{G} on top of {1}{G}, "each" instead of "target".
        "Fangs of Kalonia" => s(
            &[
                "Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on each creature that had a +1/+1 counter put on it this way.",
                "Overload {4}{G}{G}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]);
                d.kicker = ManaCost::parse("{3}{G}");
                d.kicked_spell = Some(Ability::new(
                    vec![],
                    vec![Effect::CountersAll { who: Who::You, n: 1 }, Effect::DoubleCountersEachYours],
                ));
            },
        ),
        // The Saga as Befriending the Moths; the back's Vehicles as a lord's scope.
        "Okiba Reckoner Raid // Nezumi Road Captain" => s(
            &[
                "I, II — Each opponent loses 1 life and you gain 1 life.",
                "III — Exile this Saga, then return it to the battlefield transformed under your control.",
                "Back: Vehicles you control have menace.",
            ],
            |d, _| {
                for n in [1, 2] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)]));
                }
                chapter(d, 3, Ability::new(vec![], vec![Effect::ExileSelfReturn { transformed: true }]));
                let b = d.back.as_mut().expect("Nezumi Road Captain");
                static_on(b, Scope::OtherYourSubtype("Vehicle"), false, Keywords::MENACE);
            },
        ),
        // ---- Batch 4 ----
        // A Room (CR 709.5) as Secret Arcade // Dusty Parlor: the left door's trigger only while unlocked.
        "Funeral Room // Awakening Hall" => s(
            &[
                "Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.",
                "Split: When you unlock this door, return all creature cards from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let mut drain = Ability::new(vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)]);
                drain.condition = Some(Condition::LpBDoorUnlocked(0));
                d.triggers.push(Trigger { when: When::CreatureYouControlDies, ability: drain });
                let back = Effect::ReanimateAll { all_graveyards: false, max_mana_value: None };
                on(d, When::UnlockThisDoor(1), vec![], vec![back]);
            },
        ),
        // The look as Incubation's (a permanent card, the rest to the graveyard); the Spawn as Growth Spasm's.
        "Malevolent Rumble" => s(
            &["Reveal the top four cards of your library. You may put a permanent card from among them into your hand. Put the rest into your graveyard. Create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Permanent, chosen_to: LookTo::Hand, rest_to: LookRest::Graveyard };
                spell(d, vec![], vec![look, Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W5_NP_SCRIPTED: &[&str] = &[
    "Gods Willing",
    "Crystal Grotto",
    "Efficient Construction",
    "Captivating Cave",
    "Selfless Savior",
    "Workshop Assistant",
    "Mist-Cloaked Herald",
    "Ajani's Welcome",
    "Lifecreed Duo",
    "Collector's Vault",
    "Invigorating Surge",
    "Deliberate",
    "Leyline of Hope",
    "Lyla, Holographic Assistant",
    "Elderfang Disciple",
    "Rogue's Gloves",
    "Charmed Sleep",
    "Flame Lash",
    "Rumbling Rockslide",
    "Honest Rutstein",
    "Royal Assassin",
    "Psychic Corrosion",
    "Songs of the Damned",
    "Flow of Knowledge",
    "Murderous Redcap",
    "Mass Calcify",
    "Supernatural Stamina",
    "Thran Power Suit",
    "Brotherhood Regalia",
    "Diamond Pick-Axe",
    "Glóin, Dwarf Emissary",
    "Ioreth of the Healing House",
    "Ganax, Astral Hunter",
    "Leaf-Crowned Visionary",
    "Molten Gatekeeper",
    "Dusk Legion Duelist",
    "Renata, Called to the Hunt",
    "Lizard Blades",
    "Gift of the Viper",
    "Jarad's Orders",
    "Commune with Nature",
    "Elvish Harbinger",
    "Geth's Grimoire",
    "Artificer's Assistant",
    "Prized Statue",
    "Traveler's Amulet",
    "Sling-Gang Lieutenant",
    "Claim the Precious",
    "Sam's Desperate Rescue",
    "Inherited Envelope",
    "Skulduggery",
    "Glass Casket",
    "Siege Smash",
    "Sejiri Shelter // Sejiri Glacier",
    "Your Temple Is Under Attack",
    "Luminate Primordial",
    "Golgari Thug",
    "Kelpie Guide",
    "Envoy of the Ancestors",
    "Heartless Summoning",
    "Mindwhisker",
    "Valgavoth's Lair",
    "Engulf the Shore",
    "Vraan, Executioner Thane",
    "Thorin, King of Durin's Folk",
    "Fangs of Kalonia",
    "Okiba Reckoner Raid // Nezumi Road Captain",
    "Funeral Room // Awakening Hall",
    "Malevolent Rumble",
];
