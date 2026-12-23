//! Pool-grow round 12 (lane PD): the 55 cards of `grow_rounds.json[11]`. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r12_pd.rs. Engine pieces: bolt-core/src/game/gr_pd12.rs
//! (behind round 3's per-game `GrowPdState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, LpCEffect, LpNEffect};

fn gr(e: GrowPdEffect) -> Effect {
    Effect::GrowPd(e)
}

const SPELL_IS: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    spells: true,
    spell_instant_or_sorcery: true,
    ..Filter::ANY
};

const OPPONENT_PLAYER: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn recruit(t: &Tokens) -> Effect {
    gr(GrowPdEffect::Recruit { def: t.human_soldier })
}

fn swap_draw_trigger(d: &mut CardDef, effects: Vec<Effect>) {
    // "Whenever a player draws their second card each turn": you, or an opponent.
    on(d, When::YouDrawSecond, vec![], effects.clone());
    on(d, When::OpponentDrawsSecond, vec![], effects);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Aclazotz, Deepest Betrayal // Temple of the Dead" => s(
            &[
                "Whenever Aclazotz attacks, each opponent discards a card. For each opponent who can't, you draw a card.",
                "Whenever an opponent discards a land card, create a 1/1 black Bat creature token with flying.",
                "When Aclazotz dies, return it to the battlefield tapped and transformed under its owner's control.",
                "Back: {T}: Add {B}.",
                "Back: {2}{B}, {T}: Transform this land. Activate only if a player has one or fewer cards in hand and only as a sorcery.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::LIFELINK);
                on(d, When::Attacks, vec![], vec![gr(GrowPdEffect::OpponentsDiscardDrawPerCant)]);
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::OpponentDiscards, vec![that], vec![gr(GrowPdEffect::TokenIfSlotLand { slot: 0, def: t.bat })]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfTappedTransformed]);
                let b = d.back.as_mut().expect("Temple of the Dead");
                b.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(b, "{2}{B}", true, vec![], vec![Effect::TransformSelf]);
                b.activated[n].sorcery = true;
                b.activated[n].lpa_only_if = Some(Condition::GrPdAPlayerHandAtMostOne);
            },
        ),
        "Alandra, Sky Dreamer" => s(
            &[
                "Whenever you draw your second card each turn, create a 2/2 blue Drake creature token with flying.",
                "Whenever you draw your fifth card each turn, Alandra and Drakes you control each get +X/+X until end of turn, where X is the number of cards in your hand.",
            ],
            |d, t| {
                on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.drake, n: 1 }]);
                d.gr_pd.draw_fifth_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::PumpSelfAndSubtypeHandSize("Drake"))]);
            },
        ),
        "Bard's Company" => s(
            &[
                "You may cast this spell as though it had flash if you control a Human.",
                "Other creatures you control get +1/+1.",
                "Whenever this creature enters or attacks, recruit.",
            ],
            |d, t| {
                d.gr_pd.flash_if_control_human = true;
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (1, 1);
                on(d, When::Enters, vec![], vec![recruit(t)]);
                on(d, When::Attacks, vec![], vec![recruit(t)]);
            },
        ),
        "Bard, King of Dale" => s(
            &[
                "If you would draw a card except the first one you draw in each of your draw steps, draw two cards instead.",
                "If one or more tokens would be created under your control, twice that many of those tokens are created instead.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::REACH).with(Keywords::VIGILANCE);
                d.extra_draws_doubled = true;
                d.doubles_tokens = true;
            },
        ),
        "Barrowgoyf" => s(
            &[
                "Barrowgoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1.",
                "Whenever this creature deals combat damage to a player, you may mill that many cards. If you do, you may put a creature card from among them into your hand.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::DEATHTOUCH).with(Keywords::LIFELINK);
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                d.gr_pd.pt_card_types_in_graveyards = true; // game/gr_pd12.rs
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![gr(GrowPdEffect::MayMillAmountTakeCreature)]);
            },
        ),
        "Black Sun's Zenith" => s(
            &["Put X -1/-1 counters on each creature. Shuffle Black Sun's Zenith into its owner's library."],
            |d, _| {
                spell(d, vec![], vec![gr(GrowPdEffect::MinusCountersEachCreatureX)]);
                d.shuffle_on_resolve = true;
            },
        ),
        "Blood Celebrant" => s(&["{B}, Pay 1 life: Add one mana of any color."], |d, _| {
            let n = activated(d, "{B}", false, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].life = 1;
        }),
        "Blood Tribute" => s(
            &[
                "Kicker\u{2014}Tap an untapped Vampire you control.",
                "Target opponent loses half their life, rounded up. If this spell was kicked, you gain life equal to the life lost this way.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::GrPdKickerTapVampire);
                spell(d, vec![OPPONENT_PLAYER], vec![gr(GrowPdEffect::LosesHalfGainIfKicked(0))]);
            },
        ),
        "Body Launderer" => s(
            &[
                "Whenever another nontoken creature you control dies, this creature connives.",
                "When this creature dies, return another target non-Rogue creature card with equal or lesser power from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::DEATHTOUCH);
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![Effect::ConniveSelf]);
                let f = Filter {
                    other: true,
                    not_subtype: Some("Rogue"),
                    grpd_power_at_most_source_power: true,
                    ..graveyard_cards(true, Controller::You)
                };
                on(d, When::Dies, vec![f], vec![Effect::Reanimate(0)]);
            },
        ),
        "Bubbling Muck" => s(
            &["Until end of turn, whenever a player taps a Swamp for mana, that player adds an additional {B}."],
            |d, _| spell(d, vec![], vec![gr(GrowPdEffect::SwampsAddExtraBlackThisTurn)]),
        ),
        "Chthonian Nightmare" => s(
            &[
                "When this enchantment enters, you get {E}{E}{E} .",
                "Pay X {E}, Sacrifice a creature, Return this enchantment to its owner's hand: Return target creature card with mana value X from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Energy(3)]);
                let card = Filter { grpd_mana_value_at_most_energy: true, ..graveyard_cards(true, Controller::You) };
                // Paying X {E} and returning it to hand happen as it resolves (game/gr_pd12.rs).
                let n = activated(d, "", false, vec![card], vec![gr(GrowPdEffect::ReanimatePayingEnergy(0))]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Counterbalance" => s(
            &["Whenever an opponent casts a spell, you may reveal the top card of your library. If you do, counter that spell if it has the same mana value as the revealed card."],
            |d, _| may(d, When::OpponentCasts, vec![], vec![gr(GrowPdEffect::CounterbalanceReveal)]),
        ),
        "Court of Ambition" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "At the beginning of your upkeep, each opponent loses 3 life unless they discard a card. If you're the monarch, instead each opponent loses 6 life unless they discard two cards.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![gr(GrowPdEffect::CourtOfAmbition)]);
            },
        ),
        "Cursecatcher" => s(&["Sacrifice this creature: Counter target instant or sorcery spell unless its controller pays {1}."], |d, _| {
            let n = activated(d, "", false, vec![SPELL_IS], vec![Effect::CounterUnlessPays(0, 1, 1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Darkness" => s(&["Prevent all combat damage that would be dealt this turn."], |d, _| {
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
        }),
        "Dreadhorde Invasion" => s(
            &[
                "At the beginning of your upkeep, you lose 1 life and amass Zombies 1.",
                "Whenever a Zombie token you control with power 6 or greater attacks, it gains lifelink until end of turn.",
            ],
            |d, t| {
                let amass = Effect::Amass { subtype: "Zombie", n: 1, def: t.grown("zombie_army") };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }, amass]);
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::SubtypeYouControlAttacks("Zombie"), vec![it], vec![gr(GrowPdEffect::LifelinkIfTokenPowerSix(0))]);
            },
        ),
        "Emrakul's Messenger" => s(
            &[
                "Devoid",
                "Whenever you draw your second card each turn, create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]);
            },
        ),
        "Faramir, Prince of Ithilien" => s(
            &["At the beginning of your end step, choose an opponent. At the beginning of that player's next end step, you draw a card if they didn't attack you that turn. Otherwise, create three 1/1 white Human Soldier creature tokens."],
            |d, t| {
                let k = d.triggers.len() as u8 + 1;
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![gr(GrowPdEffect::FaramirChoose { trigger: k })]);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::FaramirResolve { def: t.human_soldier })]);
            },
        ),
        "Fascination" => s(
            &["Choose one \u{2014}", "\u{2022} Each player draws X cards.", "\u{2022} Each player mills X cards."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::EachPlayerDrawsX]),
                        Ability::new(vec![], vec![gr(GrowPdEffect::EachPlayerMillsX)]),
                    ],
                )
            },
        ),
        "Flash of Insight" => s(
            &[
                "Look at the top X cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order.",
                "Flashback\u{2014}{1}{U}, Exile X blue cards from your graveyard.",
            ],
            |d, _| {
                spell(d, vec![], vec![gr(GrowPdEffect::LookXTakeOne)]);
                // Its flashback (exiling X blue cards for X) isn't offered.
            },
        ),
        "Forbid" => s(&["Buyback\u{2014}Discard two cards.", "Counter target spell."], |d, _| {
            // Its buyback (discard two cards) isn't offered.
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
        }),
        "Ghastly Conscription" => s(
            &["Exile all creature cards from target player's graveyard in a face-down pile, shuffle that pile, then manifest those cards."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![gr(GrowPdEffect::ManifestCreatureCardsFrom(0))]),
        ),
        "Great Unclean One" => s(
            &["Reverberating Summons \u{2014} At the beginning of your end step, each opponent loses 2 life. Then for each opponent who has less life than you, create a 1/3 black Demon creature token named Plaguebearer of Nurgle."],
            |d, t| {
                let def = t.grown("plaguebearer_of_nurgle");
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![gr(GrowPdEffect::GreatUncleanOne { def })]);
            },
        ),
        "Infernal Darkness" => s(
            &[
                "Cumulative upkeep\u{2014}Pay {B} and 1 life.",
                "If a land is tapped for mana, it produces {B} instead of any other type.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![gr(GrowPdEffect::CumulativeUpkeepBlackAndLife)]);
                d.gr_pd.cumulative_upkeep_life = true; // game/gr_pd12.rs
                d.gr_pd.lands_produce_black = true;
            },
        ),
        "Invoke Despair" => s(
            &["Target opponent sacrifices a creature of their choice. If they can't, they lose 2 life and you draw a card. Then repeat this process for an enchantment and a planeswalker."],
            |d, _| spell(d, vec![OPPONENT_PLAYER], vec![gr(GrowPdEffect::InvokeDespair(0))]),
        ),
        "Jace, Wielder of Mysteries" => s(
            &[
                "If you would draw a card while your library has no cards in it, you win the game instead.",
                "+1: Target player mills two cards. Draw a card.",
                "\u{2212}8: Draw seven cards. Then if your library has no cards in it, you win the game.",
            ],
            |d, _| {
                d.win_on_empty_draw = true;
                loyalty(d, 1, Ability::new(vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }, draw(1)]));
                loyalty(d, -8, Ability::new(vec![], vec![draw(7), gr(GrowPdEffect::WinIfLibraryEmpty)]));
            },
        ),
        "Jace, the Perfected Mind" => s(
            &[
                "Compleated",
                "+1: Until your next turn, up to one target creature gets -3/-0.",
                "\u{2212}2: Target player mills three cards. Then if a graveyard has twenty or more cards in it, you draw three cards. Otherwise, you draw a card.",
                "\u{2212}X: Target player mills three times X cards.",
            ],
            |d, _| {
                d.mana_ext.compleated = true;
                let minus = Effect::PumpUntilYourNextTurn { slot: 0, power: -3, toughness: 0 };
                loyalty(d, 1, up_to(vec![CREATURE], vec![minus]));
                loyalty(d, -2, Ability::new(vec![Filter::PLAYER], vec![gr(GrowPdEffect::JaceMillThenDraw(0))]));
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![Filter::PLAYER], vec![gr(GrowPdEffect::MillThreeTimesX(0))]));
            },
        ),
        "Killing Wave" => s(
            &["For each creature, its controller sacrifices it unless they pay X life."],
            |d, _| spell(d, vec![], vec![gr(GrowPdEffect::KillingWave)]),
        ),
        "King T'Challa // Black Panther, Hope Enduring" => s(
            &[
                "Whenever a player draws their second card each turn, you draw a card.",
                "{4}{W}{U}: Transform King T'Challa. Activate only as a sorcery.",
                "Back: Prevent all damage that would be dealt to Black Panther.",
                "Back: Whenever Black Panther deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLASH);
                swap_draw_trigger(d, vec![draw(1)]);
                let n = activated(d, "{4}{W}{U}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sorcery = true;
                let cost = d.cost;
                let b = d.back.as_mut().expect("Black Panther, Hope Enduring");
                b.cost = cost; // turned over, not cast: the front's mana value (CR 712.8e)
                b.keywords = b.keywords.with(Keywords::FLASH).with(Keywords::DOUBLE_STRIKE);
                b.gr_pd.prevent_all_damage_to_self = true; // game/gr_pd12.rs
                on(b, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Leveler" => s(&["When this creature enters, exile all cards from your library."], |d, _| {
            on(d, When::Enters, vec![], vec![gr(GrowPdEffect::ExileYourLibrary)]);
        }),
        "Malevolent Hermit // Benevolent Geist" => s(
            &[
                "{U}, Sacrifice this creature: Counter target noncreature spell unless its controller pays {3}.",
                "Disturb {2}{U}",
                "Back: Noncreature spells you control can't be countered.",
                "Back: If Benevolent Geist would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                let n = activated(d, "{U}", false, vec![noncreature], vec![Effect::CounterUnlessPays(0, 3, 3)]);
                d.activated[n].sacrifice_self = true;
                d.lp_dk.disturb = ManaCost::parse("{2}{U}"); // CR 702.146a
                let b = d.back.as_mut().expect("Benevolent Geist");
                b.keywords = b.keywords.with(Keywords::FLYING);
                b.gr_pd.your_noncreature_spells_uncounterable = true; // game/gr_pd12.rs
                b.lp_dk.exile_instead_of_graveyard = true;
            },
        ),
        "Meticulous Archive" => s(
            &["This land enters tapped.", "When this land enters, surveil 1."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Mirko Vosk, Mind Drinker" => s(
            &[
                "Whenever Mirko Vosk deals combat damage to a player, that player reveals cards from the top of their library until they reveal four land cards, then puts those cards into their graveyard.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![gr(GrowPdEffect::ThatPlayerRevealsUntilLands(4))]);
            },
        ),
        "Monologue Tax" => s(&["Whenever an opponent casts their second spell each turn, you create a Treasure token."], |d, t| {
            on(d, When::OpponentCastsSecondSpell, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        "Oppression" => s(&["Whenever a player casts a spell, that player discards a card."], |d, _| {
            on(d, When::YouCast, vec![], vec![Effect::Discard { who: Who::You, n: 1 }]);
            on(d, When::OpponentCasts, vec![], vec![Effect::Discard { who: Who::ThatPlayer, n: 1 }]);
        }),
        "Oversold Cemetery" => s(
            &["At the beginning of your upkeep, if you have four or more creature cards in your graveyard, you may return target creature card from your graveyard to your hand."],
            |d, _| {
                let mut a = Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                a.condition = Some(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(4));
                a.optional = true;
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability: a });
            },
        ),
        "Paradigm Shift" => s(&["Exile all cards from your library. Then shuffle your graveyard into your library."], |d, _| {
            spell(d, vec![], vec![gr(GrowPdEffect::ExileYourLibrary), Effect::OwnerShufflesGraveyardIntoLibrary]);
        }),
        "Plague Spitter" => s(
            &[
                "At the beginning of your upkeep, this creature deals 1 damage to each creature and each player.",
                "When this creature dies, it deals 1 damage to each creature and each player.",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                let each = vec![damage(1, Recipient::EachCreature { without_flying: false }), damage(1, Recipient::EachPlayer)];
                on(d, When::Upkeep { your_turn_only: true }, vec![], each.clone());
                on(d, When::Dies, vec![], each);
            },
        ),
        "Prince Imrahil the Fair" => s(
            &["Whenever you draw your second card each turn, create a 1/1 white Human Soldier creature token."],
            |d, t| on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.human_soldier, n: 1 }]),
        ),
        "Psychic Rebuttal" => s(
            &[
                "Counter target instant or sorcery spell that targets you.",
                "Spell mastery \u{2014} If there are two or more instant and/or sorcery cards in your graveyard, you may copy the spell countered this way. You may choose new targets for the copy.",
            ],
            |d, _| {
                let at_you = Filter { grpd_targets_you: true, ..SPELL_IS };
                spell(d, vec![at_you], vec![gr(GrowPdEffect::CounterMasteryMayCopy(0))]);
            },
        ),
        "Psychic Spiral" => s(
            &["Shuffle all cards from your graveyard into your library. Target player mills that many cards."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![gr(GrowPdEffect::ShuffleGraveyardTargetMillsThatMany(0))]),
        ),
        "Sea Gate Restoration // Sea Gate, Reborn" => s(
            &[
                "Draw cards equal to the number of cards in your hand plus one. You have no maximum hand size for the rest of the game.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {U}.",
            ],
            |d, _| {
                spell(d, vec![], vec![gr(GrowPdEffect::DrawHandPlusOneNoMaxHandSize)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Sea Gate, Reborn");
                b.shock_land = true;
                b.zones.shock_life = 3;
                b.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Sigil Tracer" => s(
            &["{1}{U}, Tap two untapped Wizards you control: Copy target instant or sorcery spell. You may choose new targets for the copy."],
            |d, _| {
                let n = activated(d, "{1}{U}", false, vec![SPELL_IS], vec![Effect::CopyTargetSpell(0)]);
                let wizards = Filter { controller: Controller::You, subtype: Some("Wizard"), ..CREATURE };
                d.activated[n].tap_named_permanent = Some(wizards);
                d.activated[n].tap_named_count = 2;
                d.activated[n].tap_named_includes_source = true; // it's a Wizard too
            },
        ),
        "Sky Diamond" => s(&["This artifact enters tapped.", "{T}: Add {U}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue]));
        }),
        "Super Shredder" => s(
            &["Whenever another permanent leaves the battlefield, put a +1/+1 counter on Super Shredder."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::MENACE);
                d.gr_pd.another_permanent_leaves_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Tainted Remedy" => s(&["If an opponent would gain life, that player loses that much life instead."], |d, _| {
            d.opponents_life_gain_becomes_loss = true;
        }),
        "Teferi, Temporal Pilgrim" => s(
            &[
                "Whenever you draw a card, put a loyalty counter on Teferi.",
                "0: Draw a card.",
                "\u{2212}2: Create a 2/2 blue Spirit creature token with vigilance and \"Whenever you draw a card, put a +1/+1 counter on this token.\"",
                "\u{2212}12: Target opponent chooses a permanent they control and returns it to its owner's hand. Then they shuffle each nonland permanent they control into its owner's library.",
            ],
            |d, t| {
                on(d, When::YouDraw, vec![], vec![Effect::LoyaltySelf(1)]);
                loyalty(d, 0, Ability::new(vec![], vec![draw(1)]));
                let spirit = Effect::CreateToken { who: Who::You, def: t.grown("spirit_2_2_blue_vigilance_draws"), n: 1 };
                loyalty(d, -2, Ability::new(vec![], vec![spirit]));
                loyalty(d, -12, Ability::new(vec![OPPONENT_PLAYER], vec![gr(GrowPdEffect::TeferiUltimate(0))]));
            },
        ),
        "The Council of Four" => s(
            &[
                "Whenever a player draws their second card during their turn, you draw a card.",
                "Whenever a player casts their second spell during their turn, you create a 2/2 white Knight creature token.",
            ],
            |d, t| {
                d.gr_pd.second_draw_on_own_turn_trigger = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![draw(1)]);
                d.gr_pd.second_spell_on_own_turn_trigger = Some(d.triggers.len() as u8);
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white"), n: 1 };
                on(d, When::Never, vec![], vec![knight]);
            },
        ),
        "The Queen of Dale" => s(
            &["Whenever an opponent casts their first noncreature spell each turn, you recruit."],
            |d, t| on(d, When::OpponentCastsFirstNoncreature, vec![], vec![recruit(t)]),
        ),
        "Thought Lash" => s(
            &[
                "Cumulative upkeep\u{2014}Exile the top card of your library.",
                "When a player doesn't pay this enchantment's cumulative upkeep, that player exiles all cards from their library.",
                "Exile the top card of your library: Prevent the next 1 damage that would be dealt to you this turn.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![gr(GrowPdEffect::ThoughtLashUpkeep)]);
                // Exiling the top card (the cost) happens as it resolves (game/gr_pd12.rs).
                activated(d, "", false, vec![], vec![gr(GrowPdEffect::PreventNextOneToYou)]);
            },
        ),
        "Trinket Mage" => s(
            &["When this creature enters, you may search your library for an artifact card with mana value 1 or less, reveal that card, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::LpPaArtifactMvAtMost(1), SearchTo::Hand)]),
        ),
        "Unstoppable Slasher" => s(
            &[
                "Whenever this creature deals combat damage to a player, they lose half their life, rounded up.",
                "When this creature dies, if it had no counters on it, return it to the battlefield tapped under its owner's control with two stun counters on it.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::DEATHTOUCH);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![gr(GrowPdEffect::ThatPlayerLosesHalfLife)]);
                on(d, When::Dies, vec![], vec![gr(GrowPdEffect::ReturnTappedStunnedIfNoCounters)]);
            },
        ),
        "Urborg" => s(
            &["{T}: Add {B}.", "{T}: Target creature loses first strike or swampwalk until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                activated(d, "", true, vec![CREATURE], vec![gr(GrowPdEffect::LosesFirstStrikeEot(0))]);
            },
        ),
        "Whisper, Blood Liturgist" => s(
            &["{T}, Sacrifice two creatures: Return target creature card from your graveyard to the battlefield."],
            |d, _| {
                let n = activated(d, "", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                // "Sacrifice two creatures" (it may be one): the player picks both
                // (Decision::SacrificeCreaturesForCost), as Westvale Abbey's five.
                d.activated[n].sacrifice_n_creatures = 2;
            },
        ),
        "Zenos yae Galvus // Shinryu, Transcendent Rival" => s(
            &[
                "My First Friend \u{2014} When Zenos yae Galvus enters, choose a creature an opponent controls. Until end of turn, creatures other than Zenos yae Galvus and the chosen creature get -2/-2.",
                "When the chosen creature leaves the battlefield, transform Zenos yae Galvus.",
                "Back: As this creature transforms into Shinryu, choose an opponent.",
                "Back: Burning Chains \u{2014} When the chosen player loses the game, you win the game.",
            ],
            |d, _| {
                let k = d.triggers.len() as u8 + 1;
                on(d, When::Enters, vec![], vec![gr(GrowPdEffect::ZenosChoose { trigger: k })]);
                on(d, When::Never, vec![], vec![gr(GrowPdEffect::ZenosTransform)]);
                let b = d.back.as_mut().expect("Shinryu, Transcendent Rival");
                b.keywords = b.keywords.with(Keywords::FLYING);
                b.gr_pd.chosen_player_loses_you_win = true; // game/gr_pd12.rs
            },
        ),
        _ => None,
    }
}

/// The cards this file scripts (tests/pg_grow_r12_pd.rs checks each is supported).
pub const PG_GROW_R12_PD_SCRIPTED: &[&str] = &[
    "Aclazotz, Deepest Betrayal // Temple of the Dead",
    "Alandra, Sky Dreamer",
    "Bard's Company",
    "Bard, King of Dale",
    "Barrowgoyf",
    "Black Sun's Zenith",
    "Blood Celebrant",
    "Blood Tribute",
    "Body Launderer",
    "Bubbling Muck",
    "Chthonian Nightmare",
    "Counterbalance",
    "Court of Ambition",
    "Cursecatcher",
    "Darkness",
    "Dreadhorde Invasion",
    "Emrakul's Messenger",
    "Faramir, Prince of Ithilien",
    "Fascination",
    "Flash of Insight",
    "Forbid",
    "Ghastly Conscription",
    "Great Unclean One",
    "Infernal Darkness",
    "Invoke Despair",
    "Jace, Wielder of Mysteries",
    "Jace, the Perfected Mind",
    "Killing Wave",
    "King T'Challa // Black Panther, Hope Enduring",
    "Leveler",
    "Malevolent Hermit // Benevolent Geist",
    "Meticulous Archive",
    "Mirko Vosk, Mind Drinker",
    "Monologue Tax",
    "Oppression",
    "Oversold Cemetery",
    "Paradigm Shift",
    "Plague Spitter",
    "Prince Imrahil the Fair",
    "Psychic Rebuttal",
    "Psychic Spiral",
    "Sea Gate Restoration // Sea Gate, Reborn",
    "Sigil Tracer",
    "Sky Diamond",
    "Super Shredder",
    "Tainted Remedy",
    "Teferi, Temporal Pilgrim",
    "The Council of Four",
    "The Queen of Dale",
    "Thought Lash",
    "Trinket Mage",
    "Unstoppable Slasher",
    "Urborg",
    "Whisper, Blood Liturgist",
    "Zenos yae Galvus // Shinryu, Transcendent Rival",
];
