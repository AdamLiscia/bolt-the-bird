//! Playgroup decks, Mac lane D: Faerie Tribal (NL 103, Alela, Artful Provocateur) and Prosper
//! (NL 2346, Prosper, Tome-Bound). Conventions: docs/lane-brief.md. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_lp_d.rs. Engine pieces: bolt-core/src/game/lp_d.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpDEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- NL 103, Faerie Tribal ----
        "Black Market" => s(
            &[
                "Whenever a creature dies, put a charge counter on this enchantment.",
                "At the beginning of your first main phase, add {B} for each charge counter on this enchantment.",
            ],
            |d, _| {
                // Charge counters are the card's own kind counters (`Object::kind_counters`).
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::KindCounterSelf(1)]);
                let add = LpDEffect::AddManaPerKindCounter(Color::Black);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::LaneLpD(add)]);
            },
        ),
        "Ethersworn Adjudicator" => s(
            &["{1}{W}{B}, {T}: Destroy target creature or enchantment.", "{2}{U}: Untap this creature."],
            |d, _| {
                let f = Filter { players: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
                activated(d, "{1}{W}{B}", true, vec![f], vec![Effect::Destroy(0)]);
                activated(d, "{2}{U}", false, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Filigree Angel" => s(&["When this creature enters, you gain 3 life for each artifact you control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::LaneLpD(LpDEffect::GainLifePerArtifactYouControl(3))]);
        }),
        "Jubilant Skybonder" => s(
            &["Creatures you control with flying have \"Spells your opponents cast that target this creature cost {2} more to cast.\""],
            |d, _| d.mana_ext.your_fliers_targeted_tax = 2,
        ),
        "Latchkey Faerie" => s(&["Prowl {2}{U}", "When this creature enters, if its prowl cost was paid, draw a card."], |d, _| {
            d.alt_cost = Some((ManaCost::parse("{2}{U}").expect("cost"), 0));
            d.mana_ext.prowl = true;
            on(d, When::Enters, vec![], vec![Effect::LaneLpD(LpDEffect::DrawIfProwled)]);
        }),
        "Magister Sphinx" => s(&["When this creature enters, target player's life total becomes 10."], |d, _| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LaneLpD(LpDEffect::TargetPlayerLifeBecomes(10))]);
        }),
        "Platinum Angel" => s(&["You can't lose the game and your opponents can't win the game."], |d, _| {
            d.cant_lose = true;
        }),
        "Render Silent" => s(&["Counter target spell. Its controller can't cast spells this turn."], |d, _| {
            // The controller is read before the spell leaves the stack.
            let silence = Effect::LaneLpD(LpDEffect::SlotSpellControllerCantCastThisTurn(0));
            spell(d, vec![SPELL], vec![silence, Effect::Counter(0)]);
        }),
        "Sharuum the Hegemon" => s(
            &["When Sharuum enters, you may return target artifact card from your graveyard to the battlefield."],
            |d, _| {
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Enters, vec![artifact_card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Sphinx Summoner" => s(
            &["When this creature enters, you may search your library for an artifact creature card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::ArtifactCreature, SearchTo::Hand)]),
        ),
        "Steel Hellkite" => s(
            &[
                "{2}: This creature gets +1/+0 until end of turn.",
                "{X}: Destroy each nonland permanent with mana value X whose controller was dealt combat damage by this creature this turn. Activate only once each turn.",
            ],
            |d, _| {
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                let destroy = Effect::LaneLpD(LpDEffect::DestroyMvXOfPlayersDamagedBySource);
                let n = activated(d, "{X}", false, vec![], vec![destroy]);
                d.activated[n].once_each_turn = true;
            },
        ),
        // ---- NL 2346, Prosper ----
        "Birgi, God of Storytelling // Harnfel, Horn of Bounty" => s(
            &[
                "Whenever you cast a spell, add {R}. Until end of turn, you don't lose this mana as steps and phases end.",
                "Creatures you control can boast twice during each of your turns rather than once.",
                "Back: Discard a card: Exile the top two cards of your library. You may play those cards this turn.",
            ],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::LaneLpD(LpDEffect::AddRedUntilEndOfTurn)]);
                // Boast: no card the engine knows has boast, so the second line changes nothing.
                // (Since cards push 4 there are some: bolt-core game/w4c_actcost2.rs.)
                d.lp_pb.w4c_actcost2.boast_twice = true;
                d.modal_back = true;
                let b = d.back.as_mut().expect("Harnfel, Horn of Bounty");
                let n = activated(b, "", false, vec![], vec![Effect::ExileTopToPlayThisTurn(2)]);
                b.activated[n].discard_any_card = true;
            },
        ),
        "Commune with Lava" => s(
            &["Exile the top X cards of your library. Until the end of your next turn, you may play those cards."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpD(LpDEffect::ExileTopXToPlayUntilNextTurn)]),
        ),
        "Decadent Dragon // Expensive Taste" => s(
            &[
                "Whenever this creature attacks, create a Treasure token.",
                "Omen: Exile the top two cards of target opponent's library face down. You may look at and play those cards for as long as they remain exiled.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let taste = LpDEffect::ExileTopOfTargetOpponentFaceDownPlayable(2);
                omen(d, Ability::new(vec![opp], vec![Effect::LaneLpD(taste)]));
                d.adventure = true;
            },
        ),
        "Delayed Blast Fireball" => s(
            &[
                "Delayed Blast Fireball deals 2 damage to each opponent and each creature they control. If this spell was cast from exile, it deals 5 damage to each opponent and each creature they control instead.",
                "Foretell {4}{R}{R}",
            ],
            |d, _| {
                let fire = LpDEffect::DamageEachOpponentAndTheirsMoreIfCastFromExile { amount: 2, from_exile: 5 };
                spell(d, vec![], vec![Effect::LaneLpD(fire)]);
                foretell(d, "{4}{R}{R}");
            },
        ),
        "Fevered Suspicion" => s(
            &[
                "Each opponent exiles cards from the top of their library until they exile a nonland card. You may cast any number of spells from among those nonland cards without paying their mana costs.",
                "Rebound",
            ],
            |d, _| {
                let exile = Effect::LaneLpD(LpDEffect::OpponentsExileUntilNonlandYouCastFree);
                spell(d, vec![], vec![exile, Effect::Rebound]);
            },
        ),
        "Hex Magic" => s(
            &["Exile all the cards from your hand, then draw that many cards. Until the end of your next turn, you may play cards exiled this way."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpD(LpDEffect::ExileHandDrawThatManyPlayUntilNextTurn)]),
        ),
        "Hurl Through Hell" => s(
            &["Exile target creature. Until the end of your next turn, you may cast that card and you may spend mana as though it were mana of any color to cast that spell."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::LaneLpD(LpDEffect::ExileSlotCastableUntilNextTurnAnyColor(0))]),
        ),
        "Ignite the Future" => s(
            &[
                "Exile the top three cards of your library. Until the end of your next turn, you may play those cards. If this spell was cast from a graveyard, you may play cards this way without paying their mana costs.",
                "Flashback {7}{R}",
            ],
            |d, _| {
                let exile = LpDEffect::ExileTopToPlayUntilNextTurnFreeIfCastFromGraveyard(3);
                spell(d, vec![], vec![Effect::LaneLpD(exile)]);
                d.flashback = ManaCost::parse("{7}{R}");
            },
        ),
        "Reckless Impulse" => s(
            &["Exile the top two cards of your library. Until the end of your next turn, you may play those cards."],
            |d, _| spell(d, vec![], vec![Effect::ExileTopToPlayAll(2)]),
        ),
        "Theater of Horrors" => s(
            &[
                "At the beginning of your upkeep, exile the top card of your library.",
                "During your turn, if an opponent lost life this turn, you may play lands and cast spells from among cards exiled with this enchantment.",
                "{3}{R}: This enchantment deals 1 damage to target opponent or planeswalker.",
            ],
            |d, _| {
                let exile = Effect::LaneLpD(LpDEffect::ExileTopWithSource);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![exile]);
                // The permission is `Game::lpd_theater_playable`, read from the cards it exiled.
                // 1v1: the opponent or a planeswalker they control (as Ral, Crackling Wit's).
                let opp_or_pw = Filter { creatures: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                activated(d, "{3}{R}", false, vec![opp_or_pw], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Wild-Magic Sorcerer" => s(
            &["The first spell you cast from exile each turn has cascade."],
            |d, _| {
                let first = Effect::LaneLpD(LpDEffect::StopUnlessFirstSpellCastFromExileThisTurn);
                on(d, When::YouCastSpellFromExile, vec![], vec![first, Effect::Cascade]);
            },
        ),
        "Wrenn's Resolve" => s(
            &["Exile the top two cards of your library. Until the end of your next turn, you may play those cards."],
            |d, _| spell(d, vec![], vec![Effect::ExileTopToPlayAll(2)]),
        ),
        "You Find Some Prisoners" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Break Their Chains \u{2014} Destroy target artifact.",
                "\u{2022} Interrogate Them \u{2014} Exile the top three cards of target opponent's library. Choose one of them. Until the end of your next turn, you may play that card, and you may spend mana as though it were mana of any color to cast it.",
            ],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let interrogate = LpDEffect::ExileTopOfTargetOpponentChooseOnePlayableAnyColor(3);
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![opp], vec![Effect::LaneLpD(interrogate)]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

/// Foretell (CR 702.143): "{2}, exile it from your hand face down during your turn; cast it on a
/// later turn for `cost`" (as lanes d1 and d2 write it).
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub const PG_LP_D_SCRIPTED: &[&str] = &[
    "Black Market",
    "Ethersworn Adjudicator",
    "Filigree Angel",
    "Jubilant Skybonder",
    "Latchkey Faerie",
    "Magister Sphinx",
    "Platinum Angel",
    "Render Silent",
    "Sharuum the Hegemon",
    "Sphinx Summoner",
    "Steel Hellkite",
    "Birgi, God of Storytelling // Harnfel, Horn of Bounty",
    "Commune with Lava",
    "Decadent Dragon // Expensive Taste",
    "Delayed Blast Fireball",
    "Fevered Suspicion",
    "Hex Magic",
    "Hurl Through Hell",
    "Ignite the Future",
    "Reckless Impulse",
    "Theater of Horrors",
    "Wild-Magic Sorcerer",
    "Wrenn's Resolve",
    "You Find Some Prisoners",
];
