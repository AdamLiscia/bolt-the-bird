//! Cards push 5, lane oth3: the parked cards core lane oth3's pieces unlock (bolt-core
//! game/w5c_oth3.rs): restricted mana of given colors ("Spend this mana only to ..."), mana that
//! stays until end of turn, and target checks ("creature or Food card", "artifact or tapped
//! creature"). Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests:
//! tests/w5_oth3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::RestrictedManaUse;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWho};
use bolt_core::game::w5c_small::W5cSmallKinds;
use bolt_core::{
    W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who, W5cOth3Effect, W5cOth3Only, W5cOth3Use,
    W5cSmallCond,
};
use std::sync::Arc;

fn lane(e: W5cOth3Effect) -> Effect {
    Effect::LaneW5cOth3(e)
}

const U: u8 = 1 << 1;
const B: u8 = 1 << 2;
const R: u8 = 1 << 3;
const G: u8 = 1 << 4;
const W: u8 = 1;
/// One mana of any color.
const ANY: u8 = 31;
/// `{C}`.
const C: u8 = 0;

const fn oth3(u: W5cOth3Use) -> RestrictedManaUse {
    RestrictedManaUse::W5cOth3(u)
}

/// "Add [colors]. Spend this mana only to ..." as an effect.
fn add(colors: &'static [u8], use_: RestrictedManaUse) -> Effect {
    lane(W5cOth3Effect::AddMana { colors, use_ })
}

/// A "{cost}, {T}: Add [colors]. Spend this mana only to ..." mana ability; returns its number.
fn mana(d: &mut CardDef, cost: &str, tap: bool, colors: &'static [u8], use_: RestrictedManaUse) -> usize {
    activated(d, cost, tap, vec![], vec![add(colors, use_)])
}

const INSTANT_SORCERY: RestrictedManaUse = oth3(W5cOth3Use::InstantSorcerySpell);

/// Cards in your hand.
static HAND: W3cACount = W3cACount::Hand(W3cAWho::You);

/// Station (CR 702.184) as trc_tb's: the player names the other creature to tap; its power in
/// charge counters, only as a sorcery. An artifact creature at `at`+.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

const PLAYER: Filter = Filter {
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};

const CREATURE_OR_SPACECRAFT: W5cSmallKinds = W5cSmallKinds {
    creature: true,
    land: false,
    artifact: false,
    enchantment: false,
    planeswalker: false,
    instant: false,
    sorcery: false,
    subtypes: &["Spacecraft"],
};

/// A card in your graveyard of any of these kinds.
const fn gy_kinds(k: W5cSmallKinds) -> Filter {
    Filter {
        w5c_oth3: W5cOth3Only::Kinds(k),
        ..graveyard_cards(false, Controller::You)
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- restricted mana ----
        // The mana is added as the trigger resolves in the first main phase and empties as it ends.
        "Abstract Paintmage" => s(
            &["At the beginning of your first main phase, add {U}{R}. Spend this mana only to cast instant and sorcery spells."],
            |d, _| on(d, When::FirstMainPhaseYourTurn, vec![], vec![add(&[U, R], INSTANT_SORCERY)]),
        ),
        "Hydro-Channeler" => s(
            &[
                "{T}: Add {U}. Spend this mana only to cast an instant or sorcery spell.",
                "{1}, {T}: Add one mana of any color. Spend this mana only to cast an instant or sorcery spell.",
            ],
            |d, _| {
                mana(d, "", true, &[U], INSTANT_SORCERY);
                mana(d, "{1}", true, &[ANY], INSTANT_SORCERY);
            },
        ),
        "Guidelight Optimizer" => s(
            &["{T}: Add {U}. Spend this mana only to cast an artifact spell or activate an ability."],
            |d, _| {
                mana(d, "", true, &[U], oth3(W5cOth3Use::ArtifactSpellOrAnyAbility));
            },
        ),
        "Purple Dragon Punks" => s(
            &["{T}: Add {R}. Spend this mana only to cast an artifact spell or to activate an ability."],
            |d, _| {
                mana(d, "", true, &[R], oth3(W5cOth3Use::ArtifactSpellOrAnyAbility));
            },
        ),
        "Castle Doom" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast an artifact spell.",
                "{3}, {T}, Sacrifice an artifact: Create a 3/3 colorless Robot Villain artifact creature token named Doombot. Activate only as a sorcery.",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                mana(d, "", true, &[ANY], oth3(W5cOth3Use::ArtifactSpell));
                let doombot = Effect::CreateToken { who: Who::You, def: t.grown("doombot"), n: 1 };
                let n = activated(d, "{3}", true, vec![], vec![doombot]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The Dragon mana is the existing restricted Dragon mana (Crucible of the Spirit Dragon's).
        "Orb of Dragonkind" => s(
            &[
                "{1}, {T}: Add two mana in any combination of colors. Spend this mana only to cast Dragon spells or activate abilities of Dragons.",
                "{R}, {T}, Sacrifice this artifact: Look at the top seven cards of your library. You may reveal a Dragon card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                mana(d, "{1}", true, &[ANY, ANY], RestrictedManaUse::DragonSpellOrAbility);
                let look = Effect::LookAtTop {
                    n: 7,
                    pick: Pick::SubtypesAny(&["Dragon"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                let n = activated(d, "{R}", true, vec![], vec![look]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Troyan, Gutsy Explorer" => s(
            &[
                "{T}: Add {G}{U}. Spend this mana only to cast spells with mana value 5 or greater or spells with {X} in their mana costs.",
                "{U}, {T}: Draw a card, then discard a card.",
            ],
            |d, _| {
                mana(d, "", true, &[G, U], oth3(W5cOth3Use::MvFiveOrXSpell));
                activated(d, "{U}", true, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Gideon's Memorial" => s(
            &[
                "Creature tokens you control get +1/+0 and have vigilance.",
                "{T}: Add one mana of any color. Spend this mana only to cast a planeswalker spell.",
                "{1}{W}, Discard this card: It deals 4 damage to target attacking or blocking creature.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::VIGILANCE);
                d.statics.last_mut().expect("the static").power = 1;
                mana(d, "", true, &[ANY], oth3(W5cOth3Use::PlaneswalkerSpell));
                let fighting = Filter { lpo_attacking_or_blocking: true, ..CREATURE };
                let n = activated(d, "{1}{W}", false, vec![fighting], vec![damage(4, Recipient::Target(0))]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // Flying and trample are keyword lines.
        "Lord of the Forsaken" => s(
            &[
                "{B}, Sacrifice another creature: Target player mills three cards.",
                "Pay 1 life: Add {C}. Spend this mana only to cast a spell from your graveyard.",
            ],
            |d, _| {
                let n = activated(d, "{B}", false, vec![PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
                d.activated[n].sacrifice_other_creature = true;
                let n = mana(d, "", false, &[C], oth3(W5cOth3Use::SpellFromGraveyard));
                d.activated[n].life = 1;
            },
        ),
        // The exile as Light Up the Stage's.
        "Interdimensional Web Watch" => s(
            &[
                "When this artifact enters, exile the top two cards of your library. Until the end of your next turn, you may play those cards.",
                "{T}: Add two mana in any combination of colors. Spend this mana only to cast spells from exile.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ExileTopToPlayAll(2)]);
                mana(d, "", true, &[ANY, ANY], oth3(W5cOth3Use::SpellFromExile));
            },
        ),
        "Cryptic Trilobite" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "Remove a +1/+1 counter from this creature: Add {C}{C}. Spend this mana only to activate abilities.",
                "{1}, {T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                let n = mana(d, "", false, &[C, C], oth3(W5cOth3Use::AnyAbility));
                d.activated[n].remove_plus_counters = 1;
                activated(d, "{1}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // Soul Tether as Konstrari Improviser's.
        "Heartwood Crafter // Soul Tether" => s(
            &[
                "This creature enters prepared.",
                "{T}: Add {C}. This mana can't be spent to cast spells from your hand.",
            ],
            |d, t| {
                let heartwood = Effect::CreateToken { who: Who::You, def: t.grown("heartwood"), n: 1 };
                prepare(d, "Soul Tether", "{2}{R/G}", Ability::new(vec![], vec![heartwood]));
                mana(d, "", true, &[C], oth3(W5cOth3Use::NotSpellFromHand));
            },
        ),
        // Companion does nothing in a Commander deck (the card is one of the 100).
        "Jegantha, the Wellspring" => s(
            &[
                "Companion — No card in your starting deck has more than one of the same mana symbol in its mana cost.",
                "{T}: Add {W}{U}{B}{R}{G}. This mana can't be spent to pay generic mana costs.",
            ],
            |d, _| {
                mana(d, "", true, &[W, U, B, R, G], oth3(W5cOth3Use::NotGeneric));
            },
        ),
        // Granted mana abilities (game/w4c_p2.rs).
        "Ambulatory Reactor" => s(
            &["Artifact creatures you control have \"{T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source.\""],
            |d, _| {
                let a = Activated {
                    tap: true,
                    ability: Ability::new(vec![], vec![add(&[C], oth3(W5cOth3Use::ArtifactSpellOrArtifactAbility))]),
                    ..Activated::default()
                };
                let who = W4cP2Who { artifact: true, ..W4cP2Who::YOUR_CREATURES };
                d.mana_ext.w4c_p2.grant(who, W4cP2Gives::activated(a));
            },
        ),
        "Resonating Lute" => s(
            &[
                "Lands you control have \"{T}: Add two mana of any one color. Spend this mana only to cast instant and sorcery spells.\"",
                "{T}: Draw a card. Activate only if you have seven or more cards in your hand.",
            ],
            |d, _| {
                let a = Activated {
                    tap: true,
                    ability: Ability::new(vec![], vec![lane(W5cOth3Effect::AddOneColor { n: 2, use_: INSTANT_SORCERY })]),
                    ..Activated::default()
                };
                let who = W4cP2Who { creature: false, land: true, ..W4cP2Who::YOUR_CREATURES };
                d.mana_ext.w4c_p2.grant(who, W4cP2Gives::activated(a));
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = Some(Condition::W5cSmall(W5cSmallCond::CountAtLeast(&HAND, 7)));
            },
        ),
        "Queen's Diamond" => s(
            &[
                "{T}: Choose a color. Add one mana of that color for each charge counter on Queen's Diamond. Spend this mana only to cast your commander.",
                "Station",
                "8+ | Flying, vigilance, haste",
            ],
            |d, _| {
                let add = W5cOth3Effect::AddOneColorPerKindCounters(oth3(W5cOth3Use::YourCommander));
                activated(d, "", true, vec![], vec![lane(add)]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE).with(Keywords::HASTE);
            },
        ),
        // ---- mana that stays until end of turn ----
        // Menace is a keyword line.
        "Qo'noS Quartermaster" => s(
            &["Whenever this creature attacks, add one mana of any color. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| on(d, When::Attacks, vec![], vec![lane(W5cOth3Effect::AddKeptAnyColor(1))]),
        ),
        // Flying is a keyword line.
        "Photon, Mighty Marvel" => s(
            &["Whenever Photon deals combat damage to a player, add that much mana of any one color. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(W5cOth3Effect::AddKeptOneColorAmount)]),
        ),
        // ---- target checks ----
        "Ragamuffin Raptor" => s(
            &["When this creature enters, return up to one target creature or Food card from your graveyard to your hand."],
            |d, _| {
                let card = gy_kinds(W5cSmallKinds { creature: true, subtypes: &["Food"], ..W5cSmallKinds::default() });
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![card], vec![Effect::Bounce(0)]) });
            },
        ),
        // The two targets are one "one or two target" word (identical adjacent filters).
        "Stray from History" => s(
            &[
                "Choose one —",
                "• Rewrite the Past — Return one or two target creature and/or Spacecraft cards from your graveyard to your hand.",
                "• Repair the Timeline — Target opponent reveals their hand. You choose a nonland card from it. Exile that card.",
            ],
            |d, _| {
                let card = gy_kinds(CREATURE_OR_SPACECRAFT);
                let mut rewrite = Ability::new(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                rewrite.min_targets = Some(1);
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let repair = Ability::new(vec![opp], vec![Effect::ChooseExileFromHand { slot: 0 }]);
                modes(d, vec![rewrite, repair]);
            },
        ),
        "Seedship Broodtender" => s(
            &[
                "When this creature enters, mill three cards.",
                "{3}{B}{G}, Sacrifice this creature: Return target creature or Spacecraft card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                let n = activated(d, "{3}{B}{G}", false, vec![gy_kinds(CREATURE_OR_SPACECRAFT)], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Scrounge for Eternity" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Return target creature or Spacecraft card with mana value 5 or less from your graveyard to the battlefield. Then create a Lander token.",
            ],
            |d, t| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                let card = Filter { max_mana_value: Some(5), ..gy_kinds(CREATURE_OR_SPACECRAFT) };
                let lander = Effect::CreateToken { who: Who::You, def: t.lander, n: 1 };
                spell(d, vec![card], vec![Effect::Reanimate(0), lander]);
            },
        ),
        "Damage Control Crew" => s(
            &[
                "When this creature enters, choose one —",
                "• Repair — Return target card with mana value 4 or greater from your graveyard to your hand.",
                "• Impound — Exile target artifact or enchantment.",
            ],
            |d, _| {
                let card = Filter { w5c_oth3: W5cOth3Only::MvAtLeast(4), ..graveyard_cards(false, Controller::You) };
                let repair = Ability::new(vec![card], vec![Effect::Bounce(0)]);
                let impound = Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
                on_modal(d, When::Enters, None, vec![repair, impound]);
            },
        ),
        "Radiant Strike" => s(&["Destroy target artifact or tapped creature. You gain 3 life."], |d, _| {
            let target = Filter {
                artifacts: true,
                w5c_oth3: W5cOth3Only::ArtifactOrTappedCreature,
                ..CREATURE
            };
            spell(d, vec![target], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        "Coeurl" => s(&["{1}{W}, {T}: Tap target nonenchantment creature."], |d, _| {
            let target = Filter { w5c_oth3: W5cOth3Only::Nonenchantment, ..CREATURE };
            activated(d, "{1}{W}", true, vec![target], vec![Effect::Tap(0)]);
        }),
        // The return is untargeted (a lane small3 pick), after the mill.
        "Fell Gravship" => s(
            &[
                "When this Spacecraft enters, mill three cards, then return a creature or Spacecraft card from your graveyard to your hand.",
                "Station",
                "8+ | Flying, lifelink",
            ],
            |d, _| {
                let back = Effect::ReturnFromGraveyard { pick: Pick::W5cSmallAnyOf(CREATURE_OR_SPACECRAFT) };
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, back]);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::LIFELINK);
            },
        ),
        // ---- granted abilities (game/w4c_p2.rs) ----
        // Swampwalk only on Zombie creatures; the regeneration on every other Zombie permanent.
        "Zombie Master" => s(
            &[
                "Other Zombie creatures have swampwalk.",
                "Other Zombies have \"{B}: Regenerate this permanent.\"",
            ],
            |d, _| {
                let mut walk = CardDef::default();
                static_on(&mut walk, Scope::This, false, Keywords::SWAMPWALK);
                let creatures = W4cP2Who { other: true, creature: true, ..W4cP2Who::all("Zombie") };
                d.mana_ext.w4c_p2.grant(creatures, Arc::new(W4cP2Gives::Static(walk.statics[0])));
                let regen = Activated {
                    mana: ManaCost::parse("{B}").expect("cost"),
                    ability: Ability::new(vec![], vec![Effect::RegenerateSelf]),
                    ..Activated::default()
                };
                let others = W4cP2Who { other: true, ..W4cP2Who::all("Zombie") };
                d.mana_ext.w4c_p2.grant(others, W4cP2Gives::activated(regen));
            },
        ),
        "Field-Tested Frying Pan" => s(
            &[
                "When this Equipment enters, create a Food token, then create a 1/1 white Halfling creature token and attach this Equipment to it.",
                "Equipped creature has \"Whenever you gain life, this creature gets +X/+X until end of turn, where X is the amount of life you gained.\"",
                "Equip {2}",
            ],
            |d, t| {
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let halfling = Effect::CreateToken { who: Who::You, def: t.halfling, n: 1 };
                on(d, When::Enters, vec![], vec![food, halfling, Effect::AttachToCreated]);
                let pump = W3cAEffect::Run(W3cACount::Amount, W3cADo::Pump { on: W3cAOn::Source, power: 1, toughness: 1 });
                let who = W4cP2Who { creature: true, ..W4cP2Who::ATTACHED };
                d.mana_ext.w4c_p2.grant(who, W4cP2Gives::trigger(When::YouGainLife, vec![], vec![pump.effect()]));
                equip(d, "{2}");
            },
        ),
        // ---- look at the top ----
        "Pictures of Spider-Man" => s(
            &[
                "When this artifact enters, look at the top five cards of your library. You may reveal up to two creature cards from among them and put them into your hand. Put the rest on the bottom of your library in a random order.",
                "{1}, {T}, Sacrifice this artifact: Create a Treasure token.",
            ],
            |d, t| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::W5cSmallAnyOf(W5cSmallKinds { creature: true, ..W5cSmallKinds::default() }),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::W5cOth3BottomRandomUpToTwo,
                };
                on(d, When::Enters, vec![], vec![look]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let n = activated(d, "{1}", true, vec![], vec![treasure]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Reach is a keyword line.
        "Paradox Surveyor" => s(
            &["When this creature enters, look at the top five cards of your library. You may reveal a land card or a card with {X} in its mana cost from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::W5cOth3LandOrX,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // The granted trigger is the creature's, so "you" is its controller (game/w4c_p2.rs); then
        // that controller chooses whether the 1 damage happens (a lane B choice).
        "Requiem Monolith" => s(
            &["{T}: Until end of turn, target creature gains \"Whenever this creature is dealt damage, you draw that many cards and lose that much life.\" That creature's controller may have this artifact deal 1 damage to it. Activate only as a sorcery."],
            |d, _| {
                let draw_n = W3cAEffect::Run(W3cACount::Amount, W3cADo::Draw(W3cAWho::You)).effect();
                let lose_n = W3cAEffect::Run(W3cACount::Amount, W3cADo::LoseLife(W3cAWho::You)).effect();
                let gift = W4cP2Gives::trigger(When::DealtDamage, vec![], vec![draw_n, lose_n]);
                d.mana_ext.w4c_p2.gifts.push(("Requiem Monolith", gift));
                let give = Effect::LaneW4cP2(W4cP2Effect::Give {
                    to: W4cP2To::Slot(0),
                    gift: "Requiem Monolith",
                    until: W4cP2Until::EndOfTurn,
                });
                let ping: &'static [Effect] = vec![damage(1, Recipient::Target(0))].leak();
                let may = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::ControllerOfSlot(0),
                    act: W3cBAct::Choose,
                    then: ping,
                    otherwise: &[],
                });
                let n = activated(d, "", true, vec![CREATURE], vec![give, may]);
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W5_OTH3_SCRIPTED: &[&str] = &[
    "Abstract Paintmage",
    "Hydro-Channeler",
    "Guidelight Optimizer",
    "Purple Dragon Punks",
    "Castle Doom",
    "Orb of Dragonkind",
    "Troyan, Gutsy Explorer",
    "Gideon's Memorial",
    "Lord of the Forsaken",
    "Interdimensional Web Watch",
    "Cryptic Trilobite",
    "Heartwood Crafter // Soul Tether",
    "Jegantha, the Wellspring",
    "Ambulatory Reactor",
    "Resonating Lute",
    "Queen's Diamond",
    "Qo'noS Quartermaster",
    "Photon, Mighty Marvel",
    "Ragamuffin Raptor",
    "Stray from History",
    "Seedship Broodtender",
    "Scrounge for Eternity",
    "Damage Control Crew",
    "Radiant Strike",
    "Coeurl",
    "Fell Gravship",
    "Zombie Master",
    "Field-Tested Frying Pan",
    "Pictures of Spider-Man",
    "Paradox Surveyor",
    "Requiem Monolith",
];
