//! Cards week 12-20, lane WB: the still-unsupported cards of four playgroup decks (Temur Roar,
//! Magda, World Shaper, Jurassic Park), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/week_wb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- World Shaper (Spr3adsh33t) ----
        // As Pernicious Deed's X sweep, the nonland form (planeswalkers and battles included).
        "Gaze of Granite" => s(
            &["Destroy each nonland permanent with mana value X or less."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::DestroyEachMvAtMostX {
                        nonland: true,
                    })],
                )
            },
        ),
        // ---- Magda (Time) ----
        // Maze's End's "Return this ... to its owner's hand" cost; no target and it adds mana, so it's
        // a mana ability (CR 605.1a) that resolves at once, only as a sorcery.
        "Grinning Ignus" => s(
            &["{R}, Return this creature to its owner's hand: Add {C}{C}{R}. Activate only as a sorcery."],
            |d, _| {
                let mana = vec![
                    Effect::AddColorless(2),
                    Effect::AddMana {
                        color: Color::Red,
                        n: 1,
                    },
                ];
                let n = activated(d, "{R}", false, vec![], mana);
                d.activated[n].sorcery = true;
                d.activated[n].lppb_return_self = true;
            },
        ),
        // As Fervor's haste and Sylvan Safekeeper's "Sacrifice a land" cost (the player picks the land).
        "Hammer of Purphoros" => s(
            &[
                "Creatures you control have haste.",
                "{2}{R}, {T}, Sacrifice a land: Create a 3/3 colorless Golem enchantment artifact creature token.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                let golem = Effect::CreateToken { who: Who::You, def: t.grown("golem_3_3_enchantment_artifact"), n: 1 };
                let n = activated(d, "{2}{R}", true, vec![], vec![golem]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        // Landfall on `When::LandYouControlEnters`; the dies trigger as pg_lp_a's "this or another Angel
        // you control dies" (Omnath's last known information deals the damage).
        "Omnath, Locus of Rage" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, create a 5/5 red and green Elemental creature token.",
                "Whenever Omnath or another Elemental you control dies, Omnath deals 3 damage to any target.",
            ],
            |d, t| {
                let elemental = Effect::CreateToken { who: Who::You, def: t.grown("elemental_5_5_red_green"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![elemental]);
                let when = When::ThisOrAnotherYouControlDiesWithSubtype("Elemental");
                on(d, when, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        // ---- Temur Roar (Adam) ----
        // Kicker and the intervening "if it was kicked" as Wanted lane C's kicker ETBs.
        "Verix Bladewing" => s(
            &[
                "Kicker {3}",
                "When Verix Bladewing enters, if it was kicked, create Karox Bladewing, a legendary 4/4 red Dragon creature token with flying.",
            ],
            |d, t| {
                d.kicker = ManaCost::parse("{3}");
                let karox = Effect::CreateToken { who: Who::You, def: t.grown("karox_bladewing"), n: 1 };
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![karox]);
            },
        ),
        // ---- Scions and spellcraft (NL 1319) ----
        // As Orzhov Signet's two-mana ability.
        "Desolate Mire" => s(&["{1}, {T}: Add {W}{B}."], |d, _| two_mana_wb(d)),
        // Typed tapped duals: the land types' mana, as the Triomes.
        "Sunlit Marsh" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::White, Color::Black)),
        "Contaminated Aquifer" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::Blue, Color::Black)),
        "Idyllic Beachfront" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::White, Color::Blue)),
        // Merciless Eviction's creature mode.
        "Final Judgment" => s(&["Exile all creatures."], |d, _| spell(d, vec![], vec![Effect::ExileAllOfType(1)])),
        // Partner with as Sylvia Brightspear's; Highspire Bell-Ringer's second-spell discount.
        "Alisaie Leveilleur" => s(
            &[
                "Partner with Alphinaud Leveilleur",
                "Dualcast \u{2014} The second spell you cast each turn costs {2} less to cast.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Alphinaud Leveilleur"]), SearchTo::Hand)]);
                d.second_spell_discount = 2;
            },
        ),
        // Partner with as above; flurry's "whenever you cast your second spell each turn".
        "Alphinaud Leveilleur" => s(
            &[
                "Partner with Alisaie Leveilleur",
                "Eukrasia \u{2014} Whenever you cast your second spell each turn, draw a card.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Alisaie Leveilleur"]), SearchTo::Hand)]);
                flurry(d, vec![], vec![draw(1)]);
            },
        ),
        // Ward as Gisa's; Rogue's Passage's "can't be blocked this turn" with a +1/+0 pump.
        "Hraesvelgr of the First Brood" => s(
            &[
                "Flying, vigilance, ward {2}",
                "Shiva's Aid \u{2014} When Hraesvelgr enters and whenever you cast a noncreature spell, target creature gets +1/+0 until end of turn and can't be blocked this turn.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
                d.ward = ManaCost::parse("{2}");
                let aid = || {
                    vec![
                        Effect::Pump { slot: 0, power: 1, toughness: 0 },
                        Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE },
                    ]
                };
                on(d, When::Enters, vec![CREATURE], aid());
                on(d, When::YouCastNoncreature, vec![CREATURE], aid());
            },
        ),
        // An Adventure as Realm-Cloaked Giant's; Minor Misstep's mana-value counter.
        "Hypnotic Sprite // Mesmeric Glare" => s(&["Omen: Counter target spell with mana value 3 or less."], |d, _| {
            omen(d, Ability::new(vec![Filter { max_mana_value: Some(3), ..SPELL }], vec![Effect::Counter(0)]));
            d.adventure = true;
        }),
        // As Oblivion Ring's "until this leaves" exile.
        "White Auracite" => s(
            &[
                "When this artifact enters, exile target nonland permanent an opponent controls until this artifact leaves the battlefield.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                d.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        // Ghost Quarter's destroy-and-fetch, then the controller's own optional basic search.
        "Demolition Field" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. That land's controller may search their library for a basic land card, put it onto the battlefield, then shuffle. You may search your library for a basic land card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let effects = vec![
                    Effect::DestroyControllerMayFetchBasic(0),
                    Effect::MayContinue,
                    search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false }),
                ];
                let n = activated(d, "{2}", true, vec![theirs], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- Sultai Arisen (NL 1323 / 1611) ----
        "Stitcher's Supplier" => s(&["When this creature enters or dies, mill three cards."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
            on(d, When::Dies, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
        }),
        "Hedron Crab" => s(
            &["Landfall \u{2014} Whenever a land you control enters, target player mills three cards."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            },
        ),
        // Phyrexian Reclamation's return, on a sacrificed land.
        "Memorial to Folly" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "{2}{B}, {T}, Sacrifice this land: Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(d, "{2}{B}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Nyx Weaver" => s(
            &[
                "At the beginning of your upkeep, mill two cards.",
                "{1}{B}{G}, Exile this creature: Return target card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                let n = activated(d, "{1}{B}{G}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].exile_self = true;
            },
        ),
        // Landfall counters; Survival of the Fittest's "Discard a creature card" cost.
        "Floral Evoker" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on this creature.",
                "{G}, Discard a creature card: Return target land card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{G}", false, vec![land], vec![Effect::ReturnTapped(0)]);
                d.activated[n].discard_creature_card = true;
            },
        ),
        // Inspiration from Beyond's mill-then-return; the pick may be declined ("you may").
        "Grapple with the Past" => s(
            &["Mill three cards, then you may return a creature or land card from your graveyard to your hand."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![Effect::Mill { who: Who::You, n: 3 }, Effect::ReturnFromGraveyard { pick: Pick::CreatureOrLand }],
                )
            },
        ),
        // ---- Sauron (NL 1330) ----
        "Boon of the Wish-Giver" => s(&["Draw four cards.", "Cycling {1}"], |d, _| {
            spell(d, vec![], vec![draw(4)]);
            let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Desolate Lighthouse" => s(&["{T}: Add {C}.", "{1}{U}{R}, {T}: Draw a card, then discard a card."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{1}{U}{R}", true, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
        }),
        // As Riddlekeeper: one trigger per attacking creature; its controller is the active player.
        "Revenge of Ravens" => s(
            &["Whenever a creature attacks you or a planeswalker you control, that creature's controller loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::ActivePlayer, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::LpNCreatureAttacksYou, vec![], drain);
            },
        ),
        // Pathrazer of Ulamog's three-blocker rule; Swampcycling as the typecyclers.
        "Troll of Khazad-d\u{fb}m" => s(
            &["This creature can't be blocked except by three or more creatures.", "Swampcycling {1}"],
            |d, _| {
                d.mana_ext.min_blockers = 3;
                let n = activated(d, "{1}", false, vec![], vec![search(SearchFor::Subtype("Swamp"), SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        // ---- Fae Dominion (NL 1340) ----
        // As Harmonized Crescendo (without convoke).
        "Distant Melody" => s(
            &["Choose a creature type. Draw a card for each permanent you control of that type."],
            |d, _| {
                d.lp_pa.draw_per_chosen_type = true;
                spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::ChooseTypeDrawPerPermanent)]);
            },
        ),
        "Faerie Seer" => s(&["When this creature enters, scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }])
        }),
        "Nightveil Sprite" => s(&["Whenever this creature attacks, surveil 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Surveil { n: 1 }])
        }),
        "Obyra, Dreaming Duelist" => s(&["Whenever another Faerie you control enters, each opponent loses 1 life."], |d, _| {
            on(d, When::AnotherYouControlEntersWithSubtype("Faerie"), vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }])
        }),
        "Repulse" => s(&["Return target creature to its owner's hand.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0), draw(1)])
        }),
        "Reckless Spite" => s(&["Destroy two target nonblack creatures. You lose 5 life."], |d, _| {
            let nonblack = Filter { not_color: Some(2), ..CREATURE };
            spell(
                d,
                vec![nonblack, nonblack],
                vec![Effect::Destroy(0), Effect::Destroy(1), Effect::LoseLife { who: Who::You, n: 5 }],
            )
        }),
        // Burglar Rat's enters; Reprieve's spell bounce as the Adventure.
        "Spellscorn Coven // Take It Back" => s(
            &["When this creature enters, each opponent discards a card.", "Omen: Return target spell to its owner's hand."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                omen(d, Ability::new(vec![SPELL], vec![Effect::BounceSpellOrPermanent(0)]));
                d.adventure = true;
            },
        ),
        // As Tainted Field.
        "Tainted Isle" => s(&["{T}: Add {C}.", "{T}: Add {U} or {B}. Activate only if you control a Swamp."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Blue, Color::Black]) });
            d.colored_mana_only_if_you_control = Some("Swamp");
        }),
        // A Faerie lord; The Great Goblin's "another [subtype] you control dies".
        "Tegwyll, Duke of Splendor" => s(
            &[
                "Other Faeries you control get +1/+1.",
                "Whenever another Faerie you control dies, you draw a card and you lose 1 life.",
            ],
            |d, _| {
                lord(d, "Faerie");
                d.lp_pb.another_dies_subtypes = Some(&["Faerie"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Faerie Formation" => s(&["{3}{U}: Create a 1/1 blue Faerie creature token with flying. Draw a card."], |d, t| {
            let faerie = Effect::CreateToken { who: Who::You, def: t.grown("faerie_1_1_blue_flying"), n: 1 };
            activated(d, "{3}{U}", false, vec![], vec![faerie, draw(1)]);
        }),
        // Lane WA's: storm as Grapeshot's (copies of a spell with no targets).
        "Elemental Eruption" => s(
            &["Create a 4/4 red Dragon Elemental creature token with flying and prowess.", "Storm"],
            |d, t| {
                let def = t.grown("dragon_elemental_4_4_red_flying_prowess");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        // ---- Terra (NL 428) and Triggers (NL 640) ----
        "Geothermal Bog" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::Black, Color::Red)),
        "Sacred Peaks" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::Red, Color::White)),
        // As Thrill of Possibility's discard cost, with flashback.
        "Laughing Mad" => s(
            &["As an additional cost to cast this spell, discard a card.", "Draw two cards.", "Flashback {3}{R}"],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Discard);
                d.flashback = ManaCost::parse("{3}{R}");
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Priest of Ancient Lore" => s(&["When this creature enters, you gain 1 life and draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)])
        }),
        "For the Emperor!" => s(&["Creatures you control get +2/+2 and gain vigilance and lifelink until end of turn."], |d, _| {
            let keywords = Keywords::VIGILANCE.with(Keywords::LIFELINK);
            let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 2 };
            spell(d, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords }]);
        }),
        // The O-Ring family: exiled until the source leaves the battlefield.
        "Banisher Priest" => s(
            &["When this creature enters, exile target creature an opponent controls until this creature leaves the battlefield."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        "Prison Realm" => s(
            &[
                "When this enchantment enters, exile target creature or planeswalker an opponent controls until this enchantment leaves the battlefield.",
                "When this enchantment enters, scry 1.",
            ],
            |d, _| {
                let target = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![target], vec![Effect::ExileUntilSourceLeaves(0)]);
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
            },
        ),
        "Journey to Oblivion" => s(
            &[
                "This spell costs {1} less to cast for each creature in your party.",
                "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPdPerPartyMember);
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Static Net" => s(
            &[
                "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield.",
                "When this enchantment enters, you gain 2 life and create a tapped Powerstone token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::LaneLpPa(LpPaEffect::TokenTapped(t.powerstone))]);
            },
        ),
        "Phyrexia's Core" => s(&["{T}: Add {C}.", "{1}, {T}, Sacrifice an artifact: You gain 1 life."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "{1}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            d.activated[n].sacrifice_artifact = true;
        }),
        // As the Keyrunes.
        "Thunder Totem" => s(
            &["{T}: Add {W}.", "{1}{W}{W}: This artifact becomes a 2/2 white Spirit artifact creature with flying and first strike until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::White]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Spirit"],
                    keywords: Keywords::FLYING.with(Keywords::FIRST_STRIKE),
                    colors: Some([true, false, false, false, false]),
                    artifact: true,
                    all_creature_types: false,
                };
                activated(d, "{1}{W}{W}", false, vec![], vec![animate]);
            },
        ),
        "Sleeper Dart" => s(
            &["When this artifact enters, draw a card.", "{T}, Sacrifice this artifact: Target creature doesn't untap during its controller's next untap step."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let skip = Effect::LaneLpPd(bolt_core::LpPdEffect::SkipNextUntap(0));
                let n = activated(d, "", true, vec![CREATURE], vec![skip]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Claim Jumper's fetch: a search that finds nothing covers "you may".
        "Knight of the White Orchid" => s(
            &["When this creature enters, if an opponent controls more lands than you, you may search your library for a Plains card, put it onto the battlefield, then shuffle."],
            |d, _| white_orchid(d, false),
        ),
        "Space Marine Scout" => s(
            &["Concealed Position \u{2014} When this creature enters, if an opponent controls more lands than you, you may search your library for a Plains card, put it onto the battlefield tapped, then shuffle."],
            |d, _| white_orchid(d, true),
        ),
        "Knight Paladin" => s(
            &["Rapid-fire Battle Cannon \u{2014} When this Vehicle enters, it deals 4 damage to each opponent.", "Crew 1"],
            |d, _| {
                on(d, When::Enters, vec![], vec![damage(4, Recipient::EachOpponent)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        "Angel of Invention" => s(&["Fabricate 2", "Other creatures you control get +1/+1."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Fabricate { n: 2, servo: t.servo }]);
            static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
            let s = d.statics.last_mut().expect("just added");
            (s.power, s.toughness) = (1, 1);
        }),
        // Trigger 2 is the reflexive "when you do", as the Go-Shintai.
        "Terra, Herald of Hope" => s(
            &[
                "Trance \u{2014} At the beginning of combat on your turn, mill two cards. Terra gains flying until end of turn.",
                "Whenever Terra deals combat damage to a player, you may pay {2}. When you do, return target creature card with power 3 or less from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                let trance = vec![Effect::Mill { who: Who::You, n: 2 }, Effect::GrantSelf { keywords: Keywords::FLYING }];
                on(d, When::BeginCombatYourTurn, vec![], trance);
                let two = ManaCost::parse("{2}").expect("a mana cost");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::MayPay(two), Effect::Reflexive(2)]);
                let small = Filter { creature_max_power: Some(3), ..graveyard_cards(true, Controller::You) };
                on(d, When::Never, vec![small], vec![Effect::ReanimateTapped(0)]);
            },
        ),
        // As Ghostly Pilferer's untap trigger and discard cost.
        "Key to the City" => s(
            &[
                "{T}, Discard a card: Up to one target creature can't be blocked this turn.",
                "Whenever this artifact becomes untapped, you may pay {2}. If you do, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                d.activated[n].discard_cost = true;
                d.activated[n].ability.min_targets = Some(0); // "up to one"
                let two = ManaCost::parse("{2}").expect("a mana cost");
                on(d, When::BecomesUntapped, vec![], vec![Effect::MayPay(two), draw(1)]);
            },
        ),
        // As Mystic Sanctuary.
        "Idyllic Grange" => s(
            &[
                "This land enters tapped unless you control three or more other Plains.",
                "When this land enters untapped, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::White]));
                d.mana_ext.enters_tapped_unless_other_subtype = Some(("Plains", 3));
                on(d, When::EntersUntapped, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Animal Sanctuary" => s(
            &["{T}: Add {C}.", "{2}, {T}: Put a +1/+1 counter on target Bird, Cat, Dog, Goat, Ox, or Snake."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let animal = Filter { subtypes_any: &["Bird", "Cat", "Dog", "Goat", "Ox", "Snake"], ..CREATURE };
                activated(d, "{2}", true, vec![animal], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Urza's Factory" => s(
            &["{T}: Add {C}.", "{7}, {T}: Create a 2/2 colorless Assembly-Worker artifact creature token."],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let worker = t.grown("assembly_worker_2_2_artifact");
                activated(d, "{7}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: worker, n: 1 }]);
            },
        ),
        // Unearth as Perennial Behemoth's.
        "Priest of Fell Rites" => s(
            &[
                "{T}, Pay 3 life, Sacrifice this creature: Return target creature card from your graveyard to the battlefield. Activate only as a sorcery.",
                "Unearth {3}{W}{B}",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].life = 3;
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
                let n = activated(d, "{3}{W}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- Algebra (NL 471) and Quandrix Unlimited (NL 1317) ----
        "Tangled Islet" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::Green, Color::Blue)),
        // As the other Turbulent lands.
        "Turbulent Wilderness" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            d.gr_pc.enters_tapped_unless_opponents_lands = 8;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
        }),
        "Paradox Gardens" => s(
            &["This land enters tapped.", "{T}: Add {G} or {U}.", "{2}{G}{U}, {T}: Surveil 1."],
            |d, _| {
                tapped_dual(d, Color::Green, Color::Blue);
                activated(d, "{2}{G}{U}", true, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Quandrix Campus" => s(&["This land enters tapped.", "{T}: Add {G} or {U}.", "{4}, {T}: Scry 1."], |d, _| {
            tapped_dual(d, Color::Green, Color::Blue);
            activated(d, "{4}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Eureka Moment" => s(&["Draw two cards. You may put a land card from your hand onto the battlefield."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::MayPutLandFromHand])
        }),
        "Primal Might" => s(
            &["Target creature you control gets +X/+X until end of turn. Then it fights up to one target creature you don't control."],
            |d, _| {
                let pump = Effect::PumpXXAndGrant { slot: 0, keywords: Keywords::NONE };
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![pump, Effect::FightBetween { a: 0, b: 1 }]);
                d.spell.as_mut().expect("just set").min_targets = Some(1); // "up to one" (CR 115.1)
            },
        ),
        "Decisive Denial" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Target creature you control fights target creature you don't control.",
                "\u{2022} Counter target noncreature spell unless its controller pays {3}.",
            ],
            |d, _| {
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]),
                        Ability::new(vec![noncreature], vec![Effect::CounterUnlessPays(0, 3, 3)]),
                    ],
                )
            },
        ),
        "Quandrix Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Counter target spell unless its controller pays {2}.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Target creature has base power and toughness 5/5 until end of turn.",
            ],
            |d, _| {
                let enchantment = Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 2)]),
                        Ability::new(vec![enchantment], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::BasePtEot { slot: 0, power: 5, toughness: 5 }]),
                    ],
                )
            },
        ),
        "Entrancing Melody" => s(&["Gain control of target creature with mana value X."], |d, _| {
            spell(d, vec![Filter { mana_value_is_x: true, ..CREATURE }], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))])
        }),
        // ---- Wakanda Forever (NL 1333) and Avengers Assemble (NL 1630) ----
        "Rip Apart" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Rip Apart deals 3 damage to target creature or planeswalker.",
                "\u{2022} Destroy target artifact or enchantment.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![damage(3, Recipient::Target(0))]),
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                    ],
                )
            },
        ),
        "Panther Robot" => s(&["Affinity for artifacts"], |d, _| d.reduction = Some(Reduction::PerArtifactYouControl)),
        "Professor Hulk" => s(&["Whenever Professor Hulk deals combat damage to a player, draw that many cards."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::DrawAmount])
        }),
        "Mind's Eye" => s(&["Whenever an opponent draws a card, you may pay {1}. If you do, draw a card."], |d, _| {
            let one = ManaCost::parse("{1}").expect("a mana cost");
            on(d, When::OpponentDraws, vec![], vec![Effect::MayPay(one), draw(1)]);
        }),
        "Black Widow, Agile Avenger" => s(
            &["Whenever an opponent draws their second card each turn, put a +1/+1 counter on Black Widow and you draw a card."],
            |d, _| on(d, When::OpponentDrawsSecond, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]),
        ),
        "Jarvis, Earth's Mightiest Butler" => s(&["Whenever you cast a Hero spell, draw a card."], |d, _| {
            on(d, When::YouCastSubtype("Hero"), vec![], vec![draw(1)])
        }),
        "Falcon and Redwing" => s(
            &["Whenever Falcon and Redwing deal combat damage to a player, create that many 1/1 white Bird creature tokens with flying, then put a +1/+1 counter on Falcon and Redwing."],
            |d, t| {
                let birds = Effect::CreateTokensAmount { def: t.grown("bird_1_1_white_flying") };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![birds, Effect::CountersSelf { n: 1 }]);
            },
        ),
        "The Great Mound" => s(&["{T}: Add {C}.", "{3}, {T}: Create a tapped Vibranium token.", "{6}, {T}: Draw a card."], |d, t| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let vibranium = Effect::LaneLpPa(LpPaEffect::TokenTapped(t.grown("vibranium")));
            activated(d, "{3}", true, vec![], vec![vibranium]);
            activated(d, "{6}", true, vec![], vec![draw(1)]);
        }),
        "Vibranium Mining Mech" => s(
            &[
                "Whenever this Vehicle enters or attacks, create a tapped Vibranium token.",
                "{2}: This Vehicle gets +1/+0 until end of turn.",
                "Crew 2",
            ],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::LaneLpPa(LpPaEffect::TokenTapped(t.grown("vibranium")))]);
                }
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Trading Post" => s(
            &[
                "{1}, {T}, Discard a card: You gain 4 life.",
                "{1}, {T}, Pay 1 life: Create a 0/1 white Goat creature token.",
                "{1}, {T}, Sacrifice a creature: Return target artifact card from your graveyard to your hand.",
                "{1}, {T}, Sacrifice an artifact: Draw a card.",
            ],
            |d, t| {
                let n = activated(d, "{1}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
                d.activated[n].discard_cost = true;
                let n = activated(d, "{1}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goat, n: 1 }]);
                d.activated[n].life = 1;
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{1}", true, vec![artifact_card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_creature = true;
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        // ---- Lane WA's token parks ----
        "Deeproot Waters" => s(
            &["Whenever you cast a Merfolk spell, create a 1/1 blue Merfolk creature token with hexproof."],
            |d, t| {
                let merfolk = Effect::CreateToken { who: Who::You, def: t.grown("merfolk_1_1_blue_hexproof"), n: 1 };
                on(d, When::YouCastSubtype("Merfolk"), vec![], vec![merfolk]);
            },
        ),
        "Chivalric Alliance" => s(
            &[
                "Whenever you attack with two or more creatures, draw a card.",
                "{2}, Discard a card: Create a 2/2 white and blue Knight creature token with vigilance.",
            ],
            |d, t| {
                on(d, When::YouAttackWithAtLeast(2), vec![], vec![draw(1)]);
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_blue_vigilance"), n: 1 };
                let n = activated(d, "{2}", false, vec![], vec![knight]);
                d.activated[n].discard_cost = true;
            },
        ),
        "Xerex Strobe-Knight" => s(
            &["{T}: Create a 2/2 white and blue Knight creature token with vigilance. Activate only if you've cast two or more spells this turn."],
            |d, t| {
                let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_blue_vigilance"), n: 1 };
                let n = activated(d, "", true, vec![], vec![knight]);
                d.activated[n].lpa_only_if = Some(Condition::CastTwoSpellsThisTurn);
            },
        ),
        // As Verix Bladewing's kicked enter.
        "Josu Vess, Lich Knight" => s(
            &[
                "Kicker {5}{B}",
                "When Josu Vess enters, if he was kicked, create eight 2/2 black Zombie Knight creature tokens with menace.",
            ],
            |d, t| {
                d.kicker = ManaCost::parse("{5}{B}");
                let knights = Effect::CreateToken { who: Who::You, def: t.grown("zombie_knight_2_2_black_menace"), n: 8 };
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![knights]);
            },
        ),
        "Madame Hydra" => s(
            &["Whenever you cast a Villain spell, create a 2/1 black Villain creature token with menace."],
            |d, t| {
                let villain = Effect::CreateToken { who: Who::You, def: t.grown("villain_2_1_black_menace"), n: 1 };
                on(d, When::YouCastSubtype("Villain"), vec![], vec![villain]);
            },
        ),
        "Red Ghost, Intangible Genius" => s(
            &[
                "Ward {2}",
                "Red Ghost can't be blocked.",
                "Whenever you draw your second card each turn, create a 3/3 red Ape Villain creature token with haste.",
            ],
            |d, t| {
                d.ward = ManaCost::parse("{2}");
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let ape = Effect::CreateToken { who: Who::You, def: t.grown("ape_villain_3_3_red_haste"), n: 1 };
                on(d, When::YouDrawSecond, vec![], vec![ape]);
            },
        ),
        "Call the Bloodline" => s(
            &["{1}, Discard a card: Create a 1/1 black Vampire Knight creature token with lifelink. Activate only once each turn."],
            |d, t| {
                let vampire = Effect::CreateToken { who: Who::You, def: t.grown("vampire_knight_1_1_black_lifelink"), n: 1 };
                let n = activated(d, "{1}", false, vec![], vec![vampire]);
                d.activated[n].discard_cost = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Scuttletide" => s(
            &[
                "{1}, Discard a card: Create a 0/3 blue Crab creature token.",
                "Delirium \u{2014} Crabs you control get +1/+1 as long as there are four or more card types among cards in your graveyard.",
            ],
            |d, t| {
                let crab = Effect::CreateToken { who: Who::You, def: t.grown("crab_0_3_blue"), n: 1 };
                let n = activated(d, "{1}", false, vec![], vec![crab]);
                d.activated[n].discard_cost = true;
                // "Other" excludes only the source, an enchantment: every Crab you control.
                static_on(d, Scope::OtherYourSubtype("Crab"), false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (1, 1);
                s.condition = Some(StaticCondition::LpPbDelirium);
            },
        ),
        _ => None,
    }
}

/// "{1}, {T}: Add {W}{B}." (Desolate Mire), as the Signets.
fn two_mana_wb(d: &mut CardDef) {
    d.paid_mana = Some((
        ManaCost::parse("{1}").expect("a mana cost"),
        [ManaSource::of(&[Color::White]), ManaSource::of(&[Color::Black])],
    ));
}

/// "When this creature enters, if an opponent controls more lands than you, you may search your
/// library for a Plains card, put it onto the battlefield [tapped], then shuffle."
fn white_orchid(d: &mut CardDef, tapped: bool) {
    let plains = SearchFor::LandTypes {
        types: land_types(&["Plains"]),
        basic: false,
    };
    let fetch = search(plains, SearchTo::Battlefield { tapped });
    conditional(
        d,
        When::Enters,
        Condition::OpponentControlsMoreLands,
        vec![],
        vec![fetch],
    );
}

/// A two-type land that enters tapped ("({T}: Add {a} or {b}.)" is reminder text).
fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

pub const WEEK_WB_SCRIPTED: &[&str] = &[
    "Gaze of Granite",
    "Grinning Ignus",
    "Hammer of Purphoros",
    "Omnath, Locus of Rage",
    "Verix Bladewing",
    "Desolate Mire",
    "Sunlit Marsh",
    "Contaminated Aquifer",
    "Idyllic Beachfront",
    "Final Judgment",
    "Alisaie Leveilleur",
    "Alphinaud Leveilleur",
    "Hraesvelgr of the First Brood",
    "Hypnotic Sprite // Mesmeric Glare",
    "White Auracite",
    "Demolition Field",
    "Stitcher's Supplier",
    "Hedron Crab",
    "Memorial to Folly",
    "Nyx Weaver",
    "Floral Evoker",
    "Grapple with the Past",
    "Boon of the Wish-Giver",
    "Desolate Lighthouse",
    "Revenge of Ravens",
    "Troll of Khazad-d\u{fb}m",
    "Distant Melody",
    "Faerie Seer",
    "Nightveil Sprite",
    "Obyra, Dreaming Duelist",
    "Repulse",
    "Reckless Spite",
    "Spellscorn Coven // Take It Back",
    "Tainted Isle",
    "Tegwyll, Duke of Splendor",
    "Faerie Formation",
    "Elemental Eruption",
    "Geothermal Bog",
    "Sacred Peaks",
    "Laughing Mad",
    "Priest of Ancient Lore",
    "For the Emperor!",
    "Banisher Priest",
    "Prison Realm",
    "Journey to Oblivion",
    "Static Net",
    "Phyrexia's Core",
    "Thunder Totem",
    "Sleeper Dart",
    "Knight of the White Orchid",
    "Space Marine Scout",
    "Knight Paladin",
    "Angel of Invention",
    "Terra, Herald of Hope",
    "Key to the City",
    "Idyllic Grange",
    "Animal Sanctuary",
    "Urza's Factory",
    "Priest of Fell Rites",
    "Tangled Islet",
    "Turbulent Wilderness",
    "Paradox Gardens",
    "Quandrix Campus",
    "Eureka Moment",
    "Primal Might",
    "Decisive Denial",
    "Quandrix Charm",
    "Entrancing Melody",
    "Rip Apart",
    "Panther Robot",
    "Professor Hulk",
    "Mind's Eye",
    "Black Widow, Agile Avenger",
    "Jarvis, Earth's Mightiest Butler",
    "Falcon and Redwing",
    "The Great Mound",
    "Vibranium Mining Mech",
    "Trading Post",
    "Deeproot Waters",
    "Chivalric Alliance",
    "Xerex Strobe-Knight",
    "Josu Vess, Lich Knight",
    "Madame Hydra",
    "Red Ghost, Intangible Genius",
    "Call the Bloodline",
    "Scuttletide",
];
