//! Cards push 4 core, lane group: each player, or each opponent, makes their own choice (bolt-core
//! game/w4c_group.rs). Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_group.rs.

use super::*;
use bolt_core::effect::{W3cCEffect, W3cObjs, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWhat, W3cAWho};
use bolt_core::game::w4c_group::{
    W4cGroupEffect as Op, W4cGroupEven as Even, W4cGroupFaces, W4cGroupFrom as From, W4cGroupOr,
    W4cGroupPick, W4cGroupShare as Share, W4cGroupSlot as Slot, W4cGroupThen as Then, W4cGroupWhen,
    W4cGroupWho as Each,
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const OPP_NONBASIC: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    nonbasic: true,
    controller: Controller::Opponent,
    ..Filter::ANY
};
const YOUR_NONLEGENDARY_CREATURE_CARD: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    graveyard: Some(true),
    nonlegendary: true,
    controller: Controller::You,
    ..Filter::ANY
};

const fn g(e: Op) -> Effect {
    Effect::LaneW4cGroup(e)
}

const fn pick(who: Each, from: From, may: bool, then: Then) -> Effect {
    g(Op::Pick(W4cGroupPick { who, from, may, then }))
}

/// `f` with something of this lane's about it.
const fn slot(f: Filter, w4c_group: Slot) -> Filter {
    Filter { w4c_group, ..f }
}

/// Turns the lane's hooks on: every card here does.
fn lane(d: &mut CardDef) {
    d.lp_pb.w4c_group = true;
}

/// Station (CR 702.184), as the Spacecraft in w3_s4.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Summon: Valefor" => s(
            &[
                "I — Sonic Wings — Each opponent chooses a creature with the greatest mana value among creatures they control. Return those creatures to their owners' hands.",
                "II, III, IV — Tap up to one target creature and put a stun counter on it.",
            ],
            |d, _| {
                lane(d);
                let wings = pick(Each::Opponents, From::GreatestManaValue, false, Then::ToHand);
                chapter(d, 1, Ability::new(vec![], vec![wings]));
                for n in [2, 3, 4] {
                    chapter(d, n, up_to(vec![CREATURE], vec![Effect::TapAndStun(0)]));
                }
            },
        ),
        "Grave Sifter" => s(
            &[
                "When this creature enters, each player chooses a creature type and returns any number of cards of that type from their graveyard to their hand.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![g(Op::TypeToHand)]);
            },
        ),
        "Borderland Explorer" => s(
            &[
                "When this creature enters, each player may discard a card. Each player who discarded a card this way may search their library for a basic land card, reveal it, put it into their hand, then shuffle.",
            ],
            |d, _| {
                lane(d);
                let e = Op::MaySearch { discard: true, what: SearchFor::BasicLand };
                on(d, When::Enters, vec![], vec![g(e)]);
            },
        ),
        "Noble Benefactor" => s(
            &[
                "When this creature dies, each player may search their library for a card and put that card into their hand. Then each player who searched their library this way shuffles.",
            ],
            |d, _| {
                lane(d);
                let e = Op::MaySearch { discard: false, what: SearchFor::Any };
                on(d, When::Dies, vec![], vec![g(e)]);
            },
        ),
        "Conundrum Sphinx" => s(
            &[
                "Whenever this creature attacks, each player chooses a card name. Then each player reveals the top card of their library. If the card a player revealed has the name they chose, that player puts it into their hand. If it doesn't, that player puts it on the bottom of their library.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Attacks, vec![], vec![g(Op::NameTopCard)]);
            },
        ),
        "Zndrsplt's Judgment" => s(
            &[
                "For each player, choose friend or foe. Each friend creates a token that's a copy of a creature they control. Each foe returns a creature they control to its owner's hand.",
            ],
            |d, _| {
                lane(d);
                let e = Op::FriendOrFoe { friend: Then::CopyToken, foe: Then::ToHand };
                spell(d, vec![], vec![g(e)]);
            },
        ),
        "The Horus Heresy" => s(
            &[
                "I — For each opponent, gain control of up to one target nonlegendary creature that player controls for as long as this Saga remains on the battlefield.",
                "II — Draw a card for each creature you control but don't own.",
                "III — Starting with you, each player chooses a creature. Destroy each creature chosen this way.",
            ],
            |d, _| {
                lane(d);
                let nonlegendary = Filter { nonlegendary: true, ..OPP_CREATURE };
                let theirs = per_player(nonlegendary, bolt_core::LpPdSlot::EachUpTo);
                chapter(d, 1, up_to(theirs, vec![g(Op::TakeWhileSourceRemains)]));
                let borrowed = W3cAWhat { not_owned: true, ..W3cAWhat::CREATURE };
                let count = W3cACount::Permanents(W3cAWho::You, borrowed);
                let cards = W3cAEffect::Run(count, W3cADo::Draw(W3cAWho::You)).effect();
                chapter(d, 2, Ability::new(vec![], vec![cards]));
                let doom = pick(Each::EachFromYou, From::AnyCreature, false, Then::Destroy);
                chapter(d, 3, Ability::new(vec![], vec![doom]));
            },
        ),
        // The active player chooses the target ("that player chooses target player ...").
        "Oath of Druids" => s(
            &[
                "At the beginning of each player's upkeep, that player chooses target player who controls more creatures than they do and is their opponent. The first player may reveal cards from the top of their library until they reveal a creature card. If the first player does, that player puts that card onto the battlefield and all other cards revealed this way into their graveyard.",
            ],
            |d, _| {
                lane(d);
                let more = slot(Filter::PLAYER, Slot::MoreCreaturesThanActive);
                on(d, When::Upkeep { your_turn_only: false }, vec![more], vec![g(Op::ActiveMayRevealCreature)]);
            },
        ),
        "Oath of Lieges" => s(
            &[
                "At the beginning of each player's upkeep, that player chooses target player who controls more lands than they do and is their opponent. The first player may search their library for a basic land card, put that card onto the battlefield, then shuffle.",
            ],
            |d, _| {
                lane(d);
                let more = slot(Filter::PLAYER, Slot::MoreLandsThanActive);
                on(d, When::Upkeep { your_turn_only: false }, vec![more], vec![g(Op::ActiveMaySearchBasic)]);
            },
        ),
        "The Beamtown Bullies" => s(
            &[
                "{T}: Target opponent whose turn it is puts target nonlegendary creature card from your graveyard onto the battlefield under their control. It gains haste. Goad it. At the beginning of the next end step, exile it.",
            ],
            |d, _| {
                lane(d);
                let targets = vec![slot(OPPONENT, Slot::WhoseTurnItIs), YOUR_NONLEGENDARY_CREATURE_CARD];
                activated(d, "", true, targets, vec![g(Op::GiveGoaded { player: 0, card: 1 })]);
            },
        ),
        "S.S. Botany Bay" => s(
            &[
                "{T}: Each opponent exiles a card from their graveyard. You may exile a card from your graveyard.",
                "Station",
                "8+ | Flying",
                "Whenever S.S. Botany Bay deals combat damage to a player, return each creature card you own exiled with it to the battlefield.",
            ],
            |d, _| {
                lane(d);
                let effects = vec![
                    pick(Each::Opponents, From::TheirGraveyard, false, Then::ExileWithSource),
                    pick(Each::You, From::TheirGraveyard, true, Then::ExileWithSource),
                ];
                activated(d, "", true, vec![], effects);
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![g(Op::ReturnExiledCreatures)]);
            },
        ),
        "Nihiloor" => s(
            &[
                "When Nihiloor enters, for each opponent, tap up to one untapped creature you control. When you do, gain control of target creature that player controls with power less than or equal to the tapped creature's power for as long as you control Nihiloor.",
                "Whenever you attack with a creature an opponent owns, you gain 2 life and that player loses 2 life.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![g(Op::TapForEachOpponent { trigger: 1 })]);
                let theirs = Filter { lppa_about_controls: true, ..slot(CREATURE, Slot::PowerAtMostTapped) };
                on(d, When::Never, vec![theirs], vec![g(Op::TakeWhileYouControlSource(0))]); // 1: "when you do"
                on(
                    d,
                    When::W4cGroup(W4cGroupWhen::YouAttackWithOpponentsCreature),
                    vec![],
                    vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::LoseLife { who: Who::ThatPlayer, n: 2 }],
                );
            },
        ),
        "Volcanic Offering" => s(
            &[
                "Destroy target nonbasic land you don't control and target nonbasic land of an opponent's choice you don't control.",
                "Volcanic Offering deals 7 damage to target creature you don't control and 7 damage to target creature of an opponent's choice you don't control.",
            ],
            |d, _| {
                lane(d);
                let targets = vec![
                    OPP_NONBASIC,
                    slot(OPP_NONBASIC, Slot::OpponentsChoice),
                    OPP_CREATURE,
                    slot(OPP_CREATURE, Slot::OpponentsChoice),
                ];
                let effects = vec![
                    g(Op::DestroyFirst(2)),
                    damage(7, Recipient::Target(2)),
                    damage(7, Recipient::Target(3)),
                ];
                spell(d, targets, effects);
            },
        ),
        // Precon cards.
        "Compulsive Research" => s(
            &["Target player draws three cards. Then that player discards two cards unless they discard a land card."],
            |d, _| {
                lane(d);
                let draw = Effect::Draw { who: Who::TargetPlayer(0), n: 3 };
                spell(d, vec![Filter::PLAYER], vec![draw, g(Op::DiscardTwoUnlessLand(0))]);
            },
        ),
        "Cait, Cage Brawler" => s(
            &[
                "During your turn, Cait has indestructible.",
                "Whenever Cait attacks, you and defending player each draw a card, then discard a card. Put two +1/+1 counters on Cait if you discarded the card with the greatest mana value among those cards or tied for greatest.",
            ],
            |d, _| {
                lane(d);
                static_on(d, Scope::This, true, Keywords::INDESTRUCTIBLE);
                let effects = vec![
                    Effect::Draw { who: Who::You, n: 1 },
                    Effect::Draw { who: Who::DefendingPlayer, n: 1 },
                    g(Op::DiscardForCounters),
                ];
                on(d, When::Attacks, vec![], effects);
            },
        ),
        "Day of the Moon" => s(
            &["I, II, III — Choose a creature card name, then goad all creatures with a name chosen for this enchantment."],
            |d, _| {
                lane(d);
                for n in [1, 2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![g(Op::NameAndGoad)]));
                }
            },
        ),
        "Gallifrey Stands" => s(
            &[
                "When Gallifrey Stands enters, return all Doctor cards from your graveyard to your hand.",
                "At the beginning of your upkeep, you may put a Doctor creature card from your hand onto the battlefield. Then if you control thirteen or more Doctors, you win the game.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![g(Op::ReturnType("Doctor"))]);
                let win = g(Op::WinWith { subtype: "Doctor", n: 13 });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![g(Op::PutFromHand("Doctor")), win]);
            },
        ),
        "The Master, Gallifrey's End" => s(
            &[
                "Make Them Pay — Whenever a nontoken artifact creature you control dies, you may exile it. If you do, choose an opponent with the most life among your opponents. That player faces a villainous choice — They lose 4 life, or you create a token that's a copy of that card.",
            ],
            |d, _| {
                lane(d);
                let which = W3cWhich { nontoken: true, artifact: true, yours: Some(true), ..W3cWhich::CREATURE };
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Extra, stop: true });
                let (who, or) = (W4cGroupFaces::MostLife, W4cGroupOr::YouCopyThatCard);
                let face = g(Op::Villain { who, life: 4, or });
                may(d, When::W3cC(W3cWhen::Dies(which)), vec![], vec![exile, face]);
            },
        ),
        "This Is How It Ends" => s(
            &[
                "Target creature's owner shuffles it into their library, then faces a villainous choice — They lose 5 life, or they shuffle another creature they own into their library.",
            ],
            |d, _| {
                lane(d);
                let (who, or) = (W4cGroupFaces::OwnerOf(0), W4cGroupOr::TheyShuffleACreature);
                spell(d, vec![CREATURE], vec![g(Op::ShuffleIn(0)), g(Op::Villain { who, life: 5, or })]);
            },
        ),
        "Disorienting Choice" => s(
            &[
                "For each opponent, choose up to one target artifact or enchantment that player controls. For each permanent chosen this way, its controller may exile it. Then if one or more of the chosen permanents are still on the battlefield, you search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                lane(d);
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    artifacts: true,
                    enchantments: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let slots = per_player(theirs, bolt_core::LpPdSlot::EachUpTo);
                d.spell = Some(up_to(slots, vec![g(Op::MayExileThenLands)]));
            },
        ),
        "Neyam Shai Murad" => s(
            &[
                "Rogue Trader — Whenever Neyam Shai Murad deals combat damage to a player, you may have that player return target permanent card from their graveyard to their hand. If you do, that player chooses a permanent card in your graveyard, then you put it onto the battlefield under your control.",
            ],
            |d, _| {
                lane(d);
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    graveyard: Some(false),
                    permanent_cards: true,
                    controller: Controller::Opponent,
                    lppa_about_controls: true,
                    ..Filter::ANY
                };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![g(Op::ReturnThenTheyChoose)]);
            },
        ),
        "Magus of the Balance" => s(
            &[
                "{4}{W}, {T}, Sacrifice this creature: Each player chooses a number of lands they control equal to the number of lands controlled by the player who controls the fewest, then sacrifices the rest. Players discard cards and sacrifice creatures the same way.",
            ],
            |d, _| {
                lane(d);
                let parts = [Even::Lands, Even::Hand, Even::Creatures];
                let n = activated(d, "{4}{W}", true, vec![], parts.map(|e| g(Op::EvenOut(e))).to_vec());
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Benevolent Offering" => s(
            &[
                "Choose an opponent. You and that player each create three 1/1 white Spirit creature tokens with flying.",
                "Choose an opponent. You gain 2 life for each creature you control and that player gains 2 life for each creature they control.",
            ],
            |d, t| {
                lane(d);
                let spirits = g(Op::WithAnOpponent(Share::Tokens { def: t.spirit, n: 3 }));
                spell(d, vec![], vec![spirits, g(Op::WithAnOpponent(Share::LifePerCreature(2)))]);
            },
        ),
        "Imposing Grandeur" => s(
            &[
                "Each player may discard their hand and draw cards equal to the greatest mana value of a commander they own on the battlefield or in the command zone.",
            ],
            |d, _| {
                lane(d);
                spell(d, vec![], vec![g(Op::MayNewHandByCommander)]);
            },
        ),
        "Garna, the Bloodflame" => s(
            &[
                "When Garna enters, return to your hand all creature cards in your graveyard that were put there from anywhere this turn.",
                "Other creatures you control have haste.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![g(Op::ReturnCreaturesPutThisTurn)]);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::HASTE);
            },
        ),
        "Ominous Cemetery" => s(
            &["{T}: Add {C}.", "{5}, {T}, Exile this land: Target creature's owner shuffles it into their library."],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{5}", true, vec![CREATURE], vec![g(Op::ShuffleIn(0))]);
                d.activated[n].exile_self = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_GROUP_SCRIPTED: &[&str] = &[
    "Summon: Valefor",
    "Grave Sifter",
    "Borderland Explorer",
    "Noble Benefactor",
    "Conundrum Sphinx",
    "Zndrsplt's Judgment",
    "The Horus Heresy",
    "Oath of Druids",
    "Oath of Lieges",
    "The Beamtown Bullies",
    "S.S. Botany Bay",
    "Nihiloor",
    "Volcanic Offering",
    "Compulsive Research",
    "Cait, Cage Brawler",
    "Day of the Moon",
    "Gallifrey Stands",
    "The Master, Gallifrey's End",
    "This Is How It Ends",
    "Disorienting Choice",
    "Neyam Shai Murad",
    "Magus of the Balance",
    "Benevolent Offering",
    "Imposing Grandeur",
    "Garna, the Bloodflame",
    "Ominous Cemetery",
];
