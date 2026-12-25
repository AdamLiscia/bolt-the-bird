//! Cards push 5, lane meta6: the Standard and Modern meta cards core lane meta6's pieces unlock
//! (bolt-core game/w5c_meta6.rs). Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json.
//! Tests: tests/w5_meta6.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds};
use bolt_core::{LpPdCheck, W5cMeta6Effect, W5cMeta6When};

fn m6(e: W5cMeta6Effect) -> Effect {
    Effect::LaneW5cMeta6(e)
}

/// "Cycling {cost}" ({cost}, discard this card: draw a card).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

fn opponent() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Consign to Memory" => s(
            &["Replicate {1}", "Counter target triggered ability or colorless spell."],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{1}");
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
                let f = Filter {
                    abilities: true,
                    lp_pd_check: LpPdCheck::W5cM6TriggeredOrColorlessSpell,
                    ..SPELL
                };
                spell(d, vec![f], vec![Effect::CounterSpellOrAbility(0)]);
            },
        ),
        "Engineered Explosives" => s(
            &[
                "Sunburst",
                "{2}, Sacrifice this artifact: Destroy each nonland permanent with mana value equal to the number of charge counters on this artifact.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta6.sunburst = true;
                d.lp_pb.w4c_mass_fresh_kind_counters = true; // a new object has none
                let e = m6(W5cMeta6Effect::DestroyNonlandManaValueIsKindCounters);
                let n = activated(d, "{2}", false, vec![], vec![e]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Psychic Frog" => s(
            &[
                "Whenever this creature deals combat damage to a player or planeswalker, draw a card.",
                "Discard a card: Put a +1/+1 counter on this creature.",
                "Exile three cards from your graveyard: This creature gains flying until end of turn.",
            ],
            |d, _| {
                let hit = When::LaneW5cMeta6(W5cMeta6When::CombatDamageToPlayerOrPlaneswalker);
                on(d, hit, vec![], vec![draw(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].discard_cost = true;
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
                d.activated[n].exile_graveyard_card = true;
                d.lp_pb.w5c_meta6.exile_graveyard_n = 3;
            },
        ),
        "Spoils of the Vault" => s(
            &["Choose a card name. Reveal cards from the top of your library until you reveal a card with that name, then put that card into your hand. Exile all other cards revealed this way, and you lose 1 life for each of the exiled cards."],
            |d, _| {
                d.lp_pb.w5c_meta6.spoils = true;
                spell(d, vec![], vec![m6(W5cMeta6Effect::SpoilsOfTheVault)]);
            },
        ),
        "Heartless Act" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with no counters on it.",
                "\u{2022} Remove up to three counters from target creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true; // core lane H's counter choice
                let bare = Filter {
                    lp_pd_check: LpPdCheck::W5cM6NoCounters,
                    ..CREATURE
                };
                let strip = Effect::LaneW3cH(W3cHEffect::Remove {
                    from: W3cHFrom::Slot(0),
                    kinds: W3cHKinds::Any,
                    n: 3,
                    up_to: true,
                });
                modes(
                    d,
                    vec![
                        Ability::new(vec![bare], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![strip]),
                    ],
                );
            },
        ),
        "The Wandering Emperor" => s(
            &[
                "As long as The Wandering Emperor entered this turn, you may activate her loyalty abilities any time you could cast an instant.",
                "+1: Put a +1/+1 counter on up to one target creature. It gains first strike until end of turn.",
                "\u{2212}1: Create a 2/2 white Samurai creature token with vigilance.",
                "\u{2212}2: Exile target tapped creature. You gain 2 life.",
            ],
            |d, t| {
                d.lp_pb.w5c_meta6.loyalty_instant_the_turn_it_entered = true;
                let strike = Effect::Grant {
                    slot: 0,
                    keywords: Keywords::FIRST_STRIKE,
                };
                loyalty(d, 1, up_to(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, strike]));
                let samurai = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("samurai_2_2_white_vigilance"),
                    n: 1,
                };
                loyalty(d, -1, Ability::new(vec![], vec![samurai]));
                let tapped = Filter {
                    tapped_only: true,
                    ..CREATURE
                };
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                loyalty(d, -2, Ability::new(vec![tapped], vec![Effect::Exile(0), gain]));
            },
        ),
        "Intimidation Tactics" => s(
            &[
                "Target opponent reveals their hand. You choose an artifact or creature card from it. Exile that card.",
                "Cycling {3}",
            ],
            |d, _| {
                let e = m6(W5cMeta6Effect::ChooseArtifactOrCreatureFromHand {
                    slot: 0,
                    graveyard: false,
                });
                spell(d, vec![opponent()], vec![e]);
                cycling(d, "{3}");
            },
        ),
        "Dreams of Steel and Oil" => s(
            &["Target opponent reveals their hand. You choose an artifact or creature card from it, then choose an artifact or creature card from their graveyard. Exile the chosen cards."],
            |d, _| {
                let e = m6(W5cMeta6Effect::ChooseArtifactOrCreatureFromHand {
                    slot: 0,
                    graveyard: true,
                });
                spell(d, vec![opponent()], vec![e]);
            },
        ),
        "Planar Genesis" => s(
            &["Look at the top four cards of your library. You may put a land card from among them onto the battlefield tapped. If you don't, put a card from among them into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| spell(d, vec![], vec![m6(W5cMeta6Effect::LookLandOrCard(4))]),
        ),
        "Sundering Titan" => s(
            &["When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands."],
            |d, _| {
                let e = m6(W5cMeta6Effect::DestroyLandOfEachBasicType);
                on(d, When::Enters, vec![], vec![e]);
                on(d, When::LeavesBattlefield, vec![], vec![e]);
            },
        ),
        "Steamcore Scholar" => s(
            &["When this creature enters, draw two cards. Then discard two cards unless you discard an instant or sorcery card or a creature card with flying."],
            |d, _| on(d, When::Enters, vec![], vec![draw(2), m6(W5cMeta6Effect::DiscardTwoUnless)]),
        ),
        "Atraxa, Grand Unifier" => s(
            &["When Atraxa enters, reveal the top ten cards of your library. For each card type, you may put a card of that type from among the revealed cards into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| on(d, When::Enters, vec![], vec![m6(W5cMeta6Effect::RevealTopOneOfEachType(10))]),
        ),
        "Ambitious Augmenter" => s(
            &[
                "Increment",
                "When this creature dies, if it had one or more counters on it, create a 0/0 green and blue Fractal creature token, then put this creature's counters on that token.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true; // its counters as it last existed (core lane H)
                on(d, When::YouCast, vec![], vec![Effect::IncrementSelf]);
                // The "if" reads counters fixed as it died, so checking it on resolution is the same.
                let fractal = m6(W5cMeta6Effect::FractalWithLastCounters { def: t.grown("fractal") });
                on(d, When::Dies, vec![], vec![fractal]);
            },
        ),
        "Khan, Vengeful Heart" => s(
            &[
                "When Khan enters, you may sacrifice another creature or artifact. If you do, draw two cards.",
                "You may cast this card from exile.",
            ],
            |d, _| {
                let sac = m6(W5cMeta6Effect::MaySacrificeAnotherArtifactOrCreature);
                on(d, When::Enters, vec![], vec![sac, draw(2)]);
                d.zones.cast_from_exile = true;
            },
        ),
        "Gemstone Mine" => s(
            &[
                "This land enters with three mining counters on it.",
                "{T}, Remove a mining counter from this land: Add one mana of any color. If there are no mining counters on this land, sacrifice it.",
            ],
            |d, _| {
                d.zones.enters_with_kind_counters = 3;
                d.lp_pb.w4c_mass_fresh_kind_counters = true;
                d.mana = Some(ManaSource {
                    colorless: false,
                    colors: [true; 5],
                });
                d.mana_ext.colored_removes_kind_counter = true;
                d.lp_pb.w5c_meta6.sacrifice_without_kind_counters = true;
            },
        ),
        "Bristlebane Battler" => s(
            &[
                "Trample, ward {2}",
                "This creature enters with five -1/-1 counters on it.",
                "Whenever another creature you control enters while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.ward = ManaCost::parse("{2}");
                d.mana_ext.enters_with_minus_counters = 5;
                d.lp_pb.w3c_h.on = true;
                let has = Condition::W3cHAtLeast(W3cHCount::OnSource(W3cHKinds::MINUS), 1);
                let remove = Effect::LaneW3cH(W3cHEffect::Remove {
                    from: W3cHFrom::Source,
                    kinds: W3cHKinds::MINUS,
                    n: 1,
                    up_to: false,
                });
                conditional(d, When::AnotherCreatureYouControlEnters, has, vec![], vec![remove]);
            },
        ),
        _ => None,
    }
}

pub const W5_META6_SCRIPTED: &[&str] = &[
    "Consign to Memory",
    "Engineered Explosives",
    "Psychic Frog",
    "Spoils of the Vault",
    "Heartless Act",
    "The Wandering Emperor",
    "Intimidation Tactics",
    "Dreams of Steel and Oil",
    "Planar Genesis",
    "Sundering Titan",
    "Steamcore Scholar",
    "Atraxa, Grand Unifier",
    "Ambitious Augmenter",
    "Khan, Vengeful Heart",
    "Gemstone Mine",
    "Bristlebane Battler",
];
