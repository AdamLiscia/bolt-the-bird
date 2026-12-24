//! Cards push 4, core lane castcost: more extra and other costs of casting a spell. The rules are
//! bolt-core game/w4c_castcost.rs (and game/w4c_addcost.rs). Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/w4_c_castcost.rs.

use super::*;
use bolt_core::{
    W3cEEffect, W3cEFrom, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho, W3cFEffect, W4cAddcostEffect,
    W4cAdditional, W4cCards, W4cCastcostExt, W4cObjects, W4cPay, W4cPermanents,
};

fn lane(e: W4cAddcostEffect) -> Effect {
    Effect::LaneW4cAddcost(e)
}

fn cost(c: &str) -> ManaCost {
    ManaCost::parse(c).expect("cost")
}

fn pieces(d: &mut CardDef) -> &mut W4cCastcostExt {
    &mut d.mana_ext.w4c_addcost.castcost
}

fn create(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// "Squad\u{2014}{mana}, [n of `pay`]" (CR 702.157), as w3_c_f's with the objects added.
fn squad(d: &mut CardDef, mana: ManaCost, pay: W4cPay, n: u8) {
    d.mana_ext.multikicker = Some(mana);
    d.mana_ext.w3c_f.squad = true;
    pieces(d).squad = Some((pay, n));
    on(
        d,
        When::W3cFSquadEnters,
        vec![],
        vec![Effect::LaneW3cF(W3cFEffect::SquadCopies)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- objects ----
        "Elder Deep-Fiend" => s(
            &["Emerge {5}{U}{U}", "When you cast this spell, tap up to four target permanents."],
            |d, _| {
                pieces(d).emerge = Some(cost("{5}{U}{U}"));
                let permanent =
                    Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let ability = up_to(vec![permanent; 4], (0..4).map(Effect::Tap).collect());
                d.triggers.push(Trigger { when: When::YouCastThis, ability });
            },
        ),
        "Scourge of Nel Toth" => s(
            &["You may cast this creature from your graveyard by paying {B}{B} and sacrificing two creatures rather than paying its mana cost."],
            |d, _| {
                let mana = Some(cost("{B}{B}"));
                let from = W3cEFrom::ThisCard;
                d.zones.w3c_e.ways = vec![W3cEWay { from, mana, alternative: true, w4c_sacrifice: 2, ..W3cEWay::NONE }];
            },
        ),
        "Hierophant Bio-Titan" => s(
            &[
                "Frenzied Metabolism \u{2014} As an additional cost to cast this spell, you may remove any number of +1/+1 counters from among creatures you control. This spell costs {2} less to cast for each counter removed this way.",
                "Reach, vigilance, ward {2}",
                "Titanic \u{2014} This creature can't be blocked by creatures with power 2 or less.",
            ],
            |d, _| {
                pieces(d).counters_less = 2;
                d.keywords = d.keywords.with(Keywords::REACH).with(Keywords::VIGILANCE);
                d.ward = ManaCost::parse("{2}");
                d.not_blocked_by_power_at_most = Some(2);
            },
        ),
        "Tegwyll's Scouring" => s(
            &[
                "You may cast this spell as though it had flash by tapping three untapped creatures you control with flying in addition to paying its other costs.",
                "Destroy all creatures. Create three 1/1 black Faerie Rogue creature tokens with flying.",
            ],
            |d, t| {
                pieces(d).flash_objects = Some(W4cObjects::new(W4cPay::Tap(W4cPermanents::Flier), 3));
                spell(d, vec![], vec![Effect::DestroyAllCreatures, create(t.faerie_rogue, 3)]);
            },
        ),
        "Exterminate!" => s(
            &["Replicate\u{2014}Tap an untapped Dalek you control.", "Destroy target creature. Its controller loses 3 life."],
            |d, _| {
                pieces(d).replicate = Some(W4cPay::Tap(W4cPermanents::Subtype("Dalek")));
                let copies = vec![lane(W4cAddcostEffect::ReplicateCopies)];
                conditional(d, When::YouCastThis, Condition::W4cCastcostReplicated, vec![], copies);
                let loses = Effect::LoseLife { who: Who::ControllerOf(0), n: 3 };
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), loses]);
            },
        ),
        "Lunar Hatchling" => s(
            &[
                "Basic landcycling {2}",
                "Escape\u{2014}{4}{G}{U}, Exile a land you control, Exile five other cards from your graveyard.",
            ],
            |d, _| {
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.mana_ext.escape = Some((cost("{4}{G}{U}"), 5, 0));
                pieces(d).escape_objects = Some(W4cObjects::new(W4cPay::ExilePermanent(W4cPermanents::Land), 1));
            },
        ),
        "Ultimate Nullification" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a legendary creature.",
                "Exile all creatures and graveyards. Put Ultimate Nullification on the bottom of its owner's library.",
            ],
            |d, _| {
                let legend = W4cObjects::new(W4cPay::Sacrifice(W4cPermanents::LegendaryCreature), 1);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(legend);
                let exile = lane(W4cAddcostEffect::ExileAllCreaturesAndGraveyards);
                spell(d, vec![], vec![exile, lane(W4cAddcostEffect::SpellToBottomOfLibrary)]);
            },
        ),
        "Dusk Mangler" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature, discard a card, or pay 4 life.",
                "When this creature enters, each opponent sacrifices a creature of their choice, discards a card, and loses 4 life.",
            ],
            |d, _| {
                pieces(d).sacrifice_discard_or_life = 4;
                let who = Who::EachOpponent;
                let effects = vec![
                    Effect::SacrificeCreatures { who, n: 1 },
                    Effect::Discard { who, n: 1 },
                    Effect::LoseLife { who, n: 4 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Redemptor Dreadnought" => s(
            &[
                "Fallen Warrior \u{2014} As an additional cost to cast this spell, you may exile a creature card from your graveyard.",
                "Plasma Incinerator \u{2014} Whenever this creature attacks, if a card is exiled with it, it gets +X/+X until end of turn, where X is the power of the exiled card.",
            ],
            |d, _| {
                let exile = W4cObjects::new(W4cPay::ExileCreatureFromGraveyard, 1);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::May(exile);
                pieces(d).links_exiled = true;
                let pump = vec![lane(W4cAddcostEffect::SourceGetsExiledCardsPower)];
                conditional(d, When::Attacks, Condition::W4cCastcostCardExiledWith, vec![], pump);
            },
        ),
        "Gorex, the Tombshell" => s(
            &[
                "As an additional cost to cast this spell, you may exile any number of creature cards from your graveyard. This spell costs {2} less to cast for each card exiled this way.",
                "Whenever Gorex attacks or dies, choose a card at random exiled with Gorex and put that card into its owner's hand.",
            ],
            |d, _| {
                pieces(d).exile_less = 2;
                pieces(d).links_exiled = true;
                for (when, died) in [(When::Attacks, false), (When::Dies, true)] {
                    on(d, when, vec![], vec![lane(W4cAddcostEffect::RandomExiledCardToHand { died })]);
                }
            },
        ),
        // ---- a card revealed ----
        // The stack entry's amount is the revealed card's mana value.
        "Disaster Radius" => s(
            &[
                "As an additional cost to cast this spell, reveal a creature card from your hand.",
                "Disaster Radius deals X damage to each creature your opponents control, where X is the revealed card's mana value.",
            ],
            |d, _| {
                let reveal = W4cObjects::new(W4cPay::Reveal(W4cCards::Creature), 1);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(reveal);
                spell(d, vec![], vec![Effect::DamageAmountToEachOpponentCreature]);
            },
        ),
        "Orator of Ojutai" => s(
            &[
                "As an additional cost to cast this spell, you may reveal a Dragon card from your hand.",
                "When this creature enters, if you revealed a Dragon card or controlled a Dragon as you cast this spell, draw a card.",
            ],
            |d, _| {
                let reveal = W4cObjects::new(W4cPay::Reveal(W4cCards::Subtype("Dragon")), 1);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::May(reveal);
                conditional(d, When::Enters, Condition::W4cCastcostDragon, vec![], vec![draw(1)]);
            },
        ),
        // ---- mana ----
        "Taj-Nar Swordsmith" => s(
            &["When this creature enters, you may pay {X}. If you do, search your library for an Equipment card with mana value X or less, put that card onto the battlefield, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![lane(W4cAddcostEffect::MayPayXSearch("Equipment"))]),
        ),
        "Stormscape Battlemage" => s(
            &[
                "Kicker {W} and/or {2}{B}",
                "When this creature enters, if it was kicked with its {W} kicker, you gain 3 life.",
                "When this creature enters, if it was kicked with its {2}{B} kicker, destroy target nonblack creature. That creature can't be regenerated.",
            ],
            |d, _| {
                pieces(d).kickers = Some([cost("{W}"), cost("{2}{B}")]);
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                conditional(d, When::Enters, Condition::W4cCastcostKickedWith(0), vec![], vec![gain]);
                let nonblack = Filter { not_color: Some(2), ..CREATURE };
                let destroy = vec![Effect::DestroyNoRegen(0)];
                conditional(d, When::Enters, Condition::W4cCastcostKickedWith(1), vec![nonblack], destroy);
            },
        ),
        "Street Spasm" => s(
            &["Street Spasm deals X damage to target creature without flying you don't control.", "Overload {X}{X}{R}{R}"],
            |d, _| {
                let grounded = Filter { creature_without_flying: true, ..CREATURE }.controlled_by(Controller::Opponent);
                spell(d, vec![grounded], vec![Effect::DamageX { to: Recipient::Target(0) }]);
                d.alt_cost = Some((cost("{X}{X}{R}{R}"), 0));
                pieces(d).overload_x = true;
                let each = lane(W4cAddcostEffect::DamageXToOthersCreaturesWithoutFlying);
                d.overload_spell = Some(Ability::new(vec![], vec![each]));
            },
        ),
        "Cobra Trap" => s(
            &[
                "If a noncreature permanent under your control was destroyed this turn by a spell or ability an opponent controlled, you may pay {G} rather than pay this spell's mana cost.",
                "Create four 1/1 green Snake creature tokens.",
            ],
            |d, t| {
                d.alt_cost = Some((cost("{G}"), 0));
                pieces(d).alt_if_destroyed = true;
                spell(d, vec![], vec![create(t.snake_green, 4)]);
            },
        ),
        "Chorus of the Conclave" => s(
            &["As an additional cost to cast creature spells, you may pay any amount of mana. If you do, that creature enters with that many additional +1/+1 counters on it."],
            |d, _| pieces(d).more_mana = true,
        ),
        "Strength of the Tajuru" => s(
            &[
                "Multikicker {1}",
                "Choose target creature, then choose another target creature for each time this spell was kicked. Put X +1/+1 counters on each of them.",
            ],
            |d, _| {
                // As many targets as the engine's most kicks (30) ask for.
                d.mana_ext.multikicker = Some(cost("{1}"));
                pieces(d).kicks_need_targets = true;
                let mut a = Ability::new(vec![CREATURE; 31], (0..31).map(|n| Effect::LaneW3cB(bolt_core::W3cBEffect::CountersX(n))).collect());
                a.min_targets = Some(1);
                a.targets_one_plus_kicks = true;
                d.spell = Some(a);
            },
        ),
        // ---- life ----
        "Marshland Bloodcaster" => s(
            &["{1}{B}, {T}: Rather than pay the mana cost of the next spell you cast this turn, you may pay life equal to that spell's mana value."],
            |d, _| {
                activated(d, "{1}{B}", true, vec![], vec![lane(W4cAddcostEffect::NextSpellForLife)]);
            },
        ),
        // ---- an ability's cost ----
        "Necropolis Fiend" => s(
            &["Delve", "{X}, {T}, Exile X cards from your graveyard: Target creature gets -X/-X until end of turn."],
            |d, _| {
                d.mana_ext.delve = true;
                let n = activated(d, "{X}", true, vec![CREATURE], vec![Effect::PumpMinusXMinusX(0)]);
                d.activated[n].w4c_exile_x_graveyard = true;
            },
        ),
        // ---- squad and blitz ----
        "Ruthless Radrat" => s(&["Squad\u{2014}Exile four cards from your graveyard."], |d, _| {
            squad(d, ManaCost::default(), W4cPay::ExileFromGraveyard, 4);
        }),
        "Thrill-Kill Disciple" => s(
            &["Squad\u{2014}{1}, Discard a card.", "When this creature dies, create a Junk token."],
            |d, t| {
                squad(d, cost("{1}"), W4cPay::Discard { land: false }, 1);
                on(d, When::Dies, vec![], vec![create(t.grown("junk"), 1)]);
            },
        ),
        "Sabin, Master Monk" => s(
            &["Blitz\u{2014}{2}{R}{R}, Discard a card.", "You may cast this card from your graveyard using its blitz ability."],
            |d, _| {
                on(d, When::Never, vec![], vec![draw(1)]); // blitz's granted "when this creature dies, draw a card"
                let blitz = cost("{2}{R}{R}");
                d.alt_cost = Some((blitz, 0));
                d.blitz = Some(0);
                let discard = Some(W4cObjects::new(W4cPay::Discard { land: false }, 1));
                pieces(d).alt_objects = discard;
                // From the graveyard for that cost and no other: the engine's escape, with no cards
                // to exile.
                d.mana_ext.escape = Some((blitz, 0, 0));
                pieces(d).escape_objects = discard;
            },
        ),
        "Skaab Ruinator" => s(
            &[
                "As an additional cost to cast this spell, exile three creature cards from your graveyard.",
                "You may cast this card from your graveyard.",
            ],
            |d, _| {
                let three = W4cObjects::new(W4cPay::ExileCreatureFromGraveyard, 3);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(three);
                let from = W3cEFrom::ThisCard;
                d.zones.w3c_e.ways = vec![W3cEWay { from, w4c_own_cost: true, ..W3cEWay::NONE }];
            },
        ),
        "Wastescape Battlemage" => s(
            &[
                "Kicker {G} and/or {1}{U}",
                "When you cast this spell, if it was kicked with its {G} kicker, exile target artifact or enchantment an opponent controls.",
                "When you cast this spell, if it was kicked with its {1}{U} kicker, return target creature an opponent controls to its owner's hand.",
            ],
            |d, _| {
                pieces(d).kickers = Some([cost("{G}"), cost("{1}{U}")]);
                let theirs = Filter { controller: Controller::Opponent, ..ARTIFACT_OR_ENCHANTMENT };
                let exile = vec![Effect::Exile(0)];
                conditional(d, When::YouCastThis, Condition::W4cCastcostKickedWith(0), vec![theirs], exile);
                let bounce = vec![Effect::Bounce(0)];
                conditional(d, When::YouCastThis, Condition::W4cCastcostKickedWith(1), vec![OPP_CREATURE], bounce);
            },
        ),
        // ---- abilities given to the spells you cast ----
        "Ashad, the Lone Cyberman" => s(
            &[
                "The first nonlegendary artifact spell you cast each turn has casualty 2.",
                "Whenever you sacrifice another creature, put a +1/+1 counter on Ashad.",
            ],
            |d, _| {
                pieces(d).first_artifact_casualty = 2;
                on(d, When::W4cYouSacrificeAnotherCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Rooftop Storm" => s(
            &["You may pay {0} rather than pay the mana cost for Zombie creature spells you cast."],
            |d, _| pieces(d).zombies_for_zero = true,
        ),
        // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
        "Ian Chesterton" => s(
            &[
                "Science Teacher \u{2014} Each Saga spell you cast has replicate. The replicate cost is equal to its mana cost.",
                "Doctor's companion",
            ],
            |d, _| pieces(d).sagas_replicate = true,
        ),
        "Peri Brown" => s(
            &["The first historic spell you cast each turn has convoke.", "Doctor's companion"],
            |d, _| pieces(d).first_historic_convoke = true,
        ),
        "Rassilon, the War President" => s(
            &[
                "At the beginning of your upkeep, you lose 2 life and exile the top card of your library. You may play that card for as long as it remains exiled.",
                "Each noncreature spell you cast from exile has conspire.",
            ],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(1),
                    play: Some(W3cEPlay::play(W3cEUntil::WhileExiled)),
                    link: false,
                    face_down: false,
                });
                let effects = vec![Effect::LoseLife { who: Who::You, n: 2 }, exile];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
                pieces(d).exile_conspire = true;
            },
        ),
        // ---- web-slinging ----
        "Silk, Web Weaver" => s(
            &[
                "Web-slinging {1}{G}{W}",
                "Whenever you cast a creature spell, create a 1/1 green and white Human Citizen creature token.",
                "{3}{G}{W}: Creatures you control get +2/+2 and gain vigilance until end of turn.",
            ],
            |d, t| {
                d.mana_ext.w4c_addcost.web_slinging = Some(cost("{1}{G}{W}"));
                on(d, When::YouCastCreature, vec![], vec![create(t.grown("human_citizen_1_1_green_white"), 1)]);
                let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 2 };
                let vigilance = Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE };
                activated(d, "{3}{G}{W}", false, vec![], vec![pump, vigilance]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CASTCOST_SCRIPTED: &[&str] = &[
    "Elder Deep-Fiend",
    "Scourge of Nel Toth",
    "Hierophant Bio-Titan",
    "Tegwyll's Scouring",
    "Exterminate!",
    "Lunar Hatchling",
    "Ultimate Nullification",
    "Disaster Radius",
    "Orator of Ojutai",
    "Taj-Nar Swordsmith",
    "Stormscape Battlemage",
    "Street Spasm",
    "Cobra Trap",
    "Chorus of the Conclave",
    "Strength of the Tajuru",
    "Marshland Bloodcaster",
    "Necropolis Fiend",
    "Silk, Web Weaver",
    "Ruthless Radrat",
    "Thrill-Kill Disciple",
    "Sabin, Master Monk",
    "Skaab Ruinator",
    "Wastescape Battlemage",
    "Ashad, the Lone Cyberman",
    "Ian Chesterton",
    "Peri Brown",
    "Rassilon, the War President",
    "Dusk Mangler",
    "Redemptor Dreadnought",
    "Gorex, the Tombshell",
    "Rooftop Storm",
];
