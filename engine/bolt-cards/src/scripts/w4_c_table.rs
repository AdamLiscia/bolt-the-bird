//! Cards push 4 core, lane table: parley, join forces, radiance and other precon cards that had no
//! owner (bolt-core game/w4c_table.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_table.rs.

use super::*;
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::game::w4c_table::{
    W4cTableCards as Cards, W4cTableChooser, W4cTableEffect as Op, W4cTableJoin as Join,
    W4cTableParley as Parley, W4cTableRadiance as Radiance, W4cTableSearch, W4cTableWhen, W4C_TABLE_TARGETS,
};
use bolt_core::{W3cBAct, W3cBEffect, W3cBWho};

const fn t(e: Op) -> Effect {
    Effect::LaneW4cTable(e)
}

/// Turns the lane's hooks on.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_table.on = true;
}

/// "Parley — Whenever this creature attacks, [...]"
fn parley_attack(d: &mut CardDef, what: Parley) {
    on(d, When::Attacks, vec![], vec![t(Op::Parley(what))]);
}

/// "Search your library and/or graveyard for a card [...] and put it into your hand", as it enters.
fn enters_search(d: &mut CardDef, spec: &'static W4cTableSearch) {
    on(d, When::Enters, vec![], vec![t(Op::LibraryAndOrGraveyard(spec))]);
}

const TOWER: W4cTableSearch = W4cTableSearch {
    cards: Cards::Named(&["Command Tower"]),
    n: 1,
    kicked_battlefield: false,
};
const DOCTORS: W4cTableSearch = W4cTableSearch {
    cards: Cards::Subtype("Doctor"),
    n: 5,
    kicked_battlefield: true,
};
const CHEAP_ARTIFACT: W4cTableSearch = W4cTableSearch {
    cards: Cards::ArtifactMvAtMost(2),
    n: 1,
    kicked_battlefield: false,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- choose, then act on it ----
        "Winding Way" => s(
            &[
                "Choose creature or land. Reveal the top four cards of your library. Put all cards of the chosen type revealed this way into your hand and the rest into your graveyard.",
            ],
            |d, _| spell(d, vec![], vec![t(Op::CreatureOrLandFromTop(4))]),
        ),
        "Expel the Interlopers" => s(
            &[
                "Choose a number between 0 and 10. Destroy all creatures with power greater than or equal to the chosen number.",
            ],
            |d, _| spell(d, vec![], vec![t(Op::DestroyPowerAtLeastChosen)]),
        ),
        "Crosis, the Purger" => s(
            &[
                "Whenever Crosis deals combat damage to a player, you may pay {2}{B}. If you do, choose a color, then that player reveals their hand and discards all cards of that color.",
            ],
            |d, _| {
                lane(d);
                let pay = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayMana(ManaCost::parse("{2}{B}").expect("cost")),
                    then: &[t(Op::TheyDiscardChosenColor)],
                    otherwise: &[],
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![pay]);
            },
        ),
        "Creeping Renaissance" => s(
            &[
                "Choose a permanent type. Return all cards of the chosen type from your graveyard to your hand.",
                "Flashback {5}{G}{G}",
            ],
            |d, _| {
                spell(d, vec![], vec![t(Op::ReturnChosenPermanentType)]);
                d.flashback = ManaCost::parse("{5}{G}{G}");
            },
        ),
        "Brave the Elements" => s(
            &[
                "Choose a color. White creatures you control gain protection from the chosen color until end of turn.",
            ],
            |d, _| spell(d, vec![], vec![t(Op::WhiteCreaturesProtection)]),
        ),
        // ---- parley ----
        "Phabine, Boss's Confidant" => s(
            &[
                "Creature tokens you control have haste.",
                "Parley — At the beginning of combat on your turn, each player reveals the top card of their library. For each land card revealed this way, you create a 1/1 green and white Citizen creature token. Then creatures you control get +1/+1 until end of turn for each nonland card revealed this way. Then each player draws a card.",
            ],
            |d, k| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::HASTE);
                let what = Parley::TokensAndPump { def: k.citizen as u16 };
                on(d, When::BeginCombatYourTurn, vec![], vec![t(Op::Parley(what))]);
            },
        ),
        "Innocuous Researcher" => s(
            &[
                "Parley — Whenever this creature attacks, each player reveals the top card of their library. For each nonland card revealed this way, you investigate. Then each player draws a card.",
                "At the beginning of your end step, you may untap all lands you control. If you do, you can't cast spells until your next turn.",
            ],
            |d, k| {
                lane(d);
                parley_attack(d, Parley::Investigate { clue: k.clue as u16 });
                on(
                    d,
                    When::EndStep { your_turn_only: true },
                    vec![],
                    vec![t(Op::MayUntapLandsForNoSpells)],
                );
            },
        ),
        "Storm Fleet Negotiator" => s(
            &[
                "Parley — Whenever this creature attacks, each player reveals the top card of their library. For each nonland card revealed this way, you create a Map token. Then each player draws a card.",
            ],
            |d, k| {
                let def = k.grown("map") as u16;
                parley_attack(d, Parley::Tokens { def, tapped: false });
            },
        ),
        "Cutthroat Negotiator" => s(
            &[
                "Parley — Whenever this creature attacks, each player reveals the top card of their library. For each nonland card revealed this way, you create a tapped Treasure token. Then each player draws a card.",
            ],
            |d, k| {
                let def = k.treasure as u16;
                parley_attack(d, Parley::Tokens { def, tapped: true });
            },
        ),
        // ---- join forces ----
        "Mana-Charged Dragon" => s(
            &[
                "Join forces — Whenever this creature attacks or blocks, each player starting with you may pay any amount of mana. This creature gets +X/+0 until end of turn, where X is the total amount of mana paid this way.",
            ],
            |d, _| {
                for when in [When::Attacks, When::Blocks] {
                    on(d, when, vec![], vec![t(Op::JoinForces(Join::PumpSource))]);
                }
            },
        ),
        "Alliance of Arms" => s(
            &[
                "Join forces — Starting with you, each player may pay any amount of mana. Each player creates X 1/1 white Soldier creature tokens, where X is the total amount of mana paid this way.",
            ],
            |d, k| {
                let def = k.grown("soldier_1_1_white") as u16;
                spell(d, vec![], vec![t(Op::JoinForces(Join::EachCreates { def }))]);
            },
        ),
        "Shared Trauma" => s(
            &[
                "Join forces — Starting with you, each player may pay any amount of mana. Each player mills X cards, where X is the total amount of mana paid this way.",
            ],
            |d, _| spell(d, vec![], vec![t(Op::JoinForces(Join::EachMills))]),
        ),
        // ---- radiance ----
        "Bathe in Light" => s(
            &[
                "Radiance — Choose a color. Target creature and each other creature that shares a color with it gain protection from the chosen color until end of turn.",
            ],
            |d, _| spell(d, vec![CREATURE], vec![t(Op::Radiance(Radiance::Protection))]),
        ),
        "Cleansing Beam" => s(
            &[
                "Radiance — Cleansing Beam deals 2 damage to target creature and each other creature that shares a color with it.",
            ],
            |d, _| spell(d, vec![CREATURE], vec![t(Op::Radiance(Radiance::Damage(2)))]),
        ),
        // ---- searches ----
        "Tower Winder" => s(
            &[
                "When this creature enters, search your library and/or graveyard for a card named Command Tower, reveal it, and put it into your hand. If you search your library this way, shuffle.",
            ],
            |d, _| enters_search(d, &TOWER),
        ),
        "Delivery Moogle" => s(
            &[
                "When this creature enters, search your library and/or graveyard for an artifact card with mana value 2 or less, reveal it, and put it into your hand. If you search your library this way, shuffle.",
            ],
            |d, _| enters_search(d, &CHEAP_ARTIFACT),
        ),
        "The Five Doctors" => s(
            &[
                "Kicker {5}",
                "Search your library and/or graveyard for up to five Doctor cards, reveal them, and put them into your hand. If you search your library this way, shuffle. If this spell was kicked, put those cards onto the battlefield instead of putting them into your hand.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{5}");
                spell(d, vec![], vec![t(Op::LibraryAndOrGraveyard(&DOCTORS))]);
            },
        ),
        "Canoptek Wraith" => s(
            &[
                "Wraith Form — This creature can't be blocked.",
                "Transdimensional Scout — When this creature deals combat damage to a player, you may pay {3} and sacrifice it. If you do, choose a land you control. Then search your library for up to two basic land cards which have the same name as the chosen land, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::UNBLOCKABLE);
                on(
                    d,
                    When::DealsCombatDamageToPlayer,
                    vec![],
                    vec![t(Op::PayAndSacrificeForBasics)],
                );
            },
        ),
        "Boreas Charger" => s(
            &[
                "When this creature leaves the battlefield, choose an opponent who controls more lands than you. Search your library for a number of Plains cards equal to the difference, reveal those cards, put one of them onto the battlefield tapped and the rest into your hand, then shuffle.",
            ],
            |d, _| {
                lane(d);
                on(
                    d,
                    When::LeavesBattlefield,
                    vec![],
                    vec![t(Op::PlainsForTheDifference)],
                );
            },
        ),
        // ---- targets another player chooses ----
        "Bladegriff Prototype" => s(
            &[
                "Whenever this creature deals combat damage to a player, destroy target nonland permanent of that player's choice that one of your opponents controls.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_table.chooser = W4cTableChooser::DamagedPlayer;
                on(
                    d,
                    When::DealsCombatDamageToPlayer,
                    vec![OPP_NONLAND],
                    vec![Effect::Destroy(0)],
                );
            },
        ),
        "Mogg Assassin" => s(
            &[
                "{T}: You choose target creature an opponent controls, and that opponent chooses target creature. Flip a coin. If you win the flip, destroy the creature you chose. If you lose the flip, destroy the creature your opponent chose.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_table.chooser = W4cTableChooser::FirstTargetsController;
                let flip = Effect::LaneW3cG(W3cGEffect::Flip {
                    win: &[Effect::Destroy(0)],
                    lose: &[Effect::Destroy(1)],
                });
                activated(d, "", true, vec![OPP_CREATURE, CREATURE], vec![flip]);
            },
        ),
        // ---- cards in graveyards can't be targets ----
        "Ground Seal" => s(
            &[
                "When this enchantment enters, draw a card.",
                "Cards in graveyards can't be the targets of spells or abilities.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_table.no_graveyard_targets = true;
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Dennick, Pious Apprentice" => s(
            &[
                "Cards in graveyards can't be the targets of spells or abilities.",
                "Disturb {2}{W}{U}",
                "Back: Whenever one or more creature cards are put into graveyards from anywhere, investigate. This ability triggers only once each turn.",
                "Back: If Dennick would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, k| {
                lane(d);
                d.mana_ext.w4c_table.no_graveyard_targets = true;
                d.lp_dk.disturb = ManaCost::parse("{2}{W}{U}"); // CR 702.146a
                let b = d.back.as_mut().expect("Dennick, Pious Apparition");
                b.lp_dk.exile_instead_of_graveyard = true;
                b.mana_ext.w4c_table.on = true;
                let when = When::W4cTable(W4cTableWhen::CreatureCardsToGraveyardsOncePerTurn);
                on(b, when, vec![], vec![Effect::Investigate { def: k.clue, n: 1 }]);
            },
        ),
        // ---- as many targets as a count ----
        "Ravenous Gigantotherium" => s(
            &[
                "Devour 3",
                "When this creature enters, it deals X damage divided as you choose among up to X target creatures, where X is its power. Each of those creatures deals damage equal to its power to this creature.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.devour = 3;
                d.mana_ext.w4c_table.divide_power = true;
                let ability = up_to(
                    vec![CREATURE; W4C_TABLE_TARGETS],
                    vec![Effect::DividedDamage, t(Op::TargetsHitBack)],
                );
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Glissa's Retriever" => s(
            &[
                "Haste, toxic 3",
                "This creature can't be blocked by creatures with power 2 or less.",
                "Corrupted — When this creature dies, exile it. When you do, return up to X target cards from your graveyard to your hand, where X is the number of opponents who have three or more poison counters.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                d.keywords = d.keywords.with(Keywords::HASTE);
                d.toxic = 3;
                on(d, When::Dies, vec![], vec![t(Op::ExileThenCorrupted(1))]);
                let card = Filter {
                    up_to_x: true,
                    ..graveyard_cards(false, Controller::You)
                };
                // As many as there can be opponents (`MAX_SEATS` - 1).
                let ability = up_to(vec![card; 5], vec![t(Op::ReturnTargets)]);
                d.triggers.push(Trigger { when: When::Never, ability });
            },
        ),
        _ => None,
    }
}

pub const W4_C_TABLE_SCRIPTED: &[&str] = &[
    "Winding Way",
    "Expel the Interlopers",
    "Crosis, the Purger",
    "Creeping Renaissance",
    "Brave the Elements",
    "Phabine, Boss's Confidant",
    "Innocuous Researcher",
    "Storm Fleet Negotiator",
    "Cutthroat Negotiator",
    "Mana-Charged Dragon",
    "Alliance of Arms",
    "Shared Trauma",
    "Bathe in Light",
    "Cleansing Beam",
    "Tower Winder",
    "Delivery Moogle",
    "The Five Doctors",
    "Canoptek Wraith",
    "Boreas Charger",
    "Bladegriff Prototype",
    "Mogg Assassin",
    "Ground Seal",
    "Dennick, Pious Apprentice",
    "Ravenous Gigantotherium",
    "Glissa's Retriever",
];
