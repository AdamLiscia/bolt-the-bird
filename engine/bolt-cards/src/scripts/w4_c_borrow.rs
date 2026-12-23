//! Cards push 4, lane borrow: "has all activated abilities of ..." (bolt-core game/w4c_borrow.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_borrow.rs.

use super::*;
use bolt_core::{
    W4cAnyColor, W4cAnyColorFor, W4cBorrow, W4cBorrowCard as Card, W4cBorrowEffect, W4cBorrowFrom as From,
    W4cBorrowOf, W4cBorrowWho, W4cP2To, W4cP2Until, W4cP2Who,
};

fn borrow(d: &mut CardDef, b: W4cBorrow) {
    d.mana_ext.w4c_borrow.borrows.push(b);
}

/// An effect of the lane.
fn fx(d: &mut CardDef, e: W4cBorrowEffect) -> Effect {
    d.mana_ext.w4c_borrow.effects = true;
    Effect::LaneW4cBorrow(e)
}

/// "Exile [the targets]", with this.
const EXILE: W4cBorrowEffect = W4cBorrowEffect::ExileSlots { counter: None };

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Manascape Refractor" => s(
            &[
                "This artifact enters tapped.",
                "This artifact has all activated abilities of all lands on the battlefield.",
                "You may spend mana as though it were mana of any color to pay the activation costs of this artifact's abilities.",
            ],
            |d, _| {
                d.enters_tapped = true;
                borrow(d, W4cBorrow::this(From::Lands));
                d.mana_ext.w4c_borrow.any_color_for = W4cAnyColorFor::This;
            },
        ),
        "Dark Impostor" => s(
            &[
                "{4}{B}{B}: Exile target creature and put a +1/+1 counter on this creature.",
                "This creature has all activated abilities of all creature cards exiled with it.",
            ],
            |d, _| {
                let exile = fx(d, EXILE);
                activated(d, "{4}{B}{B}", false, vec![CREATURE], vec![exile, Effect::CountersSelf { n: 1 }]);
                borrow(d, W4cBorrow::this(From::ExiledWith(Card::Creature)));
            },
        ),
        "Grell Philosopher" => s(
            &["Aberrant Tinkering — When this creature enters and at the beginning of your upkeep, each Horror you control gains all activated abilities of target artifact an opponent controls until end of turn. You may spend blue mana as though it were mana of any color to activate those abilities."],
            |d, _| {
                let gain = fx(d, W4cBorrowEffect::Gain {
                    to: W4cP2To::Each(W4cP2Who::yours("Horror")),
                    of: W4cBorrowOf::Slot(0),
                    any_color: W4cAnyColor::Blue,
                    until: W4cP2Until::EndOfTurn,
                });
                let theirs = ARTIFACT.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![theirs], vec![gain]);
                on(d, When::Upkeep { your_turn_only: true }, vec![theirs], vec![gain]);
            },
        ),
        "Steward of the Harvest" => s(
            &[
                "When this creature enters, exile up to three target land cards from your graveyard.",
                "Creatures you control have all activated abilities of all land cards exiled with this creature.",
            ],
            |d, _| {
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let exile = fx(d, EXILE);
                on(d, When::Enters, vec![land; 3], vec![exile]);
                d.triggers.last_mut().expect("the trigger").ability.min_targets = Some(0);
                borrow(d, W4cBorrow {
                    who: W4cBorrowWho::Each(W4cP2Who::YOUR_CREATURES),
                    ..W4cBorrow::this(From::ExiledWith(Card::Land))
                });
            },
        ),
        "Rex, Cyber-Hound" => s(
            &[
                "Whenever Rex deals combat damage to a player, they mill two cards and you get {E}{E} .",
                "Pay {E}{E}: Choose target creature card in a graveyard. Exile it with a brain counter on it. Activate only as a sorcery.",
                "Rex has all activated abilities of all cards in exile with brain counters on them.",
            ],
            |d, _| {
                let mill = Effect::Mill { who: Who::OpponentThatPlayer, n: 2 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![mill, Effect::Energy(2)]);
                let exile = fx(d, W4cBorrowEffect::ExileSlots { counter: Some("brain") });
                let n = activated(d, "", false, vec![graveyard_cards(true, Controller::Any)], vec![exile]);
                d.activated[n].lppa_energy = 2;
                d.activated[n].sorcery = true;
                borrow(d, W4cBorrow::this(From::ExiledWithCounter { counter: "brain", you_own: false }));
            },
        ),
        "Mairsil, the Pretender" => s(
            &[
                "When Mairsil enters, you may exile an artifact or creature card from your hand or graveyard and put a cage counter on it.",
                "Mairsil has all activated abilities of all cards you own in exile with cage counters on them. You may activate each of those abilities only once each turn.",
            ],
            |d, _| {
                let cage = fx(d, W4cBorrowEffect::MayExileFromHandOrGraveyard { counter: "cage" });
                on(d, When::Enters, vec![], vec![cage]);
                borrow(d, W4cBorrow {
                    once_each_turn: true,
                    ..W4cBorrow::this(From::ExiledWithCounter { counter: "cage", you_own: true })
                });
            },
        ),
        "Idris, Soul of the TARDIS" => s(
            &[
                "Vanishing 3",
                "Imprint — When Idris enters, exile another artifact you control until Idris leaves the battlefield.",
                "Idris has all activated and triggered abilities of the exiled card and gets +X/+X, where X is the exiled card's mana value.",
            ],
            |d, _| {
                d.vanishing = 3;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
                let imprint = fx(d, W4cBorrowEffect::ExileYourArtifactUntilLeaves);
                on(d, When::Enters, vec![], vec![imprint]);
                borrow(d, W4cBorrow { triggers: true, ..W4cBorrow::this(From::Linked) });
                d.mana_ext.w4c_borrow.plus_linked_mana_value = true;
            },
        ),
        "Trazyn the Infinite" => s(
            &["Prismatic Gallery — As long as Trazyn is on the battlefield, it has all activated abilities of all artifact cards in your graveyard."],
            |d, _| borrow(d, W4cBorrow::this(From::YourGraveyard(Card::Artifact))),
        ),
        "Agatha's Soul Cauldron" => s(
            &[
                "You may spend mana as though it were mana of any color to activate abilities of creatures you control.",
                "Creatures you control with +1/+1 counters on them have all activated abilities of all creature cards exiled with Agatha's Soul Cauldron.",
                "{T}: Exile target card from a graveyard. When a creature card is exiled this way, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                d.mana_ext.w4c_borrow.any_color_for = W4cAnyColorFor::YourCreatures;
                borrow(d, W4cBorrow {
                    who: W4cBorrowWho::EachWithPlusCounter(W4cP2Who::YOUR_CREATURES),
                    ..W4cBorrow::this(From::ExiledWith(Card::Creature))
                });
                let trigger = d.triggers.len();
                on(d, When::Never, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let exile = fx(d, W4cBorrowEffect::ExileThenIfCreature { trigger });
                activated(d, "", true, vec![graveyard_cards(false, Controller::Any)], vec![exile]);
            },
        ),
        "Drana and Linvala" => s(
            &[
                "Activated abilities of creatures your opponents control can't be activated.",
                "Drana and Linvala has all activated abilities of all creatures your opponents control. You may spend mana as though it were mana of any color to activate those abilities.",
            ],
            |d, _| {
                d.lp_b.opponents_creature_abilities_stopped = true;
                borrow(d, W4cBorrow {
                    any_color: W4cAnyColor::Any,
                    ..W4cBorrow::this(From::OpponentsCreatures)
                });
            },
        ),
        "Koh, the Face Stealer" => s(
            &[
                "When Koh enters, exile up to one other target creature.",
                "Whenever another nontoken creature dies, you may exile it.",
                "Pay 1 life: Choose a creature card exiled with Koh.",
                "Koh has all activated and triggered abilities of the last chosen card.",
            ],
            |d, _| {
                let exile = fx(d, EXILE);
                on(d, When::Enters, vec![Filter { other: true, ..CREATURE }], vec![exile]);
                d.triggers.last_mut().expect("the trigger").ability.min_targets = Some(0);
                let it = fx(d, W4cBorrowEffect::MayExileExtra);
                on(d, When::AnotherNontokenCreatureDies, vec![], vec![it]);
                let choose = fx(d, W4cBorrowEffect::ChooseExiledCreature);
                let n = activated(d, "", false, vec![], vec![choose]);
                d.activated[n].life = 1;
                borrow(d, W4cBorrow { triggers: true, ..W4cBorrow::this(From::Linked) });
            },
        ),
        "Marvin, Murderous Mimic" => s(
            &["Marvin has all activated abilities of creatures you control that don't have the same name as this creature."],
            |d, _| borrow(d, W4cBorrow::this(From::YourCreaturesOtherName)),
        ),
        "Nicol Bolas, Dragon-God" => s(
            &[
                "Nicol Bolas has all loyalty abilities of all other planeswalkers on the battlefield.",
                "+1: You draw a card. Each opponent exiles a card from their hand or a permanent they control.",
                "−3: Destroy target creature or planeswalker.",
                "−8: Each opponent who doesn't control a legendary creature or planeswalker loses the game.",
            ],
            |d, _| {
                borrow(d, W4cBorrow::this(From::OtherPlaneswalkersLoyalty));
                let exile = fx(d, W4cBorrowEffect::EachOpponentExilesHandOrPermanent);
                loyalty(d, 1, Ability::new(vec![], vec![draw(1), exile]));
                loyalty(d, -3, Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]));
                let lose = fx(d, W4cBorrowEffect::OpponentsWithoutLegendaryLose);
                loyalty(d, -8, Ability::new(vec![], vec![lose]));
            },
        ),
        "Thranduil, the Elvenking" => s(
            &[
                "Thranduil has all activated abilities of all Elf cards in your graveyard.",
                "Whenever another legendary Elf you control enters, draw two cards, then discard a card.",
            ],
            |d, _| {
                borrow(d, W4cBorrow::this(From::YourGraveyard(Card::Subtype("Elf"))));
                let when = When::W4cBorrowAnotherLegendaryYouControlEnters("Elf");
                on(d, when, vec![], vec![draw(2), discard(1)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_BORROW_SCRIPTED: &[&str] = &[
    "Manascape Refractor",
    "Dark Impostor",
    "Grell Philosopher",
    "Steward of the Harvest",
    "Rex, Cyber-Hound",
    "Mairsil, the Pretender",
    "Idris, Soul of the TARDIS",
    "Trazyn the Infinite",
    "Agatha's Soul Cauldron",
    "Drana and Linvala",
    "Koh, the Face Stealer",
    "Marvin, Murderous Mimic",
    "Nicol Bolas, Dragon-God",
    "Thranduil, the Elvenking",
];
