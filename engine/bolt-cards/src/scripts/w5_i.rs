//! Cards push 5, lane I: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_i.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{LpClEffect, LpPbEffect, W3cHEffect, W3cHFrom, W3cHKinds, W3cHWhen};

fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

/// "If `c`, `then`; otherwise `otherwise`", checked as it resolves (core lane B).
fn branch(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

/// "Target nonland permanent an opponent controls with mana value 2 or less".
const OPP_NONLAND_MV2: Filter = Filter {
    max_mana_value: Some(2),
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Urza's Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Creatures you don't control get -2/-0 until end of turn.",
                "\u{2022} Create a tapped Powerstone token.",
                "\u{2022} Create a tapped 0/0 colorless Construct artifact creature token with \"This token gets +1/+1 for each artifact you control.\"",
                "\u{2022} Scry 1, then draw a card.",
            ],
            |d, t| {
                // The two modes chosen, as one mode for each pair in printed order (CR 700.2), as
                // Austere Command's.
                let parts: [Vec<Effect>; 4] = [
                    vec![Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: 0 }],
                    vec![Effect::CreateTokensTapped { def: t.powerstone, n: 1 }],
                    vec![Effect::CreateTokensTapped { def: t.saga_construct, n: 1 }],
                    vec![Effect::Scry { n: 1 }, draw(1)],
                ];
                let mut pairs = Vec::new();
                for i in 0..4 {
                    for j in i + 1..4 {
                        let mut e = parts[i].clone();
                        e.extend(parts[j].iter().copied());
                        pairs.push(Ability::new(vec![], e));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Portable Hole" => s(
            &["When this artifact enters, exile target nonland permanent an opponent controls with mana value 2 or less until this artifact leaves the battlefield."],
            |d, _| on(d, When::Enters, vec![OPP_NONLAND_MV2], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        "Kabira Takedown // Kabira Plateau" => s(
            &[
                "Kabira Takedown deals damage equal to the number of creatures you control to target creature or planeswalker.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {W}.",
            ],
            |d, _| {
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::DamagePerCreatures(0)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Kabira Plateau");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        "Jagged Barrens" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {B} or {R}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
            },
        ),
        "Multiversal Recruitment" => s(
            &[
                "Create a token that's a copy of target creature you control, except it isn't legendary.",
                "Flashback {5}{U}{U}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: true }]);
                d.flashback = ManaCost::parse("{5}{U}{U}");
            },
        ),
        "Archfiend of Sorrows" => s(
            &[
                "When this creature enters, creatures your opponents control get -2/-2 until end of turn.",
                "Unearth {3}{B}{B}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: -2 }]);
                let n = activated(d, "{3}{B}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Kraum, Violent Cacophony" => s(
            &["Whenever you cast your second spell each turn, put a +1/+1 counter on Kraum and draw a card."],
            |d, _| on(d, When::YouCastSecondSpell, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]),
        ),
        "Mobilize" => s(&["Untap all creatures you control."], |d, _| {
            spell(d, vec![], vec![Effect::UntapCreaturesYouControl]);
        }),
        "Blood Vassal" => s(&["Sacrifice this creature: Add {B}{B}."], |d, _| {
            // A mana ability activated at priority, like Wild Cantor's.
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Black, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Molten Vortex" => s(
            &["{R}, Discard a land card: This enchantment deals 2 damage to any target."],
            |d, _| {
                let n = activated(d, "{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].discard_land_card = true;
            },
        ),
        "Stocking the Pantry" => s(
            &[
                "Whenever you put one or more +1/+1 counters on a creature you control, put a supply counter on this enchantment.",
                "{2}, Remove a supply counter from this enchantment: Draw a card.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let supply = Effect::LaneW3cH(W3cHEffect::Put { on: W3cHFrom::Source, kind: W3cHKinds::OWN, n: 1 });
                on(d, When::W3cH(W3cHWhen::YouPutPlusCountersOnYourCreature), vec![], vec![supply]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Slaughter Specialist" => s(
            &[
                "When this creature enters, each opponent creates a 1/1 white Human creature token.",
                "Whenever a creature an opponent controls dies, put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::EachOpponent, def: t.human, n: 1 }]);
                on(d, When::OpponentCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Liliana's Elite" => s(&["This creature gets +1/+1 for each creature card in your graveyard."], |d, _| {
            d.pt_per_graveyard_creature = true;
        }),
        "Galvanic Blast" => s(
            &[
                "Galvanic Blast deals 2 damage to any target.",
                "Metalcraft \u{2014} Galvanic Blast deals 4 damage instead if you control three or more artifacts.",
            ],
            |d, _| {
                let metalcraft = W3cBCond::Holds(Condition::ControlArtifactsAtLeast(3));
                let hit = branch(metalcraft, vec![damage(4, Recipient::Target(0))], vec![damage(2, Recipient::Target(0))]);
                spell(d, vec![Filter::ANY], vec![hit]);
            },
        ),
        "Genemorph Imago" => s(
            &["Landfall \u{2014} Whenever a land you control enters, target creature has base power and toughness 3/3 until end of turn. If you control six or more lands, that creature has base power and toughness 6/6 until end of turn instead."],
            |d, _| {
                let six = W3cBCond::Holds(Condition::ControlLandsAtLeast(6));
                let base = |n| Effect::BasePtEot { slot: 0, power: n, toughness: n };
                on(d, When::LandYouControlEnters, vec![CREATURE], vec![branch(six, vec![base(6)], vec![base(3)])]);
            },
        ),
        "Oxidize" => s(&["Destroy target artifact. It can't be regenerated."], |d, _| {
            spell(d, vec![ARTIFACT], vec![Effect::DestroyNoRegen(0)]);
        }),
        "Act of Treason" => s(
            &["Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // The draw first, as Glen Elendra Guardian's "Its controller draws a card": its controller
        // is read while the permanent is still there.
        "Introduction to Annihilation" => s(&["Exile target nonland permanent. Its controller draws a card."], |d, _| {
            let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
            spell(d, vec![nonland], vec![Effect::Draw { who: Who::ControllerOf(0), n: 1 }, Effect::Exile(0)]);
        }),
        "Raiders' Wake" => s(
            &[
                "Whenever an opponent discards a card, that player loses 2 life.",
                "Raid \u{2014} At the beginning of your end step, if you attacked this turn, target opponent discards a card.",
            ],
            |d, _| {
                // As Liliana's Caress.
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::OpponentDiscards, vec![that], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
                d.mp_pb.that_player = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let discard = vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }];
                conditional(d, When::EndStep { your_turn_only: true }, Condition::Attacked, vec![opp], discard);
            },
        ),
        "Time Reversal" => s(
            &["Each player shuffles their hand and graveyard into their library, then draws seven cards. Exile Time Reversal."],
            |d, _| {
                // As Timetwister, then exiled as it resolves.
                spell(d, vec![], vec![Effect::LaneLpPb(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven), Effect::ExileSourceSpell]);
            },
        ),
        "Gretchen Titchwillow" => s(
            &["{2}{G}{U}: Draw a card. You may put a land card from your hand onto the battlefield."],
            |d, _| {
                activated(d, "{2}{G}{U}", false, vec![], vec![draw(1), Effect::MayPutLandFromHand]);
            },
        ),
        "Goblin Chainwhirler" => s(
            &["When this creature enters, it deals 1 damage to each opponent and each creature and planeswalker they control."],
            |d, _| {
                let theirs = What { creature: true, planeswalker: true, ..What::ANY };
                let to = To::EachPlayerAndTheir(W::Opponents, theirs);
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(N::Fixed(1), Do::Damage(to)).effect()]);
            },
        ),
        "Mistblade Shinobi" => s(
            &[
                "Ninjutsu {U}",
                "Whenever this creature deals combat damage to a player, you may return target creature that player controls to its owner's hand.",
            ],
            |d, _| {
                // Ninjutsu as Ink-Eyes'.
                let n = activated(d, "{U}", false, vec![], vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Bounce(0)]);
            },
        ),
        "Flay Essence" => s(
            &["Exile target creature or planeswalker. You gain life equal to the number of counters on it."],
            |d, _| {
                // Every kind of counter, loyalty included, counted before it's exiled.
                let count = W3cAEffect::Keep(N::Slot(0, Stat::AnyCounters)).effect();
                let gain = W3cAEffect::Run(N::Kept, Do::GainLife(W::You)).effect();
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![count, Effect::Exile(0), gain]);
            },
        ),
        "Practiced Scrollsmith" => s(
            &["When this creature enters, exile target noncreature, nonland card from your graveyard. Until the end of your next turn, you may cast that card."],
            |d, _| {
                // A noncreature, nonland card: "play" it is casting it.
                let card = Filter { noncreature_nonland: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::ExileGraveyardCardPlayableUntilYourNextTurn(0)]);
            },
        ),
        "Andúril, Narsil Reforged // Andúril, Narsil Reforged" => s(
            &[
                "Ascend",
                "Whenever equipped creature attacks, put a +1/+1 counter on each creature you control. If you have the city's blessing, put two +1/+1 counters on each creature you control instead.",
                "Equip {3}",
            ],
            |d, _| {
                d.ascend = true;
                let each = |n| W3cAEffect::Run(N::Fixed(n), Do::Counters(On::Each(W::You, What::CREATURE))).effect();
                let blessed = W3cBCond::Holds(Condition::YouHaveCitysBlessing);
                on(d, When::EquippedAttacks, vec![], vec![branch(blessed, vec![each(2)], vec![each(1)])]);
                equip(d, "{3}");
            },
        ),
        "Glistening Oil" => s(
            &[
                "Enchant creature",
                "Enchanted creature has infect.",
                "At the beginning of your upkeep, put a -1/-1 counter on enchanted creature.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.lp_q.enchanted_has_infect = true;
                let wither = W3cAEffect::Run(N::Fixed(1), Do::MinusCounters(On::Host)).effect();
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![wither]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Shred Memory" => s(
            &["Exile up to four target cards from a single graveyard.", "Transmute {1}{B}{B}"],
            |d, _| {
                let f = graveyard_cards(false, Controller::Any);
                let mut a = up_to(vec![f; 4], (0..4u8).map(Effect::Exile).collect());
                a.same_graveyard = true;
                d.spell = Some(a);
                // Transmute as Tolaria West's: a card with mana value 2.
                let n = activated(d, "{1}{B}{B}", false, vec![], vec![search(SearchFor::ManaValue(2), SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W5_I_SCRIPTED: &[&str] = &[
    "Urza's Command",
    "Portable Hole",
    "Kabira Takedown // Kabira Plateau",
    "Jagged Barrens",
    "Multiversal Recruitment",
    "Archfiend of Sorrows",
    "Kraum, Violent Cacophony",
    "Mobilize",
    "Blood Vassal",
    "Molten Vortex",
    "Stocking the Pantry",
    "Slaughter Specialist",
    "Liliana's Elite",
    "Galvanic Blast",
    "Genemorph Imago",
    "Oxidize",
    "Act of Treason",
    "Introduction to Annihilation",
    "Raiders' Wake",
    "Time Reversal",
    "Gretchen Titchwillow",
    "Goblin Chainwhirler",
    "Mistblade Shinobi",
    "Flay Essence",
    "Practiced Scrollsmith",
    "Andúril, Narsil Reforged // Andúril, Narsil Reforged",
    "Glistening Oil",
    "Shred Memory",
];
