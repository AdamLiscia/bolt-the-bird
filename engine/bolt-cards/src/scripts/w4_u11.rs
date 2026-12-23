//! Cards push 4, lane U11: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u11.rs.

#![allow(unused_imports)]
use super::*;
use bolt_core::{LpPaEffect, LpPbEffect, LpPdSlot};

/// "target permanent": anyone's.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "another target permanent you control".
const OTHER_YOUR_PERMANENT: Filter = Filter {
    other: true,
    controller: Controller::You,
    ..PERMANENT
};

fn treasure(t: &Tokens) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def: t.treasure,
        n: 1,
    }
}

fn tempts() -> Effect {
    Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "[Cost]: Level N" (CR 716.2a).
fn class_level(d: &mut CardDef, cost: &str, level: u8) {
    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
    d.activated[n].sorcery = true;
    d.activated[n].level_up_to = level;
}

/// "Reconfigure [cost]" (CR 702.151a), as Komainu Battle Armor's.
fn reconfigure(d: &mut CardDef, cost: &str) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let attach = vec![Effect::LaneLpPa(LpPaEffect::ReconfigureAttach(0))];
    let n = activated(d, cost, false, vec![another], attach);
    d.activated[n].sorcery = true;
    let unattach = vec![Effect::LaneLpPa(LpPaEffect::ReconfigureUnattach)];
    let n = activated(d, cost, false, vec![], unattach);
    d.activated[n].sorcery = true;
    d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Instants and sorceries ----
        "Shore Up" => s(
            &["Target creature you control gets +1/+1 and gains hexproof until end of turn. Untap it."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                    Effect::UntapTarget(0),
                ];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        "Supernatural Stamina" => s(
            &["Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield tapped under its owner's control.\""],
            |d, _| {
                // The granted trigger as Pain 101's.
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                spell(d, vec![CREATURE], vec![pump, Effect::GrantDiesTrigger { slot: 0, trigger: 0 }]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReturnTapped(0)]);
            },
        ),
        "Pyretic Ritual" => s(&["Add {R}{R}{R}."], |d, _| {
            spell(d, vec![], vec![Effect::AddMana { color: Color::Red, n: 3 }]);
        }),
        "Songs of the Damned" => s(&["Add {B} for each creature card in your graveyard."], |d, _| {
            let count = bolt_core::effect::ManaCount::LpPbCreatureCardsInYourGraveyard;
            spell(d, vec![], vec![Effect::AddManaPerCount { color: Color::Black, count }]);
        }),
        "Archmage's Charm" => s(
            &[
                "Choose one —",
                "• Counter target spell.",
                "• Target player draws two cards.",
                "• Gain control of target nonland permanent with mana value 1 or less.",
            ],
            |d, _| {
                let cheap = Filter { controller: Controller::Any, max_mana_value: Some(1), ..OPP_NONLAND };
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::Counter(0)]),
                        Ability::new(vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]),
                        Ability::new(vec![cheap], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))]),
                    ],
                );
            },
        ),
        "Gods Willing" => s(
            &["Target creature you control gains protection from the color of your choice until end of turn.", "Scry 1."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0)), Effect::Scry { n: 1 }]),
        ),
        "Flow of Knowledge" => s(&["Draw a card for each Island you control, then discard two cards."], |d, _| {
            const DRAW: &Effect = &Effect::Draw { who: Who::You, n: 0 };
            let islands = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Island", mult: 1, e: DRAW });
            spell(d, vec![], vec![islands, discard(2)]);
        }),
        // As Fork in the Road's two searches: either one may find nothing, so a lone card can go to either place.
        "Jarad's Orders" => s(
            &["Search your library for up to two creature cards and reveal them. Put one into your hand and the other into your graveyard. Then shuffle."],
            |d, _| {
                let any = SearchFor::CreatureMvAtLeast(0);
                spell(d, vec![], vec![search(any, SearchTo::Hand), search(any, SearchTo::Graveyard)]);
            },
        ),
        "Sleight of Hand" => s(
            &["Look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library."],
            |d, _| {
                let look = Effect::LookAtTop { n: 2, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                spell(d, vec![], vec![look]);
            },
        ),
        "Deliberate" => s(&["Scry 2, then draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
        }),
        "Fangs of Kalonia" => s(
            &[
                "Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on each creature that had a +1/+1 counter put on it this way.",
                "Overload {4}{G}{G}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]);
                d.alt_cost = Some((ManaCost::parse("{4}{G}{G}").expect("cost"), 0));
                let each = vec![Effect::CountersAll { who: Who::You, n: 1 }, Effect::DoubleCountersEachYours];
                d.overload_spell = Some(Ability::new(vec![], each));
            },
        ),
        "Malevolent Rumble" => s(
            &["Reveal the top four cards of your library. You may put a permanent card from among them into your hand. Put the rest into your graveyard. Create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Permanent, chosen_to: LookTo::Hand, rest_to: LookRest::Graveyard };
                spell(d, vec![], vec![look, Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]);
            },
        ),
        "Claim the Precious" => s(&["Destroy target creature. The Ring tempts you."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), tempts()]);
        }),
        // Two different players: per-player slots (`Game::lppd_slot_open`), as Gleaming Splendor's.
        "Scheming Symmetry" => s(
            &["Choose two target players. Each of them searches their library for a card, then shuffles and puts that card on top."],
            |d, _| {
                let player = Filter { lp_pd_slot: LpPdSlot::Each, ..Filter::PLAYER };
                let find = |slot| Effect::SlotPlayerSearches { slot, what: SearchFor::Any, to: SearchTo::Top };
                spell(d, vec![player, player], vec![find(0), find(1)]);
            },
        ),
        // ---- Creatures ----
        // The two slots of the second ability have the same filter, so they're two different
        // creatures (CR 115.3, `Game::same_word_slots`).
        "Ioreth of the Healing House" => s(
            &["{T}: Untap another target permanent.", "{T}: Untap two other target legendary creatures."],
            |d, _| {
                activated(d, "", true, vec![Filter { other: true, ..PERMANENT }], vec![Effect::UntapTarget(0)]);
                let legend = Filter { other: true, legendary_only: true, ..CREATURE };
                activated(d, "", true, vec![legend, legend], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]);
            },
        ),
        "Enduring Curiosity" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, draw a card.",
                "When Enduring Curiosity dies, if it was a creature, return it to the battlefield under its owner's control. It's an enchantment.",
            ],
            |d, _| {
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfAsEnchantment]);
            },
        ),
        "Felidar Guardian" => s(
            &["When this creature enters, you may exile another target permanent you control, then return that card to the battlefield under its owner's control."],
            |d, _| may(d, When::Enters, vec![OTHER_YOUR_PERMANENT], vec![Effect::BlinkSlotToOwner(0)]),
        ),
        "Wavebreak Hippocamp" => s(
            &["Whenever you cast your first spell during each opponent's turn, draw a card."],
            |d, _| conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::NotYourTurn, vec![], vec![draw(1)]),
        ),
        "Leaf-Crowned Visionary" => s(
            &["Other Elves you control get +1/+1.", "Whenever you cast an Elf spell, you may pay {G}. If you do, draw a card."],
            |d, _| {
                lord(d, "Elf");
                let pay = Effect::MayPay(ManaCost::parse("{G}").expect("cost"));
                on(d, When::YouCastSubtype("Elf"), vec![], vec![pay, draw(1)]);
            },
        ),
        "Molten Gatekeeper" => s(
            &["Whenever another creature you control enters, this creature deals 1 damage to each opponent.", "Unearth {R}"],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
                let n = activated(d, "{R}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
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
        // One ability with two events: the resolutions are counted on the source, so both add up.
        "Elrond, Lord of Rivendell" => s(
            &["Whenever Elrond or another creature you control enters, scry 1. If this is the second time this ability has resolved this turn, the Ring tempts you."],
            |d, _| {
                for when in [When::Enters, When::AnotherCreatureYouControlEnters] {
                    on(d, when, vec![], vec![Effect::Scry { n: 1 }, Effect::StopUnlessNthResolutionThisTurn(2), tempts()]);
                }
            },
        ),
        "Selfless Savior" => s(
            &["Sacrifice this creature: Another target creature you control gains indestructible until end of turn."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "", false, vec![another], vec![grant]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Golgari Thug" => s(
            &["When this creature dies, put target creature card from your graveyard on top of your library.", "Dredge 4"],
            |d, _| {
                on(d, When::Dies, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
                d.zones.lpg_dredge = 4;
            },
        ),
        "Workshop Assistant" => s(
            &["When this creature dies, return another target artifact card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { artifact_cards: true, other: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Kelpie Guide" => s(
            &[
                "{T}: Untap another target permanent you control.",
                "{T}: Tap target permanent. Activate only if you control eight or more lands.",
            ],
            |d, _| {
                activated(d, "", true, vec![OTHER_YOUR_PERMANENT], vec![Effect::UntapTarget(0)]);
                let n = activated(d, "", true, vec![PERMANENT], vec![Effect::Tap(0)]);
                d.activated[n].lpa_only_if = Some(Condition::ControlLandsAtLeast(8));
            },
        ),
        "Vraan, Executioner Thane" => s(
            &["Whenever one or more other creatures you control die, each opponent loses 2 life and you gain 2 life. This ability triggers only once each turn."],
            |d, _| {
                // The limit is checked as the ability resolves (accepted cap), which also makes
                // one drain of creatures dying together.
                let drain = vec![
                    Effect::OnlyOnceEachTurn,
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                on(d, When::AnotherCreatureYouControlDies, vec![], drain);
            },
        ),
        "Coppercoat Vanguard" => s(&["Each other Human you control gets +1/+0 and has ward {1}."], |d, _| {
            lord(d, "Human");
            d.statics.last_mut().expect("just added").toughness = 0;
            d.lp_pa.others_subtype_ward = Some(("Human", 1));
        }),
        // ---- Enchantments ----
        "Psychic Corrosion" => s(&["Whenever you draw a card, each opponent mills two cards."], |d, _| {
            on(d, When::YouDraw, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 2 }]);
        }),
        "Night of the Sweets' Revenge" => s(
            &[
                "When this enchantment enters, create a Food token.",
                "Foods you control have \"{T}: Add {G}.\"",
                "{5}{G}{G}, Sacrifice this enchantment: Creatures you control get +X/+X until end of turn, where X is the number of Foods you control. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                d.your_subtypes_tap_for_green = &["Food"];
                const PUMP: &Effect = &Effect::PumpAllX { who: Who::You };
                let foods = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Food", mult: 1, e: PUMP });
                let n = activated(d, "{5}{G}{G}", false, vec![], vec![foods]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Sylvan Anthem" => s(
            &["Green creatures you control get +1/+1.", "Whenever a green creature you control enters, scry 1."],
            |d, _| {
                lord(d, "");
                d.statics.last_mut().expect("just added").scope = Scope::LpPaYourCreaturesOfColor(4);
                // The Anthem isn't a creature, so "another creature" is every creature.
                let green = When::AnotherCreatureYouControlEntersWithColor(Color::Green as usize);
                on(d, green, vec![], vec![Effect::Scry { n: 1 }]);
            },
        ),
        "Gossip's Talent" => s(
            &[
                "Whenever a creature you control enters, surveil 1.",
                "{1}{U}: Level 2",
                "Whenever you attack, target attacking creature with power 3 or less can't be blocked this turn.",
                "{3}{U}: Level 3",
                "Whenever a creature you control deals combat damage to a player, you may exile it, then return it to the battlefield under its owner's control.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::Surveil { n: 1 }]);
                class_level(d, "{1}{U}", 2);
                let small = Filter { attacking: true, creature_max_power: Some(3), ..CREATURE };
                let slip = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
                conditional(d, When::YouAttack, Condition::ClassLevelAtLeast(2), vec![small], vec![slip]);
                class_level(d, "{3}{U}", 3);
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                let mut blink = Ability::new(vec![it], vec![Effect::BlinkSlotToOwner(0)]).optional();
                blink.condition = Some(Condition::ClassLevelAtLeast(3));
                d.triggers.push(Trigger { when: When::YourCreatureDealsCombatDamageToPlayerIt, ability: blink });
            },
        ),
        "Stormchaser's Talent" => s(
            &[
                "When this Class enters, create a 1/1 blue and red Otter creature token with prowess.",
                "{3}{U}: Level 2",
                "When this Class becomes level 2, return target instant or sorcery card from your graveyard to your hand.",
                "{5}{U}: Level 3",
                "Whenever you cast an instant or sorcery spell, create a 1/1 blue and red Otter creature token with prowess.",
            ],
            |d, t| {
                let otter = Effect::CreateToken { who: Who::You, def: t.grown("otter_ur_prowess"), n: 1 };
                on(d, When::Enters, vec![], vec![otter]);
                class_level(d, "{3}{U}", 2);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::ClassBecomesLevel(2), vec![card], vec![Effect::Bounce(0)]);
                class_level(d, "{5}{U}", 3);
                conditional(d, When::YouCastInstantOrSorcery, Condition::ClassLevelAtLeast(3), vec![], vec![otter]);
            },
        ),
        // ---- Artifacts ----
        "Lizard Blades" => s(&["Equipped creature has double strike.", "Reconfigure {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
            reconfigure(d, "{2}");
        }),
        "Beamtown Beatstick" => s(
            &[
                "Equipped creature gets +1/+0 and has menace.",
                "Whenever equipped creature deals combat damage to a player or battle, create a Treasure token.",
                "Equip {2}",
            ],
            |d, t| {
                attached(d, false, 1, 0, Keywords::MENACE);
                // There are no battles in Commander decks here: combat damage to a player.
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![treasure(t)]);
                equip(d, "{2}");
            },
        ),
        "Prized Statue" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, create a Treasure token."],
            |d, t| {
                on(d, When::Enters, vec![], vec![treasure(t)]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![treasure(t)]);
            },
        ),
        "Weatherlight" => s(
            &[
                "Whenever Weatherlight deals combat damage to a player, look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Crew 3",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::LpPbHistoric, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![look]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        "Geth's Grimoire" => s(&["Whenever an opponent discards a card, you may draw a card."], |d, _| {
            // Slot 0 is the discarded card (not a target), as Megrim's.
            let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
            may(d, When::OpponentDiscards, vec![that], vec![draw(1)]);
        }),
        "Rogue's Gloves" => s(
            &["Whenever equipped creature deals combat damage to a player, you may draw a card.", "Equip {2}"],
            |d, _| {
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                equip(d, "{2}");
            },
        ),
        // ---- Lands ----
        "Abstergo Entertainment" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{3}, {T}, Exile Abstergo Entertainment: Return up to one target historic card from your graveyard to your hand, then exile all graveyards.",
            ],
            |d, _| {
                colorless(d);
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("cost"), [any, ManaSource::default()]));
                let historic = Filter { grpd_historic_cards: true, ..graveyard_cards(false, Controller::You) };
                let effects = vec![
                    Effect::Bounce(0),
                    Effect::ExileGraveyard { who: Who::You },
                    Effect::ExileGraveyard { who: Who::EachOpponent },
                ];
                let n = activated(d, "{3}", true, vec![historic], effects);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].exile_self = true;
            },
        ),
        "Valgavoth's Lair" => s(
            &["This land enters tapped. As it enters, choose a color.", "{T}: Add one mana of the chosen color."],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_of_chosen_color = true;
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/w4_u11.rs`).
pub const W4_U11_SCRIPTED: &[&str] = &[
    "Shore Up",
    "Supernatural Stamina",
    "Pyretic Ritual",
    "Songs of the Damned",
    "Archmage's Charm",
    "Gods Willing",
    "Flow of Knowledge",
    "Jarad's Orders",
    "Sleight of Hand",
    "Deliberate",
    "Fangs of Kalonia",
    "Malevolent Rumble",
    "Claim the Precious",
    "Scheming Symmetry",
    "Ioreth of the Healing House",
    "Enduring Curiosity",
    "Felidar Guardian",
    "Wavebreak Hippocamp",
    "Leaf-Crowned Visionary",
    "Molten Gatekeeper",
    "Honest Rutstein",
    "Elrond, Lord of Rivendell",
    "Selfless Savior",
    "Golgari Thug",
    "Workshop Assistant",
    "Kelpie Guide",
    "Vraan, Executioner Thane",
    "Coppercoat Vanguard",
    "Psychic Corrosion",
    "Night of the Sweets' Revenge",
    "Sylvan Anthem",
    "Gossip's Talent",
    "Stormchaser's Talent",
    "Lizard Blades",
    "Beamtown Beatstick",
    "Prized Statue",
    "Weatherlight",
    "Geth's Grimoire",
    "Rogue's Gloves",
    "Abstergo Entertainment",
    "Valgavoth's Lair",
];
