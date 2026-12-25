//! Cards push 5, lane J: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_j.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{LpPbEffect, LpPdEffect};

/// No permanent types and no players: set the ones a card names.
const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const ENCHANTMENT: Filter = Filter {
    enchantments: true,
    ..NOTHING
};

/// Count on resolution, then do it (w3_c_a's `run`).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Evoke {cost}", as Slithermuse's (w3_l14's `evoke`).
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

/// "Suspend N—{cost}" (CR 702.62), as Rift Sower's (w3_d15's `suspend`).
fn suspend(d: &mut CardDef, n: u8, cost: &str) {
    let i = activated(d, cost, false, vec![], vec![Effect::SuspendSource(n)]);
    d.activated[i].plot = true;
    d.activated[i].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Flusterstorm's counter, plus a draw.
        "Disrupt" => s(
            &["Counter target instant or sorcery spell unless its controller pays {1}.", "Draw a card."],
            |d, _| {
                let instant_or_sorcery = Filter {
                    spell_instant_or_sorcery: true,
                    ..SPELL
                };
                spell(d, vec![instant_or_sorcery], vec![Effect::CounterUnlessPays(0, 1, 1), draw(1)]);
            },
        ),
        // Monk Realist's enters trigger, evoke as Faultgrinder's.
        "Wispmare" => s(&["When this creature enters, destroy target enchantment.", "Evoke {W}"], |d, _| {
            on(d, When::Enters, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
            evoke(d, "{W}");
        }),
        // Cascade as Into the Time Vortex's; haste is a keyword line.
        "Boarding Party" => s(&["Cascade"], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        // Malevolent Whispers' effects, without madness.
        "Traitorous Instinct" => s(
            &["Gain control of target creature until end of turn. Untap that creature. Until end of turn, it gets +2/+0 and gains haste."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Pump {
                        slot: 0,
                        power: 2,
                        toughness: 0,
                    },
                    Effect::Grant {
                        slot: 0,
                        keywords: Keywords::HASTE,
                    },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // Blight Grenade's -3/-3, then Sram's Expertise's free cast.
        "Yahenni's Expertise" => s(
            &[
                "All creatures get -3/-3 until end of turn.",
                "You may cast a spell with mana value 3 or less from your hand without paying its mana cost.",
            ],
            |d, _| {
                let effects = vec![
                    Effect::PumpAll {
                        who: Who::You,
                        power: -3,
                        toughness: -3,
                    },
                    Effect::PumpAll {
                        who: Who::EachOpponent,
                        power: -3,
                        toughness: -3,
                    },
                    Effect::MayCastFromHandFree { max_mv: 3 },
                ];
                spell(d, vec![], effects);
            },
        ),
        // Wish counters and the tutor as Wishclaw Talisman's.
        "Ring of Three Wishes" => s(
            &[
                "This artifact enters with three wish counters on it.",
                "{5}, {T}, Remove a wish counter from this artifact: Search your library for a card, put that card into your hand, then shuffle.",
            ],
            |d, _| {
                d.zones.enters_with_kind_counters = 3;
                let n = activated(d, "{5}", true, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        // As Planar Incision.
        "Spaceshift" => s(
            &["Exile target artifact or creature, then return that card to the battlefield under its owner's control with a +1/+1 counter on it."],
            |d, _| {
                let f = Filter {
                    creatures: true,
                    artifacts: true,
                    ..NOTHING
                };
                spell(d, vec![f], vec![Effect::LaneLpPd(LpPdEffect::BlinkToOwnerWithCounter(0))]);
            },
        ),
        // Daydream's blink, as a sorcery-speed ability on another creature you control.
        "Lilysplash Mentor" => s(
            &["{1}{G}{U}: Exile another target creature you control, then return it to the battlefield under its owner's control with a +1/+1 counter on it. Activate only as a sorcery."],
            |d, _| {
                let other = Filter {
                    other: true,
                    ..YOUR_CREATURE
                };
                let blink = Effect::LaneLpPd(LpPdEffect::BlinkToOwnerWithCounter(0));
                let n = activated(d, "{1}{G}{U}", false, vec![other], vec![blink]);
                d.activated[n].sorcery = true;
            },
        ),
        // Suspend as Rift Sower's; {C}{C} as Worn Powerstone's.
        "Sol Talisman" => s(&["Suspend 3—{1}", "{T}: Add {C}{C}."], |d, _| {
            suspend(d, 3, "{1}");
            d.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            d.mana_amount = 2;
        }),
        // The discount as Lyse Hext's; the ping as a noncreature cast trigger.
        "Longshot, Rebel Bowman" => s(
            &[
                "Noncreature spells you cast cost {1} less to cast.",
                "Whenever you cast a noncreature spell, Longshot deals 2 damage to each opponent.",
            ],
            |d, _| {
                d.mana_ext.noncreature_spell_discount = 1;
                on(d, When::YouCastNoncreature, vec![], vec![damage(2, Recipient::EachOpponent)]);
            },
        ),
        // As Skyshroud Poacher, for Goblins.
        "Moggcatcher" => s(
            &["{3}, {T}: Search your library for a Goblin permanent card, put it onto the battlefield, then shuffle."],
            |d, _| {
                let goblin = search(SearchFor::GrPcPermanentSubtype("Goblin"), SearchTo::Battlefield { tapped: false });
                activated(d, "{3}", true, vec![], vec![goblin]);
            },
        ),
        // Storm as Grapeshot's: put_pending_copies asks a new target for each copy (the same one is
        // allowed), which is "you may choose new targets for the copies".
        "Tendrils of Agony" => s(&["Target player loses 2 life and you gain 2 life.", "Storm"], |d, _| {
            let effects = vec![
                Effect::LoseLife {
                    who: Who::TargetPlayer(0),
                    n: 2,
                },
                Effect::GainLife { who: Who::You, n: 2 },
            ];
            spell(d, vec![Filter::PLAYER], effects);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        // Echo of Eons' wheel, Frantic Search's untap, and Heartless Conscription's self-exile (the spell
        // is on the stack while the wheel shuffles, so exiling it last is the same).
        "Time Spiral" => s(
            &["Exile Time Spiral. Each player shuffles their hand and graveyard into their library, then draws seven cards. You untap up to six lands."],
            |d, _| {
                let effects = vec![
                    Effect::LaneLpPb(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven),
                    Effect::UntapLandsUpToChosen(6),
                    Effect::ExileSourceSpell,
                ];
                spell(d, vec![], effects);
            },
        ),
        // Menace as Captain N'ghathrod's; the token as Havengul Runebinder's.
        "Graf Harvest" => s(
            &[
                "Zombies you control have menace.",
                "{3}{B}, Exile a creature card from your graveyard: Create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Zombie"), false, Keywords::MENACE);
                let zombie = Effect::CreateToken {
                    who: Who::You,
                    def: t.zombie,
                    n: 1,
                };
                let n = activated(d, "{3}{B}", false, vec![], vec![zombie]);
                d.activated[n].exile_creature_card = true;
            },
        ),
        // "During your upkeep" as Sundial of the Infinite's.
        "Gate to Phyrexia" => s(
            &["Sacrifice a creature: Destroy target artifact. Activate only during your upkeep and only once each turn."],
            |d, _| {
                let n = activated(d, "", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].once_each_turn = true;
                d.activated[n].lpa_only_if = Some(Condition::LpGuYourUpkeep);
            },
        ),
        "Etherium Spinner" => s(
            &["Whenever you cast a spell with mana value 4 or greater, create a 1/1 colorless Thopter artifact creature token with flying."],
            |d, t| {
                let thopter = Effect::CreateToken {
                    who: Who::You,
                    def: t.thopter,
                    n: 1,
                };
                on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![thopter]);
            },
        ),
        // As Sword of Fire and Ice; the hand counts as w3_c_a's, "that player" the damaged one.
        "Sword of War and Peace" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from red and from white.",
                "Whenever equipped creature deals combat damage to a player, this Equipment deals damage to that player equal to the number of cards in their hand and you gain 1 life for each card in your hand.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                // WUBRG: white and red (CR 702.16).
                d.statics.last_mut().expect("just added").protection = [true, false, false, true, false];
                let effects = vec![
                    run(N::Hand(W::About), Do::Damage(To::Players(W::About))),
                    run(N::Hand(W::You), Do::GainLife(W::You)),
                ];
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], effects);
                equip(d, "{2}");
            },
        ),
        // As Den of the Bugbear; "defending player's graveyard" as Rakshasa Debaser's.
        "Hive of the Eye Tyrant" => s(
            &[
                "If you control two or more other lands, this land enters tapped.",
                "{T}: Add {B}.",
                "{3}{B}: Until end of turn, this land becomes a 3/3 black Beholder creature with menace and \"Whenever this creature attacks, exile target card from defending player's graveyard.\" It's still a land.",
            ],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(1);
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &["Beholder"],
                    keywords: Keywords::MENACE,
                    colors: Some([false, false, true, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{3}{B}", false, vec![], vec![animate]);
                let card = Filter {
                    mp_that_player: true,
                    ..graveyard_cards(false, Controller::Opponent)
                };
                conditional(d, When::Attacks, Condition::AnimatedByOwnAbility, vec![card], vec![Effect::Exile(0)]);
            },
        ),
        // "Up to two" as Yavimaya Elder's search.
        "Ranger of Eos" => s(
            &["When this creature enters, you may search your library for up to two creature cards with mana value 1 or less, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let two = Effect::Search {
                    what: SearchFor::CreatureMvAtMost(1),
                    to: SearchTo::Hand,
                    n: 2,
                    kicked_n: None,
                };
                may(d, When::Enters, vec![], vec![two]);
            },
        ),
        // Devoid as Drowner of Hope's; the Spawn are the shared colorless 0/1 with "Sacrifice: Add {C}".
        "Spawn-Gang Commander" => s(
            &[
                "Devoid",
                "When you cast this spell, create three 0/1 colorless Eldrazi Spawn creature tokens with \"Sacrifice this token: Add {C}.\"",
                "{1}{C}, Sacrifice an Eldrazi: This creature deals 2 damage to any target.",
            ],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                let spawn = Effect::CreateToken {
                    who: Who::You,
                    def: t.eldrazi_spawn,
                    n: 3,
                };
                on(d, When::CastThisSpell, vec![], vec![spawn]);
                let n = activated(d, "{1}{C}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].sacrifice_subtype = Some("Eldrazi");
            },
        ),
        // God-Eternal Bontu's sacrifice-and-draw, as a sorcery; plot as Outcaster Trailblazer's.
        "Pitiless Carnage" => s(
            &["Sacrifice any number of permanents you control, then draw that many cards.", "Plot {1}{B}{B}"],
            |d, _| {
                spell(d, vec![], vec![Effect::SacrificeOthersDrawThatMany]);
                let n = activated(d, "{1}{B}{B}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // "A land" is yours or an opponent's: one trigger for each.
        "Sarinth Greatwurm" => s(&["Whenever a land enters, create a tapped Powerstone token."], |d, t| {
            let stone = Effect::CreateTokensTapped {
                def: t.powerstone,
                n: 1,
            };
            on(d, When::LandYouControlEnters, vec![], vec![stone]);
            on(d, When::LandOpponentControlsEnters, vec![], vec![stone]);
        }),
        // An aura as Twinblade Blessing; the land back as pg_lp_w's `mdfc_land`.
        "Glasswing Grace // Age-Graced Chapel" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2 and has flying and lifelink.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {W} or {B}.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::FLYING.with(Keywords::LIFELINK));
                d.modal_back = true;
                let b = d.back.as_mut().expect("the land face");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
            },
        ),
        // "Double the power" as +X/+0, X each one's power (w3_c_a's `It`); vigilance as Cactusfolk
        // Sureshot's grant with no power floor; the leave trigger as God-Eternal Oketra's.
        "God-Eternal Rhonas" => s(
            &[
                "When God-Eternal Rhonas enters, double the power of each other creature you control until end of turn. Those creatures gain vigilance until end of turn.",
                "When God-Eternal Rhonas dies or is put into exile from the battlefield, you may put it into its owner's library third from the top.",
            ],
            |d, _| {
                let double = run(
                    N::It(Stat::Power),
                    Do::Pump {
                        on: On::Each(W::You, What::CREATURE.other()),
                        power: 1,
                        toughness: 0,
                    },
                );
                let vigilance = Effect::LaneLpPb(LpPbEffect::G9(bolt_core::G9Effect::GrantOthersPowerAtLeast(i32::MIN, Keywords::VIGILANCE)));
                on(d, When::Enters, vec![], vec![double, vigilance]);
                let mut a = Ability::new(vec![], vec![Effect::SourceThirdFromTop]).optional();
                a.condition = Some(Condition::SourceInGraveyardOrExile);
                d.triggers.push(Trigger {
                    when: When::LeavesBattlefield,
                    ability: a,
                });
            },
        ),
        // The Treasure as Professional Face-Breaker's; the back's {U} per artifact as w3_c_a's mana counts.
        "Storm the Vault // Vault of Catlacan" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, create a Treasure token.",
                "At the beginning of your end step, if you control five or more artifacts, transform Storm the Vault.",
                "Back: {T}: Add one mana of any color.",
                "Back: {T}: Add {U} for each artifact you control.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 1,
                };
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![treasure]);
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::ControlArtifactsAtLeast(5), vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("the land face");
                b.mana = Some(ManaSource::of(&Color::ALL));
                let blue = W3cAEffect::Mana(N::Permanents(W::You, What::ARTIFACT), W3cAMana::Color(1)).effect();
                activated(b, "", true, vec![], vec![blue]);
            },
        ),
        _ => None,
    }
}

pub const W5_J_SCRIPTED: &[&str] = &[
    "Disrupt",
    "Wispmare",
    "Boarding Party",
    "Traitorous Instinct",
    "Yahenni's Expertise",
    "Ring of Three Wishes",
    "Spaceshift",
    "Lilysplash Mentor",
    "Sol Talisman",
    "Longshot, Rebel Bowman",
    "Moggcatcher",
    "Tendrils of Agony",
    "Time Spiral",
    "Graf Harvest",
    "Gate to Phyrexia",
    "Etherium Spinner",
    "Sword of War and Peace",
    "Hive of the Eye Tyrant",
    "Ranger of Eos",
    "Spawn-Gang Commander",
    "Pitiless Carnage",
    "Sarinth Greatwurm",
    "Glasswing Grace // Age-Graced Chapel",
    "God-Eternal Rhonas",
    "Storm the Vault // Vault of Catlacan",
];
