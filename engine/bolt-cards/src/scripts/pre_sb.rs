//! NL Commander precons, lane SB: the unsupported cards of Subjective Reality (c18) and the other
//! lane-SB decks whose commanders need core (see tests/pre_sb.rs), card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json / CMD_oracle.json. Tests: tests/pre_sb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpClEffect, LpNsEffect, LpPaEffect};

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// "This land enters tapped." / "{T}: Add {a} or {b}." (the common taplands)
fn tapland(d: &mut CardDef, colors: &[Color]) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(colors));
}

/// "Miracle {cost}" (CR 702.94), as Reforge the Soul.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    on(
        d,
        When::LpNsMiracle,
        vec![],
        vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)],
    );
}

/// "Ninjutsu {cost}" (CR 702.49), as Yuffie.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)],
    );
    d.activated[n].lpcl_ninjutsu = true;
}

/// "Evoke {cost}", as Spitebellows.
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

/// "Cycling {cost}", as blc_b's.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "Foretell {cost}", as pg_d1's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "[Type]cycling {cost}": search for a card with that land type, as Elvish Aberration.
fn typecycling(d: &mut CardDef, land: &'static str, cost: &str) {
    let find = SearchFor::LandTypes {
        types: land_types(&[land]),
        basic: false,
    };
    let n = activated(d, cost, false, vec![], vec![search(find, SearchTo::Hand)]);
    d.activated[n].from_hand_discard = true;
}

/// "Delirium — This creature gets +P/+T as long as there are four or more card types among cards
/// in your graveyard." (lane PB's delirium condition, as Deathcap Cultivator)
fn delirium_pump(d: &mut CardDef, power: i32, toughness: i32) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("the static");
    (st.power, st.toughness) = (power, toughness);
    st.condition = Some(StaticCondition::LpPbDelirium);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Subjective Reality (c18) ----
        "Meandering River" => s(&["This land enters tapped.", "{T}: Add {W} or {U}."], |d, _| {
            tapland(d, &[Color::White, Color::Blue])
        }),
        "Submerged Boneyard" => s(&["This land enters tapped.", "{T}: Add {U} or {B}."], |d, _| {
            tapland(d, &[Color::Blue, Color::Black])
        }),
        "Halimar Depths" => s(
            &[
                "This land enters tapped.",
                "When this land enters, look at the top three cards of your library, then put them back in any order.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                tapland(d, &[Color::Blue]);
                on(d, When::Enters, vec![], vec![Effect::LookTopReorder(3)]);
            },
        ),
        "Sphinx of Jwar Isle" => s(&["You may look at the top card of your library any time."], |_, _| {
            // Looking at the top card is information only: no rules effect (as Glarb).
        }),
        "Crystal Ball" => s(&["{1}, {T}: Scry 2."], |d, _| {
            activated(d, "{1}", true, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Seer's Lantern" => s(&["{T}: Add {C}.", "{2}, {T}: Scry 1."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{2}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Sigiled Starfish" => s(&["{T}: Scry 1."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Akroma's Vengeance" => s(&["Destroy all artifacts, creatures, and enchantments.", "Cycling {3}"], |d, _| {
            let all = Effect::DestroyAllMatching {
                artifacts: true,
                enchantments: true,
                creature_mv: (0, u8::MAX),
            };
            spell(d, vec![], vec![all]);
            cycling(d, "{3}");
        }),
        "Esper Charm" => s(
            &[
                "Choose one —",
                "• Destroy target enchantment.",
                "• Draw two cards.",
                "• Target player discards two cards.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(2)]),
                        Ability::new(vec![Filter::PLAYER], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }]),
                    ],
                );
            },
        ),
        "Ninja of the Deep Hours" => s(
            &["Ninjutsu {1}{U}", "Whenever this creature deals combat damage to a player, you may draw a card."],
            |d, _| {
                ninjutsu(d, "{1}{U}");
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Night Incarnate" => s(
            &["When this creature leaves the battlefield, all creatures get -3/-3 until end of turn.", "Evoke {3}{B}"],
            |d, _| {
                let all = vec![
                    Effect::PumpAll { who: Who::You, power: -3, toughness: -3 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -3, toughness: -3 },
                ];
                on(d, When::LeavesBattlefield, vec![], all);
                evoke(d, "{3}{B}");
            },
        ),
        "Enigma Sphinx" => s(
            &[
                "When this creature is put into your graveyard from the battlefield, put it into your library third from the top.",
                "Cascade",
            ],
            |d, _| {
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::SourceThirdFromTop]);
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            },
        ),
        "Banishing Stroke" => s(
            &["Put target artifact, creature, or enchantment on the bottom of its owner's library.", "Miracle {W}"],
            |d, _| {
                spell(d, vec![ART_ENCH], vec![Effect::ToLibrary(0, false)]);
                miracle(d, "{W}");
            },
        ),
        "High Priest of Penance" => s(
            &["Whenever this creature is dealt damage, you may destroy target nonland permanent."],
            |d, _| may(d, When::DealtDamage, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0)]),
        ),
        // ---- Subjective Reality (c18), batch 2 ----
        "Serra Avatar" => s(
            &[
                "Serra Avatar's power and toughness are each equal to your life total.",
                "When Serra Avatar is put into a graveyard from anywhere, shuffle it into its owner's library.",
            ],
            |d, _| {
                // The CDA as Ajani Goldmane's Avatar token; the shuffle as Worldspine Wurm.
                d.lp_q.pt_controller_life = true;
                on(d, When::PutIntoGraveyardFromAnywhere, vec![], vec![Effect::ShuffleSourceFromGraveyardIntoLibrary]);
            },
        ),
        // ---- Other lane-SB decks (their commanders need core) ----
        "Natural Reclamation" => s(&["Cascade", "Destroy target artifact or enchantment."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
        }),
        // Indestructible comes from the pool's keywords.
        "Darkmoss Bridge" => s(&["This land enters tapped.", "{T}: Add {B} or {G}."], |d, _| {
            tapland(d, &[Color::Black, Color::Green])
        }),
        "Drossforge Bridge" => s(&["This land enters tapped.", "{T}: Add {B} or {R}."], |d, _| {
            tapland(d, &[Color::Black, Color::Red])
        }),
        // The mana line is reminder text on a Snow Mountain Forest, as Sulfurous Mire.
        "Highland Forest" => s(&["This land enters tapped."], |d, _| tapland(d, &[Color::Red, Color::Green])),
        "Prismari Campus" => s(&["This land enters tapped.", "{T}: Add {U} or {R}.", "{4}, {T}: Scry 1."], |d, _| {
            tapland(d, &[Color::Blue, Color::Red]);
            activated(d, "{4}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Prophetic Prism" => s(&["When this artifact enters, draw a card.", "{1}, {T}: Add one mana of any color."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
            // A paid mana ability making one mana, as The Mycosynth Gardens'.
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
        }),
        "Carven Caryatid" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Jaddi Offshoot" => s(&["Landfall — Whenever a land you control enters, you gain 1 life."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "Shivan Hellkite" => s(&["{1}{R}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "{1}{R}", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Hordeling Outburst" => s(&["Create three 1/1 red Goblin creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 3 }]);
        }),
        "Midnight Haunting" => s(&["Create two 1/1 white Spirit creature tokens with flying."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 2 }]);
        }),
        "Phantom General" => s(&["Creature tokens you control get +1/+1."], |d, _| {
            static_on(d, Scope::YourCreatureTokens, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("the static");
            (st.power, st.toughness) = (1, 1);
        }),
        "Intangible Virtue" => s(&["Creature tokens you control get +1/+1 and have vigilance."], |d, _| {
            static_on(d, Scope::YourCreatureTokens, false, Keywords::VIGILANCE);
            let st = d.statics.last_mut().expect("the static");
            (st.power, st.toughness) = (1, 1);
        }),
        "Nyx-Fleece Ram" => s(&["At the beginning of your upkeep, you gain 1 life."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "Breath of Malfegor" => s(&["Breath of Malfegor deals 5 damage to each opponent."], |d, _| {
            spell(d, vec![], vec![damage(5, Recipient::EachOpponent)]);
        }),
        "Magmatic Force" => s(&["At the beginning of each upkeep, this creature deals 3 damage to any target."], |d, _| {
            on(d, When::Upkeep { your_turn_only: false }, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
        }),
        "Thunder Dragon" => s(&["When this creature enters, it deals 3 damage to each creature without flying."], |d, _| {
            on(d, When::Enters, vec![], vec![damage(3, Recipient::EachCreature { without_flying: true })]);
        }),
        "Sprite Dragon" => s(&["Whenever you cast a noncreature spell, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Executioner's Capsule" => s(&["{1}{B}, {T}, Sacrifice this artifact: Destroy target nonblack creature."], |d, _| {
            let nonblack = Filter { not_color: Some(2), ..CREATURE };
            let n = activated(d, "{1}{B}", true, vec![nonblack], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Servo Schematic" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, create a 1/1 colorless Servo artifact creature token."],
            |d, t| {
                let servo = Effect::CreateToken { who: Who::You, def: t.servo, n: 1 };
                on(d, When::Enters, vec![], vec![servo]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![servo]);
            },
        ),
        // ---- Batch 3 ----
        "Stensia Bloodhall" => s(&["{T}: Add {C}.", "{3}{B}{R}, {T}: This land deals 2 damage to target player or planeswalker."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let player_or_pw = Filter { creatures: false, ..Filter::ANY };
            activated(d, "{3}{B}{R}", true, vec![player_or_pw], vec![damage(2, Recipient::Target(0))]);
        }),
        "Shire Terrace" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{1}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "The Gaffer" => s(&["At the beginning of each end step, if you gained 3 or more life this turn, draw a card."], |d, _| {
            let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
            conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![draw(1)]);
        }),
        "Butterbur, Bree Innkeeper" => s(&["At the beginning of your end step, if you don't control a Food, create a Food token."], |d, t| {
            let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
            conditional(d, When::EndStep { your_turn_only: true }, Condition::ControlNoSubtype("Food"), vec![], vec![food]);
        }),
        "Deathreap Ritual" => s(&["Morbid — At the beginning of each end step, if a creature died this turn, you may draw a card."], |d, _| {
            let mut a = Ability::new(vec![], vec![draw(1)]).optional();
            a.condition = Some(Condition::CreatureDiedThisTurn);
            d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability: a });
        }),
        "Bloodgift Demon" => s(&["At the beginning of your upkeep, target player draws a card and loses 1 life."], |d, _| {
            let effects = vec![
                Effect::Draw { who: Who::TargetPlayer(0), n: 1 },
                Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 },
            ];
            on(d, When::Upkeep { your_turn_only: true }, vec![Filter::PLAYER], effects);
        }),
        // A white Bird from the shared 1/1 flying Bird slot, as blc_b's.
        "Emeria Angel" => s(&["Landfall — Whenever a land you control enters, you may create a 1/1 white Bird creature token with flying."], |d, t| {
            may(d, When::LandYouControlEnters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bird, n: 1 }]);
        }),
        "Ingot Chewer" => s(&["When this creature enters, destroy target artifact.", "Evoke {R}"], |d, _| {
            on(d, When::Enters, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            evoke(d, "{R}");
        }),
        "Goldnight Commander" => s(
            &["Whenever another creature you control enters, creatures you control get +1/+1 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]),
        ),
        "Arboreal Grazer" => s(&["When this creature enters, you may put a land card from your hand onto the battlefield tapped."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::MayPutLandFromHandTapped]);
        }),
        "Tower Defense" => s(&["Creatures you control get +0/+5 and gain reach until end of turn."], |d, _| {
            let pump = Effect::PumpAll { who: Who::You, power: 0, toughness: 5 };
            spell(d, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords: Keywords::REACH }]);
        }),
        "Hornet Nest" => s(
            &["Whenever this creature is dealt damage, create that many 1/1 green Insect creature tokens with flying and deathtouch."],
            |d, t| on(d, When::DealtDamage, vec![], vec![Effect::CreateTokensAmount { def: t.insect_deathtouch }]),
        ),
        "Greenwarden of Murasa" => s(
            &[
                "When this creature enters, you may return target card from your graveyard to your hand.",
                "When this creature dies, you may exile it. If you do, return target card from your graveyard to your hand.",
            ],
            |d, _| {
                let card = graveyard_cards(false, Controller::You);
                may(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                may(d, When::Dies, vec![card], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Bounce(0)]);
            },
        ),
        "Mycosynth Wellspring" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                // Searching may find nothing, which covers "you may" (as pg_d1's).
                let find = search(SearchFor::BasicLand, SearchTo::Hand);
                on(d, When::Enters, vec![], vec![find]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![find]);
            },
        ),
        "Wall of Blossoms" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Rile" => s(
            &["Rile deals 1 damage to target creature you control. That creature gains trample until end of turn.", "Draw a card."],
            |d, _| {
                let effects = vec![
                    damage(1, Recipient::Target(0)),
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    draw(1),
                ];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        // ---- Batch 4 ----
        "Demon Bolt" => s(&["Demon Bolt deals 4 damage to target creature or planeswalker.", "Foretell {R}"], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))]);
            foretell(d, "{R}");
        }),
        "Foundation Breaker" => s(&["When this creature enters, you may destroy target artifact or enchantment.", "Evoke {1}{G}"], |d, _| {
            may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            evoke(d, "{1}{G}");
        }),
        "Orchard Strider" => s(&["When this creature enters, create two Food tokens.", "Basic landcycling {1}{G}"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 2 }]);
            // As Ash Barrens.
            let n = activated(d, "{1}{G}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Eagles of the North" => s(
            &["When this creature enters, creatures you control get +1/+0 and gain first strike until end of turn.", "Plainscycling {1}"],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                on(d, When::Enters, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords: Keywords::FIRST_STRIKE }]);
                typecycling(d, "Plains", "{1}");
            },
        ),
        "Generous Ent" => s(&["When this creature enters, create a Food token.", "Forestcycling {1}"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
            typecycling(d, "Forest", "{1}");
        }),
        // The 2/2 Cat slot (as Jetmir's), as the Zenith cycle's shuffle.
        "White Sun's Zenith" => s(&["Create X 2/2 white Cat creature tokens. Shuffle White Sun's Zenith into its owner's library."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensX { def: t.cat_2 }]);
            d.shuffle_on_resolve = true;
        }),
        "Herald of Anguish" => s(
            &[
                "Improvise",
                "At the beginning of your end step, each opponent discards a card.",
                "{1}{B}, Sacrifice an artifact: Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                d.mana_ext.improvise = true;
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                let n = activated(d, "{1}{B}", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        // ---- Batch 5 ----
        "Pristine Talisman" => s(&["{T}: Add {C}. You gain 1 life."], |d, _| {
            // As The Great Henge's mana ability with life.
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            d.mana_tap_life = 1;
        }),
        "Mask of Memory" => s(
            &["Whenever equipped creature deals combat damage to a player, you may draw two cards. If you do, discard a card.", "Equip {1}"],
            |d, _| {
                attached(d, false, 0, 0, Keywords::NONE);
                equip(d, "{1}");
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(2), Effect::Discard { who: Who::You, n: 1 }]);
            },
        ),
        // As Urban Utopia (the same three lines).
        "Abundant Growth" => s(
            &["Enchant land", "When this Aura enters, draw a card.", "Enchanted land has \"{T}: Add one mana of any color.\""],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                d.gr_pd.enchanted_land_any_color = true;
            },
        ),
        "Prava of the Steel Legion" => s(
            &["During your turn, creature tokens you control get +1/+4.", "{3}{W}: Create a 1/1 white Soldier creature token.", "Partner"],
            |d, t| {
                static_on(d, Scope::YourCreatureTokens, true, Keywords::NONE);
                let st = d.statics.last_mut().expect("the static");
                (st.power, st.toughness) = (1, 4);
                activated(d, "{3}{W}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier, n: 1 }]);
            },
        ),
        // ---- Batch 6 ----
        "Gnarlwood Dryad" => s(
            &["Delirium — This creature gets +2/+2 as long as there are four or more card types among cards in your graveyard."],
            |d, _| delirium_pump(d, 2, 2),
        ),
        "Grim Flayer" => s(
            &[
                "Whenever this creature deals combat damage to a player, surveil 3.",
                "Delirium — This creature gets +2/+2 as long as there are four or more card types among cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Surveil { n: 3 }]);
                delirium_pump(d, 2, 2);
            },
        ),
        "Skyship Stalker" => s(
            &[
                "{R}: This creature gets +1/+0 until end of turn.",
                "{R}: This creature gains first strike until end of turn.",
                "{R}: This creature gains haste until end of turn.",
            ],
            |d, _| {
                activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                activated(d, "{R}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
                activated(d, "{R}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::HASTE }]);
            },
        ),
        "Siege-Gang Lieutenant" => s(
            &[
                "Lieutenant — At the beginning of combat on your turn, if you control your commander, create two 1/1 red Goblin creature tokens. Those tokens gain haste until end of turn.",
                "{2}, Sacrifice a Goblin: This creature deals 1 damage to any target.",
            ],
            |d, t| {
                // Lieutenant as pg_d2's; the hasty tokens as Tolarian Kraken's channel (lane PA).
                let goblins = Effect::LaneLpPa(LpPaEffect::TokensWithHasteEot { def: t.goblin, n: 2 });
                conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![], vec![goblins]);
                let n = activated(d, "{2}", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].sacrifice_subtype = Some("Goblin");
            },
        ),
        // ---- Batch 7 ----
        "Entreat the Dead" => s(&["Return X target creature cards from your graveyard to the battlefield.", "Miracle {X}{B}{B}"], |d, _| {
            // "X target": a slot per possible target, exactly X of them filled (as Magus of the
            // Candelabra); the miracle as Entreat the Angels'.
            let mut a = Ability::new(vec![graveyard_cards(true, Controller::You); 20], (0..20).map(Effect::Reanimate).collect());
            a.min_targets = Some(0);
            a.targets_exactly_x = true;
            d.spell = Some(a);
            miracle(d, "{X}{B}{B}");
        }),
        "Treason of Isengard" => s(
            &["Put up to one target instant or sorcery card from your graveyard on top of your library.", "Amass Orcs 2."],
            |d, t| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                let amass = Effect::Amass { subtype: "Orc", n: 2, def: t.orc_army };
                d.spell = Some(up_to(vec![card], vec![Effect::ToLibrary(0, true), amass]));
            },
        ),
        // ---- Batch 8 ----
        "Bloodbraid Challenger" => s(&["Cascade", "Escape—{3}{R}{G}, Exile three other cards from your graveyard."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            // As pg_d1's escape cards: (cost, cards exiled, counters it escapes with).
            d.mana_ext.escape = Some((ManaCost::parse("{3}{R}{G}").expect("cost"), 3, 0));
        }),
        "Great Oak Guardian" => s(
            &["When this creature enters, creatures target player controls get +2/+2 until end of turn. Untap them."],
            |d, _| on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::PumpUntapPlayersCreatures { slot: 0, n: 2 }]),
        ),
        "Treebeard, Gracious Host" => s(
            &[
                "Trample, ward {2}",
                "When Treebeard enters, create two Food tokens.",
                "Whenever you gain life, put that many +1/+1 counters on target Halfling or Treefolk.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.ward = ManaCost::parse("{2}");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 2 }]);
                let kin = Filter { subtypes_any: &["Halfling", "Treefolk"], ..PERMANENT };
                on(d, When::YouGainLife, vec![kin], vec![Effect::CountersAmount(0)]);
            },
        ),
        "Corsairs of Umbar" => s(
            &[
                "{2}{U}: Target Goblin, Orc, or Pirate can't be blocked this turn.",
                "Whenever this creature deals combat damage to a player, amass Orcs 3.",
            ],
            |d, t| {
                let kin = Filter { subtypes_any: &["Goblin", "Orc", "Pirate"], ..CREATURE };
                activated(d, "{2}{U}", false, vec![kin], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                let amass = Effect::Amass { subtype: "Orc", n: 3, def: t.orc_army };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![amass]);
            },
        ),
        "Slobad, Goblin Tinkerer" => s(&["Sacrifice an artifact: Target artifact gains indestructible until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![ARTIFACT], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            d.activated[n].sacrifice_artifact = true;
        }),
        "Decree of Savagery" => s(
            &[
                "Put four +1/+1 counters on each creature you control.",
                "Cycling {4}{G}{G}",
                "When you cycle this card, you may put four +1/+1 counters on target creature.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::CountersAll { who: Who::You, n: 4 }]);
                cycling(d, "{4}{G}{G}");
                may(d, When::YouCycleThis, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 4 }]);
            },
        ),
        _ => None,
    }
}

pub const PRE_SB_SCRIPTED: &[&str] = &[
    "Meandering River",
    "Submerged Boneyard",
    "Halimar Depths",
    "Sphinx of Jwar Isle",
    "Crystal Ball",
    "Seer's Lantern",
    "Sigiled Starfish",
    "Akroma's Vengeance",
    "Esper Charm",
    "Ninja of the Deep Hours",
    "Night Incarnate",
    "Enigma Sphinx",
    "Banishing Stroke",
    "High Priest of Penance",
    "Serra Avatar",
    "Natural Reclamation",
    "Darkmoss Bridge",
    "Drossforge Bridge",
    "Highland Forest",
    "Prismari Campus",
    "Prophetic Prism",
    "Carven Caryatid",
    "Jaddi Offshoot",
    "Shivan Hellkite",
    "Hordeling Outburst",
    "Midnight Haunting",
    "Phantom General",
    "Intangible Virtue",
    "Nyx-Fleece Ram",
    "Breath of Malfegor",
    "Magmatic Force",
    "Thunder Dragon",
    "Sprite Dragon",
    "Executioner's Capsule",
    "Servo Schematic",
    "Stensia Bloodhall",
    "Shire Terrace",
    "The Gaffer",
    "Butterbur, Bree Innkeeper",
    "Deathreap Ritual",
    "Bloodgift Demon",
    "Emeria Angel",
    "Ingot Chewer",
    "Goldnight Commander",
    "Generous Ent",
    "Arboreal Grazer",
    "Tower Defense",
    "Hornet Nest",
    "Greenwarden of Murasa",
    "Mycosynth Wellspring",
    "Wall of Blossoms",
    "Rile",
    "Demon Bolt",
    "Foundation Breaker",
    "Orchard Strider",
    "Eagles of the North",
    "White Sun's Zenith",
    "Herald of Anguish",
    "Pristine Talisman",
    "Mask of Memory",
    "Abundant Growth",
    "Prava of the Steel Legion",
    "Gnarlwood Dryad",
    "Grim Flayer",
    "Skyship Stalker",
    "Siege-Gang Lieutenant",
    "Entreat the Dead",
    "Treason of Isengard",
    "Bloodbraid Challenger",
    "Great Oak Guardian",
    "Treebeard, Gracious Host",
    "Corsairs of Umbar",
    "Slobad, Goblin Tinkerer",
    "Decree of Savagery",
];
