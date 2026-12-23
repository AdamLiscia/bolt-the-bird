//! Cards push 3, Standard lane S18: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s18.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpPaEffect, LpPdEffect};

/// Station (CR 702.184), as Hearthhull's (trc_ta).
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// Crew N (CR 702.122).
fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
}

/// "Exhaust — {cost}: ..." (CR 702.177).
fn exhaust(d: &mut CardDef, cost: &str, effects: Vec<Effect>) {
    let n = activated(d, cost, false, vec![], effects);
    d.activated[n].exhaust = true;
}

/// Job select, the equipped creature's extra type, and equip (as Black Mage's Rod, pg_lp_b).
fn job_select(d: &mut CardDef, t: &Tokens, subtype: &'static str, cost: &str) {
    on(
        d,
        When::Enters,
        vec![],
        vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))],
    );
    d.lp_b.equipped_subtype = Some(subtype);
    equip(d, cost);
}

fn cycling(d: &mut CardDef, cost: &str, effect: Effect) {
    let n = activated(d, cost, false, vec![], vec![effect]);
    d.activated[n].from_hand_discard = true;
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn you_gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn pump(power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot: 0,
        power,
        toughness,
    }
}

fn grant(keywords: Keywords) -> Effect {
    Effect::Grant { slot: 0, keywords }
}

/// "if at least four mana was spent to cast it", on `When::YouCastNoncreatureManaSpent`: the mana
/// spent can't change, so checking it as the trigger resolves gives the same result.
fn if_four_spent() -> Effect {
    Effect::LaneLpPa(LpPaEffect::StopUnlessAmountAtLeast(4))
}

const OTHER_YOUR_CREATURE: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};
/// "Target nonland permanent".
const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "SP//dr, Piloted by Peni" => s(&["When SP//dr enters, put a +1/+1 counter on target creature.", "Whenever a modified creature you control deals combat damage to a player, draw a card."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            on(d, When::LpHModifiedYourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        "Starling, Aerial Ally" => s(&["When Starling enters, another target creature you control gains flying until end of turn."], |d, _| {
            on(d, When::Enters, vec![OTHER_YOUR_CREATURE], vec![grant(Keywords::FLYING)]);
        }),
        "Oscorp Research Team" => s(&["{6}{U}: Draw two cards."], |d, _| {
            activated(d, "{6}{U}", false, vec![], vec![draw(2)]);
        }),
        "Scorpion's Sting" => s(&["Target creature gets -3/-3 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(-3, -3)]);
        }),
        "Romantic Rendezvous" => s(&["Discard a card, then draw two cards."], |d, _| {
            spell(d, vec![], vec![discard(1), draw(2)]);
        }),
        "Kraven's Cats" => s(&["{2}{G}: This creature gets +2/+2 until end of turn. Activate only once each turn."], |d, _| {
            let n = activated(d, "{2}{G}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].once_each_turn = true;
        }),
        "Spider-Bot" => s(&["When this creature enters, you may search your library for a basic land card, reveal it, then shuffle and put that card on top."], |d, _| {
            may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Top)]);
        }),
        "Starwinder" => s(&["Whenever a creature you control deals combat damage to a player, you may draw that many cards.", "Warp {2}{U}{U}"], |d, _| {
            may(d, When::YourCreatureDealsCombatDamageToPlayerAmount, vec![], vec![Effect::DrawAmount]);
            d.warp = ManaCost::parse("{2}{U}{U}");
        }),
        "All-Fates Stalker" => s(&["When this creature enters, exile up to one target non-Assassin creature until this creature leaves the battlefield.", "Warp {1}{W}"], |d, _| {
            let other = Filter { not_subtype: Some("Assassin"), ..CREATURE };
            d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::ExileUntilSourceLeaves(0)]) });
            d.warp = ManaCost::parse("{1}{W}");
        }),
        "Atomic Microsizer" => s(&["Equipped creature gets +1/+0.", "Whenever equipped creature attacks, choose up to one target creature. That creature can't be blocked this turn and has base power and toughness 1/1 until end of turn.", "Equip {2}"], |d, _| {
            attached(d, false, 1, 0, Keywords::NONE);
            let shrink = vec![grant(Keywords::UNBLOCKABLE), Effect::BasePtEot { slot: 0, power: 1, toughness: 1 }];
            d.triggers.push(Trigger { when: When::EquippedAttacks, ability: up_to(vec![CREATURE], shrink) });
            equip(d, "{2}");
        }),
        "Monoist Sentry" => s(&[], |_, _| {}),
        "Debris Field Crusher" => s(&["When this Spacecraft enters, it deals 3 damage to any target.", "Station", "8+ | Flying", "{1}{R}: This Spacecraft gets +2/+0 until end of turn."], |d, _| {
            on(d, When::Enters, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            station(d, 8);
            d.keywords = d.keywords.with(Keywords::FLYING);
            let n = activated(d, "{1}{R}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
            d.activated[n].min_kind_counters = 8; // printed in the 8+ box
        }),
        "Remnant Elemental" => s(&["Landfall — Whenever a land you control enters, this creature gets +2/+0 until end of turn."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
        }),
        "Syr Vondam, the Lucent" => s(&["Whenever Syr Vondam enters or attacks, other creatures you control get +1/+0 and gain deathtouch until end of turn."], |d, _| {
            for when in [When::Enters, When::Attacks] {
                on(d, when, vec![], vec![Effect::PumpOthersAndGrant { power: 1, toughness: 0, keywords: Keywords::DEATHTOUCH }]);
            }
        }),
        "Starfighter Pilot" => s(&["Whenever this creature becomes tapped, surveil 1."], |d, _| {
            on(d, When::BecomesTapped, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Illvoi Galeblade" => s(&["{2}, Sacrifice this creature: Draw a card."], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Biosynthic Burst" => s(&["Put a +1/+1 counter on target creature you control. It gains reach, trample, and indestructible until end of turn. Untap it."], |d, _| {
            let k = Keywords::REACH.with(Keywords::TRAMPLE).with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, grant(k), Effect::UntapTarget(0)]);
        }),
        "Intrepid Tenderfoot" => s(&["{3}: Put a +1/+1 counter on this creature. Activate only as a sorcery."], |d, _| {
            let n = activated(d, "{3}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sorcery = true;
        }),
        "Pinnacle Kill-Ship" => s(&["When this Spacecraft enters, it deals 10 damage to up to one target creature.", "Station", "7+ | Flying"], |d, _| {
            d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![damage(10, Recipient::Target(0))]) });
            station(d, 7);
            d.keywords = d.keywords.with(Keywords::FLYING);
        }),
        "Minwu, White Mage" => s(&["Whenever you gain life, put a +1/+1 counter on each Cleric you control."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersOnYourSubtype("Cleric")]);
        }),
        "Seymour Flux" => s(&["At the beginning of your upkeep, you may pay 1 life. If you do, draw a card and put a +1/+1 counter on Seymour Flux."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::MayPayLife(1), draw(1), Effect::CountersSelf { n: 1 }]);
        }),
        "Auron's Inspiration" => s(&["Attacking creatures get +2/+0 until end of turn.", "Flashback {2}{W}{W}"], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPd(LpPdEffect::PumpAllAttackers(2))]);
            d.flashback = ManaCost::parse("{2}{W}{W}");
        }),
        "The Prima Vista" => s(&["Whenever you cast a noncreature spell, if at least four mana was spent to cast it, The Prima Vista becomes an artifact creature until end of turn.", "Crew 2"], |d, _| {
            on(d, When::YouCastNoncreatureManaSpent, vec![], vec![if_four_spent(), Effect::CrewedSelf]);
            crew(d, 2);
        }),
        // The granted trigger is kept on the Equipment, as Black Mage's Rod's.
        "Thief's Knife" => s(&["Job select", "Equipped creature gets +1/+1, has \"Whenever this creature deals combat damage to a player, draw a card,\" and is a Rogue in addition to its other types.", "Equip {4}"], |d, t| {
            d.mana_ext.w4c_bugs4.creature_has_triggers = true;
            job_select(d, t, "Rogue", "{4}");
            attached(d, false, 1, 1, Keywords::NONE);
            on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        "Samurai's Katana" => s(&["Job select", "Equipped creature gets +2/+2, has trample and haste, and is a Samurai in addition to its other types.", "Murasame — Equip {5}"], |d, t| {
            job_select(d, t, "Samurai", "{5}");
            attached(d, false, 2, 2, Keywords::TRAMPLE.with(Keywords::HASTE));
        }),
        "Coliseum Behemoth" => s(&["When this creature enters, choose one —", "• Destroy target artifact or enchantment.", "• Draw a card."], |d, _| {
            on_modal(d, When::Enters, None, vec![
                Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                Ability::new(vec![], vec![draw(1)]),
            ]);
        }),
        "Black Waltz No. 3" => s(&["Whenever you cast a noncreature spell, Black Waltz No. 3 deals 2 damage to each opponent."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![damage(2, Recipient::EachOpponent)]);
        }),
        "Gladiolus Amicitia" => s(&["When Gladiolus Amicitia enters, search your library for a land card, put it onto the battlefield tapped, then shuffle.", "Landfall — Whenever a land you control enters, another target creature you control gets +2/+2 and gains trample until end of turn."], |d, _| {
            on(d, When::Enters, vec![], vec![search(SearchFor::Land, SearchTo::Battlefield { tapped: true })]);
            on(d, When::LandYouControlEnters, vec![OTHER_YOUR_CREATURE], vec![pump(2, 2), grant(Keywords::TRAMPLE)]);
        }),
        "Ring of the Lucii" => s(&["{T}: Add {C}{C}.", "{2}, {T}, Pay 1 life: Tap target nonland permanent."], |d, _| {
            colorless(d);
            d.mana_amount = 2;
            let n = activated(d, "{2}", true, vec![NONLAND], vec![Effect::Tap(0)]);
            d.activated[n].life = 1;
        }),
        "Fate of the Sun-Cryst" => s(&["This spell costs {2} less to cast if it targets a tapped creature.", "Destroy target nonland permanent."], |d, _| {
            d.reduction = Some(Reduction::IfTargetsTapped(2));
            spell(d, vec![NONLAND], vec![Effect::Destroy(0)]);
        }),
        // "+4/+4 instead" as +2/+2 twice, with nothing able to happen between them.
        "You're Not Alone" => s(&["Target creature gets +2/+2 until end of turn. If you control three or more creatures, it gets +4/+4 until end of turn instead."], |d, _| {
            let mut a = Ability::new(vec![CREATURE], vec![pump(2, 2), Effect::StopUnlessCondition, pump(2, 2)]);
            a.condition = Some(Condition::LpJControlCreaturesAtLeast(3));
            d.spell = Some(a);
        }),
        "Malboro" => s(&["Bad Breath — When this creature enters, each opponent discards a card, loses 2 life, and exiles the top three cards of their library.", "Swampcycling {2}"], |d, _| {
            on(d, When::Enters, vec![], vec![
                Effect::Discard { who: Who::EachOpponent, n: 1 },
                Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                Effect::EachOpponentExilesTop(3),
            ]);
            let swamp = SearchFor::LandTypes { types: land_types(&["Swamp"]), basic: false };
            cycling(d, "{2}", search(swamp, SearchTo::Hand));
        }),
        "Blazing Bomb" => s(&["Whenever you cast a noncreature spell, if at least four mana was spent to cast it, put a +1/+1 counter on this creature.", "Blow Up — {T}, Sacrifice this creature: It deals damage equal to its power to target creature. Activate only as a sorcery."], |d, _| {
            on(d, When::YouCastNoncreatureManaSpent, vec![], vec![if_four_spent(), Effect::CountersSelf { n: 1 }]);
            let n = activated(d, "", true, vec![CREATURE], vec![Effect::DamageEqualSourcePower(0)]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].sorcery = true;
        }),
        "Summon: G.F. Ifrit" => s(&["I, II — You may discard a card. If you do, draw a card.", "III, IV — Add {R}."], |d, _| {
            for n in [1, 2] {
                chapter(d, n, Ability::new(vec![], vec![Effect::MayDiscardToDraw]));
            }
            for n in [3, 4] {
                chapter(d, n, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]));
            }
        }),
        "Adventurer's Airship" => s(&["Whenever this Vehicle attacks, draw a card, then discard a card.", "Crew 2"], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(1), discard(1)]);
            crew(d, 2);
        }),
        "Adventurer's Inn" => s(&["When this land enters, you gain 2 life.", "{T}: Add {C}."], |d, _| {
            on(d, When::Enters, vec![], vec![you_gain(2)]);
            colorless(d);
        }),
        "Sharlayan, Nation of Scholars" => s(&["This land enters tapped.", "{T}: Add {W} or {U}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
        }),
        "Unstoppable Plan" => s(&["At the beginning of your end step, untap all nonland permanents you control."], |d, _| {
            on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::UntapNonlandYouControl]);
        }),
        // The power as Adeline's.
        "Lumbering Worldwagon" => s(&["This Vehicle's power is equal to the number of lands you control.", "Whenever this Vehicle enters or attacks, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle.", "Crew 4"], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.scale = Some(Scale::PerLandYouControl);
            for when in [When::Enters, When::Attacks] {
                may(d, when, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
            }
            crew(d, 4);
        }),
        "Air Response Unit" => s(&["Crew 1"], |d, _| crew(d, 1)),
        "Diversion Unit" => s(&["{U}, Sacrifice this creature: Counter target instant or sorcery spell unless its controller pays {3}."], |d, _| {
            let target = Filter { spell_instant_or_sorcery: true, ..SPELL };
            let n = activated(d, "{U}", false, vec![target], vec![Effect::CounterUnlessPays(0, 3, 3)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Fuel the Flames" => s(&["Fuel the Flames deals 2 damage to each creature.", "Cycling {2}"], |d, _| {
            spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
            cycling(d, "{2}", draw(1));
        }),
        "Greenbelt Guardian" => s(&["{G}: Target creature gains trample until end of turn.", "Exhaust — {3}{G}: Put three +1/+1 counters on this creature."], |d, _| {
            activated(d, "{G}", false, vec![CREATURE], vec![grant(Keywords::TRAMPLE)]);
            exhaust(d, "{3}{G}", vec![Effect::CountersSelf { n: 3 }]);
        }),
        "Boosted Sloop" => s(&["Whenever you attack, draw a card, then discard a card.", "Crew 1"], |d, _| {
            on(d, When::YouAttack, vec![], vec![draw(1), discard(1)]);
            crew(d, 1);
        }),
        "Veteran Beastrider" => s(&["At the beginning of your end step, untap each creature you control.", "{2}{G}{W}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::UntapCreaturesYouControl]);
            activated(d, "{2}{G}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        "Reef Roads" => s(&["This land enters tapped unless you control a Mount or Vehicle.", "{T}: Add {U}.", "{1}{U}, {T}, Sacrifice this land: Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\" Activate only as a sorcery."], |d, t| {
            d.enters_tapped_unless = Some(["Mount", "Vehicle"]);
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            let n = activated(d, "{1}{U}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.pilot, n: 1 }]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].sorcery = true;
        }),
        "Voyager Quickwelder" => s(&["Artifact spells you cast cost {1} less to cast."], |d, _| {
            d.lp_gu.artifact_spell_discount = 1;
        }),
        "Keen Buccaneer" => s(&["Exhaust — {1}{U}: Draw a card, then discard a card. Put a +1/+1 counter on this creature."], |d, _| {
            exhaust(d, "{1}{U}", vec![draw(1), discard(1), Effect::CountersSelf { n: 1 }]);
        }),
        "Deathless Pilot" => s(&["This creature saddles Mounts and crews Vehicles as though its power were 2 greater.", "{3}{B}: Return this card from your graveyard to your hand."], |d, _| {
            d.zones.crews_as_power_plus = 2;
            let n = activated(d, "{3}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
            d.activated[n].from_graveyard = true;
        }),
        "Risky Shortcut" => s(&["Draw two cards. Each player loses 2 life."], |d, _| {
            let lose = |who| Effect::LoseLife { who, n: 2 };
            spell(d, vec![], vec![draw(2), lose(Who::You), lose(Who::EachOpponent)]);
        }),
        "Dynamite Diver" => s(&["This creature saddles Mounts and crews Vehicles as though its power were 2 greater.", "When this creature dies, it deals 1 damage to any target."], |d, _| {
            d.zones.crews_as_power_plus = 2;
            on(d, When::Dies, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Thunderhead Gunner" => s(&["Discard a card: Draw a card. Activate only as a sorcery and only once each turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
            d.activated[n].sorcery = true;
            d.activated[n].once_each_turn = true;
        }),
        "Pothole Mole" => s(&["When this creature enters, mill three cards, then you may return a land card from your graveyard to your hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, Effect::ReturnPickFromGraveyardToHand(Pick::Land)]);
        }),
        "Aggressive Mammoth" => s(&["Other creatures you control have trample."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
        }),
        "Elspeth's Smite" => s(&["Elspeth's Smite deals 3 damage to target attacking or blocking creature. If that creature would die this turn, exile it instead."], |d, _| {
            let fighting = Filter { in_combat: true, ..CREATURE };
            spell(d, vec![fighting], vec![Effect::ExileIfDiesThisTurn(0), damage(3, Recipient::Target(0))]);
        }),
        "Deadly Plot" => s(&["Choose one —", "• Destroy target creature or planeswalker.", "• Return target Zombie creature card from your graveyard to the battlefield tapped."], |d, _| {
            let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(true, Controller::You) };
            modes(d, vec![
                Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]),
                Ability::new(vec![zombie], vec![Effect::ReturnTapped(0)]),
            ]);
        }),
        "Gnarlback Rhino" => s(&["Whenever you cast a spell that targets this creature, draw a card."], |d, _| {
            on(d, When::YouCastSpellTargetingThis, vec![], vec![draw(1)]);
        }),
        "Starlight Snare" => s(&["Enchant creature", "When this Aura enters, tap enchanted creature.", "Enchanted creature doesn't untap during its controller's untap step."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            on(d, When::Enters, vec![], vec![Effect::TapAttached]);
            d.enchanted_doesnt_untap = true;
        }),
        "Vampire Neonate" => s(&["{2}, {T}: Each opponent loses 1 life and you gain 1 life."], |d, _| {
            activated(d, "{2}", true, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, you_gain(1)]);
        }),
        "Swab Goblin" => s(&[], |_, _| {}),
        "Uncharted Haven" => s(&["This land enters tapped. As it enters, choose a color.", "{T}: Add one mana of the chosen color."], |d, _| {
            d.enters_tapped = true;
            d.choose_color = true;
            d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
            d.mana_of_chosen_color = true;
        }),
        "Viashino Pyromancer" => s(&["When this creature enters, it deals 2 damage to target player or planeswalker."], |d, _| {
            let target = Filter { creatures: false, ..Filter::ANY };
            on(d, When::Enters, vec![target], vec![damage(2, Recipient::Target(0))]);
        }),
        "Melded Moxite" => s(
            &[
                "When this artifact enters, you may discard a card. If you do, draw two cards.",
                "{3}, Sacrifice this artifact: Create a tapped 2/2 colorless Robot artifact creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDrawN(2)]);
                let robot = Effect::CreateTokensTapped { def: t.grown("robot_2_2_artifact"), n: 1 };
                let n = activated(d, "{3}", false, vec![], vec![robot]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W3_S18_SCRIPTED: &[&str] = &[
    "SP//dr, Piloted by Peni",
    "Starling, Aerial Ally",
    "Oscorp Research Team",
    "Scorpion's Sting",
    "Romantic Rendezvous",
    "Kraven's Cats",
    "Spider-Bot",
    "Starwinder",
    "All-Fates Stalker",
    "Atomic Microsizer",
    "Monoist Sentry",
    "Debris Field Crusher",
    "Remnant Elemental",
    "Syr Vondam, the Lucent",
    "Starfighter Pilot",
    "Illvoi Galeblade",
    "Biosynthic Burst",
    "Intrepid Tenderfoot",
    "Pinnacle Kill-Ship",
    "Minwu, White Mage",
    "Seymour Flux",
    "Auron's Inspiration",
    "The Prima Vista",
    "Thief's Knife",
    "Samurai's Katana",
    "Coliseum Behemoth",
    "Black Waltz No. 3",
    "Gladiolus Amicitia",
    "Ring of the Lucii",
    "Fate of the Sun-Cryst",
    "You're Not Alone",
    "Malboro",
    "Blazing Bomb",
    "Summon: G.F. Ifrit",
    "Adventurer's Airship",
    "Adventurer's Inn",
    "Sharlayan, Nation of Scholars",
    "Unstoppable Plan",
    "Lumbering Worldwagon",
    "Air Response Unit",
    "Diversion Unit",
    "Fuel the Flames",
    "Greenbelt Guardian",
    "Boosted Sloop",
    "Veteran Beastrider",
    "Reef Roads",
    "Voyager Quickwelder",
    "Keen Buccaneer",
    "Deathless Pilot",
    "Risky Shortcut",
    "Dynamite Diver",
    "Thunderhead Gunner",
    "Pothole Mole",
    "Aggressive Mammoth",
    "Elspeth's Smite",
    "Deadly Plot",
    "Gnarlback Rhino",
    "Starlight Snare",
    "Vampire Neonate",
    "Swab Goblin",
    "Uncharted Haven",
    "Viashino Pyromancer",
    "Melded Moxite",
];
