//! Cards push 4, core lane mass: effects on everything that passes a list of tests (engine half:
//! bolt-core/src/game/w4c_mass.rs). Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_mass.rs.

use super::*;
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassCmp::{AtLeast, AtMost, Equal, Less, More};
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::{
    AllColors, Artifact, BasicLand, Color as OfColor, Commander, Creature, Enchantment, Flier, Land,
    Legendary, Multicolored, NonFlier, Permanent, Planeswalker, Subtype, Token,
};
use bolt_core::W4cMassNum::{CardsInHand, RevealedManaValue, SlotPower, XPlus, N};
use bolt_core::W4cMassTest::{
    ChosenColor, ChosenParity, ManaValue, NamedLikeSlot, NoneOf, NotChosenType, NotEnteredThisTurn,
    NotReturned, NotSource, OneOf, Power, Toughness,
};
use bolt_core::W4cMassWho::{Everyone, Opponents, You};
use bolt_core::{W4cMassCards, W4cMassTest, W4cMassWho};

fn mass(e: Mass) -> Effect {
    Effect::LaneW4cMass(e)
}

/// `acts` on every permanent of `who` that passes `tests`.
fn all(who: W4cMassWho, tests: &'static [W4cMassTest], acts: &'static [Act]) -> Effect {
    mass(Mass::All { who, tests, acts })
}

/// A spell that does `acts` to every permanent that passes `tests`, and nothing else.
fn sweep(d: &mut CardDef, tests: &'static [W4cMassTest], acts: &'static [Act]) {
    spell(d, vec![], vec![all(Everyone, tests, acts)]);
}

const CREATURES: W4cMassTest = OneOf(&[Creature]);
/// "Until end of turn. Untap them. They gain haste until end of turn."
const THREATEN: &[Act] = &[Act::GainControlUntilEot, Act::Untap, Act::Haste];

/// Cards from your graveyard onto the battlefield.
const YOURS: W4cMassCards = W4cMassCards {
    all_graveyards: false,
    tests: &[],
    tapped: false,
    haste: false,
    black_zombies: false,
};

/// "Miracle {cost}" (CR 702.94), as Reforge the Soul.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    let window = Effect::LaneLpNs(bolt_core::LpNsEffect::MiracleCastWindow);
    on(d, When::LpNsMiracle, vec![], vec![window]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- the lane's list ----
        "Fell the Mighty" => s(&["Destroy all creatures with power greater than target creature's power."], |d, _| {
            let bigger = all(Everyone, &[CREATURES, Power(More, SlotPower(0))], &[Act::Destroy]);
            spell(d, vec![CREATURE], vec![bigger]);
        }),
        "Mandate of Abaddon" => s(
            &["Choose target creature you control. Destroy all creatures with power less than that creature's power."],
            |d, _| {
                let smaller = all(Everyone, &[CREATURES, Power(Less, SlotPower(0))], &[Act::Destroy]);
                spell(d, vec![YOUR_CREATURE], vec![smaller]);
            },
        ),
        "Whelming Wave" => s(
            &["Return all creatures to their owners' hands except for Krakens, Leviathans, Octopuses, and Serpents."],
            |d, _| {
                const NOT_SEA: W4cMassTest = NoneOf(&[
                    Subtype("Kraken"),
                    Subtype("Leviathan"),
                    Subtype("Octopus"),
                    Subtype("Serpent"),
                ]);
                sweep(d, &[CREATURES, NOT_SEA], &[Act::ReturnToHand]);
            },
        ),
        "Wake the Past" => s(
            &["Return all artifact cards from your graveyard to the battlefield. They gain haste until end of turn."],
            |d, _| {
                let cards = W4cMassCards { tests: &[OneOf(&[Artifact])], haste: true, ..YOURS };
                spell(d, vec![], vec![mass(Mass::Reanimate(cards))]);
            },
        ),
        "Dauntless Dismantler" => s(
            &[
                "Artifacts your opponents control enter tapped.",
                "{X}{X}{W}, Sacrifice this creature: Destroy each artifact with mana value X.",
            ],
            |d, _| {
                d.mana_ext.opponents_artifacts_enter_tapped = true;
                let hit = all(Everyone, &[OneOf(&[Artifact]), ManaValue(Equal, XPlus(0))], &[Act::Destroy]);
                let n = activated(d, "{X}{X}{W}", false, vec![], vec![hit]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Summon: Leviathan" => s(
            &[
                "I — Return each creature that isn't a Kraken, Leviathan, Merfolk, Octopus, or Serpent to its owner's hand.",
                "II, III — Until end of turn, whenever a Kraken, Leviathan, Merfolk, Octopus, or Serpent attacks, draw a card.",
                "Ward {2}",
            ],
            |d, _| {
                const NOT_SEA: W4cMassTest = NoneOf(&[
                    Subtype("Kraken"),
                    Subtype("Leviathan"),
                    Subtype("Merfolk"),
                    Subtype("Octopus"),
                    Subtype("Serpent"),
                ]);
                d.ward = ManaCost::parse("{2}");
                let bounce = all(Everyone, &[CREATURES, NOT_SEA], &[Act::ReturnToHand]);
                chapter(d, 1, Ability::new(vec![], vec![bounce]));
                on(d, When::Never, vec![], vec![draw(1)]);
                let watch = mass(Mass::WatchAttacks {
                    subtypes: &["Kraken", "Leviathan", "Merfolk", "Octopus", "Serpent"],
                    trigger: d.triggers.len() - 1,
                });
                for n in [2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![watch]));
                }
            },
        ),
        "Desynchronization" => s(
            &["Return each nonland permanent that's not historic to its owner's hand."],
            |d, _| {
                // Historic: artifacts, legendaries and Sagas (CR 700.6).
                const TESTS: &[W4cMassTest] = &[NoneOf(&[Land, Artifact, Legendary, Subtype("Saga")])];
                sweep(d, TESTS, &[Act::ReturnToHand]);
            },
        ),
        "Silklash Spider" => s(
            &["{X}{G}{G}: This creature deals X damage to each creature with flying."],
            |d, _| {
                let hit = all(Everyone, &[OneOf(&[Flier])], &[Act::Damage(XPlus(0))]);
                activated(d, "{X}{G}{G}", false, vec![], vec![hit]);
            },
        ),
        "Grimoire of the Dead" => s(
            &[
                "{1}, {T}, Discard a card: Put a study counter on Grimoire of the Dead.",
                "{T}, Remove three study counters from Grimoire of the Dead and sacrifice it: Put all creature cards from all graveyards onto the battlefield under your control. They're black Zombies in addition to their other colors and types.",
            ],
            |d, _| {
                // Study counters are its own kind (`Object::kind_counters`).
                d.lp_pb.w4c_mass_fresh_kind_counters = true;
                let n = activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].discard_any_card = true;
                let cards = W4cMassCards { all_graveyards: true, tests: &[CREATURES], black_zombies: true, ..YOURS };
                let n = activated(d, "", true, vec![], vec![mass(Mass::Reanimate(cards))]);
                d.activated[n].remove_kind_counters = 3;
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Perilous Vault" => s(&["{5}, {T}, Exile this artifact: Exile all nonland permanents."], |d, _| {
            let n = activated(d, "{5}", true, vec![], vec![all(Everyone, &[NoneOf(&[Land])], &[Act::Exile])]);
            d.activated[n].exile_self = true;
        }),
        "Eyeblight Massacre" => s(&["Non-Elf creatures get -2/-2 until end of turn."], |d, _| {
            sweep(d, &[CREATURES, NoneOf(&[Subtype("Elf")])], &[Act::Pump(-2, -2)]);
        }),
        "Let the Galaxy Burn" => s(
            &[
                "Cascade",
                "Let the Galaxy Burn deals X plus 2 damage to each creature that didn't enter this turn.",
            ],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![mass(Mass::CascadeWithX)]);
                sweep(d, &[CREATURES, NotEnteredThisTurn], &[Act::Damage(XPlus(2))]);
            },
        ),
        "Hourglass of the Lost" => s(
            &[
                "{T}: Add {W}. Put a time counter on this artifact.",
                "{T}, Remove X time counters from this artifact and exile it: Return each nonland permanent card with mana value X from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                // Time counters are its own kind (`Object::kind_counters`).
                d.lp_pb.w4c_mass_fresh_kind_counters = true;
                let white = Effect::AddMana { color: Color::White, n: 1 };
                activated(d, "", true, vec![], vec![white, Effect::KindCounterSelf(1)]);
                let cards = W4cMassCards {
                    tests: &[OneOf(&[Permanent]), NoneOf(&[Land]), ManaValue(Equal, XPlus(0))],
                    ..YOURS
                };
                let n = activated(d, "", true, vec![], vec![mass(Mass::Reanimate(cards))]);
                d.activated[n].w4c_mass_remove_x_kind_counters = true;
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Calamity of the Titans" => s(
            &[
                "As an additional cost to cast this spell, reveal a colorless creature card from your hand.",
                "Exile each creature and planeswalker with mana value less than the revealed card's mana value.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::RevealColorlessCreature);
                const TESTS: &[W4cMassTest] = &[OneOf(&[Creature, Planeswalker]), ManaValue(Less, RevealedManaValue)];
                sweep(d, TESTS, &[Act::Exile]);
            },
        ),
        "Monstrosity of the Lake" => s(
            &[
                "When Monstrosity of the Lake enters, you may pay {5}. If you do, tap all creatures your opponents control, then put a stun counter on each of those creatures.",
                "Islandcycling {2}",
            ],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{5}").expect("cost"));
                let freeze = all(Opponents, &[CREATURES], &[Act::Tap, Act::StunCounter]);
                on(d, When::Enters, vec![], vec![pay, freeze]);
                let island = SearchFor::LandTypes { types: land_types(&["Island"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(island, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Too Greedily, Too Deep" => s(
            &["Put target creature card from a graveyard onto the battlefield under your control. That creature deals damage equal to its power to each other creature."],
            |d, _| {
                let hit = all(Everyone, &[CREATURES, NotReturned(0)], &[Act::DamageByReturned(0)]);
                spell(d, vec![graveyard_cards(true, Controller::Any)], vec![Effect::Reanimate(0), hit]);
            },
        ),
        "Praetor's Counsel" => s(
            &["Return all cards from your graveyard to your hand. Exile Praetor's Counsel. You have no maximum hand size for the rest of the game."],
            |d, _| {
                let back = mass(Mass::GraveyardToHand { tests: &[] });
                spell(d, vec![], vec![back, Effect::ExileSourceSpell, mass(Mass::NoMaximumHandSize)]);
            },
        ),
        // ---- added to the list ----
        "Banishment" => s(
            &["When this enchantment enters, exile target nonland permanent an opponent controls and all other nonland permanents your opponents control with the same name as that permanent until this enchantment leaves the battlefield."],
            |d, _| {
                let hit = all(Opponents, &[NoneOf(&[Land]), NamedLikeSlot(0)], &[Act::ExileUntilSourceLeaves]);
                on(d, When::Enters, vec![OPP_NONLAND], vec![hit]);
            },
        ),
        "Magmaquake" => s(
            &["Magmaquake deals X damage to each creature without flying and each planeswalker."],
            |d, _| sweep(d, &[OneOf(&[NonFlier, Planeswalker])], &[Act::Damage(XPlus(0))]),
        ),
        "Extinction Event" => s(
            &["Choose odd or even. Exile each creature with mana value of the chosen quality."],
            |d, _| {
                let hit = all(Everyone, &[CREATURES, ChosenParity], &[Act::Exile]);
                spell(d, vec![], vec![mass(Mass::ChooseOddOrEven), hit]);
            },
        ),
        "Delete" => s(&["Delete deals X damage to each nonartifact creature and each player."], |d, _| {
            let hit = all(Everyone, &[CREATURES, NoneOf(&[Artifact])], &[Act::Damage(XPlus(0))]);
            spell(d, vec![], vec![hit, mass(Mass::DamageEachPlayer(XPlus(0)))]);
        }),
        // ---- others these effects cover ----
        "Raise the Palisade" => s(
            &["Choose a creature type. Return all creatures that aren't of the chosen type to their owners' hands."],
            |d, _| {
                let bounce = all(Everyone, &[CREATURES, NotChosenType], &[Act::ReturnToHand]);
                spell(d, vec![], vec![mass(Mass::ChooseCreatureType), bounce]);
            },
        ),
        "Insurrection" => s(
            &["Untap all creatures and gain control of them until end of turn. They gain haste until end of turn."],
            |d, _| sweep(d, &[CREATURES], &[Act::Untap, Act::GainControlUntilEot, Act::Haste]),
        ),
        "Mob Rule" => s(
            &[
                "Choose one —",
                "• Gain control of all creatures with power 4 or greater until end of turn. Untap those creatures. They gain haste until end of turn.",
                "• Gain control of all creatures with power 3 or less until end of turn. Untap those creatures. They gain haste until end of turn.",
            ],
            |d, _| {
                let big = all(Everyone, &[CREATURES, Power(AtLeast, N(4))], THREATEN);
                let small = all(Everyone, &[CREATURES, Power(AtMost, N(3))], THREATEN);
                modes(d, vec![Ability::new(vec![], vec![big]), Ability::new(vec![], vec![small])]);
            },
        ),
        "Zombie Apocalypse" => s(
            &["Return all Zombie creature cards from your graveyard to the battlefield tapped, then destroy all Humans."],
            |d, _| {
                let zombies = W4cMassCards { tests: &[CREATURES, OneOf(&[Subtype("Zombie")])], tapped: true, ..YOURS };
                let humans = all(Everyone, &[OneOf(&[Subtype("Human")])], &[Act::Destroy]);
                spell(d, vec![], vec![mass(Mass::Reanimate(zombies)), humans]);
            },
        ),
        "Wave of Reckoning" => s(&["Each creature deals damage to itself equal to its power."], |d, _| {
            sweep(d, &[CREATURES], &[Act::DamageItselfByPower]);
        }),
        "Wash Out" => s(
            &["Return all permanents of the color of your choice to their owners' hands."],
            |d, _| {
                let bounce = all(Everyone, &[ChosenColor], &[Act::ReturnToHand]);
                spell(d, vec![], vec![mass(Mass::ChooseColor), bounce]);
            },
        ),
        "Terminus" => s(
            &["Put all creatures on the bottom of their owners' libraries.", "Miracle {W}"],
            |d, _| {
                sweep(d, &[CREATURES], &[Act::LibraryBottom]);
                miracle(d, "{W}");
            },
        ),
        "Citywide Bust" => s(&["Destroy all creatures with toughness 4 or greater."], |d, _| {
            sweep(d, &[CREATURES, Toughness(AtLeast, N(4))], &[Act::Destroy]);
        }),
        "Day of Black Sun" => s(
            &["Each creature with mana value X or less loses all abilities until end of turn. Destroy those creatures."],
            |d, _| {
                sweep(d, &[CREATURES, ManaValue(AtMost, XPlus(0))], &[Act::LoseAbilities, Act::Destroy]);
            },
        ),
        "Beyond the Quiet" => s(&["Exile all creatures and Spacecraft."], |d, _| {
            sweep(d, &[OneOf(&[Creature, Subtype("Spacecraft")])], &[Act::Exile]);
        }),
        "Broadcast Takeover" => s(
            &["Gain control of all artifacts your opponents control until end of turn. Untap them. They gain haste until end of turn."],
            |d, _| spell(d, vec![], vec![all(Opponents, &[OneOf(&[Artifact])], THREATEN)]),
        ),
        "Mutinous Massacre" => s(
            &["Choose odd or even. Destroy each creature with mana value of the chosen quality. Then gain control of all creatures until end of turn. Untap them. They gain haste until end of turn."],
            |d, _| {
                let destroy = all(Everyone, &[CREATURES, ChosenParity], &[Act::Destroy]);
                let take = all(Everyone, &[CREATURES], THREATEN);
                spell(d, vec![], vec![mass(Mass::ChooseOddOrEven), destroy, take]);
            },
        ),
        "Whirlwind" => s(&["Destroy all creatures with flying."], |d, _| {
            sweep(d, &[OneOf(&[Flier])], &[Act::Destroy]);
        }),
        "Extinguish All Hope" => s(&["Destroy all nonenchantment creatures."], |d, _| {
            sweep(d, &[CREATURES, NoneOf(&[Enchantment])], &[Act::Destroy]);
        }),
        "Ravnica at War" => s(&["Exile all multicolored permanents."], |d, _| {
            sweep(d, &[OneOf(&[Multicolored])], &[Act::Exile]);
        }),
        "Subjugate the Hobbits" => s(
            &["Gain control of each noncommander creature with mana value 3 or less."],
            |d, _| {
                const TESTS: &[W4cMassTest] = &[CREATURES, NoneOf(&[Commander]), ManaValue(AtMost, N(3))];
                sweep(d, TESTS, &[Act::GainControl]);
            },
        ),
        "Whipflare" => s(&["Whipflare deals 2 damage to each nonartifact creature."], |d, _| {
            sweep(d, &[CREATURES, NoneOf(&[Artifact])], &[Act::Damage(N(2))]);
        }),
        "Famine" => s(&["Famine deals 3 damage to each creature and each player."], |d, _| {
            let hit = all(Everyone, &[CREATURES], &[Act::Damage(N(3))]);
            spell(d, vec![], vec![hit, mass(Mass::DamageEachPlayer(N(3)))]);
        }),
        "Pest Control" => s(
            &["Destroy all nonland permanents with mana value 1 or less.", "Cycling {2}"],
            |d, _| {
                sweep(d, &[NoneOf(&[Land]), ManaValue(AtMost, N(1))], &[Act::Destroy]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Raging Swordtooth" => s(
            &["When this creature enters, it deals 1 damage to each other creature."],
            |d, _| {
                let hit = all(Everyone, &[CREATURES, NotSource], &[Act::Damage(N(1))]);
                on(d, When::Enters, vec![], vec![hit]);
            },
        ),
        "Harbinger of the Hunt" => s(
            &[
                "{2}{R}: This creature deals 1 damage to each creature without flying.",
                "{2}{G}: This creature deals 1 damage to each other creature with flying.",
            ],
            |d, _| {
                let low = all(Everyone, &[OneOf(&[NonFlier])], &[Act::Damage(N(1))]);
                activated(d, "{2}{R}", false, vec![], vec![low]);
                let high = all(Everyone, &[OneOf(&[Flier]), NotSource], &[Act::Damage(N(1))]);
                activated(d, "{2}{G}", false, vec![], vec![high]);
            },
        ),
        "Slinn Voda, the Rising Deep" => s(
            &[
                "Kicker {1}{U}",
                "When Slinn Voda enters, if it was kicked, return all creatures to their owners' hands except for Merfolk, Krakens, Leviathans, Octopuses, and Serpents.",
            ],
            |d, _| {
                const NOT_SEA: W4cMassTest = NoneOf(&[
                    Subtype("Merfolk"),
                    Subtype("Kraken"),
                    Subtype("Leviathan"),
                    Subtype("Octopus"),
                    Subtype("Serpent"),
                ]);
                d.kicker = ManaCost::parse("{1}{U}");
                let bounce = all(Everyone, &[CREATURES, NOT_SEA], &[Act::ReturnToHand]);
                on_if(d, Condition::Kicked, vec![], vec![bounce]);
            },
        ),
        "Reiver Demon" => s(
            &["When this creature enters, if you cast it from your hand, destroy all nonartifact, nonblack creatures. They can't be regenerated."],
            |d, _| {
                const TESTS: &[W4cMassTest] = &[CREATURES, NoneOf(&[Artifact, OfColor(2)])];
                let destroy = all(Everyone, TESTS, &[Act::DestroyNoRegeneration]);
                on_if(d, Condition::CastFromHand, vec![], vec![destroy]);
            },
        ),
        "Dread Cacodemon" => s(
            &["When this creature enters, if you cast it from your hand, destroy all creatures your opponents control, then tap all other creatures you control."],
            |d, _| {
                let destroy = all(Opponents, &[CREATURES], &[Act::Destroy]);
                let tap = all(You, &[CREATURES, NotSource], &[Act::Tap]);
                on_if(d, Condition::CastFromHand, vec![], vec![destroy, tap]);
            },
        ),
        "Child of Alara" => s(
            &["When Child of Alara dies, destroy all nonland permanents. They can't be regenerated."],
            |d, _| {
                let destroy = all(Everyone, &[NoneOf(&[Land])], &[Act::DestroyNoRegeneration]);
                on(d, When::Dies, vec![], vec![destroy]);
            },
        ),
        "Nightmare Unmaking" => s(
            &[
                "Choose one —",
                "• Exile each creature with power greater than the number of cards in your hand.",
                "• Exile each creature with power less than the number of cards in your hand.",
            ],
            |d, _| {
                let big = all(Everyone, &[CREATURES, Power(More, CardsInHand)], &[Act::Exile]);
                let small = all(Everyone, &[CREATURES, Power(Less, CardsInHand)], &[Act::Exile]);
                modes(d, vec![Ability::new(vec![], vec![big]), Ability::new(vec![], vec![small])]);
            },
        ),
        "Iridian Maelstrom" => s(&["Destroy each creature that isn't all colors."], |d, _| {
            sweep(d, &[CREATURES, NoneOf(&[AllColors])], &[Act::Destroy]);
        }),
        "Redress Fate" => s(
            &[
                "Return all artifact and enchantment cards from your graveyard to the battlefield.",
                "Miracle {3}{W}",
            ],
            |d, _| {
                let cards = W4cMassCards { tests: &[OneOf(&[Artifact, Enchantment])], ..YOURS };
                spell(d, vec![], vec![mass(Mass::Reanimate(cards))]);
                miracle(d, "{3}{W}");
            },
        ),
        "Return to the Light Realms" => s(
            &["Return all nonland permanent cards from your graveyard to the battlefield."],
            |d, _| {
                let cards = W4cMassCards { tests: &[OneOf(&[Permanent]), NoneOf(&[Land])], ..YOURS };
                spell(d, vec![], vec![mass(Mass::Reanimate(cards))]);
            },
        ),
        "Crystal Chimes" => s(
            &["{3}, {T}, Sacrifice this artifact: Return all enchantment cards from your graveyard to your hand."],
            |d, _| {
                let back = mass(Mass::GraveyardToHand { tests: &[OneOf(&[Enchantment])] });
                let n = activated(d, "{3}", true, vec![], vec![back]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Crisis of Conscience" => s(
            &["Choose one —", "• Destroy all tokens.", "• Destroy all nonland, nontoken permanents."],
            |d, _| {
                let tokens = all(Everyone, &[OneOf(&[Token])], &[Act::Destroy]);
                let cards = all(Everyone, &[NoneOf(&[Land, Token])], &[Act::Destroy]);
                modes(d, vec![Ability::new(vec![], vec![tokens]), Ability::new(vec![], vec![cards])]);
            },
        ),
        "Ruination" => s(&["Destroy all nonbasic lands."], |d, _| {
            sweep(d, &[OneOf(&[Land]), NoneOf(&[BasicLand])], &[Act::Destroy]);
        }),
        "Sudden Demise" => s(
            &["Choose a color. Sudden Demise deals X damage to each creature of the chosen color."],
            |d, _| {
                let hit = all(Everyone, &[CREATURES, ChosenColor], &[Act::Damage(XPlus(0))]);
                spell(d, vec![], vec![mass(Mass::ChooseColor), hit]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_MASS_SCRIPTED: &[&str] = &[
    "Fell the Mighty",
    "Mandate of Abaddon",
    "Whelming Wave",
    "Wake the Past",
    "Dauntless Dismantler",
    "Summon: Leviathan",
    "Desynchronization",
    "Silklash Spider",
    "Grimoire of the Dead",
    "Perilous Vault",
    "Eyeblight Massacre",
    "Let the Galaxy Burn",
    "Hourglass of the Lost",
    "Calamity of the Titans",
    "Monstrosity of the Lake",
    "Too Greedily, Too Deep",
    "Praetor's Counsel",
    "Banishment",
    "Magmaquake",
    "Extinction Event",
    "Delete",
    "Raise the Palisade",
    "Insurrection",
    "Mob Rule",
    "Zombie Apocalypse",
    "Wave of Reckoning",
    "Wash Out",
    "Terminus",
    "Citywide Bust",
    "Day of Black Sun",
    "Beyond the Quiet",
    "Broadcast Takeover",
    "Mutinous Massacre",
    "Whirlwind",
    "Extinguish All Hope",
    "Ravnica at War",
    "Subjugate the Hobbits",
    "Whipflare",
    "Famine",
    "Pest Control",
    "Raging Swordtooth",
    "Harbinger of the Hunt",
    "Slinn Voda, the Rising Deep",
    "Reiver Demon",
    "Dread Cacodemon",
    "Child of Alara",
    "Nightmare Unmaking",
    "Iridian Maelstrom",
    "Redress Fate",
    "Return to the Light Realms",
    "Crystal Chimes",
    "Crisis of Conscience",
    "Ruination",
    "Sudden Demise",
];
