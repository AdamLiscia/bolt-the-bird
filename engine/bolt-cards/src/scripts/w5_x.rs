//! Cards push 5, lane X: the next most-used Commander cards (pool round 4), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_x.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};

/// Count on resolution, then do it (lane w3_c_a's count engine).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Count once on resolution; the effects after it read `N::Kept`.
fn keep(n: N) -> Effect {
    W3cAEffect::Keep(n).effect()
}

const YOUR_CREATURES: N = N::Permanents(W::You, What::CREATURE);
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// A static on `scope` granting `power`/`toughness` and `keywords`, as Anthem of Champions'.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Tooth and Nail's search, for enchantments ("reveal" isn't modelled).
        "Plea for Guidance" => s(
            &["Search your library for up to two enchantment cards, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let find = Effect::Search { what: SearchFor::Enchantment, to: SearchTo::Hand, n: 2, kicked_n: None };
                spell(d, vec![], vec![find]);
            },
        ),
        // As Bite Down: the two slots can't overlap (yours / not yours).
        "Hard-Hitting Question" => s(
            &["Target creature you control deals damage equal to its power to target creature or planeswalker you don't control."],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }])
            },
        ),
        // As Beregond of the Guard; Appa is an Ally himself.
        "Appa, the Vigilant" => s(
            &["Whenever Appa or another Ally you control enters, creatures you control get +1/+1 and gain flying and vigilance until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::FLYING.with(Keywords::VIGILANCE) },
                ];
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], effects);
            },
        ),
        "Myr Scrapling" => s(&["Sacrifice this creature: Put a +1/+1 counter on target creature."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Suplex.
        "Agate Assault" => s(
            &[
                "Choose one —",
                "• Agate Assault deals 4 damage to target creature. If that creature would die this turn, exile it instead.",
                "• Exile target artifact.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::ExileIfDiesThisTurn(0), damage(4, Recipient::Target(0))]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Exile(0)]),
                    ],
                );
            },
        ),
        "Antagonize" => s(&["Target creature gets +4/+3 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 4, 3)]);
        }),
        "Jace's Ingenuity" => s(&["Draw three cards."], |d, _| spell(d, vec![], vec![draw(3)])),
        "Mind Sculpt" => s(&["Target opponent mills seven cards."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            spell(d, vec![opponent], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 7 }]);
        }),
        "Gaea's Anthem" => s(&["Creatures you control get +1/+1."], |d, _| {
            anthem(d, Scope::YourCreatures, 1, 1, Keywords::NONE);
        }),
        // As Cybernetic Specialist's, without the tap.
        "Tomb Trawler" => s(&["{2}: Put target card from your graveyard on the bottom of your library."], |d, _| {
            activated(d, "{2}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::ToLibrary(0, false)]);
        }),
        "Spider-Man, Peter Parker" => s(
            &["Whenever you gain life, put a +1/+1 counter on target creature you control. It gains indestructible until end of turn."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, grant(0, Keywords::INDESTRUCTIBLE)];
                on(d, When::YouGainLife, vec![YOUR_CREATURE], effects);
            },
        ),
        "Scale of Chiss-Goria" => s(
            &["Affinity for artifacts", "{T}: Target creature gets +0/+1 until end of turn."],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                activated(d, "", true, vec![CREATURE], vec![pump(0, 0, 1)]);
            },
        ),
        // Sun Titan's attack half, for creature cards.
        "Bishop of Rebirth" => s(
            &["Whenever this creature attacks, you may return target creature card with mana value 3 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                may(d, When::Attacks, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Charge Through" => s(&["Target creature gains trample until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![grant(0, Keywords::TRAMPLE), draw(1)]);
        }),
        // Changeling as Chomping Changeling's; the pump as Undulating Witness's.
        "Mistwalker" => s(&["Changeling", "{1}{U}: This creature gets +1/-1 until end of turn."], |d, _| {
            d.changeling = true;
            activated(d, "{1}{U}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: -1 }]);
        }),
        // As Blade Splicer: it isn't a Golem, so "other" Golems are all of them.
        "Sensor Splicer" => s(
            &[
                "When this creature enters, create a 3/3 colorless Phyrexian Golem artifact creature token.",
                "Golem creatures you control have vigilance.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.golem, n: 1 }]);
                static_on(d, Scope::OtherYourSubtype("Golem"), false, Keywords::VIGILANCE);
            },
        ),
        "Momo, Rambunctious Rascal" => s(
            &["When Momo enters, he deals 4 damage to target tapped creature an opponent controls."],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![tapped], vec![damage(4, Recipient::Target(0))]);
            },
        ),
        "Serra's Guardian" => s(&["Other creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::VIGILANCE);
        }),
        "Phantom Ninja" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Storm Fleet Sprinter" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Titanic Growth" => s(&["Target creature gets +4/+4 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 4, 4)]);
        }),
        "Rage Reflection" => s(&["Creatures you control have double strike."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::DOUBLE_STRIKE);
        }),
        "Mighty Leap" => s(&["Target creature gets +2/+2 and gains flying until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 2), grant(0, Keywords::FLYING)]);
        }),
        "Uncaged Fury" => s(&["Target creature gets +1/+1 and gains double strike until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 1, 1), grant(0, Keywords::DOUBLE_STRIKE)]);
        }),
        "Moaning Wall" => s(&["Cycling {2}"], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Unruly Mob" => s(&["Whenever another creature you control dies, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // Entwined as Tooth and Nail: each "target" is its own word, so both may be the same permanent.
        "Dream's Grip" => s(
            &["Choose one —", "• Tap target permanent.", "• Untap target permanent.", "Entwine {1}"],
            |d, _| {
                let permanent = Filter { players: false, any_permanent: true, ..Filter::ANY };
                modes(
                    d,
                    vec![
                        Ability::new(vec![permanent], vec![Effect::Tap(0)]),
                        Ability::new(vec![permanent], vec![Effect::UntapTarget(0)]),
                        Ability::new(vec![permanent, permanent], vec![Effect::Tap(0), Effect::UntapTarget(1)]),
                    ],
                );
                d.entwine = ManaCost::parse("{1}");
            },
        ),
        "Scour All Possibilities" => s(&["Scry 2, then draw a card.", "Flashback {4}{U}"], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
            d.flashback = ManaCost::parse("{4}{U}");
        }),
        // Crew as Turtle Blimp's.
        "High-Speed Hoverbike" => s(&["When this Vehicle enters, tap up to one target creature.", "Crew 1"], |d, _| {
            d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::Tap(0)]) });
            let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[i].crew = 1;
        }),
        // As Relentless Dead's pay-then-return.
        "Tenacious Dead" => s(
            &["When this creature dies, you may pay {1}{B}. If you do, return it to the battlefield tapped under its owner's control."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}{B}").expect("cost"));
                on(d, When::Dies, vec![], vec![pay, Effect::ReturnSelfTapped]);
            },
        ),
        // The return as Eternal Dragon's.
        "Gutterbones" => s(
            &[
                "This creature enters tapped.",
                "{1}{B}: Return this card from your graveyard to your hand. Activate only during your turn and only if an opponent lost life this turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                let only = Condition::Both(Box::new(Condition::YourTurn), Box::new(Condition::OpponentLostLifeThisTurn));
                d.activated[n].lpa_only_if = Some(only);
            },
        ),
        // As Force of Negation's counter, any spell.
        "Assert Authority" => s(
            &[
                "Affinity for artifacts",
                "Counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                spell(d, vec![SPELL], vec![Effect::CounterExile(0)]);
            },
        ),
        // Suspend as Rift Sower's.
        "Shivan Meteor" => s(&["Shivan Meteor deals 13 damage to target creature.", "Suspend 2—{1}{R}{R}"], |d, _| {
            spell(d, vec![CREATURE], vec![damage(13, Recipient::Target(0))]);
            let n = activated(d, "{1}{R}{R}", false, vec![], vec![Effect::SuspendSource(2)]);
            d.activated[n].plot = true;
            d.activated[n].sorcery = true;
        }),
        "Cunning Sparkmage" => s(&["{T}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Ravenous Rats" => s(&["When this creature enters, target opponent discards a card."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            on(d, When::Enters, vec![opponent], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        "Chronomaton" => s(&["{1}, {T}: Put a +1/+1 counter on this creature."], |d, _| {
            activated(d, "{1}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Aura Blast" => s(&["Destroy target enchantment.", "Draw a card."], |d, _| {
            let enchantment = Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
            spell(d, vec![enchantment], vec![Effect::Destroy(0), draw(1)]);
        }),
        "Leonin Scimitar" => s(&["Equipped creature gets +1/+1.", "Equip {1}"], |d, _| {
            attached(d, false, 1, 1, Keywords::NONE);
            equip(d, "{1}");
        }),
        "Darksteel Axe" => s(&["Equipped creature gets +2/+0.", "Equip {2}"], |d, _| {
            attached(d, false, 2, 0, Keywords::NONE);
            equip(d, "{2}");
        }),
        "Ritual of Rejuvenation" => s(&["You gain 4 life.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }, draw(1)]);
        }),
        "Arcane Encyclopedia" => s(&["{3}, {T}: Draw a card."], |d, _| {
            activated(d, "{3}", true, vec![], vec![draw(1)]);
        }),
        "Fountain of Renewal" => s(
            &["At the beginning of your upkeep, you gain 1 life.", "{3}, Sacrifice this artifact: Draw a card."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Infectious Horror" => s(&["Whenever this creature attacks, each opponent loses 2 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
        }),
        "Elvish Doomsayer" => s(&["When this creature dies, each opponent discards a card."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        "Center Soul" => s(
            &["Target creature you control gains protection from the color of your choice until end of turn.", "Rebound"],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0)), Effect::Rebound]),
        ),
        // The mana as Fertile Ground's.
        "Verdant Haven" => s(
            &[
                "Enchant land",
                "When this Aura enters, you gain 2 life.",
                "Whenever enchanted land is tapped for mana, its controller adds an additional one mana of any color.",
            ],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                d.mana_ext.enchanted_land_extra_any = true;
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        // Storm as Sprouting Vines'.
        "Weather the Storm" => s(&["You gain 3 life.", "Storm"], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        // The initiative as White Plume Adventurer's.
        "Stirring Bard" => s(
            &[
                "When this creature enters, you take the initiative.",
                "Mantle of Inspiration — {T}: Target creature gains menace and haste until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::TakeInitiative)]);
                activated(d, "", true, vec![CREATURE], vec![grant(0, Keywords::MENACE.with(Keywords::HASTE))]);
            },
        ),
        "Marble Chalice" => s(&["{T}: You gain 1 life."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // Hada is an Ally herself.
        "Hada Freeblade" => s(
            &["Whenever this creature or another Ally you control enters, you may put a +1/+1 counter on this creature."],
            |d, _| may(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // As Leyline of the Void's opening hand and Spirit of the Hearth's hexproof.
        "Leyline of Sanctity" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "You have hexproof.",
            ],
            |d, _| {
                d.leyline = true;
                d.player_hexproof = true;
            },
        ),
        // Heroic as Hero of Iroas's.
        "Brigone, Soldier of Meletis" => s(
            &[
                "Heroic — Whenever you cast a spell that targets Brigone, put a +1/+1 counter on Brigone.",
                "{T}, Remove a +1/+1 counter from Brigone: Draw a card.",
            ],
            |d, _| {
                on(d, When::YouCastSpellTargetingThis, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Captain Storm, Cosmium Raider" => s(
            &["Whenever an artifact you control enters, put a +1/+1 counter on target Pirate you control."],
            |d, _| {
                let pirate = Filter { subtype: Some("Pirate"), ..YOUR_CREATURE };
                on(d, When::ArtifactYouControlEnters, vec![pirate], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Fear of Lost Teeth" => s(&["When this creature dies, it deals 1 damage to any target and you gain 1 life."], |d, _| {
            let effects = vec![damage(1, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }];
            on(d, When::Dies, vec![Filter::ANY], effects);
        }),
        // As Two-Headed Sliver.
        "Shadow Sliver" => s(&["All Sliver creatures have shadow."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::SHADOW);
        }),
        "Bramble Wurm" => s(
            &["When this creature enters, you gain 5 life.", "{2}{G}, Exile this card from your graveyard: You gain 5 life."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                let n = activated(d, "{2}{G}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // The reduction as Karador's.
        "Overwhelming Remorse" => s(
            &["This spell costs {1} less to cast for each creature card in your graveyard.", "Exile target creature or planeswalker."],
            |d, _| {
                d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Exile(0)]);
            },
        ),
        // As Gauntlets of Light's first lines, with Bear Umbra's umbra armor.
        "Treefolk Umbra" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +0/+2 and assigns combat damage equal to its toughness rather than its power.",
                "Umbra armor",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 2, Keywords::NONE);
                d.lp_b.enchanted_assigns_by_toughness = true;
                d.umbra_armor = true;
            },
        ),
        "Belligerent Guest" => s(&["Whenever this creature deals combat damage to a player, create a Blood token."], |d, t| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.blood, n: 1 }]);
        }),
        // As Squad Rallier's look ("reveal" isn't modelled).
        "Militia Bugler" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal a creature card with power 2 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::CreaturePowerAtMost(2), chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // As Ruin Grinder's mountaincycling.
        "Furnace Host Charger" => s(&["Mountaincycling {2}"], |d, _| {
            let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: false };
            let n = activated(d, "{2}", false, vec![], vec![search(mountain, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        // Madness as Stromkirk Occultist's.
        "Skophos Reaver" => s(&["During your turn, this creature gets +2/+0.", "Madness {1}{R}"], |d, _| {
            static_on(d, Scope::This, true, Keywords::NONE);
            d.statics.last_mut().expect("the static").power = 2;
            d.mana_ext.madness = Some(ManaCost::parse("{1}{R}").expect("cost"));
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        // As Izzet Locket.
        "Gruul Locket" => s(
            &["{T}: Add {R} or {G}.", "{R/G}{R/G}{R/G}{R/G}, {T}, Sacrifice this artifact: Draw two cards."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
                let n = activated(d, "{R/G}{R/G}{R/G}{R/G}", true, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Phyrexian Digester" => s(&["Infect"], |d, _| d.infect = true),
        // As Kemba's Banner's For Mirrodin! (the red Rebel).
        "Dragonwing Glider" => s(
            &["For Mirrodin!", "Equipped creature gets +2/+2 and has flying and haste.", "Equip {3}{R}{R}"],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
                attached(d, false, 2, 2, Keywords::FLYING.with(Keywords::HASTE));
                equip(d, "{3}{R}{R}");
            },
        ),
        "Agate-Blade Assassin" => s(
            &["Whenever this creature attacks, defending player loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::DefendingPlayer, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::Attacks, vec![], drain);
            },
        ),
        "Thistledown Players" => s(&["Whenever this creature attacks, untap target nonland permanent."], |d, _| {
            let nonland = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, ..Filter::ANY };
            on(d, When::Attacks, vec![nonland], vec![Effect::UntapTarget(0)]);
        }),
        // As Incubation's look.
        "Basic Conjuration" => s(
            &["Look at the top six cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. You gain 3 life."],
            |d, _| {
                let creature = Pick::CreatureManaValueAtMost(u32::MAX);
                let look = Effect::LookAtTop { n: 6, pick: creature, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                spell(d, vec![], vec![look, Effect::GainLife { who: Who::You, n: 3 }]);
            },
        ),
        // As Panic Spellbomb.
        "Origin Spellbomb" => s(
            &[
                "{1}, {T}, Sacrifice this artifact: Create a 1/1 colorless Myr artifact creature token.",
                "When this artifact is put into a graveyard from the battlefield, you may pay {W}. If you do, draw a card.",
            ],
            |d, t| {
                let n = activated(d, "{1}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.myr, n: 1 }]);
                d.activated[n].sacrifice_self = true;
                let pay = Effect::MayPay(ManaCost::parse("{W}").expect("a mana cost"));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![pay, draw(1)]);
            },
        ),
        // Delirium as Grim Flayer's.
        "Spineseeker Centipede" => s(
            &[
                "When this creature enters, search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "Delirium — This creature gets +1/+2 and has vigilance as long as there are four or more card types among cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                static_on(d, Scope::This, false, Keywords::VIGILANCE);
                let st = d.statics.last_mut().expect("the static");
                (st.power, st.toughness) = (1, 2);
                st.condition = Some(StaticCondition::LpPbDelirium);
            },
        ),
        // Dash as Kolaghan's.
        "Lightning Berserker" => s(&["{R}: This creature gets +1/+0 until end of turn.", "Dash {R}"], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            d.alt_cost = Some((ManaCost::parse("{R}").expect("cost"), 0));
            d.mana_ext.dash = true;
        }),
        // The graveyard cast as Demonic Embrace's.
        "Rona, Sheoldred's Faithful" => s(
            &[
                "Whenever you cast an instant or sorcery spell, each opponent loses 1 life.",
                "You may cast this card from your graveyard by discarding two cards in addition to paying its other costs.",
            ],
            |d, _| {
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
                d.zones.w3c_e.ways = vec![bolt_core::W3cEWay { from: bolt_core::W3cEFrom::ThisCard, discard: 2, ..bolt_core::W3cEWay::NONE }];
            },
        ),
        // The crime trigger as Hardbristle Bandit's.
        "Raven of Fell Omens" => s(
            &["Whenever you commit a crime, each opponent loses 1 life and you gain 1 life. This ability triggers only once each turn."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], drain);
            },
        ),
        "Hissing Iguanar" => s(
            &["Whenever another creature dies, you may have this creature deal 1 damage to target player or planeswalker."],
            |d, _| {
                let player_or_walker = Filter { creatures: false, ..Filter::ANY };
                may(d, When::AnotherCreatureDies, vec![player_or_walker], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // The X/X as lane w3_c_a's TokenXx, on Myr Enforcer's colorless Construct.
        "Oviya Pashiri, Sage Lifecrafter" => s(
            &[
                "{2}{G}, {T}: Create a 1/1 colorless Servo artifact creature token.",
                "{4}{G}, {T}: Create an X/X colorless Construct artifact creature token, where X is the number of creatures you control.",
            ],
            |d, t| {
                activated(d, "{2}{G}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.servo, n: 1 }]);
                activated(d, "{4}{G}", true, vec![], vec![run(YOUR_CREATURES, Do::TokenXx { def: t.construct_x })]);
            },
        ),
        "Foul-Tongue Shriek" => s(
            &["Target opponent loses 1 life for each attacking creature you control. You gain that much life."],
            |d, _| {
                let attackers = N::Permanents(W::You, What { attacking: true, ..What::CREATURE });
                let effects = vec![keep(attackers), run(N::Kept, Do::LoseLife(W::Slot(0))), run(N::Kept, Do::GainLife(W::You))];
                spell(d, vec![OPPONENT], effects);
            },
        ),
        "Gruesome Fate" => s(&["Each opponent loses 1 life for each creature you control."], |d, _| {
            spell(d, vec![], vec![run(YOUR_CREATURES, Do::LoseLife(W::Opponents))]);
        }),
        // Lands from the top as Augur of Autumn's (looking is information only).
        "Radha, Heart of Keld" => s(
            &[
                "During your turn, Radha has first strike.",
                "You may look at the top card of your library any time, and you may play lands from the top of your library.",
                "{4}{R}{G}: Radha gets +X/+X until end of turn, where X is the number of lands you control.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                d.lands_from_top = true;
                let lands = N::Permanents(W::You, What::LAND);
                activated(d, "{4}{R}{G}", false, vec![], vec![run(lands, Do::Pump { on: On::Source, power: 1, toughness: 1 })]);
            },
        ),
        "Nightmare" => s(&["Nightmare's power and toughness are each equal to the number of Swamps you control."], |d, _| {
            let swamps = N::Permanents(W::You, What { land: true, ..What::sub(&["Swamp"]) });
            d.subsystems.w3c_a.cda = Some((Some(swamps), Some(swamps)));
        }),
        "Eivor, Battle-Ready" => s(
            &["Whenever Eivor attacks, it deals damage equal to the number of Equipment you control to each opponent."],
            |d, _| {
                let equipment = N::Permanents(W::You, What::sub(&["Equipment"]));
                on(d, When::Attacks, vec![], vec![run(equipment, Do::Damage(To::Players(W::Opponents)))]);
            },
        ),
        // Each player's Food as Party Dude's.
        "Elephant-Mandrill" => s(
            &[
                "When this creature enters, each player creates a Food token.",
                "At the beginning of combat on your turn, this creature gets +1/+1 until end of turn for each artifact your opponents control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneW4cP910(bolt_core::W4cP910Effect::EachPlayerCreates { def: t.food })]);
                let theirs = N::Permanents(W::Opponents, What::ARTIFACT);
                on(d, When::BeginCombatYourTurn, vec![], vec![run(theirs, Do::Pump { on: On::Source, power: 1, toughness: 1 })]);
            },
        ),
        // The pump as Frontline Rush's.
        "Treeguard Duo" => s(
            &["When this creature enters, until end of turn, target creature you control gains vigilance and gets +X/+X, where X is the number of creatures you control."],
            |d, _| {
                let effects = vec![grant(0, Keywords::VIGILANCE), Effect::PumpPerCreatures { slot: 0, attacking: false }];
                on(d, When::Enters, vec![YOUR_CREATURE], effects);
            },
        ),
        "Atrocious Experiment" => s(&["Target player mills two cards, draws two cards, and loses 2 life."], |d, _| {
            let who = Who::TargetPlayer(0);
            let effects = vec![Effect::Mill { who, n: 2 }, Effect::Draw { who, n: 2 }, Effect::LoseLife { who, n: 2 }];
            spell(d, vec![Filter::PLAYER], effects);
        }),
        // As Snapcaster Mage, with plot as Railway Brawler's.
        "Slickshot Lockpicker" => s(
            &[
                "When this creature enters, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost.",
                "Plot {2}{U}",
            ],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::GrantFlashback(0)]);
                let n = activated(d, "{2}{U}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Devoid as Drowner of Hope's.
        "Eldrazi Repurposer" => s(
            &["Devoid", "When you cast this spell and when this creature dies, create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                d.colors = [false; 5];
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 };
                on(d, When::CastThisSpell, vec![], vec![spawn]);
                on(d, When::Dies, vec![], vec![spawn]);
            },
        ),
        "Vial Smasher, Gleeful Grenadier" => s(
            &["Whenever another outlaw you control enters, Vial Smasher deals 1 damage to target opponent."],
            |d, _| {
                let outlaws = When::AnotherYouControlEntersWithAnySubtype(&["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"]);
                on(d, outlaws, vec![OPPONENT], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Break Through the Line" => s(
            &["{R}: Target creature with power 2 or less gains haste until end of turn and can't be blocked this turn."],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                activated(d, "{R}", false, vec![small], vec![grant(0, Keywords::HASTE.with(Keywords::UNBLOCKABLE))]);
            },
        ),
        // As Myojin of Night's Reach, with Ghalta's "any number of creature cards from your hand".
        "Myojin of Life's Web" => s(
            &[
                "Myojin of Life's Web enters with a divinity counter on it if you cast it from your hand.",
                "Myojin of Life's Web has indestructible as long as it has a divinity counter on it.",
                "Remove a divinity counter from Myojin of Life's Web: Put any number of creature cards from your hand onto the battlefield.",
            ],
            |d, _| {
                d.lp_r.enters_with_kind_counter_if_cast_from_hand = true;
                static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(1));
                let n = activated(d, "", false, vec![], vec![Effect::CreaturesFromHand]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        // Modular 1 as Arcbound Ravager's.
        "Arcbound Worker" => s(&["Modular 1"], |d, _| {
            d.lp_pb.w3c_h.on = true;
            d.enters_counters = Some((1, Condition::Always));
            const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
            let machine = Filter { artifact_cards: true, ..CREATURE };
            let share = Effect::LaneW3cH(bolt_core::W3cHEffect::With {
                count: bolt_core::W3cHCount::OnSource(bolt_core::W3cHKinds::PLUS),
                e: &SHARE,
            });
            may(d, When::Dies, vec![machine], vec![share]);
        }),
        // Bolster as Dromoka, the Eternal's.
        "Echoes of the Kin Tree" => s(&["{2}{W}: Bolster 1."], |d, _| {
            activated(d, "{2}{W}", false, vec![], vec![Effect::LaneLpU(bolt_core::LpUEffect::Bolster(1))]);
        }),
        // The trigger as Mai, Scornful Striker's.
        "Ebon Drake" => s(&["Whenever a player casts a spell, you lose 1 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::You, n: 1 };
            on(d, When::W4cP910(bolt_core::W4cP910When::PlayerCastsSpell), vec![], vec![lose]);
        }),
        _ => None,
    }
}

pub const W5_X_SCRIPTED: &[&str] = &[
    "Plea for Guidance",
    "Hard-Hitting Question",
    "Appa, the Vigilant",
    "Myr Scrapling",
    "Agate Assault",
    "Antagonize",
    "Jace's Ingenuity",
    "Mind Sculpt",
    "Gaea's Anthem",
    "Tomb Trawler",
    "Spider-Man, Peter Parker",
    "Scale of Chiss-Goria",
    "Bishop of Rebirth",
    "Charge Through",
    "Mistwalker",
    "Sensor Splicer",
    "Momo, Rambunctious Rascal",
    "Serra's Guardian",
    "Phantom Ninja",
    "Storm Fleet Sprinter",
    "Titanic Growth",
    "Rage Reflection",
    "Mighty Leap",
    "Uncaged Fury",
    "Moaning Wall",
    "Unruly Mob",
    "Dream's Grip",
    "Scour All Possibilities",
    "High-Speed Hoverbike",
    "Tenacious Dead",
    "Gutterbones",
    "Assert Authority",
    "Shivan Meteor",
    "Cunning Sparkmage",
    "Ravenous Rats",
    "Chronomaton",
    "Aura Blast",
    "Leonin Scimitar",
    "Darksteel Axe",
    "Ritual of Rejuvenation",
    "Arcane Encyclopedia",
    "Fountain of Renewal",
    "Infectious Horror",
    "Elvish Doomsayer",
    "Center Soul",
    "Verdant Haven",
    "Weather the Storm",
    "Stirring Bard",
    "Marble Chalice",
    "Hada Freeblade",
    "Leyline of Sanctity",
    "Brigone, Soldier of Meletis",
    "Captain Storm, Cosmium Raider",
    "Fear of Lost Teeth",
    "Shadow Sliver",
    "Bramble Wurm",
    "Overwhelming Remorse",
    "Treefolk Umbra",
    "Belligerent Guest",
    "Militia Bugler",
    "Furnace Host Charger",
    "Skophos Reaver",
    "Gruul Locket",
    "Phyrexian Digester",
    "Dragonwing Glider",
    "Agate-Blade Assassin",
    "Thistledown Players",
    "Basic Conjuration",
    "Origin Spellbomb",
    "Spineseeker Centipede",
    "Lightning Berserker",
    "Rona, Sheoldred's Faithful",
    "Raven of Fell Omens",
    "Hissing Iguanar",
    "Oviya Pashiri, Sage Lifecrafter",
    "Foul-Tongue Shriek",
    "Gruesome Fate",
    "Radha, Heart of Keld",
    "Nightmare",
    "Eivor, Battle-Ready",
    "Elephant-Mandrill",
    "Treeguard Duo",
    "Atrocious Experiment",
    "Slickshot Lockpicker",
    "Eldrazi Repurposer",
    "Vial Smasher, Gleeful Grenadier",
    "Break Through the Line",
    "Myojin of Life's Web",
    "Arcbound Worker",
    "Echoes of the Kin Tree",
    "Ebon Drake",
];
