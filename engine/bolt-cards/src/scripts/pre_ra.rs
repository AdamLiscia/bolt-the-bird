//! NL Commander precons, lane RA: the unsupported cards of Quantum Quandrix (c21), Mind Flayarrrs
//! (clb), Arcane Wizardry (c17), Devour for Power (cmd), Guided By Nature (c14), Heavenly Inferno
//! (cmd), Counterpunch (cmd) and Elven Empire (khc), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pre_ra.rs.
#![allow(unused_imports)]

use super::*;

/// As pg_grow_r6_pc's: an instant or sorcery card in your graveyard.
const GRAVEYARD_INSTANT_OR_SORCERY: Filter = Filter {
    instant_or_sorcery: true,
    ..graveyard_cards(false, Controller::You)
};

/// As pre_qa's: any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// As week_wa's: an enchantment.
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// As pre_pa's: "[Scope] get +P/+T", optionally scaled.
fn anthem(d: &mut CardDef, scope: Scope, p: i32, t: i32, scale: Option<Scale>) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale,
        scope,
        your_turn_only: false,
        condition: None,
        power: p,
        toughness: t,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

/// As blc_b's: {T}: Add {C}.
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// As week_wa's Vow of Torment: Enchant creature, +2/+2 or +3/+3, a keyword, can't attack you or
/// your planeswalkers.
fn vow(d: &mut CardDef, n: i32, keyword: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, n, n, keyword);
    d.lp_o.enchanted_cant_attack_you = true;
}

/// As week_wa's Dwarven Ruins: enters tapped, {T}: `color`, {T}, sacrifice: two `color`.
fn sac_land(d: &mut CardDef, color: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[color]));
    let n = activated(d, "", true, vec![], vec![Effect::AddMana { color, n: 2 }]);
    d.activated[n].sacrifice_self = true;
}

/// As pg_lp_n's: a scaled static.
fn scaled(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, scale: Scale) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(scale));
}

/// "Cycling {cost}", as pg_p3_lands's.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "Foretell {cost}", as pg_d2's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ETB removal, as Cavalier of Night's "destroy target creature an opponent controls".
        "Ravenous Chupacabra" => s(
            &["When this creature enters, destroy target creature an opponent controls."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Destroy(0)]),
        ),
        // As Archaeomancer.
        "Izzet Chronarch" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| on(d, When::Enters, vec![GRAVEYARD_INSTANT_OR_SORCERY], vec![Effect::Bounce(0)]),
        ),
        // As Spirited Companion.
        "Merchant of Secrets" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)])
        }),
        // As pre_qa's changeling Gravedigger line.
        "Gravedigger" => s(
            &["When this creature enters, you may return target creature card from your graveyard to your hand."],
            |d, _| may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]),
        ),
        // Hexproof is a keyword line; regeneration as Blight Mamba's.
        "Troll Ascetic" => s(&["{1}{G}: Regenerate this creature."], |d, _| {
            activated(d, "{1}{G}", false, vec![], vec![Effect::RegenerateSelf]);
        }),
        // As Soul Warden: "another creature" is any player's.
        "Essence Warden" => s(&["Whenever another creature enters, you gain 1 life."], |d, _| {
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        // As Sky Diamond.
        "Moss Diamond" => s(&["This artifact enters tapped.", "{T}: Add {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green]));
        }),
        // As Phyrexian Ghoul.
        "Nantuko Husk" => s(&["Sacrifice a creature: This creature gets +2/+2 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        // As Morcant's Loyalist's second line.
        "Elderfang Ritualist" => s(
            &["When this creature dies, return another target Elf card from your graveyard to your hand."],
            |d, _| {
                let elf = Filter { subtype: Some("Elf"), other: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Dies, vec![elf], vec![Effect::Bounce(0)]);
            },
        ),
        "Foul Orchard" => s(&["This land enters tapped.", "{T}: Add {B} or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
        }),
        // As Evolution Witness's return.
        "Golgari Findbroker" => s(
            &["When this creature enters, return target permanent card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // ---- batch 2 ----
        // As Viridian Corrupter's, for an enchantment.
        "Monk Realist" => s(&["When this creature enters, destroy target enchantment."], |d, _| {
            on(d, When::Enters, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
        }),
        // Fear is a keyword line; the draw is optional.
        "Shadowmage Infiltrator" => s(
            &["Whenever this creature deals combat damage to a player, you may draw a card."],
            |d, _| may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]),
        ),
        // As Glarb's mill ability, for {1}{U}{B}.
        "Nephalia Drownyard" => s(&["{T}: Add {C}.", "{1}{U}{B}, {T}: Target player mills three cards."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{1}{U}{B}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
        }),
        "Havenwood Battleground" => s(
            &["This land enters tapped.", "{T}: Add {G}.", "{T}, Sacrifice this land: Add {G}{G}."],
            |d, _| sac_land(d, Color::Green),
        ),
        "Vow of Flight" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2, has flying, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, 2, Keywords::FLYING),
        ),
        "Vow of Wildness" => s(
            &["Enchant creature", "Enchanted creature gets +3/+3, has trample, and can't attack you or planeswalkers you control."],
            |d, _| vow(d, 3, Keywords::TRAMPLE),
        ),
        // "Each upkeep": every player's.
        "Celestial Force" => s(&["At the beginning of each upkeep, you gain 3 life."], |d, _| {
            on(d, When::Upkeep { your_turn_only: false }, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        // As pg_d2's "each opponent discards two cards" mode, without the life loss.
        "Unnerve" => s(&["Each opponent discards two cards."], |d, _| {
            spell(d, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 2 }]);
        }),
        // As Seething Landscape's search, with a {1} cost and no cycling.
        "Grixis Panorama" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Search your library for a basic Island, Swamp, or Mountain card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: [false, true, true, true, false], basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // A lord for +2/+0; the enchantment is no Elf, so "other" changes nothing.
        "Pride of the Perfect" => s(&["Elves you control get +2/+0."], |d, _| {
            lord(d, "Elf");
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (2, 0);
        }),
        // ---- batch 3 ----
        // As Snuff Out's destroy, on entering.
        "Dark Hatchling" => s(
            &["When this creature enters, destroy target nonblack creature. It can't be regenerated."],
            |d, _| on(d, When::Enters, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::DestroyNoRegen(0)]),
        ),
        // As Phyrexian Ghoul, for +2/+1.
        "Fallen Angel" => s(&["Sacrifice a creature: This creature gets +2/+1 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        // As pre_qa's storage land (X capped at 10, as there), for {B} and/or {R}.
        "Molten Slagheap" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{1}, Remove X storage counters from this land: Add X mana in any combination of {B} and/or {R}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                for x in 1..=10usize {
                    let n = activated(d, "{1}", false, vec![], vec![Effect::AddManaEither(Color::Black, Color::Red); x]);
                    d.activated[n].remove_kind_counters = x as i32;
                }
            },
        ),
        // As pg_c's landfall steal, on entering and not optional.
        "Mind Flayer" => s(
            &["Dominate Monster \u{2014} When this creature enters, gain control of target creature for as long as you control this creature."],
            |d, _| on(d, When::Enters, vec![CREATURE], vec![Effect::GainControlWhileSource(0)]),
        ),
        // As Mortivore, with Barrowgoyf's "*/1+*" base toughness.
        "Lhurgoyf" => s(
            &["Lhurgoyf's power is equal to the number of creature cards in all graveyards and its toughness is equal to that number plus 1."],
            |d, _| {
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                scaled(d, Scope::This, 1, 1, Scale::LpNCreatureCardsInAllGraveyards);
            },
        ),
        // As pg_lp_o's manland.
        "Lumbering Falls" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G} or {U}.",
                "{2}{G}{U}: Until end of turn, this land becomes a 3/3 green and blue Elemental creature with hexproof. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &["Elemental"],
                    keywords: Keywords::HEXPROOF,
                    colors: Some([false, true, false, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{G}{U}", false, vec![], vec![animate]);
            },
        ),
        // `Who::DefendingPlayer` mills (game.rs players_for).
        "Nemesis of Reason" => s(&["Whenever this creature attacks, defending player mills ten cards."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::DefendingPlayer, n: 10 }]);
        }),
        // `Who::ThatPlayer`: the opponent who cast it.
        "Memory Erosion" => s(&["Whenever an opponent casts a spell, that player mills two cards."], |d, _| {
            on(d, When::OpponentCasts, vec![], vec![Effect::Mill { who: Who::ThatPlayer, n: 2 }]);
        }),
        // ---- batch 4 ----
        "Symbiotic Wurm" => s(&["When this creature dies, create seven 1/1 green Insect creature tokens."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.insect_green, n: 7 }]);
        }),
        "Elven Ambush" => s(&["Create a 1/1 green Elf Warrior creature token for each Elf you control."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensPerYouControl { def: t.elf_warrior, sub: "Elf" }]);
        }),
        "Elvish Promenade" => s(&["Create a 1/1 green Elf Warrior creature token for each Elf you control."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensPerYouControl { def: t.elf_warrior, sub: "Elf" }]);
        }),
        "Imperious Perfect" => s(
            &["Other Elves you control get +1/+1.", "{G}, {T}: Create a 1/1 green Elf Warrior creature token."],
            |d, t| {
                lord(d, "Elf");
                activated(d, "{G}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }]);
            },
        ),
        "Eyeblight Cullers" => s(
            &["When this creature dies, create three 1/1 green Elf Warrior creature tokens, then mill three cards."],
            |d, t| {
                let e = vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 3 }, Effect::Mill { who: Who::You, n: 3 }];
                on(d, When::Dies, vec![], e);
            },
        ),
        // As pg_lp_b's Saproling destroy, for a nonblack creature.
        "Death Mutation" => s(
            &["Destroy target nonblack creature. It can't be regenerated. Create X 1/1 green Saproling creature tokens, where X is that creature's mana value."],
            |d, t| {
                let destroy = bolt_core::LpBEffect::DestroyNoRegenTokensPerManaValue { slot: 0, def: t.saproling };
                spell(d, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::LaneLpB(destroy)]);
            },
        ),
        // Intervening if, as pg_d2's morbid end step.
        "Twinblade Assassins" => s(
            &["At the beginning of your end step, if a creature died this turn, draw a card."],
            |d, _| conditional(d, When::EndStep { your_turn_only: true }, Condition::CreatureDiedThisTurn, vec![], vec![draw(1)]),
        ),
        // As Glimmerpost's count, every player's Elves.
        "Wellwisher" => s(&["{T}: You gain 1 life for each Elf on the battlefield."], |d, _| {
            let gain = Effect::LaneLpPb(bolt_core::LpPbEffect::GainLifePerSubtypeOnBattlefield("Elf"));
            activated(d, "", true, vec![], vec![gain]);
        }),
        // ---- batch 5 ----
        // As pg_b's blue bounce, for red (WUBRG index 3).
        "Oni of Wild Places" => s(
            &["At the beginning of your upkeep, return a red creature you control to its owner's hand."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ReturnCreatureOfColorYouControl(3)]),
        ),
        // As Lumbering Falls; "can't be blocked this turn" lasts as long as the animation.
        "Creeping Tar Pit" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U} or {B}.",
                "{1}{U}{B}: Until end of turn, this land becomes a 3/2 blue and black Elemental creature. It's still a land. It can't be blocked this turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 2,
                    subtypes: &["Elemental"],
                    keywords: Keywords::UNBLOCKABLE,
                    colors: Some([false, true, true, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{U}{B}", false, vec![], vec![animate]);
            },
        ),
        "Quandrix Cultivator" => s(
            &["When this creature enters, you may search your library for a basic Forest or Island card, put it onto the battlefield, then shuffle."],
            |d, _| {
                let what = SearchFor::LandTypes { types: [false, true, false, false, true], basic: true };
                may(d, When::Enters, vec![], vec![search(what, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        // As Giant Space Amoeba's copy of itself.
        "Spawnwrithe" => s(
            &["Whenever this creature deals combat damage to a player, create a token that's a copy of this creature."],
            |d, _| {
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![copy]);
            },
        ),
        // ---- batch 6 ----
        // The victim is the player's (`ActivateWith`), as Phyrexian Ghoul's.
        "Elvish Skysweeper" => s(&["{4}{G}, Sacrifice a creature: Destroy target creature with flying."], |d, _| {
            let flier = Filter { creature_needs_flying: true, ..CREATURE };
            let n = activated(d, "{4}{G}", false, vec![flier], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_creature = true;
        }),
        // An Elf spell (Kindred Elf spells too), as pg_grow_r10_pa's Spirit/Arcane casts.
        "Lys Alana Huntmaster" => s(
            &["Whenever you cast an Elf spell, you may create a 1/1 green Elf Warrior creature token."],
            |d, t| may(d, When::YouCastSubtype("Elf"), vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }]),
        ),
        // As Illusory Ambusher's "that many", with Hornet Queen's token.
        "Hornet Nest" => s(
            &["Whenever this creature is dealt damage, create that many 1/1 green Insect creature tokens with flying and deathtouch."],
            |d, t| on(d, When::DealtDamage, vec![], vec![Effect::CreateTokensAmount { def: t.insect_deathtouch }]),
        ),
        // As the cast triggers of pg_b, with Idol of Oblivion's 10/10 Eldrazi.
        "Desolation Twin" => s(&["When you cast this spell, create a 10/10 colorless Eldrazi creature token."], |d, t| {
            on(d, When::CastThisSpell, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi, n: 1 }]);
        }),
        // ---- batch 7 ----
        // As Eclipsed Elf's look (Tyvar is a planeswalker type; `SubtypesAny` reads any subtype).
        "Harald, King of Skemfar" => s(
            &["When Harald enters, look at the top five cards of your library. You may reveal an Elf, Warrior, or Tyvar card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::SubtypesAny(&["Elf", "Warrior", "Tyvar"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // As pg_b's land mode, on entering.
        "Elvish Rejuvenator" => s(
            &["When this creature enters, look at the top five cards of your library. You may put a land card from among them onto the battlefield tapped. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::Land, chosen_to: LookTo::BattlefieldTapped, rest_to: LookRest::BottomRandom };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        // ---- batch 8 ----
        // The bounce as Peregrine Drake's.
        "Arcanis the Omnipotent" => s(
            &["{T}: Draw three cards.", "{2}{U}{U}: Return Arcanis to its owner's hand."],
            |d, _| {
                activated(d, "", true, vec![], vec![draw(3)]);
                activated(d, "{2}{U}{U}", false, vec![], vec![Effect::BounceSelf]);
            },
        ),
        // Each player's loss at once: you and each opponent.
        "Orzhov Guildmage" => s(&["{2}{W}: Target player gains 1 life.", "{2}{B}: Each player loses 1 life."], |d, _| {
            activated(d, "{2}{W}", false, vec![Filter::PLAYER], vec![Effect::GainLife { who: Who::TargetPlayer(0), n: 1 }]);
            let loss = vec![Effect::LoseLife { who: Who::You, n: 1 }, Effect::LoseLife { who: Who::EachOpponent, n: 1 }];
            activated(d, "{2}{B}", false, vec![], loss);
        }),
        // As Hanweir Battlements' grant.
        "Boros Guildmage" => s(
            &["{1}{R}: Target creature gains haste until end of turn.", "{1}{W}: Target creature gains first strike until end of turn."],
            |d, _| {
                activated(d, "{1}{R}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
                activated(d, "{1}{W}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        "Predator, Flagship" => s(
            &["{2}: Target creature gains flying until end of turn.", "{5}, {T}: Destroy target creature with flying."],
            |d, _| {
                activated(d, "{2}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                activated(d, "{5}", true, vec![flier], vec![Effect::Destroy(0)]);
            },
        ),
        // As Vow's aura, with Cartouche's ETB token.
        "Fists of Ironwood" => s(
            &["Enchant creature", "When this Aura enters, create two 1/1 green Saproling creature tokens.", "Enchanted creature has trample."],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::TRAMPLE);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 2 }]);
            },
        ),
        // Buyback as Fanning the Flames; the damage as Plague Spitter's.
        "Evincar's Justice" => s(
            &["Buyback {3}", "Evincar's Justice deals 2 damage to each creature and each player."],
            |d, _| {
                d.kicker = ManaCost::parse("{3}");
                d.zones.buyback_mana = true;
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false }), damage(2, Recipient::EachPlayer)]);
            },
        ),
        // Austere Command's sweep with every creature mana value.
        "Akroma's Vengeance" => s(&["Destroy all artifacts, creatures, and enchantments.", "Cycling {3}"], |d, _| {
            spell(d, vec![], vec![Effect::DestroyAllMatching { artifacts: true, enchantments: true, creature_mv: (0, u8::MAX) }]);
            cycling(d, "{3}");
        }),
        // Liliana, Dreadhorde General's -4 (APNAP), with foretell.
        "Tergrid's Shadow" => s(&["Each player sacrifices two creatures.", "Foretell {2}{B}{B}"], |d, _| {
            let sac = vec![
                Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 2 },
                Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 2 },
            ];
            spell(d, vec![], sac);
            foretell(d, "{2}{B}{B}");
        }),
        "Fractured Sanity" => s(
            &["Each opponent mills fourteen cards.", "Cycling {1}{U}", "When you cycle this card, each opponent mills four cards."],
            |d, _| {
                spell(d, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 14 }]);
                cycling(d, "{1}{U}");
                on(d, When::YouCycleThis, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 4 }]);
            },
        ),
        // ---- batch 9 ----
        // Protection as Animar's; "a creature dies" is another one or this one.
        "Dross Harvester" => s(
            &["Protection from white", "At the beginning of your end step, you lose 4 life.", "Whenever a creature dies, you gain 2 life."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, false, false, false];
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::LoseLife { who: Who::You, n: 4 }]);
                for when in [When::AnotherCreatureDies, When::Dies] {
                    on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                }
            },
        ),
        "Crosis's Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Return target permanent to its owner's hand.",
                "\u{2022} Destroy target nonblack creature. It can't be regenerated.",
                "\u{2022} Destroy target artifact.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![PERMANENT], vec![Effect::Bounce(0)]),
                        Ability::new(vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::DestroyNoRegen(0)]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                )
            },
        ),
        "Golgari Guildmage" => s(
            &[
                "{4}{B}, Sacrifice a creature: Return target creature card from your graveyard to your hand.",
                "{4}{G}: Put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                let n = activated(d, "{4}{B}", false, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_creature = true;
                activated(d, "{4}{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // Two intervening-if, optional ETB triggers (as Oversold Cemetery's).
        "Duergar Hedge-Mage" => s(
            &[
                "When this creature enters, if you control two or more Mountains, you may destroy target artifact.",
                "When this creature enters, if you control two or more Plains, you may destroy target enchantment.",
            ],
            |d, _| {
                for (land, what) in [("Mountain", ARTIFACT), ("Plains", ENCHANTMENT)] {
                    let mut a = Ability::new(vec![what], vec![Effect::Destroy(0)]);
                    a.condition = Some(Condition::ControlSubtypeAtLeast(land, 2));
                    a.optional = true;
                    d.triggers.push(Trigger { when: When::Enters, ability: a });
                }
            },
        ),
        // ---- batch 10 ----
        // Intimidate is a keyword line.
        "Vela the Night-Clad" => s(
            &[
                "Other creatures you control have intimidate.",
                "Whenever Vela or another creature you control leaves the battlefield, each opponent loses 1 life.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::INTIMIDATE);
                // The "another" trigger doesn't see Vela herself; her own leaving is `LeavesBattlefield`.
                for when in [When::CreatureYouControlLeavesBattlefield, When::LeavesBattlefield] {
                    on(d, when, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
                }
            },
        ),
        // Each pair of modes is one mode, as Kolaghan's Command.
        "Silumgar's Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Counter target noncreature spell.",
                "\u{2022} Return target permanent to its owner's hand.",
                "\u{2022} Target creature gets -3/-3 until end of turn.",
                "\u{2022} Destroy target planeswalker.",
            ],
            |d, _| {
                let part = |i: usize, slot: u8| -> (Filter, Effect) {
                    match i {
                        0 => (Filter { spell_creature: Some(false), ..SPELL }, Effect::Counter(slot)),
                        1 => (PERMANENT, Effect::Bounce(slot)),
                        2 => (CREATURE, Effect::Pump { slot, power: -3, toughness: -3 }),
                        _ => (Filter { players: false, creatures: false, planeswalkers: true, ..Filter::ANY }, Effect::Destroy(slot)),
                    }
                };
                let mut pairs = Vec::new();
                for a in 0..4 {
                    for b in a + 1..4 {
                        let (f1, e1) = part(a, 0);
                        let (f2, e2) = part(b, 1);
                        pairs.push(Ability::new(vec![f1, f2], vec![e1, e2]));
                    }
                }
                modes(d, pairs);
            },
        ),
        // ---- batch 11 ----
        "Bestial Menace" => s(
            &["Create a 1/1 green Snake creature token, a 2/2 green Wolf creature token, and a 3/3 green Elephant creature token."],
            |d, t| {
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                spell(d, vec![], vec![make(t.snake_green), make(t.wolf_green), make(t.elephant_3)]);
            },
        ),
        // The victim is the player's (`ActivateWith`).
        "Attrition" => s(&["{B}, Sacrifice a creature: Destroy target nonblack creature."], |d, _| {
            let n = activated(d, "{B}", false, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_creature = true;
        }),
        // As week_wb's 5/5 mode, for 0/2 and another creature.
        "Serendib Sorcerer" => s(
            &["{T}: Target creature other than this creature has base power and toughness 0/2 until end of turn."],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                activated(d, "", true, vec![other], vec![Effect::BasePtEot { slot: 0, power: 0, toughness: 2 }]);
            },
        ),
        // ---- batch 12 ----
        // As Rapid Hybridization, with the Spirit token.
        "Afterlife" => s(
            &["Destroy target creature. It can't be regenerated. Its controller creates a 1/1 white Spirit creature token with flying."],
            |d, t| {
                spell(d, vec![CREATURE], vec![Effect::DestroyNoRegen(0), Effect::CreateToken { who: Who::ControllerOf(0), def: t.spirit, n: 1 }]);
            },
        ),
        // ---- lane RE ----
        "Storm Herd" => s(&["Create X 1/1 white Pegasus creature tokens with flying, where X is your life total."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensPerLife { def: t.grown("pegasus_1_1_white_flying") }]);
        }),
        "Penumbra Spider" => s(&["When this creature dies, create a 2/4 black Spider creature token with reach."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("spider_2_4_black_reach"), n: 1 }]);
        }),
        // As wanted_b's sacrifice-this-land activation.
        "Gargoyle Castle" => s(
            &["{T}: Add {C}.", "{5}, {T}, Sacrifice this land: Create a 3/4 colorless Gargoyle artifact creature token with flying."],
            |d, t| {
                colorless(d);
                let def = t.grown("gargoyle_3_4_artifact_flying");
                let n = activated(d, "{5}", true, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Duergar Hedge-Mage.
        "Gwyllion Hedge-Mage" => s(
            &[
                "When this creature enters, if you control two or more Plains, you may create a 1/1 white Kithkin Soldier creature token.",
                "When this creature enters, if you control two or more Swamps, you may put a -1/-1 counter on target creature.",
            ],
            |d, t| {
                let kithkin = Effect::CreateToken { who: Who::You, def: t.grown("kithkin_soldier_1_1_white"), n: 1 };
                for (land, targets, e) in [("Plains", vec![], kithkin), ("Swamp", vec![CREATURE], Effect::MinusCounter(0))] {
                    let mut a = Ability::new(targets, vec![e]);
                    a.condition = Some(Condition::ControlSubtypeAtLeast(land, 2));
                    a.optional = true;
                    d.triggers.push(Trigger { when: When::Enters, ability: a });
                }
            },
        ),
        "Ambition's Cost" => s(&["You draw three cards and lose 3 life."], |d, _| {
            spell(d, vec![], vec![draw(3), Effect::LoseLife { who: Who::You, n: 3 }]);
        }),
        // As Shivan Dragon.
        "Furnace Whelp" => s(&["{R}: This creature gets +1/+0 until end of turn."], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
        }),
        // As Bearer of Glory's team pump.
        "Selesnya Guildmage" => s(
            &["{3}{G}: Create a 1/1 green Saproling creature token.", "{3}{W}: Creatures you control get +1/+1 until end of turn."],
            |d, t| {
                activated(d, "{3}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
                activated(d, "{3}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
            },
        ),
        // As Akroma's Vengeance, on an artifact that enters tapped.
        "Nevinyrral's Disk" => s(
            &["This artifact enters tapped.", "{1}, {T}: Destroy all artifacts, creatures, and enchantments."],
            |d, _| {
                d.enters_tapped = true;
                let e = Effect::DestroyAllMatching { artifacts: true, enchantments: true, creature_mv: (0, u8::MAX) };
                activated(d, "{1}", true, vec![], vec![e]);
            },
        ),
        // As Bone Shredder's ETB, with Slithermuse's evoke.
        "Shriekmaw" => s(
            &["When this creature enters, destroy target nonartifact, nonblack creature.", "Evoke {1}{B}"],
            |d, _| {
                let f = Filter { nonartifact: true, not_color: Some(Color::Black as u8), ..CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::Destroy(0)]);
                d.alt_cost = Some((ManaCost::parse("{1}{B}").expect("cost"), 0));
                d.mana_ext.evoke = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        // As Scavenging Ooze's exile, creature cards only.
        "Necrogenesis" => s(
            &["{2}: Exile target creature card from a graveyard. Create a 1/1 green Saproling creature token."],
            |d, t| {
                let e = vec![Effect::Exile(0), Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }];
                activated(d, "{2}", false, vec![graveyard_cards(true, Controller::Any)], e);
            },
        ),
        // As pg_lp_v's counter per subtype, on Additive Evolution's grown Fractal.
        "Biomathematician" => s(
            &["When this creature enters, create a 0/0 green and blue Fractal creature token. Put a +1/+1 counter on each Fractal you control."],
            |d, t| {
                let e = vec![Effect::CreateToken { who: Who::You, def: t.grown("fractal"), n: 1 }, Effect::CountersOnYourSubtype("Fractal")];
                on(d, When::Enters, vec![], e);
            },
        ),
        // As Host of the Hereafter's counters and Deathsprout's removal cost.
        "Spike Feeder" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "{2}, Remove a +1/+1 counter from this creature: Put a +1/+1 counter on target creature.",
                "Remove a +1/+1 counter from this creature: You gain 2 life.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let n = activated(d, "{2}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].remove_plus_counters = 1;
                let n = activated(d, "", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // As Serendib Sorcerer's base P/T, on a creature you control, plus trample.
        "Creeperhulk" => s(
            &["{1}{G}: Until end of turn, target creature you control has base power and toughness 5/5 and gains trample."],
            |d, _| {
                let e = vec![Effect::BasePtEot { slot: 0, power: 5, toughness: 5 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
                activated(d, "{1}{G}", false, vec![YOUR_CREATURE], e);
            },
        ),
        "Skemfar Elderhall" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "{2}{B}{B}{G}, {T}, Sacrifice this land: Up to one target creature you don't control gets -2/-2 until end of turn. Create two 1/1 green Elf Warrior creature tokens. Activate only as a sorcery.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let theirs = Filter::CREATURE.controlled_by(Controller::Opponent);
                let e = vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }, Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 2 }];
                let n = activated(d, "{2}{B}{B}{G}", true, vec![theirs], e);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Dungrove Elder's count, with Hazoret's Monument-style source-power damage to a flier.
        "Jagged-Scar Archers" => s(
            &[
                "Jagged-Scar Archers's power and toughness are each equal to the number of Elves you control.",
                "{T}: This creature deals damage equal to its power to target creature with flying.",
            ],
            |d, _| {
                anthem(d, Scope::This, 1, 1, Some(Scale::PerYouControlSubtype("Elf")));
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                activated(d, "", true, vec![flier], vec![Effect::DamageEqualSourcePower(0)]);
            },
        ),
        // As Guul Draz Assassin's level bands, with Generous Gift's 3/3 Elephant (cap: the shared
        // `elephant_3` token has no color set, as for Generous Gift).
        "Kazandu Tuskcaller" => s(
            &[
                "Level up {1}{G}",
                "LEVEL 2-5",
                "1/1",
                "{T}: Create a 3/3 green Elephant creature token.",
                "LEVEL 6+",
                "1/1",
                "{T}: Create two 3/3 green Elephant creature tokens.",
            ],
            |d, t| {
                let n = activated(d, "{1}{G}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true; // "Level up only as a sorcery."
                d.mana_ext.level_pt = [(2, 1, 1), (6, 1, 1)];
                let n = activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elephant_3, n: 1 }]);
                d.activated[n].min_kind_counters = 2;
                d.activated[n].lp_v.max_kind_counters = 5;
                let n = activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elephant_3, n: 2 }]);
                d.activated[n].min_kind_counters = 6;
            },
        ),
        // As Swarmyard's subtype regeneration and Circle of Power's subtype pump.
        "Ezuri, Renegade Leader" => s(
            &["{G}: Regenerate another target Elf.", "{2}{G}{G}{G}: Elf creatures you control get +3/+3 and gain trample until end of turn."],
            |d, _| {
                let elf = Filter { subtype: Some("Elf"), other: true, ..CREATURE };
                activated(d, "{G}", false, vec![elf], vec![Effect::Regenerate(0)]);
                let pump = bolt_core::LpBEffect::PumpSubtypeGrant { sub: "Elf", power: 3, toughness: 3, keywords: Keywords::TRAMPLE };
                activated(d, "{2}{G}{G}{G}", false, vec![], vec![Effect::LaneLpB(pump)]);
            },
        ),
        // Koma's uncounterability, Auriok Champion's protection static, Shivan Dragon's pump and
        // Grim Haruspex's morph.
        "Akroma, Angel of Fury" => s(
            &[
                "This spell can't be countered.",
                "Flying, trample, protection from white and from blue",
                "{R}: Akroma gets +1/+0 until end of turn.",
                "Morph {3}{R}{R}{R}",
            ],
            |d, _| {
                d.uncounterable = true;
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::TRAMPLE);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, true, false, false, false];
                activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                d.morph = ManaCost::parse("{3}{R}{R}{R}");
            },
        ),
        // Week_wb's loot and Lithoform Engine's spell copy.
        "Nivix Guildmage" => s(
            &[
                "{1}{U}{R}: Draw a card, then discard a card.",
                "{2}{U}{R}: Copy target instant or sorcery spell you control. You may choose new targets for the copy.",
            ],
            |d, _| {
                activated(d, "{1}{U}{R}", false, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
                let instant = Filter { spell_instant_or_sorcery: true, controller: Controller::You, ..SPELL };
                let copy = Effect::CopyTargetSpellYouControl { slot: 0, permanent: false };
                activated(d, "{2}{U}{R}", false, vec![instant], vec![copy]);
            },
        ),
        // Throes of Chaos's cascade.
        "Etherium-Horn Sorcerer" => s(&["{1}{U}{R}: Return this creature to its owner's hand.", "Cascade"], |d, _| {
            activated(d, "{1}{U}{R}", false, vec![], vec![Effect::BounceSelf]);
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        "Vorosh, the Hunter" => s(
            &["Whenever Vorosh deals combat damage to a player, you may pay {2}{G}. If you do, put six +1/+1 counters on Vorosh."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}{G}").expect("cost"));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![pay, Effect::CountersSelf { n: 6 }]);
            },
        ),
        // Afterlife's "its controller creates" (`Who::ControllerOf` names a targeted player too),
        // with Chatterstorm's Squirrel (cap: the shared `squirrel` token has no color set).
        "Acorn Catapult" => s(
            &["{1}, {T}: This artifact deals 1 damage to any target. That permanent's controller or that player creates a 1/1 green Squirrel creature token."],
            |d, t| {
                let e = vec![damage(1, Recipient::Target(0)), Effect::CreateToken { who: Who::ControllerOf(0), def: t.squirrel, n: 1 }];
                activated(d, "{1}", true, vec![Filter::ANY], e);
            },
        ),
        // Squall Line's recipient, at 1, with Excavation's "any player may activate".
        "Squallmonger" => s(
            &["{2}: This creature deals 1 damage to each creature with flying and each player. Any player may activate this ability."],
            |d, _| {
                activated(d, "{2}", false, vec![], vec![damage(1, Recipient::FliersAndEachPlayer)]);
                d.lp_pb.g13_any_player_activates = true;
            },
        ),
        // Blanchwood Armor's scaled aura (per Elf), a reach grant, and pg_d1's graveyard return.
        "Crown of Skemfar" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1 for each Elf you control and has reach.",
                "{2}{G}: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                anthem(d, Scope::Attached, 1, 1, Some(Scale::PerYouControlSubtype("Elf")));
                attached(d, false, 0, 0, Keywords::REACH);
                let n = activated(d, "{2}{G}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        // Morningtide's Light's exile-until-end-step, on an attacker an opponent controls.
        "Mystifying Maze" => s(
            &[
                "{T}: Add {C}.",
                "{4}, {T}: Exile target attacking creature an opponent controls. At the beginning of the next end step, return it to the battlefield tapped under its owner's control.",
            ],
            |d, _| {
                colorless(d);
                let attacker = Filter { attacking: true, ..Filter::CREATURE.controlled_by(Controller::Opponent) };
                activated(d, "{4}", true, vec![attacker], vec![Effect::ExileSlotReturnTappedAtEnd(0)]);
            },
        ),
        _ => None,
    }
}

pub const PRE_RA_SCRIPTED: &[&str] = &[
    "Ravenous Chupacabra",
    "Izzet Chronarch",
    "Merchant of Secrets",
    "Gravedigger",
    "Troll Ascetic",
    "Essence Warden",
    "Moss Diamond",
    "Nantuko Husk",
    "Elderfang Ritualist",
    "Foul Orchard",
    "Golgari Findbroker",
    "Monk Realist",
    "Shadowmage Infiltrator",
    "Nephalia Drownyard",
    "Havenwood Battleground",
    "Vow of Flight",
    "Vow of Wildness",
    "Celestial Force",
    "Unnerve",
    "Grixis Panorama",
    "Pride of the Perfect",
    "Dark Hatchling",
    "Fallen Angel",
    "Molten Slagheap",
    "Mind Flayer",
    "Lhurgoyf",
    "Lumbering Falls",
    "Nemesis of Reason",
    "Memory Erosion",
    "Symbiotic Wurm",
    "Elven Ambush",
    "Elvish Promenade",
    "Imperious Perfect",
    "Eyeblight Cullers",
    "Death Mutation",
    "Twinblade Assassins",
    "Wellwisher",
    "Oni of Wild Places",
    "Creeping Tar Pit",
    "Quandrix Cultivator",
    "Spawnwrithe",
    "Elvish Skysweeper",
    "Lys Alana Huntmaster",
    "Hornet Nest",
    "Desolation Twin",
    "Harald, King of Skemfar",
    "Elvish Rejuvenator",
    "Arcanis the Omnipotent",
    "Orzhov Guildmage",
    "Boros Guildmage",
    "Predator, Flagship",
    "Fists of Ironwood",
    "Evincar's Justice",
    "Akroma's Vengeance",
    "Tergrid's Shadow",
    "Fractured Sanity",
    "Dross Harvester",
    "Crosis's Charm",
    "Golgari Guildmage",
    "Duergar Hedge-Mage",
    "Vela the Night-Clad",
    "Silumgar's Command",
    "Bestial Menace",
    "Attrition",
    "Serendib Sorcerer",
    "Afterlife",
    "Storm Herd",
    "Penumbra Spider",
    "Gargoyle Castle",
    "Gwyllion Hedge-Mage",
    "Ambition's Cost",
    "Furnace Whelp",
    "Selesnya Guildmage",
    "Nevinyrral's Disk",
    "Shriekmaw",
    "Necrogenesis",
    "Biomathematician",
    "Spike Feeder",
    "Creeperhulk",
    "Skemfar Elderhall",
    "Jagged-Scar Archers",
    "Kazandu Tuskcaller",
    "Ezuri, Renegade Leader",
    "Akroma, Angel of Fury",
    "Nivix Guildmage",
    "Etherium-Horn Sorcerer",
    "Vorosh, the Hunter",
    "Acorn Catapult",
    "Squallmonger",
    "Crown of Skemfar",
    "Mystifying Maze",
];
