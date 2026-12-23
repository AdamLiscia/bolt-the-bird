//! Cards push 4, lane fromexile: amounts from the card an effect just moved, cards exiled with a
//! permanent, and cards in exile chosen or targeted (bolt-core game/w4c_fromexile.rs).
//! Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_fromexile.rs.

use super::*;
use bolt_core::effect::{W3cCEffect, W3cObjs, W3cRider, W3cTokens};
use bolt_core::{LpPbEffect, W4cFromexileEffect, W4cFromexileIf, W4cFromexileTargets, W4cFromexileWhen};
use bolt_core::{W4cP1Amount, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose};

fn fx(e: W4cFromexileEffect) -> Effect {
    Effect::LaneW4cFromexile(e)
}

/// A creature or enchantment.
const CREATURE_OR_ENCHANTMENT: Filter = Filter {
    players: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// A trigger another of the card's abilities puts on the stack; its number.
fn reflexive(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    on(d, When::Never, targets, effects);
    d.triggers.len() - 1
}

fn devoid(d: &mut CardDef) {
    d.colors = [false; 5]; // CR 702.114a
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- an amount from the card just moved ----
        "Hit the Mother Lode" => s(
            &["Discover 10. If the discovered card's mana value is less than 10, create a number of tapped Treasure tokens equal to the difference."],
            |d, t| spell(d, vec![], vec![fx(W4cFromexileEffect::DiscoverThenTokens { n: 10, def: t.treasure })]),
        ),
        "Excise the Imperfect" => s(
            &["Exile target nonland permanent. Its controller incubates X, where X is its mana value."],
            |d, t| {
                let any = Filter { controller: Controller::Any, ..OPP_NONLAND };
                spell(d, vec![any], vec![fx(W4cFromexileEffect::ExileControllerIncubates { slot: 0, def: t.incubator })]);
            },
        ),
        "Entrapment Maneuver" => s(
            &["Target player sacrifices an attacking creature of their choice. You create X 1/1 white Soldier creature tokens, where X is that creature's toughness."],
            |d, t| {
                let effect = W4cFromexileEffect::SacrificesAttackerForTokens { slot: 0, def: t.soldier };
                spell(d, vec![Filter::PLAYER], vec![fx(effect)]);
            },
        ),
        "Cait Sith, Fortune Teller" => s(
            &["Lucky Slots — At the beginning of combat on your turn, scry 1, then exile the top card of your library. You may play that card this turn. When you exile a card this way, target creature you control gets +X/+0 until end of turn, where X is that card's mana value."],
            |d, _| {
                let pump = reflexive(d, vec![YOUR_CREATURE], vec![fx(W4cFromexileEffect::PumpPowerByAmount(0))]);
                let exile = fx(W4cFromexileEffect::ExileTopMayPlay { then: Some(pump) });
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::Scry { n: 1 }, exile]);
            },
        ),
        "Jace, Mirror Mage" => s(
            &[
                "Kicker {2}",
                "When Jace enters, if Jace was kicked, create a token that's a copy of Jace, except it's not legendary and its starting loyalty is 1.",
                "+1: Scry 2.",
                "0: Draw a card and reveal it. Remove a number of loyalty counters equal to that card's mana value from Jace.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                let rider = W3cRider(|c| {
                    c.types.legendary = false;
                    c.loyalty = Some(1);
                });
                let copy = W3cTokens { rider: Some(rider), ..W3cTokens::of(W3cObjs::Source) };
                on_if(d, Condition::Kicked, vec![], vec![Effect::LaneW3cC(W3cCEffect::Tokens(copy))]);
                loyalty(d, 1, Ability::new(vec![], vec![Effect::Scry { n: 2 }]));
                let reveal = vec![fx(W4cFromexileEffect::DrawAndReveal), fx(W4cFromexileEffect::LoseLoyaltyByRevealed)];
                loyalty(d, 0, Ability::new(vec![], reveal));
            },
        ),
        "Vengeful Rebirth" => s(
            &[
                "Return target card from your graveyard to your hand. If you return a nonland card to your hand this way, Vengeful Rebirth deals damage equal to that card's mana value to any target.",
                "Exile Vengeful Rebirth.",
            ],
            |d, _| {
                let targets = vec![graveyard_cards(false, Controller::You), Filter::ANY];
                let effects = vec![fx(W4cFromexileEffect::ReturnThenDamage { card: 0, to: 1 }), Effect::ExileSourceSpell];
                spell(d, targets, effects);
            },
        ),
        "Grishnákh, Brash Instigator" => s(
            &["When Grishnákh enters, amass Orcs 2. When you do, until end of turn, gain control of target nonlegendary creature an opponent controls with power less than or equal to the amassed Army's power. Untap that creature. It gains haste until end of turn."],
            |d, t| {
                let theirs = Filter {
                    nonlegendary: true,
                    w4c_fromexile: W4cFromexileTargets::PowerAtMostExtras,
                    ..OPP_CREATURE
                };
                let steal = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                let then = reflexive(d, vec![theirs], steal);
                let amass = vec![
                    fx(W4cFromexileEffect::AmassToken { def: t.orc_army }),
                    fx(W4cFromexileEffect::AmassCounters { n: 2, subtype: "Orc", then }),
                ];
                on(d, When::Enters, vec![], amass);
            },
        ),
        "Drach'Nyen" => s(
            &[
                "Echo of the First Murder — When Drach'Nyen enters, exile up to one target creature.",
                "Daemon Sword — Equipped creature has menace and gets +X/+0, where X is the exiled card's power.",
                "Equip {2}",
            ],
            |d, _| {
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![CREATURE], vec![fx(W4cFromexileEffect::ExileWithSource(0))]),
                });
                attached(d, false, 0, 0, Keywords::MENACE);
                d.lp_pb.w4c_fromexile.equipped_gets_exiled_power = true;
                equip(d, "{2}");
            },
        ),
        "Daxos of Meletis" => s(
            &[
                "Daxos can't be blocked by creatures with power 3 or greater.",
                "Whenever Daxos deals combat damage to a player, exile the top card of that player's library. You gain life equal to that card's mana value. Until end of turn, you may cast that card and you may spend mana as though it were mana of any color to cast that spell.",
            ],
            |d, _| {
                d.lp_pb.w4c_fromexile.no_blockers_with_power_at_least = Some(3);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![fx(W4cFromexileEffect::ExileTopOfThatPlayersGainCast)]);
            },
        ),
        // ---- cards exiled with a permanent ----
        "Colfenor's Urn" => s(
            &[
                "Whenever a creature with toughness 4 or greater is put into your graveyard from the battlefield, you may exile it.",
                "At the beginning of the end step, if three or more cards have been exiled with this artifact, sacrifice it. If you do, return those cards to the battlefield under their owner's control.",
            ],
            |d, _| {
                // As it left, together with this or not (CR 603.10a).
                const TOUGH: &[W4cP1Was] = &[W4cP1Was::ToughnessAtLeast(4)];
                let (who, whose) = (W4cP1Who::Any, W4cP1Whose::YourGraveyard);
                let tough = W4cP1When::new(W4cP1Event::Dies, who, whose, TOUGH).amount(W4cP1Amount::ZoneChangeCount);
                may(d, When::LaneW4cP1(tough), vec![], vec![fx(W4cFromexileEffect::ExileExtraWithSource)]);
                d.lp_pb.w4c_fromexile.on = true;
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![fx(W4cFromexileEffect::SacrificeReturnExiled)]);
                let end = d.triggers.last_mut().expect("just added");
                end.ability.condition = Some(Condition::W4cFromexile(W4cFromexileIf::ExiledWithAtLeast(3)));
            },
        ),
        "Vault 13: Dweller's Journey" => s(
            &[
                "I — For each player, exile up to one other target enchantment or creature that player controls until this Saga leaves the battlefield.",
                "II — You gain 2 life and scry 2.",
                "III — Return two cards exiled with this Saga to the battlefield under their owners' control and put the rest on the bottom of their owners' libraries.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE_OR_ENCHANTMENT };
                let targets = per_player(other, bolt_core::LpPdSlot::EachUpTo);
                let exile = per_slot(other, |n| fx(W4cFromexileEffect::ExileWithSourceUntilItLeaves(n)));
                chapter(d, 1, up_to(targets, exile));
                let two = vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::Scry { n: 2 }];
                chapter(d, 2, Ability::new(vec![], two));
                chapter(d, 3, Ability::new(vec![], vec![fx(W4cFromexileEffect::ReturnSomeRestToBottom(2))]));
                d.lp_pb.w4c_fromexile.on = true;
            },
        ),
        "Calix, Destiny's Hand" => s(
            &[
                "+1: Look at the top four cards of your library. You may reveal an enchantment card from among them and put that card into your hand. Put the rest on the bottom of your library in a random order.",
                "−3: Exile target creature or enchantment you don't control until target enchantment you control leaves the battlefield.",
                "−7: Return all enchantment cards from your graveyard to the battlefield.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::Enchantment,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                loyalty(d, 1, Ability::new(vec![], vec![look]));
                let theirs = CREATURE_OR_ENCHANTMENT.controlled_by(Controller::Opponent);
                let yours = Filter { creatures: false, controller: Controller::You, ..CREATURE_OR_ENCHANTMENT };
                let exile = fx(W4cFromexileEffect::ExileUntilSlotLeaves { slot: 0, until: 1 });
                loyalty(d, -3, Ability::new(vec![theirs, yours], vec![exile]));
                let back = Effect::LaneLpPb(LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard);
                loyalty(d, -7, Ability::new(vec![], vec![back]));
            },
        ),
        "Lucius the Eternal" => s(
            &["Armour of Shrieking Souls — When Lucius the Eternal dies, exile it and choose target creature an opponent controls. When that creature leaves the battlefield, return this card from exile to the battlefield under its owner's control."],
            |d, _| {
                let then = reflexive(d, vec![], vec![fx(W4cFromexileEffect::ReturnSelfFromExile)]);
                let exile = fx(W4cFromexileEffect::ExileSelfUntilSlotLeaves { slot: 0, then });
                on(d, When::Dies, vec![OPP_CREATURE], vec![exile]);
                d.lp_pb.w4c_fromexile.on = true;
            },
        ),
        "Glorious Protector" => s(
            &[
                "When this creature enters, you may exile any number of non-Angel creatures you control until this creature leaves the battlefield.",
                "Foretell {2}{W}",
            ],
            |d, _| {
                let exile = fx(W4cFromexileEffect::MayExileYoursUntilLeaves { not_subtype: "Angel" });
                on(d, When::Enters, vec![], vec![exile]);
                d.mana_ext.foretell = ManaCost::parse("{2}{W}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Bell Borca, Spectral Sergeant" => s(
            &[
                "Note the mana value of each card as it's put into exile.",
                "Bell Borca's power is equal to the greatest number noted for it this turn.",
                "At the beginning of your upkeep, exile the top card of your library. You may play that card this turn.",
            ],
            |d, _| {
                d.lp_pb.w4c_fromexile.power_is_greatest_exiled_mv = true;
                let exile = fx(W4cFromexileEffect::ExileTopMayPlay { then: None });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![exile]);
            },
        ),
        "Wall of Mourning" => s(
            &[
                "When this creature enters, exile a card from the top of your library face down for each opponent you have.",
                "Coven — At the beginning of your end step, if you control three or more creatures with different powers, put a card exiled with this creature into its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![fx(W4cFromexileEffect::ExileTopFaceDownPerOpponent)]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![fx(W4cFromexileEffect::ReturnExiledToHand)]);
                let coven = d.triggers.last_mut().expect("just added");
                coven.ability.condition = Some(Condition::W4cFromexile(W4cFromexileIf::Coven));
                d.lp_pb.w4c_fromexile.on = true;
            },
        ),
        "Cosima, God of the Voyage" => s(
            &[
                "At the beginning of your upkeep, you may exile Cosima. If you do, it gains \"Whenever a land you control enters, if Cosima is exiled, you may put a voyage counter on it. If you don't, return Cosima to the battlefield with X +1/+1 counters on it and draw X cards, where X is the number of voyage counters on it.\"",
                "Back: Whenever a Vehicle you control deals combat damage to a player, that player exiles that many cards from the top of their library. You may play lands from among those cards for as long as they remain exiled.",
                "Back: Crew 1",
            ],
            |d, _| {
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![fx(W4cFromexileEffect::ExileSelfOnVoyage)]);
                let land = When::W4cFromexile(W4cFromexileWhen::YourLandEntersWhileOnVoyage);
                on(d, land, vec![], vec![fx(W4cFromexileEffect::VoyageCounterOrReturn)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("The Omenkeel");
                let hit = When::W4cFromexile(W4cFromexileWhen::YourVehicleDamagesPlayer);
                on(b, hit, vec![], vec![fx(W4cFromexileEffect::ExileTopAmountPlayLands)]);
                let n = activated(b, "", false, vec![], vec![Effect::CrewedSelf]);
                b.activated[n].crew = 1;
            },
        ),
        "Valki, God of Lies" => s(
            &[
                "When Valki enters, each opponent reveals their hand. For each opponent, exile a creature card they revealed this way until Valki leaves the battlefield.",
                "{X}: Choose a creature card exiled with Valki with mana value X. Valki becomes a copy of that card.",
                "Back: As Tibalt enters, you get an emblem with \"You may play cards exiled with Tibalt, Cosmic Impostor, and you may spend mana as though it were mana of any color to cast those spells.\"",
                "Back: +2: Exile the top card of each player's library.",
                "Back: −3: Exile target artifact or creature.",
                "Back: −8: Exile all graveyards. Add {R}{R}{R}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![fx(W4cFromexileEffect::ExileFromEachHandUntilLeaves)]);
                activated(d, "{X}", false, vec![], vec![fx(W4cFromexileEffect::BecomeExiledWithMvX)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Tibalt, Cosmic Impostor");
                b.lp_pb.w4c_fromexile.play_exiled_emblem = true;
                loyalty(b, 2, Ability::new(vec![], vec![fx(W4cFromexileEffect::ExileEachTop)]));
                let thing = Filter { artifacts: true, ..CREATURE };
                loyalty(b, -3, Ability::new(vec![thing], vec![fx(W4cFromexileEffect::ExileWithSource(0))]));
                let red = Effect::AddMana { color: Color::Red, n: 3 };
                loyalty(b, -8, Ability::new(vec![], vec![fx(W4cFromexileEffect::ExileAllGraveyards), red]));
            },
        ),
        // ---- cards in exile chosen or targeted ----
        "Ulamog's Nullifier" => s(
            &[
                "Devoid",
                "When this creature enters, you may put two cards your opponents own from exile into their owners' graveyards. If you do, counter target spell.",
            ],
            |d, _| {
                devoid(d);
                on(d, When::Enters, vec![SPELL], vec![fx(W4cFromexileEffect::MayProcess(2)), Effect::Counter(0)]);
                d.lp_pb.w4c_fromexile.on = true;
            },
        ),
        "Void Attendant" => s(
            &[
                "Devoid",
                "{1}{G}, Put a card an opponent owns from exile into that player's graveyard: Create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                devoid(d);
                let scion = Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 };
                let n = activated(d, "{1}{G}", false, vec![], vec![scion]);
                d.activated[n].w4c_fromexile_process = true;
            },
        ),
        "Time Reaper" => s(
            &["Consume Anomaly — Whenever this creature deals combat damage to a player, put target face-up card they own in exile on the bottom of their library. If you do, you gain 3 life."],
            |d, _| {
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    w4c_fromexile: W4cFromexileTargets::FaceUpExiledOfThatPlayer,
                    ..Filter::ANY
                };
                let bottom = fx(W4cFromexileEffect::BottomThenGain { slot: 0, life: 3 });
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![bottom]);
                d.lp_pb.w4c_fromexile.on = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_FROMEXILE_SCRIPTED: &[&str] = &[
    "Hit the Mother Lode",
    "Excise the Imperfect",
    "Entrapment Maneuver",
    "Cait Sith, Fortune Teller",
    "Jace, Mirror Mage",
    "Vengeful Rebirth",
    "Grishnákh, Brash Instigator",
    "Drach'Nyen",
    "Daxos of Meletis",
    "Colfenor's Urn",
    "Vault 13: Dweller's Journey",
    "Calix, Destiny's Hand",
    "Lucius the Eternal",
    "Glorious Protector",
    "Bell Borca, Spectral Sergeant",
    "Wall of Mourning",
    "Cosima, God of the Voyage",
    "Valki, God of Lies",
    "Ulamog's Nullifier",
    "Void Attendant",
    "Time Reaper",
];
