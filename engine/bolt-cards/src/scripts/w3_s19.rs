//! Cards push 3, Standard lane S19: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s19.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPdEffect};

/// "creature or Vehicle", as Agonasaur Rex's.
const CREATURE_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};

/// "{T}: Add {A} or {B}." on a land that enters tapped.
fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Tidus, Blitzball Star" => s(&["Whenever an artifact you control enters, put a +1/+1 counter on Tidus.", "Whenever Tidus attacks, tap target creature an opponent controls."], |d, _| {
            on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
            on(d, When::Attacks, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
        }),
        "Capital City" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color.", "Cycling {2}"], |d, _| {
            // As Prismatic Lens; cycling as Void Beckoner's.
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Gaelicat" => s(&["As long as you control two or more artifacts, this creature gets +2/+0."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 2;
            st.condition = Some(StaticCondition::ControlArtifactsAtLeast(2));
        }),
        "Combat Tutorial" => s(&["Target player draws two cards. Put a +1/+1 counter on up to one target creature you control."], |d, _| {
            let mut ability = Ability::new(
                vec![Filter::PLAYER, YOUR_CREATURE],
                vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }, Effect::Counters { slot: 1, n: 1 }],
            );
            ability.min_targets = Some(1);
            d.spell = Some(ability);
        }),
        "Sahagin" => s(&["Whenever you cast a noncreature spell, if at least four mana was spent to cast it, put a +1/+1 counter on this creature and it can't be blocked this turn."], |d, _| {
            // The amount is the mana spent on that spell; below four, the trigger does nothing.
            let enough = Effect::LaneLpPa(LpPaEffect::StopUnlessAmountAtLeast(4));
            let unblockable = Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE };
            on(d, When::YouCastNoncreatureManaSpent, vec![], vec![enough, Effect::CountersSelf { n: 1 }, unblockable]);
        }),
        "Call the Mountain Chocobo" => s(&["Search your library for a Mountain card, reveal it, put it into your hand, then shuffle. Create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\"", "Flashback {5}{R}"], |d, t| {
            d.flashback = ManaCost::parse("{5}{R}");
            let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: false };
            spell(d, vec![], vec![search(mountain, SearchTo::Hand), make(t.bird_landfall, 1)]);
        }),
        "Suplex" => s(&["Choose one —", "• Suplex deals 3 damage to target creature. If that creature would die this turn, exile it instead.", "• Exile target artifact."], |d, _| {
            modes(
                d,
                vec![
                    Ability::new(vec![CREATURE], vec![Effect::ExileIfDiesThisTurn(0), damage(3, Recipient::Target(0))]),
                    Ability::new(vec![ARTIFACT], vec![Effect::Exile(0)]),
                ],
            );
        }),
        "Baron, Airship Kingdom" => s(&["This land enters tapped.", "{T}: Add {U} or {R}."], |d, _| {
            tapped_dual(d, Color::Blue, Color::Red);
        }),
        "Treno, Dark City" => s(&["This land enters tapped.", "{T}: Add {U} or {B}."], |d, _| {
            tapped_dual(d, Color::Blue, Color::Black);
        }),
        "Webstrike Elite" => s(&["Cycling {X}{G}{G}", "When you cycle this card, destroy up to one target artifact or enchantment with mana value X."], |d, _| {
            // The trigger's X is the cycling cost's (as Shark Typhoon).
            let n = activated(d, "{X}{G}{G}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
            let target = Filter { mana_value_is_x: true, ..ARTIFACT_OR_ENCHANTMENT };
            d.triggers.push(Trigger { when: When::YouCycleThis, ability: up_to(vec![target], vec![Effect::Destroy(0)]) });
        }),
        "Back on Track" => s(&["Return target creature or Vehicle card from your graveyard to the battlefield. Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\""], |d, t| {
            let card = Filter { grpc_creature_or_vehicle: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Reanimate(0), make(t.pilot, 1)]);
        }),
        "Greasewrench Goblin" => s(&["Exhaust — {2}{R}: Discard up to two cards, then draw that many cards. Put a +1/+1 counter on this creature."], |d, _| {
            let effects = vec![Effect::DiscardUpToThenDrawThatMany(2), Effect::CountersSelf { n: 1 }];
            let n = activated(d, "{2}{R}", false, vec![], effects);
            d.activated[n].exhaust = true;
        }),
        "Molt Tender" => s(&["{T}: Mill a card.", "{T}, Exile a card from your graveyard: Add one mana of any color."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
            let n = activated(d, "", true, vec![], vec![Effect::AddManaOneColor(1)]);
            d.activated[n].exile_graveyard_card = true;
        }),
        "Broadside Barrage" => s(&["Broadside Barrage deals 5 damage to target creature or planeswalker. Draw a card, then discard a card."], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0)), draw(1), discard(1)]);
        }),
        "Rocky Roads" => s(&["This land enters tapped unless you control a Mount or Vehicle.", "{T}: Add {R}.", "{1}{R}, {T}, Sacrifice this land: Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\" Activate only as a sorcery."], |d, t| {
            d.enters_tapped_unless = Some(["Mount", "Vehicle"]);
            d.mana = Some(ManaSource::of(&[Color::Red]));
            let n = activated(d, "{1}{R}", true, vec![], vec![make(t.pilot, 1)]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].sorcery = true;
        }),
        "Bounce Off" => s(&["Return target creature or Vehicle to its owner's hand."], |d, _| {
            spell(d, vec![CREATURE_OR_VEHICLE], vec![Effect::Bounce(0)]);
        }),
        "Engine Rat" => s(&["{5}{B}: Each opponent loses 2 life."], |d, _| {
            activated(d, "{5}{B}", false, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
        }),
        "Spin Out" => s(&["Destroy target creature or Vehicle."], |d, _| {
            spell(d, vec![CREATURE_OR_VEHICLE], vec![Effect::Destroy(0)]);
        }),
        "Scrap Compactor" => s(&["{3}, {T}, Sacrifice this artifact: It deals 3 damage to target creature.", "{6}, {T}, Sacrifice this artifact: Destroy target creature or Vehicle."], |d, _| {
            let n = activated(d, "{3}", true, vec![CREATURE], vec![damage(3, Recipient::Target(0))]);
            d.activated[n].sacrifice_self = true;
            let n = activated(d, "{6}", true, vec![CREATURE_OR_VEHICLE], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Demonic Pact" => s(&["At the beginning of your upkeep, choose one that hasn't been chosen —", "• This enchantment deals 4 damage to any target and you gain 4 life.", "• Target opponent discards two cards.", "• Draw two cards.", "• You lose the game."], |d, _| {
            // As Henrika Domnathi: each mode once for this object.
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            let gain = Effect::GainLife { who: Who::You, n: 4 };
            let modes = vec![
                Ability::new(vec![Filter::ANY], vec![damage(4, Recipient::Target(0)), gain]),
                Ability::new(vec![opponent], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }]),
                Ability::new(vec![], vec![draw(2)]),
                Ability::new(vec![], vec![Effect::LaneLpPd(LpPdEffect::YouLoseTheGame)]),
            ];
            on_modal(d, When::Upkeep { your_turn_only: true }, None, modes);
            d.modes_once_ever = true;
        }),
        "Voracious Greatshark" => s(&["When this creature enters, counter target artifact or creature spell."], |d, _| {
            let target = Filter { spell_artifact_or_creature: true, ..SPELL };
            on(d, When::Enters, vec![target], vec![Effect::Counter(0)]);
        }),
        "Maalfeld Twins" => s(&["When this creature dies, create two 2/2 black Zombie creature tokens."], |d, t| {
            on(d, When::Dies, vec![], vec![make(t.zombie, 2)]);
        }),
        "Stasis Snare" => s(&["When this enchantment enters, exile target creature an opponent controls until this enchantment leaves the battlefield."], |d, _| {
            on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
        }),
        "Make a Stand" => s(&["Creatures you control get +1/+0 and gain indestructible until end of turn."], |d, _| {
            let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
            spell(d, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE }]);
        }),
        "Adamant Will" => s(&["Target creature gets +2/+2 and gains indestructible until end of turn."], |d, _| {
            let pump = Effect::Pump { slot: 0, power: 2, toughness: 2 };
            spell(d, vec![CREATURE], vec![pump, Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
        }),
        "Vampire Spawn" => s(&["When this creature enters, each opponent loses 2 life and you gain 2 life."], |d, _| {
            let drain = Effect::LoseLife { who: Who::EachOpponent, n: 2 };
            on(d, When::Enters, vec![], vec![drain, Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        "Druid of the Cowl" => s(&["{T}: Add {G}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
        }),
        "Ballyrush Banneret" => s(&["Kithkin spells and Soldier spells you cast cost {1} less to cast."], |d, _| {
            d.lp_f.spell_discount_subtypes = &["Kithkin", "Soldier"];
        }),
        "Crusader of Odric" => s(&["Crusader of Odric's power and toughness are each equal to the number of creatures you control."], |d, _| {
            // As Geist-Honored Monk.
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.toughness = 1;
            st.scale = Some(Scale::PerCreatureYouControl);
        }),
        _ => None,
    }
}

/// Every card scripted here, for the test.
pub const W3_S19_SCRIPTED: &[&str] = &[
    "Tidus, Blitzball Star",
    "Capital City",
    "Gaelicat",
    "Combat Tutorial",
    "Sahagin",
    "Call the Mountain Chocobo",
    "Suplex",
    "Baron, Airship Kingdom",
    "Treno, Dark City",
    "Webstrike Elite",
    "Back on Track",
    "Greasewrench Goblin",
    "Molt Tender",
    "Broadside Barrage",
    "Rocky Roads",
    "Bounce Off",
    "Engine Rat",
    "Spin Out",
    "Scrap Compactor",
    "Demonic Pact",
    "Voracious Greatshark",
    "Maalfeld Twins",
    "Stasis Snare",
    "Make a Stand",
    "Adamant Will",
    "Vampire Spawn",
    "Druid of the Cowl",
    "Ballyrush Banneret",
    "Crusader of Odric",
];
