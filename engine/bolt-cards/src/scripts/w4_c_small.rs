//! Cards push 4, core lane small: cards unlocked by bolt-core game/w4c_small.rs. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_small.rs.

use super::*;
use bolt_core::{W4cSmallEffect as Op, W4cSmallThan, W4cSmallWhen as Ev};

const fn small(e: Op) -> Effect {
    Effect::LaneW4cSmall(e)
}

/// One of the lane's triggers.
fn upon(d: &mut CardDef, when: Ev, effects: Vec<Effect>) {
    lane(d);
    on(d, When::LaneW4cSmall(when), vec![], effects);
}

/// The lane's hooks are needed.
fn lane(d: &mut CardDef) {
    d.lp_pb.w4c_small.on = true;
}

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- life and toughness ----
        "Tree of Redemption" => s(&["{T}: Exchange your life total with this creature's toughness."], |d, _| {
            activated(d, "", true, vec![], vec![small(Op::ExchangeYourLifeWithToughness)]);
        }),
        // ---- explore ----
        "Jenny, Generated Anomaly" => s(&["Whenever Jenny deals combat damage to a player, it explores."], |d, _| {
            lane(d); // the revealed card stays known (`Game::determinize`)
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![small(Op::SourceExplores)]);
        }),
        "Hakbal of the Surging Soul" => s(
            &[
                "At the beginning of combat on your turn, each Merfolk creature you control explores.",
                "Whenever Hakbal attacks, you may put a land card from your hand onto the battlefield. If you don't, draw a card.",
            ],
            |d, _| {
                lane(d);
                on(d, When::BeginCombatYourTurn, vec![], vec![small(Op::EachExplores("Merfolk"))]);
                on(d, When::Attacks, vec![], vec![small(Op::MayPutLandElseDraw)]);
            },
        ),
        // ---- amass ----
        "Commence the Endgame" => s(
            &[
                "This spell can't be countered.",
                "Draw two cards, then amass Zombies X, where X is the number of cards in your hand.",
            ],
            |d, t| {
                d.uncounterable = true;
                let def = t.grown("zombie_army");
                spell(d, vec![], vec![draw(2), small(Op::AmassHandSize { subtype: "Zombie", def })]);
            },
        ),
        "Eternal Skylord" => s(
            &["When this creature enters, amass Zombies 2.", "Zombie tokens you control have flying."],
            |d, t| {
                let amass = Effect::Amass { subtype: "Zombie", n: 2, def: t.grown("zombie_army") };
                on(d, When::Enters, vec![], vec![amass]);
                static_on(d, Scope::W4cSmallYourSubtypeTokens("Zombie"), false, Keywords::FLYING);
            },
        ),
        "The Mouth of Sauron" => s(
            &["When The Mouth of Sauron enters, target player mills three cards. Then amass Orcs X, where X is the number of instant and sorcery cards in that player's graveyard."],
            |d, t| {
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 3 };
                let amass = Op::AmassGraveyardSpells { slot: 0, subtype: "Orc", def: t.orc_army };
                on(d, When::Enters, vec![Filter::PLAYER], vec![mill, small(amass)]);
            },
        ),
        "Sauron, Lord of the Rings" => s(
            &[
                "When you cast this spell, amass Orcs 5, mill five cards, then return a creature card from your graveyard to the battlefield.",
                "Whenever a commander an opponent controls dies, the Ring tempts you.",
            ],
            |d, t| {
                let amass = Effect::Amass { subtype: "Orc", n: 5, def: t.orc_army };
                let mill = Effect::Mill { who: Who::You, n: 5 };
                let back = Effect::LaneW3cF(bolt_core::W3cFEffect::ReturnACreatureCard);
                on(d, When::CastThisSpell, vec![], vec![amass, mill, back]);
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                upon(d, Ev::OpponentsCommanderDies, vec![tempts]);
            },
        ),
        // ---- Sagas and their lore counters ----
        "Narci, Fable Singer" => s(
            &[
                "Whenever you sacrifice an enchantment, draw a card.",
                "Whenever the final chapter ability of a Saga you control resolves, each opponent loses X life and you gain X life, where X is that Saga's mana value.",
            ],
            |d, _| {
                upon(d, Ev::YouSacrificeEnchantment, vec![draw(1)]);
                upon(d, Ev::YourFinalChapterResolves, vec![small(Op::DrainAmount)]);
            },
        ),
        "Garnet, Princess of Alexandria" => s(
            &["Whenever Garnet attacks, you may remove a lore counter from each of any number of Sagas you control. Put a +1/+1 counter on Garnet for each lore counter removed this way."],
            |d, _| on(d, When::Attacks, vec![], vec![small(Op::MayRemoveLoreForCounters)]),
        ),
        // ---- choose X modes ----
        // One spell ability, not `modes`: the modes are chosen as it's cast (game/w4c_small.rs).
        "Doomsday Confluence" => s(
            &[
                "Choose X. You may choose the same mode more than once.",
                "\u{2022} Each player sacrifices a nonartifact creature of their choice.",
                "\u{2022} Create a 3/3 black Dalek artifact creature token with menace.",
                "\u{2022} Each opponent discards a card.",
            ],
            |d, t| {
                lane(d);
                let dalek = t.grown("dalek_3_3_black_artifact_menace");
                spell(d, vec![], vec![small(Op::DoomsdayModes { dalek })]);
            },
        ),
        // ---- read ahead ----
        "The Elder Dragon War" => s(
            &[
                "Read ahead",
                "I \u{2014} This Saga deals 2 damage to each creature and each opponent.",
                "II \u{2014} Discard any number of cards, then draw that many cards.",
                "III \u{2014} Create a 4/4 red Dragon creature token with flying.",
            ],
            |d, t| {
                lane(d);
                d.lp_pb.w4c_small.read_ahead = true;
                let burn = vec![
                    damage(2, Recipient::EachCreature { without_flying: false }),
                    damage(2, Recipient::EachOpponent),
                ];
                chapter(d, 1, Ability::new(vec![], burn));
                chapter(d, 2, Ability::new(vec![], vec![Effect::DiscardUpToThenDrawThatMany(u8::MAX)]));
                let dragon = Effect::CreateToken { who: Who::You, def: t.dragon, n: 1 };
                chapter(d, 3, Ability::new(vec![], vec![dragon]));
            },
        ),
        "Love Song of Night and Day" => s(
            &[
                "Read ahead",
                "I \u{2014} You and target opponent each draw two cards.",
                "II \u{2014} Create a 1/1 white Bird creature token with flying.",
                "III \u{2014} Put a +1/+1 counter on each of up to two target creatures.",
            ],
            |d, t| {
                lane(d);
                d.lp_pb.w4c_small.read_ahead = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                chapter(d, 1, Ability::new(vec![opp], vec![draw(2), Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]));
                let bird = Effect::CreateToken { who: Who::You, def: t.bird, n: 1 };
                chapter(d, 2, Ability::new(vec![], vec![bird]));
                let two = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                chapter(d, 3, up_to(vec![CREATURE; 2], two));
            },
        ),
        "Barbara Wright" => s(
            &["History Teacher \u{2014} Sagas you control have read ahead.", "Doctor's companion"],
            |d, _| {
                lane(d);
                d.lp_pb.w4c_small.your_sagas_read_ahead = true;
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
            },
        ),
        // ---- guesses ----
        "The Seventh Doctor" => s(
            &["Whenever The Seventh Doctor attacks, choose a card in your hand. Defending player guesses whether that card's mana value is greater than the number of artifacts you control. If they guessed wrong, you may cast it without paying its mana cost. If you don't cast a spell this way, investigate."],
            |d, t| {
                lane(d);
                let guess = Op::GuessCardValue { than: W4cSmallThan::ArtifactsYouControl, clue: Some(t.clue) };
                on(d, When::Attacks, vec![], vec![small(guess)]);
            },
        ),
        "The Toymaker's Trap" => s(
            &["At the beginning of your upkeep, secretly choose a number between 1 and 5 that hasn't been chosen. If you do, an opponent guesses which number you chose, then you reveal the number you chose. If they guessed wrong, they lose life equal to the number they guessed and you draw a card. If they guessed right, sacrifice this enchantment."],
            |d, _| {
                lane(d);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![small(Op::SecretNumberGuess)]);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts, for the tests.
pub const W4_C_SMALL_SCRIPTED: &[&str] = &[
    "Tree of Redemption",
    "Jenny, Generated Anomaly",
    "Hakbal of the Surging Soul",
    "Commence the Endgame",
    "Eternal Skylord",
    "The Mouth of Sauron",
    "Sauron, Lord of the Rings",
    "Narci, Fable Singer",
    "Garnet, Princess of Alexandria",
    "Doomsday Confluence",
    "The Elder Dragon War",
    "Love Song of Night and Day",
    "Barbara Wright",
    "The Seventh Doctor",
    "The Toymaker's Trap",
];
