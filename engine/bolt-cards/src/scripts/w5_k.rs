//! Cards push 5, lane K: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_k.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{G5Effect, LpPaEffect, LpPbEffect, LpPbManaUse, W4cZonecast2Effect};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// Extort (CR 702.101), as week_wa's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (game/mp_pb.rs).
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Batterskull" => s(
            &[
                "Living weapon",
                "Equipped creature gets +4/+4 and has vigilance and lifelink.",
                "{3}: Return this Equipment to its owner's hand.",
                "Equip {5}",
            ],
            |d, t| {
                // Living weapon as Kaldra Compleat (pg_c): a 0/0 black Phyrexian Germ, then attach.
                let germ = Effect::CreateToken { who: Who::You, def: t.germ, n: 1 };
                on(d, When::Enters, vec![], vec![germ, Effect::AttachToCreated]);
                attached(d, false, 4, 4, Keywords::VIGILANCE.with(Keywords::LIFELINK));
                activated(d, "{3}", false, vec![], vec![Effect::BounceSelf]);
                equip(d, "{5}");
            },
        ),
        "Tune the Narrative" => s(&["Draw a card. You get {E}{E} ."], |d, _| {
            spell(d, vec![], vec![draw(1), Effect::Energy(2)]);
        }),
        // As Painted Bluffs (w3_d2).
        "Unknown Shores" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color."], |d, _| {
            colorless(d);
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
        }),
        "Leonin Warleader" => s(
            &["Whenever this creature attacks, create two 1/1 white Cat creature tokens with lifelink that are tapped and attacking."],
            |d, t| {
                let cats = Effect::CreateTokensTappedAndAttacking { def: t.grown("cat_1_1_white_lifelink"), n: 2 };
                on(d, When::Attacks, vec![], vec![cats]);
            },
        ),
        "Dust Bowl" => s(&["{T}: Add {C}.", "{3}, {T}, Sacrifice a land: Destroy target nonbasic land."], |d, _| {
            colorless(d);
            let nonbasic = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                lands: true,
                nonbasic: true,
                ..Filter::ANY
            };
            let n = activated(d, "{3}", true, vec![nonbasic], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_land = true;
        }),
        "Laid to Rest" => s(
            &[
                "Whenever a Human you control dies, draw a card.",
                "Whenever a creature you control with a +1/+1 counter on it dies, you gain 2 life.",
            ],
            |d, _| {
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Human"), vec![], vec![draw(1)]);
                // +1/+1 counters only, as Meltstrider Eulogist (w3_s10).
                d.lp_pa.counter_creature_dies_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![gain(2)]);
            },
        ),
        // "Each other": Bushmaster has deathtouch itself, so the scope may include it.
        "Bushmaster, Coiled Henchman" => s(
            &["Each other creature you control with a +1/+1 counter on it has deathtouch."],
            |d, _| static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::DEATHTOUCH),
        ),
        "Rally at the Hornburg" => s(
            &["Create two 1/1 white Human Soldier creature tokens. Humans you control gain haste until end of turn."],
            |d, t| {
                let make = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 2 };
                let haste = Effect::GrantSubtypeYouControlEot { sub: "Human", keywords: Keywords::HASTE };
                spell(d, vec![], vec![make, haste]);
            },
        ),
        "Thoughtseize" => s(
            &["Target player reveals their hand. You choose a nonland card from it. That player discards that card. You lose 2 life."],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::You, n: 2 };
                spell(d, vec![Filter::PLAYER], vec![Effect::ChooseDiscard { slot: 0 }, lose]);
            },
        ),
        "Thought Erasure" => s(
            &["Target opponent reveals their hand. You choose a nonland card from it. That player discards that card.", "Surveil 1."],
            |d, _| spell(d, vec![OPPONENT], vec![Effect::ChooseDiscard { slot: 0 }, Effect::Surveil { n: 1 }]),
        ),
        "Ice Tunnel" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
        }),
        "Kazandu Nectarpot" => s(&["Landfall — Whenever a land you control enters, you gain 1 life."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![gain(1)]);
        }),
        "Live or Die" => s(
            &["Choose one —", "• Return target creature card from your graveyard to the battlefield.", "• Destroy target creature."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![Effect::Reanimate(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Graceful Adept" => s(&["You have no maximum hand size."], |d, _| d.no_max_hand_size = true),
        "Introduction to Prophecy" => s(&["Scry 2, then draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
        }),
        "Fell" => s(&["Destroy target creature."], |d, _| spell(d, vec![CREATURE], vec![Effect::Destroy(0)])),
        "Sword of Body and Mind" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from green and from blue.",
                "Whenever equipped creature deals combat damage to a player, you create a 2/2 green Wolf creature token and that player mills ten cards.",
                "Equip {2}",
            ],
            |d, t| {
                attached(d, false, 2, 2, Keywords::NONE);
                // WUBRG: blue and green (CR 702.16).
                d.statics.last_mut().expect("just added").protection = [false, true, false, false, true];
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                let mill = Effect::Mill { who: Who::DefendingPlayer, n: 10 };
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![wolf, mill]);
                equip(d, "{2}");
            },
        ),
        "Forebear's Blade" => s(
            &[
                "Equipped creature gets +3/+0 and has vigilance and trample.",
                "Whenever equipped creature dies, attach this Equipment to target creature you control.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 3, 0, Keywords::VIGILANCE.with(Keywords::TRAMPLE));
                on(d, When::EquippedDies, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                equip(d, "{3}");
            },
        ),
        "Draconic Muralists" => s(
            &["When this creature dies, you may search your library for a Dragon card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Dies, vec![], vec![search(SearchFor::Subtype("Dragon"), SearchTo::Hand)]),
        ),
        "Zephyr Boots" => s(
            &[
                "Equipped creature has flying.",
                "Whenever equipped creature deals combat damage to a player, draw a card, then discard a card.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::FLYING);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1), discard(1)]);
                equip(d, "{2}");
            },
        ),
        "Dead Weight" => s(&["Enchant creature", "Enchanted creature gets -2/-2."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, -2, -2, Keywords::NONE);
        }),
        "Whispering Wizard" => s(
            &["Whenever you cast a noncreature spell, create a 1/1 white Spirit creature token with flying. This ability triggers only once each turn."],
            |d, t| {
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                on(d, When::YouCastNoncreature, vec![], vec![Effect::OnlyOnceEachTurn, spirit]);
            },
        ),
        "Ivora, Insatiable Heir" => s(
            &[
                "When Ivora enters and whenever it deals combat damage to a player, create a Blood token.",
                "Whenever you discard a card, put a +1/+1 counter on Ivora.",
            ],
            |d, t| {
                let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 1 };
                on(d, When::Enters, vec![], vec![blood]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![blood]);
                on(d, When::YouDiscard, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Mephitic Draught" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, you draw a card and you lose 1 life."],
            |d, _| {
                let effects = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                on(d, When::Enters, vec![], effects.clone());
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], effects);
            },
        ),
        "Peace of Mind" => s(&["{W}, Discard a card: You gain 3 life."], |d, _| {
            let n = activated(d, "{W}", false, vec![], vec![gain(3)]);
            d.activated[n].discard_cost = true;
        }),
        "Syndic of Tithes" => s(&["Extort"], |d, _| extort(d)),
        // As Bartolomé del Presidio (pg_p3_staples).
        "Hammerhead, Maggia Boss" => s(&["Sacrifice another creature or artifact: Put a +1/+1 counter on Hammerhead."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_artifact_or_creature = true;
            d.activated[n].sacrifice_another = true;
        }),
        "Artful Dodge" => s(&["Target creature can't be blocked this turn.", "Flashback {U}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            d.flashback = ManaCost::parse("{U}");
        }),
        "Distinguished Conjurer" => s(
            &[
                "Whenever another creature you control enters, you gain 1 life.",
                "{4}{W}, {T}: Exile another target creature you control, then return it to the battlefield under its owner's control.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
                let other = Filter { other: true, ..YOUR_CREATURE };
                activated(d, "{4}{W}", true, vec![other], vec![Effect::BlinkSlotToOwner(0)]);
            },
        ),
        "Slice from the Shadows" => s(&["This spell can't be countered.", "Target creature gets -X/-X until end of turn."], |d, _| {
            d.uncounterable = true;
            spell(d, vec![CREATURE], vec![Effect::PumpMinusXMinusX(0)]);
        }),
        "Pearl of Wisdom" => s(&["This spell costs {1} less to cast if you control an Otter.", "Draw two cards."], |d, _| {
            d.reduction = Some(Reduction::IfYouControl("Otter".into(), 1));
            spell(d, vec![], vec![draw(2)]);
        }),
        "Kinjalli's Caller" => s(&["Dinosaur spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Dinosaur", 1));
        }),
        "Oneirophage" => s(&["Whenever you draw a card, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Breath Weapon (pre_pa).
        "Fiery Cannonade" => s(&["Fiery Cannonade deals 2 damage to each non-Pirate creature."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPb(LpPbEffect::G5(G5Effect::DamageEachCreatureExceptSubtype(2, "Pirate")))]);
        }),
        "Devil Dinosaur" => s(&["Other Dinosaurs you control get +1/+1 and have hexproof."], |d, _| {
            lord(d, "Dinosaur");
            d.statics.last_mut().expect("just added").keywords = Keywords::HEXPROOF;
        }),
        "Leonin Lightscribe" => s(
            &["Magecraft — Whenever you cast or copy an instant or sorcery spell, creatures you control get +1/+1 until end of turn."],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![pump]);
            },
        ),
        "Rampage of the Valkyries" => s(
            &[
                "When this enchantment enters, create a 4/4 white Angel creature token with flying and vigilance.",
                "Whenever an Angel you control dies, each other player sacrifices a creature of their choice.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.angel_4_vigilance, n: 1 }]);
                // "Each other player" as Grave Pact (pg_d2): every opponent.
                let sac = Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 };
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Angel"), vec![], vec![sac]);
            },
        ),
        "Whip Silk" => s(&["Enchant creature", "Enchanted creature has reach.", "{G}: Return this Aura to its owner's hand."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 0, 0, Keywords::REACH);
            activated(d, "{G}", false, vec![], vec![Effect::BounceSelf]);
        }),
        "You See a Pair of Goblins" => s(
            &[
                "Choose one —",
                "• Charge Them — Creatures you control get +2/+0 until end of turn.",
                "• Befriend Them — Create two 1/1 red Goblin creature tokens.",
            ],
            |d, t| {
                let goblins = Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 2 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 0 }]),
                        Ability::new(vec![], vec![goblins]),
                    ],
                );
            },
        ),
        // As Rebuff the Wicked (pg_p3_interact).
        "Keep Safe" => s(&["Counter target spell that targets a permanent you control.", "Draw a card."], |d, _| {
            let spell_at_yours = Filter { targets_your_permanent: true, ..SPELL };
            spell(d, vec![spell_at_yours], vec![Effect::Counter(0), draw(1)]);
        }),
        "Hall of Tagsin" => s(
            &["{T}: Add {C}.", "{1}, {T}: Add one mana of any color.", "{4}, {T}: Create a tapped Powerstone token."],
            |d, t| {
                colorless(d);
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                activated(d, "{4}", true, vec![], vec![Effect::LaneLpPa(LpPaEffect::TokenTapped(t.powerstone))]);
            },
        ),
        "Colossification" => s(
            &["Enchant creature", "When this Aura enters, tap enchanted creature.", "Enchanted creature gets +20/+20."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                attached(d, false, 20, 20, Keywords::NONE);
            },
        ),
        // As Abraded Bluffs (w3_d15).
        "Forlorn Flats" => s(
            &["This land enters tapped.", "When this land enters, it deals 1 damage to target opponent.", "{T}: Add {W} or {B}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![OPPONENT], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
            },
        ),
        // X targets as Dregs of Sorrow (w3_l14), at most 20.
        "By Force" => s(&["Destroy X target artifacts."], |d, _| {
            let effects: Vec<Effect> = (0..20).map(Effect::Destroy).collect();
            let mut a = Ability::new(vec![ARTIFACT; 20], effects);
            a.min_targets = Some(0);
            a.targets_exactly_x = true;
            d.spell = Some(a);
        }),
        "Contingency Plan" => s(&["Surveil 5."], |d, _| spell(d, vec![], vec![Effect::Surveil { n: 5 }])),
        "Gruul War Plow" => s(
            &["Creatures you control have trample.", "{1}{R}{G}: This artifact becomes a 4/4 Juggernaut artifact creature until end of turn."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::TRAMPLE);
                let animate = Effect::BecomeCreatureUntilEot { power: 4, toughness: 4, subtype: "Juggernaut", keywords: Keywords::NONE };
                activated(d, "{1}{R}{G}", false, vec![], vec![animate]);
            },
        ),
        "Destructive Revelry" => s(
            &["Destroy target artifact or enchantment. Destructive Revelry deals 2 damage to that permanent's controller."],
            |d, _| spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::DestroyDamageController { slot: 0, n: 2 }]),
        ),
        "Sanctify" => s(&["Destroy target artifact or enchantment. You gain 3 life."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), gain(3)]);
        }),
        "Dalakos, Crafter of Wonders" => s(
            &[
                "{T}: Add {C}{C}. Spend this mana only to cast artifact spells or activate abilities of artifacts.",
                "Equipped creatures you control have flying and haste.",
            ],
            |d, _| {
                // The mana as Hargilde, Kindly Runechanter (pg_p3_dorks).
                colorless(d);
                d.mana_amount = 2;
                d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
                static_on(d, Scope::LpFYourEquippedCreatures, false, Keywords::FLYING.with(Keywords::HASTE));
            },
        ),
        "Miner's Guidewing" => s(&["When this creature dies, target creature you control explores."], |d, _| {
            on(d, When::Dies, vec![YOUR_CREATURE], vec![Effect::Explore(0)]);
        }),
        "Crumbling Vestige" => s(
            &["This land enters tapped.", "When this land enters, add one mana of any color.", "{T}: Add {C}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::AddManaAnyColor]);
                colorless(d);
            },
        ),
        // As Voltaic Key (pg_b).
        "Filigree Sages" => s(&["{2}{U}: Untap target artifact."], |d, _| {
            activated(d, "{2}{U}", false, vec![ARTIFACT], vec![Effect::UntapTarget(0)]);
        }),
        // As Old Thrush (w3_s8).
        "Boggart Harbinger" => s(
            &["When this creature enters, you may search your library for a Goblin card, reveal it, then shuffle and put that card on top."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Goblin"), SearchTo::Top)]),
        ),
        "Paladin of Predation" => s(&["Toxic 6", "This creature can't be blocked by creatures with power 2 or less."], |d, _| {
            d.toxic = 6;
            d.not_blocked_by_power_at_most = Some(2);
        }),
        // As Stuck in Summoner's Sanctum (w3_s11) and Cage of Hands (w3_d9).
        "Petrify" => s(
            &["Enchant artifact or creature", "Enchanted permanent can't attack or block, and its activated abilities can't be activated."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![Filter { artifacts: true, ..CREATURE }], vec![]));
                d.zones.enchanted_cant_attack_or_block = true;
                attached(d, false, 0, 0, Keywords::NONE); // an empty static: the flag is read from static sources
                d.enchanted_stops_activations = true;
            },
        ),
        "Ob Nixilis, Unshackled" => s(
            &[
                "Whenever an opponent searches their library, that player sacrifices a creature of their choice and loses 10 life.",
                "Whenever another creature dies, put a +1/+1 counter on Ob Nixilis.",
            ],
            |d, _| {
                let sac = Effect::SacrificeCreatures { who: Who::ThatPlayer, n: 1 };
                let lose = Effect::LoseLife { who: Who::ThatPlayer, n: 10 };
                on(d, When::OpponentSearchesLibrary, vec![], vec![sac, lose]);
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // Partner with as Rocksteady, Mutant Marauder's (w3_d2); the leaves trigger as Bloodtracker's (w3_c_a).
        "Toothy, Imaginary Friend" => s(
            &[
                "Partner with Pir, Imaginative Rascal",
                "Whenever you draw a card, put a +1/+1 counter on Toothy.",
                "When Toothy leaves the battlefield, draw a card for each +1/+1 counter on it.",
            ],
            |d, _| {
                let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Pir, Imaginative Rascal"]), to: SearchTo::Hand };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let draws = W3cAEffect::Run(N::Source(Stat::PlusCounters), Do::Draw(W::You)).effect();
                on(d, When::LeavesBattlefield, vec![], vec![draws]);
            },
        ),
        // As Leyline of Mutation (pg_grow_r5_pb).
        "Jodah, Archmage Eternal" => s(&["You may pay {W}{U}{B}{R}{G} rather than pay the mana cost for spells you cast."], |d, _| {
            d.lp_pb.g5_alt_wubrg = true;
        }),
        "From Beyond" => s(
            &[
                "Devoid",
                "At the beginning of your upkeep, create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\"",
                "{1}{G}, Sacrifice this enchantment: Search your library for an Eldrazi card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let scion = Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![scion]);
                let n = activated(d, "{1}{G}", false, vec![], vec![search(SearchFor::Subtype("Eldrazi"), SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Void Shatter" => s(
            &["Devoid", "Counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                spell(d, vec![SPELL], vec![Effect::CounterExile(0)]);
            },
        ),
        "Pia Nalaar, Consul of Revival" => s(
            &[
                "Thopters you control have haste.",
                "Whenever you play a land from exile or cast a spell from exile, create a 1/1 colorless Thopter artifact creature token with flying.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Thopter"), false, Keywords::HASTE); // she isn't one
                on(d, When::YouPlayCardFromExile, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
            },
        ),
        "Aragorn, the Uniter" => s(
            &[
                "Whenever you cast a white spell, create a 1/1 white Human Soldier creature token.",
                "Whenever you cast a blue spell, scry 2.",
                "Whenever you cast a red spell, Aragorn deals 3 damage to target opponent.",
                "Whenever you cast a green spell, target creature gets +4/+4 until end of turn.",
            ],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 1 };
                on(d, When::YouCastColor(Color::White as usize), vec![], vec![soldier]);
                on(d, When::YouCastColor(Color::Blue as usize), vec![], vec![Effect::Scry { n: 2 }]);
                on(d, When::YouCastColor(Color::Red as usize), vec![OPPONENT], vec![damage(3, Recipient::Target(0))]);
                let pump = Effect::Pump { slot: 0, power: 4, toughness: 4 };
                on(d, When::YouCastColor(Color::Green as usize), vec![CREATURE], vec![pump]);
            },
        ),
        "Voldaren Epicure" => s(&["When this creature enters, it deals 1 damage to each opponent. Create a Blood token."], |d, t| {
            let blood = Effect::CreateToken { who: Who::You, def: t.blood, n: 1 };
            on(d, When::Enters, vec![], vec![damage(1, Recipient::EachOpponent), blood]);
        }),
        "Ant Queen" => s(&["{1}{G}: Create a 1/1 green Insect creature token."], |d, t| {
            activated(d, "{1}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("insect_1_1_green"), n: 1 }]);
        }),
        "Null Brooch" => s(&["{2}, {T}, Discard your hand: Counter target noncreature spell."], |d, _| {
            let noncreature = Filter { spell_creature: Some(false), ..SPELL };
            let n = activated(d, "{2}", true, vec![noncreature], vec![Effect::Counter(0)]);
            d.activated[n].discard_hand = true;
        }),
        "Patchwork Automaton" => s(&["Ward {2}", "Whenever you cast an artifact spell, put a +1/+1 counter on this creature."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            on(d, When::YouCastArtifact, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Doomed Traveler" => s(&["When this creature dies, create a 1/1 white Spirit creature token with flying."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
        }),
        "Corrupt" => s(
            &["Corrupt deals damage to any target equal to the number of Swamps you control. You gain life equal to the damage dealt this way."],
            |d, _| {
                let swamps = N::Permanents(W::You, What::sub(&["Swamp"]));
                let hit = W3cAEffect::Run(swamps, Do::Damage(To::Slot(0))).effect();
                let heal = W3cAEffect::Run(N::DamageDealtThisWay, Do::GainLife(W::You)).effect();
                spell(d, vec![Filter::ANY], vec![hit, heal]);
            },
        ),
        "Squirrel Mob" => s(&["This creature gets +1/+1 for each other Squirrel on the battlefield."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            let others = N::Permanents(W::Everyone, What::sub(&["Squirrel"]).other());
            (st.power, st.toughness, st.scale) = (1, 1, Some(others.scale()));
        }),
        "Sunspine Lynx" => s(
            &[
                "Players can't gain life.",
                "Damage can't be prevented.",
                "When this creature enters, it deals damage to each player equal to the number of nonbasic lands that player controls.",
            ],
            |d, _| {
                d.lp_pb.players_cant_gain_life = true;
                d.gr_pc.damage_cant_be_prevented = true;
                let nonbasics = N::Permanents(W::Each, What { nonbasic: true, ..What::LAND });
                let hit = W3cAEffect::Run(nonbasics, Do::Damage(To::Players(W::Everyone))).effect();
                on(d, When::Enters, vec![], vec![hit]);
            },
        ),
        // The modes as Mana Leak (pg_b) and Impulse-style looks (pg_grow_r10_pa).
        "Supreme Will" => s(
            &[
                "Choose one —",
                "• Counter target spell unless its controller pays {3}.",
                "• Look at the top four cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                modes(
                    d,
                    vec![Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]), Ability::new(vec![], vec![look])],
                );
            },
        ),
        // As Soul Snuffers (w3_d15).
        "Harbinger of Night" => s(&["At the beginning of your upkeep, put a -1/-1 counter on each creature."], |d, _| {
            let each = vec![Effect::MinusCounterEach(Who::You), Effect::MinusCounterEach(Who::EachOpponent)];
            on(d, When::Upkeep { your_turn_only: true }, vec![], each);
        }),
        // As Explosive Getaway (w3_s23).
        "Guardian of Ghirapur" => s(
            &["When this creature enters, exile up to one other target creature or artifact you control. Return it to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let mine = Filter { artifacts: true, other: true, ..YOUR_CREATURE };
                let mut a = up_to(vec![mine], vec![Effect::Flicker(0)]);
                a.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // As Barbarian Ring (pg_b).
        "Nomad Stadium" => s(
            &[
                "{T}: Add {W}. This land deals 1 damage to you.",
                "Threshold — {W}, {T}, Sacrifice this land: You gain 4 life. Activate only if there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::White]));
                d.pain_colored = true;
                let n = activated(d, "{W}", true, vec![], vec![gain(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].needs_threshold = true;
            },
        ),
        "Elturel Survivors" => s(
            &["Trample, myriad", "As long as this creature is attacking, it gets +X/+0, where X is the number of lands defending player controls."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.mana_ext.myriad = 1;
                // Defending player's lands; nobody (0) while it isn't attacking.
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 0, Some(N::Permanents(W::DefendingIt, What::LAND).scale()));
            },
        ),
        "Hajar, Loyal Bodyguard" => s(
            &["Sacrifice Hajar: Legendary creatures you control get +1/+0 and gain indestructible until end of turn."],
            |d, _| {
                let legends = On::Each(W::You, What { legendary: true, ..What::CREATURE });
                let pump = W3cAEffect::Run(N::Fixed(1), Do::Pump { on: legends, power: 1, toughness: 0 }).effect();
                let grant = W3cAEffect::Grant(legends, Keywords::INDESTRUCTIBLE).effect();
                let n = activated(d, "", false, vec![], vec![pump, grant]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Mjölnir, Storm Hammer" => s(
            &[
                "When Mjölnir enters, attach it to target legendary creature you control.",
                "Whenever equipped creature attacks, tap target creature defending player controls and put a stun counter on it. Then Mjölnir deals damage to each opponent equal to the number of tapped creatures that opponent controls.",
                "Equip {4}",
            ],
            |d, _| {
                let legend = Filter { legendary_only: true, ..YOUR_CREATURE };
                on(d, When::Enters, vec![legend], vec![Effect::Attach { slot: 0 }]);
                // "Target creature defending player controls" as Captain America's Shield (w3_s2).
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                let tapped = N::Permanents(W::Each, What { tapped: true, ..What::CREATURE });
                let hit = W3cAEffect::Run(tapped, Do::Damage(To::Players(W::Opponents))).effect();
                on(d, When::EquippedAttacks, vec![theirs], vec![Effect::TapAndStun(0), hit]);
                equip(d, "{4}");
            },
        ),
        "Abuelo, Ancestral Echo" => s(
            &[
                "Flying, ward {2}",
                "{1}{W}{U}: Exile another target creature or artifact you control. Return it to the battlefield under its owner's control at the beginning of the next end step.",
            ],
            |d, _| {
                // The keyword line as Miirym, Sentinel Wyrm (pg_c); the flicker as Explosive Getaway (w3_s23).
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                let mine = Filter { artifacts: true, other: true, ..YOUR_CREATURE };
                activated(d, "{1}{W}{U}", false, vec![mine], vec![Effect::Flicker(0)]);
            },
        ),
        "Nico Minoru, Runaway" => s(
            &[
                "Whenever you cast a spell from anywhere other than your hand, Nico Minoru deals 2 damage to each opponent.",
                "{2}{R}, {T}, Discard a card: Exile cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost.",
            ],
            |d, _| {
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![damage(2, Recipient::EachOpponent)]);
                d.mana_ext.w4c_zonecast2.on = true;
                let cast = Effect::LaneW4cZonecast2(W4cZonecast2Effect::ExileUntilNonlandCastFree);
                let n = activated(d, "{2}{R}", true, vec![], vec![cast]);
                d.activated[n].discard_cost = true;
            },
        ),
        "Lotus Bloom" => s(&["Suspend 3—{0}", "{T}, Sacrifice this artifact: Add three mana of any one color."], |d, _| {
            d.zones.no_mana_cost = true;
            let n = activated(d, "", true, vec![], vec![W3cAEffect::Mana(N::Fixed(3), W3cAMana::OneColor).effect()]);
            d.activated[n].sacrifice_self = true;
            // Suspend as Glimpse of Tomorrow (pg_c): from your hand as a sorcery, exiled as the cost.
            let n = activated(d, "{0}", false, vec![], vec![Effect::SuspendSource(3)]);
            d.activated[n].plot = true;
            d.activated[n].sorcery = true;
        }),
        "Insidious Will" => s(
            &[
                "Choose one —",
                "• Counter target spell.",
                "• You may choose new targets for target spell.",
                "• Copy target instant or sorcery spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                // As Counterspell, Deflecting Swat (pg_b) and Reverberate (week_wa).
                let instant_or_sorcery = Filter { spell_instant_or_sorcery: true, ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::Counter(0)]),
                        Ability::new(vec![SPELL], vec![Effect::ChangeTargets(0)]),
                        Ability::new(vec![instant_or_sorcery], vec![Effect::CopyTargetSpell(0)]),
                    ],
                );
            },
        ),
        // As Takenuma's channel (pg_d3); "a creature card" is any creature mana value.
        "Corpse Churn" => s(
            &["Mill three cards, then you may return a creature card from your graveyard to your hand."],
            |d, _| {
                let back = Effect::ReturnPickFromGraveyardToHand(Pick::CreatureManaValueAtMost(u32::MAX));
                spell(d, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, Effect::MayContinue, back]);
            },
        ),
        _ => None,
    }
}

pub const W5_K_SCRIPTED: &[&str] = &[
    "Batterskull",
    "Tune the Narrative",
    "Unknown Shores",
    "Leonin Warleader",
    "Dust Bowl",
    "Laid to Rest",
    "Bushmaster, Coiled Henchman",
    "Rally at the Hornburg",
    "Thoughtseize",
    "Thought Erasure",
    "Ice Tunnel",
    "Kazandu Nectarpot",
    "Live or Die",
    "Graceful Adept",
    "Introduction to Prophecy",
    "Fell",
    "Sword of Body and Mind",
    "Forebear's Blade",
    "Draconic Muralists",
    "Zephyr Boots",
    "Dead Weight",
    "Whispering Wizard",
    "Ivora, Insatiable Heir",
    "Mephitic Draught",
    "Peace of Mind",
    "Syndic of Tithes",
    "Hammerhead, Maggia Boss",
    "Artful Dodge",
    "Distinguished Conjurer",
    "Slice from the Shadows",
    "Pearl of Wisdom",
    "Kinjalli's Caller",
    "Oneirophage",
    "Fiery Cannonade",
    "Devil Dinosaur",
    "Leonin Lightscribe",
    "Rampage of the Valkyries",
    "Whip Silk",
    "You See a Pair of Goblins",
    "Keep Safe",
    "Hall of Tagsin",
    "Colossification",
    "Forlorn Flats",
    "By Force",
    "Contingency Plan",
    "Gruul War Plow",
    "Destructive Revelry",
    "Sanctify",
    "Dalakos, Crafter of Wonders",
    "Miner's Guidewing",
    "Crumbling Vestige",
    "Filigree Sages",
    "Boggart Harbinger",
    "Paladin of Predation",
    "Petrify",
    "Ob Nixilis, Unshackled",
    "Toothy, Imaginary Friend",
    "Jodah, Archmage Eternal",
    "From Beyond",
    "Void Shatter",
    "Pia Nalaar, Consul of Revival",
    "Aragorn, the Uniter",
    "Voldaren Epicure",
    "Ant Queen",
    "Null Brooch",
    "Patchwork Automaton",
    "Doomed Traveler",
    "Corrupt",
    "Squirrel Mob",
    "Sunspine Lynx",
    "Supreme Will",
    "Harbinger of Night",
    "Guardian of Ghirapur",
    "Nomad Stadium",
    "Elturel Survivors",
    "Hajar, Loyal Bodyguard",
    "Mjölnir, Storm Hammer",
    "Abuelo, Ancestral Echo",
    "Nico Minoru, Runaway",
    "Lotus Bloom",
    "Insidious Will",
    "Corpse Churn",
];
