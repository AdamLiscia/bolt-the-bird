//! Push 4 core, lane exilecast: cards that cast one of the cards they just exiled, or give a lasting
//! permission for it, on game/w4c_exilecast.rs. Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_exilecast.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W4cExilecastEffect as X;
use bolt_core::{
    W3cEEffect, W3cEMana, W3cEPlay, W3cEUntil, W3cHEffect, W4cxFind as Find, W4cxHas, W4cxMax, W4cxN,
    W4cxOffer, W4cxPrice,
};

const fn lane(e: X) -> Effect {
    Effect::LaneW4cExilecast(e)
}

const fn find(what: Find) -> Effect {
    lane(X::Find(what))
}

const fn offer(what: W4cxOffer) -> Effect {
    lane(X::Offer(what))
}

/// You may play the cards found as `play` says.
const fn permit(play: W3cEPlay) -> Effect {
    lane(X::Permit {
        play,
        owner: false,
        exile_after: false,
    })
}

const FREE: W4cxOffer = W4cxOffer::FREE;
const CAST_THIS_TURN: W3cEPlay = W3cEPlay::cast(W3cEUntil::EndOfTurn);
const PLAY_THIS_TURN: W3cEPlay = W3cEPlay::play(W3cEUntil::EndOfTurn);
const CAST_WHILE_EXILED: W3cEPlay = W3cEPlay::cast(W3cEUntil::WhileExiled);

/// Heaven Sent, no opponent dead.
const EXILE_AND_CAST_SELF: &[Effect] = &[find(Find::Source), permit(CAST_THIS_TURN)];
/// Synth Eradicator.
const TWO_ENERGY: &[Effect] = &[Effect::Energy(2)];
const PLAY_IT_THIS_TURN: &[Effect] = &[permit(PLAY_THIS_TURN)];
/// Rashmi and Ragavan, not cast free.
const CAST_IT_THIS_TURN: &[Effect] = &[permit(CAST_THIS_TURN)];
/// Chandra, not cast.
const TWO_TO_EACH_OPPONENT: &[Effect] = &[Effect::Damage {
    amount: 2,
    kicked: None,
    to: Recipient::EachOpponent,
}];
/// Vault 112, one or more {E} paid.
const EXILE_AND_PLAY_ONE: &[Effect] = &[
    find(Find::ShuffleTop(W4cxN::EnergyPaid)),
    offer(W4cxOffer { lands: true, ..FREE }),
];

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};
const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

const fn instant_or_sorcery_card(controller: Controller) -> Filter {
    Filter {
        instant_or_sorcery: true,
        ..graveyard_cards(false, controller)
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ----- Cast as the spell or ability resolves -----
        "Power Pack" => s(
            &["Whenever Power Pack deals combat damage to a player, exile target instant or sorcery card from your graveyard chosen at random. At the beginning of your next upkeep, you may cast that card without paying its mana cost. If that spell would be put into your graveyard, exile it instead."],
            |d, _| {
                let card = instant_or_sorcery_card(Controller::You);
                let exile = vec![find(Find::Slot(0)), lane(X::AtYourNextUpkeep(1))];
                on(d, When::DealsCombatDamageToPlayer, vec![card], exile);
                let cast = W4cxOffer { exile_after: true, ..FREE };
                on(d, When::Never, vec![], vec![find(Find::Noted), offer(cast)]); // trigger 1, delayed
                d.lp_pb.w3c_g.random_targets = &[0];
            },
        ),
        "Bismuth Mindrender" => s(
            &[
                "Devoid",
                "Whenever this creature deals combat damage to a player, that player exiles cards from the top of their library until they exile a nonland card. You may cast that card by paying life equal to the spell's mana value rather than paying its mana cost.",
            ],
            |d, _| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                let cast = W4cxOffer { price: W4cxPrice::Life, ..FREE };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![find(Find::DamagedUntilNonland), offer(cast)]);
            },
        ),
        "Kefka, Dancing Mad" => s(
            &[
                "During your turn, Kefka has indestructible.",
                "At the beginning of your end step, exile a card at random from each opponent's graveyard. You may cast any number of spells from among cards exiled this way without paying their mana costs. Then each player who owns a spell you cast this way loses life equal to its mana value.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::INDESTRUCTIBLE);
                let effects = vec![
                    find(Find::RandomFromOpponentsGraveyards),
                    offer(W4cxOffer { any_number: true, ..FREE }),
                    lane(X::OwnersLoseManaValue),
                ];
                on(d, When::EndStep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Strago and Relm" => s(
            &["Sketch and Lore — {2}{R}, {T}: Target opponent exiles cards from the top of their library until they exile an instant, sorcery, or creature card. You may cast that card without paying its mana cost. If you cast a creature spell this way, it gains haste and \"At the beginning of the end step, sacrifice this creature.\" Activate only as a sorcery."],
            |d, _| {
                let cast = W4cxOffer { haste_sacrifice: true, ..FREE };
                let effects = vec![find(Find::TargetUntilSpellOrCreature), offer(cast)];
                let n = activated(d, "{2}{R}", true, vec![OPPONENT], effects);
                d.activated[n].sorcery = true;
            },
        ),
        "Vault 112: Sadistic Simulation" => s(
            &[
                "I, II — Tap up to one target creature and put a stun counter on it. You get {E}{E} .",
                "III — Pay any amount of {E}. If you paid one or more {E} this way, shuffle your library, then exile that many cards from the top. You may play one of those cards without paying its mana cost.",
            ],
            |d, _| {
                for n in [1, 2] {
                    chapter(d, n, up_to(vec![CREATURE], vec![Effect::TapAndStun(0), Effect::Energy(2)]));
                }
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then: EXILE_AND_PLAY_ONE });
                chapter(d, 3, Ability::new(vec![], vec![pay]));
            },
        ),
        "Chandra, Torch of Defiance" => s(
            &[
                "+1: Exile the top card of your library. You may cast that card. If you don't, Chandra deals 2 damage to each opponent.",
                "+1: Add {R}{R}.",
                "−3: Chandra deals 4 damage to target creature.",
                "−7: You get an emblem with \"Whenever you cast a spell, this emblem deals 5 damage to any target.\"",
            ],
            |d, _| {
                let cast = W4cxOffer { price: W4cxPrice::Normal, ..FREE };
                let effects = vec![
                    find(Find::YourTop(W4cxN::Fixed(1))),
                    offer(cast),
                    lane(X::IfNotCast(TWO_TO_EACH_OPPONENT)),
                ];
                loyalty(d, 1, Ability::new(vec![], effects));
                loyalty(d, 1, Ability::new(vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]));
                loyalty(d, -3, Ability::new(vec![CREATURE], vec![damage(4, Recipient::Target(0))]));
                let n = d.triggers.len();
                on(d, When::Never, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]); // the emblem's
                let emblem = Effect::Emblem(EmblemKind::Triggered { when: When::YouCast, trigger: n });
                loyalty(d, -7, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Dance with Calamity" => s(
            &["Shuffle your library. As many times as you choose, you may exile the top card of your library. If the total mana value of the cards exiled this way is 13 or less, you may cast any number of spells from among those cards without paying their mana costs."],
            |d, _| spell(d, vec![], vec![lane(X::Dance), offer(W4cxOffer { any_number: true, ..FREE })]),
        ),
        "Rashmi and Ragavan" => s(
            &["Whenever you cast your first spell during each of your turns, exile the top card of target opponent's library and create a Treasure token. Then you may cast the exiled card without paying its mana cost if it's a spell with mana value less than the number of artifacts you control. If you don't cast it this way, you may cast it this turn."],
            |d, t| {
                let effects = vec![
                    find(Find::TargetsTop),
                    Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 },
                    offer(W4cxOffer { max: W4cxMax::BelowYourArtifacts, ..FREE }),
                    lane(X::IfNotCast(CAST_IT_THIS_TURN)),
                ];
                conditional(d, When::LpPbYouCastFirstSpellEachTurn, Condition::YourTurn, vec![OPPONENT], effects);
            },
        ),
        "Muse Vortex" => s(
            &["Exile the top X cards of your library. You may cast an instant or sorcery spell with mana value X or less from among them without paying its mana cost. Then put the exiled instant and sorcery cards that weren't cast this way into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                let cast = W4cxOffer { max: W4cxMax::X, instant_or_sorcery: true, ..FREE };
                let effects = vec![
                    find(Find::YourTop(W4cxN::X)),
                    offer(cast),
                    lane(X::SpellsToHandRestToBottom),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Plargg, Dean of Chaos" => s(
            &[
                "{T}, Discard a card: Draw a card.",
                "{4}{R}, {T}: Reveal cards from the top of your library until you reveal a nonlegendary, nonland card with mana value 3 or less. You may cast that card without paying its mana cost. Put all revealed cards not cast this way on the bottom of your library in a random order.",
                "Back: Other tapped creatures you control get +1/+0.",
                "Back: Other untapped creatures you control get +0/+1.",
                "Back: Whenever you attack, untap each creature you control, then tap any number of creatures you control.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].discard_cost = true;
                let effects = vec![find(Find::RevealUntilNonlegendary), offer(FREE), lane(X::RestToBottom)];
                activated(d, "{4}{R}", true, vec![], effects);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Augusta, Dean of Order");
                static_on(b, Scope::OtherYourTappedCreatures, false, Keywords::NONE);
                b.statics.last_mut().expect("just added").power = 1;
                static_on(b, Scope::G9OtherYourUntappedCreatures, false, Keywords::NONE);
                b.statics.last_mut().expect("just added").toughness = 1;
                on(b, When::YouAttack, vec![], vec![lane(X::UntapAllThenTapAny)]);
            },
        ),
        "Living Lore" => s(
            &[
                "As this creature enters, exile an instant or sorcery card from your graveyard.",
                "Living Lore's power and toughness are each equal to the exiled card's mana value.",
                "Whenever this creature deals combat damage, you may sacrifice it. If you do, you may cast the exiled card without paying its mana cost.",
            ],
            |d, _| {
                d.mana_ext.w4c_exilecast = W4cxHas::Lore(d.triggers.len() as u8);
                let effects = vec![lane(X::MaySacrificeSource), find(Find::ExiledWithSource), offer(FREE)];
                on(d, When::Never, vec![], effects);
            },
        ),
        // ----- A lasting permission for the cards exiled -----
        "Conspiracy Theorist" => s(
            &[
                "Whenever this creature attacks, you may pay {1} and discard a card. If you do, draw a card.",
                "Whenever you discard one or more nonland cards, you may exile one of them from your graveyard. If you do, you may cast it this turn.",
            ],
            |d, _| {
                let rummage = vec![
                    Effect::LaneW3cE(W3cEEffect::StopUnlessCardInHand),
                    Effect::MayPay(ManaCost::parse("{1}").expect("cost")),
                    Effect::DiscardThenDraw(1),
                ];
                on(d, When::Attacks, vec![], rummage);
                d.mana_ext.w4c_exilecast = W4cxHas::DiscardTrigger(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![lane(X::MayExileDiscarded)]);
            },
        ),
        "Heaven Sent" => s(
            &[
                "I, II — Investigate.",
                "III — This Saga deals 1 damage to each opponent. Then if an opponent has 0 or less life, draw seven cards. Otherwise, exile this Saga and you may cast it this turn.",
            ],
            |d, t| {
                for n in [1, 2] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]));
                }
                let effects = vec![
                    damage(1, Recipient::EachOpponent),
                    lane(X::DrawSevenIfOpponentDeadElse(EXILE_AND_CAST_SELF)),
                ];
                chapter(d, 3, Ability::new(vec![], effects));
            },
        ),
        "Kheru Spellsnatcher" => s(
            &[
                "Morph {4}{U}{U}",
                "When this creature is turned face up, counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard. You may cast that card without paying its mana cost for as long as it remains exiled.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{4}{U}{U}");
                let play = CAST_WHILE_EXILED.mana(W3cEMana::Free);
                on(d, When::TurnedFaceUp, vec![SPELL], vec![find(Find::Countered(0)), permit(play)]);
            },
        ),
        "Dire Fleet Daredevil" => s(
            &["When this creature enters, exile target instant or sorcery card from an opponent's graveyard. You may cast it this turn, and mana of any type can be spent to cast that spell. If that spell would be put into a graveyard, exile it instead."],
            |d, _| {
                let play = CAST_THIS_TURN.mana(W3cEMana::AnyType);
                let cast = lane(X::Permit { play, owner: false, exile_after: true });
                let card = instant_or_sorcery_card(Controller::Opponent);
                on(d, When::Enters, vec![card], vec![find(Find::Slot(0)), cast]);
            },
        ),
        "Synth Eradicator" => s(
            &[
                "Whenever this creature attacks, exile the top card of your library. You may get {E}{E} . If you don't, you may play that card this turn.",
                "{T}, Pay {E}{E}{E}: This creature deals 3 damage to any target.",
            ],
            |d, _| {
                let either = lane(X::MayElse { yes: TWO_ENERGY, no: PLAY_IT_THIS_TURN });
                on(d, When::Attacks, vec![], vec![find(Find::YourTop(W4cxN::Fixed(1))), either]);
                let n = activated(d, "", true, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
                d.activated[n].lppa_energy = 3;
            },
        ),
        "Aerial Extortionist" => s(
            &[
                "Whenever this creature enters or deals combat damage to a player, exile up to one target nonland permanent. For as long as that card remains exiled, its owner may cast it.",
                "Whenever another player casts a spell from anywhere other than their hand, draw a card.",
            ],
            |d, _| {
                let cast = lane(X::Permit { play: CAST_WHILE_EXILED, owner: true, exile_after: false });
                for when in [When::Enters, When::DealsCombatDamageToPlayer] {
                    let ability = up_to(vec![NONLAND_PERMANENT], vec![find(Find::Slot(0)), cast]);
                    d.triggers.push(Trigger { when, ability });
                }
                on(d, When::OpponentCastsNotFromHand, vec![], vec![draw(1)]);
            },
        ),
        "Breeches, Brazen Plunderer" => s(
            &[
                "Whenever one or more Pirates you control deal damage to your opponents, exile the top card of each of those opponents' libraries. You may play those cards this turn, and you may spend mana as though it were mana of any color to cast those spells.",
                "Partner",
            ],
            |d, _| {
                // "Partner" is deck building only (CR 702.124).
                d.mana_ext.w4c_exilecast = W4cxHas::PirateDamageTrigger(d.triggers.len() as u8);
                let play = PLAY_THIS_TURN.mana(W3cEMana::AnyColor);
                on(d, When::Never, vec![], vec![find(Find::NotedPlayersTop), permit(play)]);
            },
        ),
        "King Narfi's Betrayal" => s(
            &[
                "I — Each player mills four cards. Then you may exile a creature or planeswalker card from each graveyard.",
                "II, III — Until end of turn, you may cast spells from among cards exiled with this Saga, and you may spend mana as though it were mana of any color to cast those spells.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![lane(X::MillThenExileFromEachGraveyard(4))]));
                let play = CAST_THIS_TURN.mana(W3cEMana::AnyColor);
                for n in [2, 3] {
                    let cast = Effect::LaneW3cE(W3cEEffect::PlayExiledWithSource { play, yours: false });
                    chapter(d, n, Ability::new(vec![], vec![cast]));
                }
            },
        ),
        "Dead Man's Chest" => s(
            &[
                "Enchant creature an opponent controls",
                "When enchanted creature dies, exile cards equal to its power from the top of its owner's library. You may cast spells from among those cards for as long as they remain exiled, and mana of any type can be spent to cast them.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![OPP_CREATURE], vec![]));
                let controller = Filter { triggering: true, ..Filter::ANY }; // filled by the trigger
                let play = CAST_WHILE_EXILED.mana(W3cEMana::AnyType);
                let effects = vec![find(Find::DeadCreaturesPower), permit(play)];
                on(d, When::EnchantedCreatureDies, vec![controller], effects);
            },
        ),
        "Author of Shadows" => s(
            &["When this creature enters, exile all opponents' graveyards. Choose a nonland card exiled this way. You may cast that card for as long as it remains exiled, and you may spend mana as though it were mana of any color to cast that spell."],
            |d, _| {
                let play = CAST_WHILE_EXILED.mana(W3cEMana::AnyColor);
                on(d, When::Enters, vec![], vec![find(Find::OpponentsGraveyardsChooseOne), permit(play)]);
            },
        ),
        "Planeswalker's Mischief" => s(
            &["{3}{U}: Target opponent reveals a card at random from their hand. If it's an instant or sorcery card, exile it. You may cast it without paying its mana cost for as long as it remains exiled. At the beginning of the next end step, if you haven't cast it, return it to its owner's hand. Activate only as a sorcery."],
            |d, _| {
                let back = d.triggers.len();
                on(d, When::Never, vec![], vec![lane(X::NotedToHand)]); // the delayed trigger
                let play = CAST_WHILE_EXILED.mana(W3cEMana::Free);
                let effects = vec![
                    find(Find::RandomFromHand),
                    permit(play),
                    lane(X::AtNextEndStep(back as u8)),
                ];
                let n = activated(d, "{3}{U}", false, vec![OPPONENT], effects);
                d.activated[n].sorcery = true;
            },
        ),
        "Locke, Treasure Hunter" => s(
            &[
                "Locke can't be blocked by creatures with greater power.",
                "Mug — Whenever Locke attacks, each player mills a card. If a land card was milled this way, create a Treasure token. Until end of turn, you may cast a spell from among those cards.",
            ],
            |d, t| {
                d.mana_ext.w4c_exilecast = W4cxHas::NotBlockedByGreaterPower;
                on(d, When::Attacks, vec![], vec![lane(X::Mug { treasure: t.treasure })]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_EXILECAST_SCRIPTED: &[&str] = &[
    "Power Pack",
    "Bismuth Mindrender",
    "Kefka, Dancing Mad",
    "Strago and Relm",
    "Vault 112: Sadistic Simulation",
    "Chandra, Torch of Defiance",
    "Dance with Calamity",
    "Rashmi and Ragavan",
    "Muse Vortex",
    "Plargg, Dean of Chaos",
    "Living Lore",
    "Conspiracy Theorist",
    "Heaven Sent",
    "Kheru Spellsnatcher",
    "Dire Fleet Daredevil",
    "Synth Eradicator",
    "Aerial Extortionist",
    "Breeches, Brazen Plunderer",
    "King Narfi's Betrayal",
    "Dead Man's Chest",
    "Author of Shadows",
    "Planeswalker's Mischief",
    "Locke, Treasure Hunter",
];
