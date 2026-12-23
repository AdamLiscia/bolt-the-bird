//! Cards push 3, lane L2: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l2.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The retarget as Deflecting Swat's (pg_grow_r11_pc); "one or two target creatures" as Vic
        // Fontaine's two same-filter slots (one word, CR 115.3).
        "Untimely Malfunction" => s(
            &[
                "Choose one —",
                "• Destroy target artifact.",
                "• Change the target of target spell or ability with a single target.",
                "• One or two target creatures can't block this turn.",
            ],
            |d, _| {
                let one = Filter { single_target: true, abilities: true, ..SPELL };
                let k = Keywords::CANT_BLOCK;
                let mut cant_block = Ability::new(
                    vec![CREATURE; 2],
                    vec![Effect::Grant { slot: 0, keywords: k }, Effect::Grant { slot: 1, keywords: k }],
                );
                cant_block.min_targets = Some(1);
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![one], vec![Effect::ChangeTheTarget(0)]),
                        cant_block,
                    ],
                );
            },
        ),
        // Response as Razorgrass Ambush; Resurgence as Relentless Assault plus Crash Through's grant.
        "Response // Resurgence" => s(
            &[
                "Response deals 5 damage to target attacking or blocking creature.",
                "Split: Creatures you control gain first strike and vigilance until end of turn. After this main phase, there is an additional combat phase followed by an additional main phase.",
            ],
            |d, _| {
                let f = Filter { in_combat: true, ..CREATURE };
                spell(d, vec![f], vec![damage(5, Recipient::Target(0))]);
                let k = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE);
                omen(d, Ability::new(vec![], vec![Effect::GrantAll { who: Who::You, keywords: k }, Effect::AdditionalCombatAndMain]));
            },
        ),
        // The Food ability as the Food token's; the shuffle as Worldspine Wurm's.
        "Lembas" => s(
            &[
                "When this artifact enters, scry 1, then draw a card.",
                "{2}, {T}, Sacrifice this artifact: You gain 3 life.",
                "When this artifact is put into a graveyard from the battlefield, its owner shuffles it into their library.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }, draw(1)]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ShuffleSourceFromGraveyardIntoLibrary]);
            },
        ),
        "Eloise, Nephalia Sleuth" => s(
            &["Whenever another creature you control dies, investigate.", "Whenever you sacrifice a token, surveil 1."],
            |d, t| {
                on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                on(d, When::YouSacrificeToken, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        // As Deranged Hermit's Squirrel anthem (anyone's Slivers, this one too).
        "Bonesplitter Sliver" => s(&["All Sliver creatures get +2/+0."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::NONE);
            d.statics.last_mut().expect("the Sliver static").power = 2;
        }),
        // The energy as Aether Hub's; the bounce as Palinchron's.
        "Aethertide Whale" => s(
            &["When this creature enters, you get six {E} .", "Pay {E}{E}{E}{E}: Return this creature to its owner's hand."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Energy(6)]);
                let n = activated(d, "", false, vec![], vec![Effect::BounceSelf]);
                d.activated[n].lppa_energy = 4;
            },
        ),
        // As Pongify's destroy, Doom Blade's filter.
        "Seal of Doom" => s(&["Sacrifice this enchantment: Destroy target nonblack creature. It can't be regenerated."], |d, _| {
            let nonblack = Filter { not_color: Some(2), ..CREATURE };
            let n = activated(d, "", false, vec![nonblack], vec![Effect::DestroyNoRegen(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Naya Charm's return, with the creature-or-land filter (Teeming Dragonstorm).
        "Pulse of Murasa" => s(
            &["Return target creature or land card from a graveyard to its owner's hand. You gain 6 life."],
            |d, _| {
                let card = Filter { creature_or_land: true, ..graveyard_cards(false, Controller::Any) };
                spell(d, vec![card], vec![Effect::Bounce(0), Effect::GainLife { who: Who::You, n: 6 }]);
            },
        ),
        "Path to the World Tree" => s(
            &[
                "When this enchantment enters, search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{2}{W}{U}{B}{R}{G}, Sacrifice this enchantment: You gain 2 life and draw two cards. Target opponent loses 2 life. This enchantment deals 2 damage to up to one target creature. You create a 2/2 green Bear creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let effects = vec![
                    Effect::GainLife { who: Who::You, n: 2 },
                    draw(2),
                    Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 },
                    damage(2, Recipient::Target(1)),
                    Effect::CreateToken { who: Who::You, def: t.bear, n: 1 },
                ];
                let n = activated(d, "{2}{W}{U}{B}{R}{G}", false, vec![opponent, CREATURE], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].ability.min_targets = Some(1);
            },
        ),
        // Inalla's copy (lane PA), once for each of up to two creatures you don't control.
        "Hate Mirage" => s(
            &["Choose up to two target creatures you don't control. For each of those creatures, create a token that's a copy of that creature. Those tokens gain haste. Exile them at the beginning of the next end step."],
            |d, _| {
                let copies = (0..2).map(|k| Effect::LaneLpPa(bolt_core::LpPaEffect::CopyTokenHasteExileAtEnd(k))).collect();
                let mut a = Ability::new(vec![OPP_CREATURE; 2], copies);
                a.min_targets = Some(0);
                d.spell = Some(a);
            },
        ),
        // Filigree Attendant's power; crew as pg_d2's Crew 2 Vehicle.
        "Brotherhood Vertibird" => s(&["Brotherhood Vertibird's power is equal to the number of artifacts you control.", "Crew 2"], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("the power static");
            (st.power, st.scale) = (1, Some(Scale::PerArtifactYouControl));
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
        }),
        // The trigger as week_wa's becomes-tapped drain; the exile as Dreg Recycler's, up to one.
        "Mistmeadow Vanisher" => s(
            &["Whenever this creature becomes tapped, exile up to one target nonland, nontoken permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step."],
            |d, _| {
                let f = Filter { nontoken: true, controller: Controller::Any, ..OPP_NONLAND };
                let mut a = Ability::new(vec![f], vec![Effect::Flicker(0)]);
                a.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::BecomesTapped, ability: a });
            },
        ),
        _ => None,
    }
}

pub const W3_L2_SCRIPTED: &[&str] = &[
    "Untimely Malfunction",
    "Response // Resurgence",
    "Lembas",
    "Eloise, Nephalia Sleuth",
    "Bonesplitter Sliver",
    "Aethertide Whale",
    "Seal of Doom",
    "Pulse of Murasa",
    "Path to the World Tree",
    "Hate Mirage",
    "Brotherhood Vertibird",
    "Mistmeadow Vanisher",
];
