//! Cards push 4, core lane becomes2: a group, an enchanted permanent or a returned card with a new
//! type, color or base power and toughness (bolt-core/src/game/w4c_becomes2.rs).
//! Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_becomes2.rs.

// Parked:
// Stormtide Leviathan: [needs:branch] ready once merged: lane restrict2 ("Creatures without flying or islandwalk can't attack"); "All lands are Islands" is `W4cBecomes2Static::LandsAreIslands`
// Dan Lewis: [needs:branch] ready once merged: lane p2 (equip {1} and "Equipped creature gets +1/+0" given to a group); its groups also need "noncreature, non-Equipment artifacts"
// Sephiroth, Fallen Hero: [needs:branch] ready once merged: lanes actcost2 (a sacrifice as a cost from the graveyard; "modified" is missing there) and counters2 (a named cell counter)
// The Curse of Fenric: [needs:multiplayer] up to one target creature for each player, with a token for each one destroyed; also a name set by an effect and "target creature named Fenric"

use super::*;
use bolt_core::{W3cEEffect, W4cBecomes2Effect, W4cBecomes2Static};

const CREATURE_OR_VEHICLE: Filter = Filter {
    artifacts: true,
    grpc_creature_or_vehicle: true,
    ..CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Tanazir Quandrix" => s(
            &[
                "When Tanazir Quandrix enters, double the number of +1/+1 counters on target creature you control.",
                "Whenever Tanazir Quandrix attacks, you may have the base power and toughness of other creatures you control become equal to Tanazir Quandrix's power and toughness until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::DoubleCounters(0)]);
                let size = Effect::LaneW4cBecomes2(W4cBecomes2Effect::OthersHaveSourceSize);
                may(d, When::Attacks, vec![], vec![size]);
            },
        ),
        "Hunting Wilds" => s(
            &[
                "Kicker {3}{G}",
                "Search your library for up to two Forest cards, put them onto the battlefield tapped, then shuffle.",
                "If this spell was kicked, untap all Forests put onto the battlefield this way. They become 3/3 green creatures with haste that are still lands.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{3}{G}");
                d.zones.w4c_becomes2.on = true;
                let what = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
                let to = SearchTo::Battlefield { tapped: true };
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::LaneW4cBecomes2(W4cBecomes2Effect::MarkBattlefield),
                        Effect::Search { what, to, n: 2, kicked_n: None },
                        Effect::LaneW4cBecomes2(W4cBecomes2Effect::KickedForestsAwaken),
                    ],
                );
            },
        ),
        "Duplicant" => s(
            &[
                "Imprint \u{2014} When this creature enters, you may exile target nontoken creature.",
                "As long as a card exiled with this creature is a creature card, this creature has the power, toughness, and creature types of the last creature card exiled with it. It's still a Shapeshifter.",
            ],
            |d, _| {
                let nontoken = Filter { nontoken: true, ..CREATURE };
                let exile = Effect::LaneW4cBecomes2(W4cBecomes2Effect::ExileWithSource(0));
                may(d, When::Enters, vec![nontoken], vec![exile]);
                d.zones.w4c_becomes2.static_ = Some(W4cBecomes2Static::LastExiledCreature);
            },
        ),
        "Assimilation Assessor" => s(
            &[
                "When this creature enters, exile target opponent's graveyard.",
                "Whenever this creature attacks, assimilate a creature card exiled with it.",
            ],
            |d, _| {
                d.zones.w4c_becomes2.on = true;
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let exile = Effect::LaneW3cE(W3cEEffect::ExileGraveyardWithSource { slot: 0 });
                on(d, When::Enters, vec![opponent], vec![exile]);
                let assimilate = vec![
                    Effect::LaneW4cBecomes2(W4cBecomes2Effect::ChooseExiledCreature),
                    Effect::LaneW4cBecomes2(W4cBecomes2Effect::AssimilateChosen),
                ];
                on(d, When::Attacks, vec![], assimilate);
            },
        ),
        "Don Andres, the Renegade" => s(
            &[
                "Each creature you control but don't own gets +2/+2, has menace and deathtouch, and is a Pirate in addition to its other types.",
                "Whenever you cast a noncreature spell you don't own, create two tapped Treasure tokens.",
            ],
            |d, t| {
                d.zones.w4c_becomes2.static_ = Some(W4cBecomes2Static::NotOwnedPirates);
                let treasures = Effect::CreateTokensTapped { def: t.treasure, n: 2 };
                on(d, When::W4cBecomes2CastNotOwned, vec![], vec![treasures]);
            },
        ),
        "Ghouls' Night Out" => s(
            &[
                "For each player, choose a creature card in that player's graveyard. Put those cards onto the battlefield under your control. They're black Zombies in addition to their other colors and types and they gain decayed.",
            ],
            |d, _| {
                d.zones.w4c_becomes2.on = true;
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::LaneW4cBecomes2(W4cBecomes2Effect::ChooseInEachGraveyard { asked: 0 }),
                        Effect::LaneW4cBecomes2(W4cBecomes2Effect::ReturnChosenAsZombies),
                    ],
                );
            },
        ),
        "Swift Reconfiguration" => s(
            &[
                "Enchant creature or Vehicle",
                "Enchanted permanent is a Vehicle artifact with crew 5 and it loses all other card types.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_VEHICLE], vec![]));
                d.zones.w4c_becomes2.static_ = Some(W4cBecomes2Static::EnchantedIsVehicle);
            },
        ),
        "Rukarumel, Biologist" => s(
            &[
                "As Rukarumel enters, choose a creature type.",
                "Slivers you control and nontoken creatures you control are the chosen type in addition to their other creature types. The same is true for creature spells you control and creature cards you own that aren't on the battlefield.",
                "{3}, {T}: Create a 1/1 colorless Sliver creature token.",
            ],
            |d, t| {
                d.choose_creature_type = true;
                d.zones.w4c_becomes2.static_ = Some(W4cBecomes2Static::YoursAreChosenType);
                let def = t.grown("sliver_1_1_colorless");
                activated(d, "{3}", true, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        "Death Is Irrelevant" => s(
            &[
                "Artifact creatures you control have indestructible.",
                "At the beginning of your end step, assimilate target creature card from a graveyard.",
            ],
            |d, _| {
                d.zones.w4c_becomes2.on = true;
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::INDESTRUCTIBLE);
                let card = graveyard_cards(true, Controller::Any);
                let assimilate = Effect::LaneW4cBecomes2(W4cBecomes2Effect::AssimilateChosen);
                on(d, When::EndStep { your_turn_only: true }, vec![card], vec![assimilate]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_BECOMES2_SCRIPTED: &[&str] = &[
    "Tanazir Quandrix",
    "Hunting Wilds",
    "Duplicant",
    "Assimilation Assessor",
    "Don Andres, the Renegade",
    "Ghouls' Night Out",
    "Swift Reconfiguration",
    "Rukarumel, Biologist",
    "Death Is Irrelevant",
];
