//! Card scripts: the rules text the engine implements, card by card, as effect-language data.
//!
//! Each script lists the exact ability lines it implements (reminder text removed). A card is
//! supported only when its scripts and keywords account for every line, and a test checks each
//! script's lines against the Scryfall text, so a script can't drift from its card.

use bolt_core::effect::{
    Ability, Condition, Controller, Effect, Filter, Recipient, Scope, SearchFor, SearchTo, Static,
    StaticCondition, Trigger, When, Who,
};
use bolt_core::effect::{EmblemKind, Scale};
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::{
    Activated, Behold, CardDef, Color, ExtraCost, Keywords, LookRest, LookTo, ManaCost, ManaSource, Pick,
    Reduction, Stage, Types,
};

/// Token definitions, appended after the 286 cards. Indices are [`Tokens`] fields.
pub fn token_defs() -> Vec<CardDef> {
    let token = |name: &str, sub: &str, p, t, k| {
        let mut d = CardDef::creature(name, "", p, t, k);
        d.token = true;
        d.subtypes = sub.split(' ').map(String::from).collect();
        d
    };
    let mut defs = vec![
        token("Insect", "Insect", 1, 1, Keywords::FLYING),
        token("Knight", "Knight", 3, 3, Keywords::NONE),
        token("Cat", "Cat", 1, 1, Keywords::NONE),
        token("Dragon", "Dragon", 4, 4, Keywords::FLYING),
        token("Soldier", "Soldier", 1, 1, Keywords::NONE),
        {
            // "1/1 green Elf Warrior creature token" (Elfsworn Giant, Wolverine Riders, Lathril).
            // Rhys the Redeemed's is green and white: it shares this one (known gap).
            let mut t = token("Elf Warrior", "Elf Warrior", 1, 1, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        token("Human", "Human", 1, 1, Keywords::NONE),
        token("Rabbit", "Rabbit", 1, 1, Keywords::NONE),
        food(),
        treasure(),
        token("Faerie", "Faerie", 1, 1, Keywords::FLYING),
        token("Goblin", "Goblin", 1, 1, Keywords::NONE),
        token("Dragon", "Dragon", 5, 5, Keywords::FLYING),
        {
            let mut scion = token("Scion of the Deep", "Octopus", 8, 8, Keywords::NONE);
            scion.types.legendary = true;
            scion
        },
        {
            // Sylvan Scavenging, Gourmand's Talent: "a 3/3 green Raccoon creature token".
            let mut t = token("Raccoon", "Raccoon", 3, 3, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        token("Koma's Coil", "Serpent", 3, 3, Keywords::NONE),
        token("Drake", "Drake", 2, 2, Keywords::FLYING),
        {
            // "a 1/1 white Spirit creature token with flying" (every maker that uses this slot).
            let mut t = token("Spirit", "Spirit", 1, 1, Keywords::FLYING);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // "a 1/1 blue Fish creature token" (Fishing Pole, Fountainport).
            let mut t = token("Fish", "Fish", 1, 1, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t
        },
        black(token("Rat", "Rat", 1, 1, Keywords::NONE)), // "1/1 black Rat" (every maker, CR 111.4)
        black(token("Zombie", "Zombie", 2, 2, Keywords::NONE)), // "2/2 black Zombie" (every maker)
        token("Ninja", "Ninja", 2, 1, Keywords::NONE),
        token("Cat", "Cat", 2, 2, Keywords::NONE),
        token("Warrior", "Warrior", 1, 1, Keywords::NONE), // Tarkir's mobilize tokens (red)
        token("Spirit", "Spirit", 0, 0, Keywords::NONE),   // endure: made N/N with counters
        token("Bird", "Bird", 1, 1, Keywords::FLYING),
        token("Zombie Druid", "Zombie Druid", 2, 2, Keywords::NONE),
        token("Elephant", "Elephant", 5, 5, Keywords::NONE),
        token("Soldier", "Soldier", 2, 2, Keywords::NONE),
        token("Spirit", "Spirit", 1, 1, Keywords::NONE), // Revival of the Ancestors' white Spirits
        {
            // A 1/1 white Monk with prowess (Jeskai Revelation).
            let mut monk = token("Monk", "Monk", 1, 1, Keywords::NONE);
            on(
                &mut monk,
                When::YouCastNoncreature,
                vec![],
                vec![Effect::PumpSelf {
                    power: 1,
                    toughness: 1,
                }],
            );
            monk
        },
        {
            // Dragonbroods' Relic: "a 4/4 Dragon creature token named Reliquary Dragon that's all
            // colors. It has flying, lifelink, and 'When this token enters, it deals 3 damage to any
            // target.'"
            let mut d = token(
                "Reliquary Dragon",
                "Dragon",
                4,
                4,
                Keywords::FLYING.with(Keywords::LIFELINK),
            );
            d.colors = [true; 5];
            on(
                &mut d,
                When::Enters,
                vec![Filter::ANY],
                vec![damage(3, Recipient::Target(0))],
            );
            d
        },
        token("Beast", "Beast", 3, 3, Keywords::NONE), // Beast Within's green 3/3
        token("Human Soldier", "Human Soldier", 1, 1, Keywords::NONE), // Bastion of Remembrance
        {
            // Blade Splicer: "a 3/3 colorless Phyrexian Golem artifact creature token".
            let mut golem = token("Phyrexian Golem", "Phyrexian Golem", 3, 3, Keywords::NONE);
            golem.types.artifact = true;
            golem
        },
        token("Elephant", "Elephant", 3, 3, Keywords::NONE), // Generous Gift's green 3/3
        token("Beast", "Beast", 4, 4, Keywords::NONE),       // Rampaging Baloths' green 4/4
        token("Frog Lizard", "Frog Lizard", 3, 3, Keywords::NONE), // Rapid Hybridization
        token("Squirrel", "Squirrel", 1, 1, Keywords::NONE), // Chatterstorm
        token("Spider", "Spider", 1, 2, Keywords::REACH),    // Arasta of the Endless Web
        {
            // Thopter Engineer: "a 1/1 colorless Thopter artifact creature token with flying".
            let mut thopter = token("Thopter", "Thopter", 1, 1, Keywords::FLYING);
            thopter.types.artifact = true;
            thopter
        },
        token("Storm Crow", "Bird", 1, 2, Keywords::FLYING), // Murmuration's blue Birds
        token("Squid", "Squid", 1, 1, Keywords::ISLANDWALK), // Chasm Skulker
        token("Citizen", "Citizen", 1, 1, Keywords::NONE),   // Boss's Chauffeur
        token("Eldrazi", "Eldrazi", 10, 10, Keywords::NONE), // Idol of Oblivion
        token("Illusion", "Illusion", 0, 0, Keywords::NONE), // Skyclave Apparition's X/X
        token("Saproling", "Saproling", 1, 1, Keywords::NONE), // Tendershoot Dryad
        {
            // Garruk, Cursed Huntsman: "2/2 black and green Wolf creature tokens with \"When this
            // token dies, put a loyalty counter on each Garruk you control.\""
            let mut wolf = token("Wolf", "Wolf", 2, 2, Keywords::NONE);
            on(
                &mut wolf,
                When::Dies,
                vec![],
                vec![Effect::LoyaltyEachYouControlSubtype("Garruk")],
            );
            wolf
        },
        {
            // Beledros Witherbloom: a 1/1 black and green Pest with "When this token dies, you gain 1 life."
            let mut pest = token("Pest", "Pest", 1, 1, Keywords::NONE);
            on(
                &mut pest,
                When::Dies,
                vec![],
                vec![Effect::GainLife { who: Who::You, n: 1 }],
            );
            pest
        },
        {
            // Octomancer's gift: "an 8/8 blue Octopus creature token".
            let mut t = token("Octopus", "Octopus", 8, 8, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t
        },
        token("Elemental", "Elemental", 4, 4, Keywords::FLYING), // Hoofprints of the Stag: white 4/4
        token("Dinosaur Beast", "Dinosaur Beast", 0, 0, Keywords::TRAMPLE), // Quartzwood Crasher's X/X
        {
            // "a 0/1 green Plant creature token" (Avenger of Zendikar, Nissa, The Necrobloom).
            let mut t = token("Plant", "Plant", 0, 1, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        token("Insect", "Insect", 1, 1, Keywords::NONE), // Scute Swarm's green 1/1
        token("Badger", "Badger", 3, 3, Keywords::NONE), // Greensleeves
        {
            // Wrenn and Seven: "a green Treefolk creature token with reach and 'This token's power and
            // toughness are each equal to the number of lands you control.'"
            let mut t = token("Treefolk", "Treefolk", 0, 0, Keywords::REACH);
            t.pt_lands = true;
            t
        },
        token("Bird", "Bird", 2, 2, Keywords::FLYING), // Swan Song's blue 2/2
        {
            // Awaken the Woods: "1/1 green Forest Dryad land creature" (a Forest: "{T}: Add {G}").
            let mut t = token("Forest Dryad", "Dryad", 1, 1, Keywords::NONE);
            t.types.land = true;
            t.subtypes = vec!["Forest".to_string(), "Dryad".to_string()];
            t.mana = Some(ManaSource::of(&[Color::Green]));
            t
        },
        {
            // Nissa, Sage Animist: "Ashaya, the Awoken World, a legendary 4/4 green Elemental".
            let mut t = token("Ashaya, the Awoken World", "Elemental", 4, 4, Keywords::NONE);
            t.types.legendary = true;
            t
        },
        token("Wurm", "Wurm", 5, 5, Keywords::TRAMPLE), // Worldspine Wurm's green 5/5s
        token("Satyr", "Satyr", 2, 2, Keywords::HASTE), // Xenagos, the Reveler's red and green 2/2
        token("Pegasus", "Pegasus", 2, 2, Keywords::FLYING), // Archon of Sun's Grace's white 2/2
        token("Spirit", "Spirit", 3, 1, Keywords::FLYING), // Ghostly Dancers' white 3/1
        token("Phyrexian Beast", "Phyrexian Beast", 4, 4, Keywords::NONE), // Ezuri's Predation's green 4/4s
        {
            // Black Market Connections: "a 3/2 colorless Shapeshifter creature token with changeling".
            let mut t = token("Shapeshifter", "Shapeshifter", 3, 2, Keywords::NONE);
            t.changeling = true;
            t
        },
        clue(),
        {
            // "a 0/1 colorless Eldrazi Spawn creature token with 'Sacrifice this token: Add {C}.'"
            let mut t = token("Eldrazi Spawn", "Eldrazi Spawn", 0, 1, Keywords::NONE);
            t.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            t.sac_for_mana = true;
            t.mana_ext.sac_mana_no_tap = true;
            t
        },
        token("Spawn", "Spawn", 3, 3, Keywords::NONE), // Magnus the Red's red 3/3
        {
            // Freyalise: "a 1/1 green Elf Druid creature token with '{T}: Add {G}.'"
            let mut t = token("Elf Druid", "Elf Druid", 1, 1, Keywords::NONE);
            t.mana = Some(ManaSource::of(&[Color::Green]));
            t
        },
        token("Frog", "Frog", 1, 1, Keywords::NONE), // Quina's green 1/1
        {
            // Crested Sunmare: "a 5/5 white Horse creature token".
            let mut t = token("Horse", "Horse", 5, 5, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // Dawn of Hope: "a 1/1 white Soldier creature token with lifelink".
            let mut t = token("Soldier", "Soldier", 1, 1, Keywords::LIFELINK);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // Ajani, Strength of the Pride: "Ajani's Pridemate" with "Whenever you gain life, put a
            // +1/+1 counter on this token."
            let mut t = token("Ajani's Pridemate", "Cat Soldier", 2, 2, Keywords::NONE);
            on(
                &mut t,
                When::YouGainLife,
                vec![],
                vec![Effect::CountersSelf { n: 1 }],
            );
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // Murmuring Mystic: "a 1/1 blue Bird Illusion creature token with flying".
            let mut t = token("Bird Illusion", "Bird Illusion", 1, 1, Keywords::FLYING);
            t.colors = [false, true, false, false, false];
            t
        },
        {
            // Third Path Iconoclast: "a 1/1 colorless Soldier artifact creature token".
            let mut t = token("Soldier", "Soldier", 1, 1, Keywords::NONE);
            t.types.artifact = true;
            t
        },
        {
            // Metallurgic Summonings: "an X/X colorless Construct artifact creature token".
            let mut t = token("Construct", "Construct", 0, 0, Keywords::NONE);
            t.types.artifact = true;
            t
        },
        token("Goat", "Goat", 0, 1, Keywords::NONE), // Woe Strider's white 0/1
        // 77-82: lane d4's (dungeon rooms, Ancient Gold Dragon, Lolth, Urza's Saga).
        black(token("Skeleton", "Skeleton", 1, 1, Keywords::NONE)), // Muiral's Graveyard
        black(token("Skeleton", "Skeleton", 4, 1, Keywords::MENACE)), // Catacombs
        black(token("God Horror", "God Horror", 4, 4, Keywords::DEATHTOUCH)), // Cradle of the Death God
        {
            // Ancient Gold Dragon: "1/1 blue Faerie Dragon creature tokens with flying".
            let mut t = token("Faerie Dragon", "Faerie Dragon", 1, 1, Keywords::FLYING);
            t.colors = [false, true, false, false, false];
            t
        },
        black(token(
            "Spider",
            "Spider",
            2,
            1,
            Keywords::REACH.with(Keywords::MENACE),
        )), // Lolth
        {
            // Urza's Saga: "a 0/0 colorless Construct artifact creature token with 'This token gets
            // +1/+1 for each artifact you control.'"
            let mut t = token("Construct", "Construct", 0, 0, Keywords::NONE);
            t.types.artifact = true;
            t.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: Some(Scale::PerArtifactYouControl),
                scope: Scope::This,
                your_turn_only: false,
                condition: None,
                power: 1,
                toughness: 1,
                keywords: Keywords::NONE,
                set_colors: None,
                becomes_land: false,
            });
            t
        },
        // 83: Lunar Convocation's Bat (lane d2). 84 is lane B's Elemental.
        black(token("Bat", "Bat", 1, 1, Keywords::FLYING)),
        red(token("Elemental", "Elemental", 1, 1, Keywords::NONE)), // Young Pyromancer's red 1/1
        {
            // Fade from History: "a 2/2 green Bear creature token".
            let mut t = token("Bear", "Bear", 2, 2, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        // Amass: "a 0/0 black Orc Army creature token".
        black(token("Orc Army", "Orc Army", 0, 0, Keywords::NONE)),
        {
            // Warping Wail: "a 1/1 colorless Eldrazi Scion creature token. It has 'Sacrifice this
            // token: Add {C}.'"
            let mut t = token("Eldrazi Scion", "Eldrazi Scion", 1, 1, Keywords::NONE);
            t.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            t.sac_for_mana = true;
            t.mana_ext.sac_mana_no_tap = true;
            t
        },
        {
            // 88, lane d1: Meloku's "1/1 blue Illusion creature token with flying".
            let mut t = token("Illusion", "Illusion", 1, 1, Keywords::FLYING);
            t.colors = [false, true, false, false, false];
            t
        },
        blood(),
        red(token("Hamster", "Hamster", 1, 1, Keywords::NONE)), // Rolling Hamsphere
        {
            // 91, lane d2: Sigil of the Empty Throne's "4/4 white Angel creature token with flying".
            let mut t = token("Angel", "Angel", 4, 4, Keywords::FLYING);
            t.colors = [true, false, false, false, false];
            t
        },
        token("Pincher", "Pincher", 2, 2, Keywords::NONE), // 92, lane d2: Summoning Station's colorless 2/2
        {
            // 93, lane d2 (d1's fabricate too): "a 1/1 colorless Servo artifact creature token".
            let mut t = token("Servo", "Servo", 1, 1, Keywords::NONE);
            t.types.artifact = true;
            t
        },
        // 94, lane d2: Gisa's Favorite Shovel's Walker, "a 2/2 black Zombie creature token named Walker".
        black(token("Walker", "Zombie", 2, 2, Keywords::NONE)),
        {
            // 95, lane d4: There and Back Again's "Smaug, a legendary 6/6 red Dragon creature token
            // with flying, haste, and 'When Smaug dies, create fourteen Treasure tokens.'"
            let mut t = red(token(
                "Smaug",
                "Dragon",
                6,
                6,
                Keywords::FLYING.with(Keywords::HASTE),
            ));
            t.types.legendary = true;
            t.triggers.push(Trigger {
                when: When::Dies,
                ability: Ability::new(
                    vec![],
                    vec![Effect::Subsystem(bolt_core::SubsystemEffect::RoomToken {
                        name: "Treasure",
                        power: 0,
                        toughness: 0,
                        n: 14,
                    })],
                ),
            });
            t
        },
        // 96, lane d2: Utvara Hellkite's "6/6 red Dragon creature token with flying".
        red(token("Dragon", "Dragon", 6, 6, Keywords::FLYING)),
        wicked_role(), // 97, lane C
        // 98, lane B: Ugin, the Ineffable's colorless 2/2 Spirit.
        token("Spirit", "Spirit", 2, 2, Keywords::NONE),
        {
            // 99, lane B: Fisher's Talent's "3/3 blue Shark creature token".
            let mut t = token("Shark", "Shark", 3, 3, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t
        },
        {
            // 100, lane d1: Pride of the Clouds' "1/1 white and blue Bird creature token with flying".
            let mut t = token("Bird", "Bird", 1, 1, Keywords::FLYING);
            t.colors = [true, true, false, false, false];
            t
        },
        {
            // 101, lane C: Hornet Queen's "1/1 green Insect creature tokens with flying and deathtouch".
            let mut t = token(
                "Insect",
                "Insect",
                1,
                1,
                Keywords::FLYING.with(Keywords::DEATHTOUCH),
            );
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 102, lane C: Wurmcoil Engine's "3/3 colorless Phyrexian Wurm artifact creature token
            // with deathtouch".
            let mut t = token("Phyrexian Wurm", "Phyrexian Wurm", 3, 3, Keywords::DEATHTOUCH);
            t.types.artifact = true;
            t
        },
        {
            // 103, lane C: Wurmcoil Engine's "3/3 colorless Phyrexian Wurm artifact creature token
            // with lifelink".
            let mut t = token("Phyrexian Wurm", "Phyrexian Wurm", 3, 3, Keywords::LIFELINK);
            t.types.artifact = true;
            t
        },
        {
            // 104, lane B: Glen Elendra's Answer's "1/1 blue and black Faerie creature token with
            // flying".
            let mut t = token("Faerie", "Faerie", 1, 1, Keywords::FLYING);
            t.colors = [false, true, true, false, false];
            t
        },
        {
            // 105, lane B: Inkshield's "2/1 white and black Inkling creature token with flying".
            let mut t = token("Inkling", "Inkling", 2, 1, Keywords::FLYING);
            t.colors = [true, false, true, false, false];
            t
        },
        {
            // 106, lane B: Najeela's "1/1 white Warrior creature token".
            let mut t = token("Warrior", "Warrior", 1, 1, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 107, lane d2: Hallowed Haunting's "white Spirit Cleric creature token with 'This
            // token's power and toughness are each equal to the number of Spirits you control.'"
            let mut t = token("Spirit Cleric", "Spirit Cleric", 0, 0, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t.statics.push(Static {
                scope: Scope::This,
                your_turn_only: false,
                condition: None,
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: Some(Scale::PerYouControlSubtype("Spirit")),
                power: 1,
                toughness: 1,
                keywords: Keywords::NONE,
                set_colors: None,
                becomes_land: false,
            });
            t
        },
        // 108, lane d2: Currency Converter's "2/2 black Rogue creature token".
        black(token("Rogue", "Rogue", 2, 2, Keywords::NONE)),
        // 109, lane d2: Toxrill, the Corrosive's "1/1 black Slug creature token".
        black(token("Slug", "Slug", 1, 1, Keywords::NONE)),
        {
            // 110, lane d1: Nissa, Ascended Animist's "X/X green Phyrexian Horror creature token"
            // (0/0, its P/T set from X).
            let mut t = token("Phyrexian Horror", "Phyrexian Horror", 0, 0, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 111, lane d2: Horizon Explorer's Lander, "an artifact with '{2}, {T}, Sacrifice this
            // token: Search your library for a basic land card, put it onto the battlefield tapped,
            // then shuffle.'"
            let mut d = artifact_token("Lander");
            let n = activated(
                &mut d,
                "{2}",
                true,
                vec![],
                vec![search(
                    SearchFor::BasicLand,
                    SearchTo::Battlefield { tapped: true },
                )],
            );
            d.activated[n].sacrifice_self = true;
            d
        },
        {
            // 112, lane d2: Kinbinding's "1/1 green and white Kithkin creature token".
            let mut t = token("Kithkin", "Kithkin", 1, 1, Keywords::NONE);
            t.colors = [true, false, false, false, true];
            t
        },
        {
            // 113, lane d2: Jadar's "2/2 black Zombie creature token with decayed".
            let mut t = black(token("Zombie", "Zombie", 2, 2, Keywords::NONE));
            t.decayed = true;
            t
        },
        // 114, lane d2: Ophiomancer's "1/1 black Snake creature token with deathtouch".
        black(token("Snake", "Snake", 1, 1, Keywords::DEATHTOUCH)),
        // 115, lane d2: Bitterblossom's "1/1 black Faerie Rogue creature token with flying".
        black(token("Faerie Rogue", "Faerie Rogue", 1, 1, Keywords::FLYING)),
        {
            // 116, lane d2: Atla Palani's "0/1 green Egg creature token with defender".
            let mut t = token("Egg", "Egg", 0, 1, Keywords::DEFENDER);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 117, lane d2: Palani's Hatcher's "0/1 green Dinosaur Egg creature tokens".
            let mut t = token("Dinosaur Egg", "Dinosaur Egg", 0, 1, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 118, lane d2: Palani's Hatcher's "3/3 green Dinosaur creature token".
            let mut t = token("Dinosaur", "Dinosaur", 3, 3, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 119, lane d3: Crib Swap's "1/1 colorless Shapeshifter creature token with changeling".
            let mut t = token("Shapeshifter", "Shapeshifter", 1, 1, Keywords::NONE);
            t.changeling = true;
            t
        },
        {
            // 120, lane C: Ashiok, Nightmare Muse's "2/3 blue and black Nightmare creature token with
            // \"Whenever this token attacks or blocks, each opponent exiles the top two cards of their
            // library.\""
            let mut t = token("Nightmare", "Nightmare", 2, 3, Keywords::NONE);
            t.colors = [false, true, true, false, false];
            for when in [When::Attacks, When::Blocks] {
                on(&mut t, when, vec![], vec![Effect::EachOpponentExilesTop(2)]);
            }
            t
        },
        {
            // 121, lane d3: Maskwood Nexus's "2/2 blue Shapeshifter creature token with changeling".
            let mut t = token("Shapeshifter", "Shapeshifter", 2, 2, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t.changeling = true;
            t
        },
        {
            // 122, lane d1: Westvale Abbey's "1/1 white and black Human Cleric creature token".
            let mut t = token("Human Cleric", "Human Cleric", 1, 1, Keywords::NONE);
            t.colors = [true, false, true, false, false];
            t
        },
        // 123, lane C: Nesting Dragon's "0/2 red Dragon Egg creature token with defender"; its dies
        // trigger (making 124) is wired in `CardSet::load`, since a row here can't name another token.
        red(token("Dragon Egg", "Dragon Egg", 0, 2, Keywords::DEFENDER)),
        {
            // 124, lane C: the Egg's "2/2 red Dragon creature token with flying and '{R}: This token
            // gets +1/+0 until end of turn.'"
            let mut t = red(token("Dragon", "Dragon", 2, 2, Keywords::FLYING));
            activated(
                &mut t,
                "{R}",
                false,
                vec![],
                vec![Effect::PumpSelf {
                    power: 1,
                    toughness: 0,
                }],
            );
            t
        },
        {
            // 125, lane d3: Skycat Sovereign's "1/1 white Cat Bird creature token with flying".
            let mut t = token("Cat Bird", "Cat Bird", 1, 1, Keywords::FLYING);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 126, lane d2: Soaring Lightbringer's "1/1 white Glimmer enchantment creature token".
            let mut t = token("Glimmer", "Glimmer", 1, 1, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t.types.enchantment = true;
            t
        },
        {
            // 127, lane d1: Dragon Broodmother's "1/1 red and green Dragon creature token with
            // flying and devour 2".
            let mut t = token("Dragon", "Dragon", 1, 1, Keywords::FLYING);
            t.colors = [false, false, false, true, true];
            t.mana_ext.devour = 2;
            t
        },
        {
            // 128, lane d2: Charismatic Conqueror's "1/1 white Vampire creature token with lifelink".
            let mut t = token("Vampire", "Vampire", 1, 1, Keywords::LIFELINK);
            t.colors = [true, false, false, false, false];
            t
        },
        // 129, lane d2: G'raha Tia's "1/1 colorless Hero creature token".
        token("Hero", "Hero", 1, 1, Keywords::NONE),
        {
            // 130, lane d2: Hermes's "1/1 blue Bird creature token with flying and vigilance".
            let mut t = token("Bird", "Bird", 1, 1, Keywords::FLYING.with(Keywords::VIGILANCE));
            t.colors = [false, true, false, false, false];
            t
        },
        {
            // 131, lane d2: Irregular Cohort's "2/2 colorless Shapeshifter creature token with
            // changeling".
            let mut t = token("Shapeshifter", "Shapeshifter", 2, 2, Keywords::NONE);
            t.changeling = true;
            t
        },
        // 132, lane d3: Lathliss, Dragon Queen's "5/5 red Dragon creature token with flying".
        {
            let mut t = token("Dragon", "Dragon", 5, 5, Keywords::FLYING);
            t.colors = [false, false, false, true, false];
            t
        },
        // 133, lane C: Forth Eorlingas!'s "2/2 red Human Knight creature tokens with trample and haste".
        red(token(
            "Human Knight",
            "Human Knight",
            2,
            2,
            Keywords::TRAMPLE.with(Keywords::HASTE),
        )),
        {
            // 134, lane d1: Wolfwillow Haven's "2/2 green Wolf creature token".
            let mut t = token("Wolf", "Wolf", 2, 2, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        // 135, lane d3: Garruk, Primal Hunter's "6/6 green Wurm creature token".
        {
            let mut t = token("Wurm", "Wurm", 6, 6, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        // 136, lane d3: Song of Totentanz's "1/1 black Rat creature token with 'This token can't
        // block.'"
        {
            let mut t = token("Rat", "Rat", 1, 1, Keywords::NONE);
            t.colors = [false, false, true, false, false];
            t.cant_block = true;
            t
        },
        {
            // 137, lane d2: Spawning Pit's "2/2 colorless Spawn artifact creature token".
            let mut t = token("Spawn", "Spawn", 2, 2, Keywords::NONE);
            t.types.artifact = true;
            t
        },
        // 138, lane d2: Rise of the Dread Marn's "2/2 black Zombie Berserker creature tokens".
        black(token(
            "Zombie Berserker",
            "Zombie Berserker",
            2,
            2,
            Keywords::NONE,
        )),
        {
            // 139, lane d1: Pink Horror's "2/2 blue and red Demon Horror creature tokens named Blue
            // Horror with 'Whenever you cast an instant or sorcery spell, this token deals 1 damage
            // to any target.'"
            let mut t = token("Blue Horror", "Demon Horror", 2, 2, Keywords::NONE);
            t.colors = [false, true, false, true, false];
            let ping = Effect::Damage {
                amount: 1,
                kicked: None,
                to: Recipient::Target(0),
            };
            on(
                &mut t,
                When::YouCastInstantOrSorcery,
                vec![Filter::ANY],
                vec![ping],
            );
            t
        },
        // 140: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 140", "Placeholder", 0, 0, Keywords::NONE),
        // 141: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 141", "Placeholder", 0, 0, Keywords::NONE),
        // 142: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 142", "Placeholder", 0, 0, Keywords::NONE),
        // 143: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 143", "Placeholder", 0, 0, Keywords::NONE),
        // 144: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 144", "Placeholder", 0, 0, Keywords::NONE),
        // 145: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 145", "Placeholder", 0, 0, Keywords::NONE),
        // 146: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 146", "Placeholder", 0, 0, Keywords::NONE),
        // 147: the desktop lanes' block (138-147), a placeholder until it lands on tarkir.
        token("Placeholder 147", "Placeholder", 0, 0, Keywords::NONE),
        // 148, lane C: Bonehoard Dracosaur's "3/1 red Dinosaur creature token".
        red(token("Dinosaur", "Dinosaur", 3, 1, Keywords::NONE)),
        {
            // 149, lane B: Kaya's Guile's "1/1 white and black Spirit creature token with flying".
            let mut t = token("Spirit", "Spirit", 1, 1, Keywords::FLYING);
            t.colors = [true, false, true, false, false];
            t
        },
        // 150, lane C: living weapon's "0/0 black Phyrexian Germ creature token" (Kaldra Compleat).
        black(token("Phyrexian Germ", "Phyrexian Germ", 0, 0, Keywords::NONE)),
        // 151, lane C: a Powerstone, "{T}: Add {C}. This mana can't be spent to cast a nonartifact
        // spell." (Cityscape Leveler)
        {
            let mut d = artifact_token("Powerstone");
            d.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            d.zones.mana_not_for_nonartifact_spells = true;
            d
        },
        {
            // 152, lane T: Phyrexian Swarmlord's "1/1 green Phyrexian Insect creature token with
            // infect".
            let mut t = token("Phyrexian Insect", "Phyrexian Insect", 1, 1, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t.infect = true;
            t
        },
        {
            // 153, lane T: Skrelv's Hive's "1/1 colorless Phyrexian Mite artifact creature token with
            // toxic 1 and 'This token can't block.'"
            let mut t = token("Phyrexian Mite", "Phyrexian Mite", 1, 1, Keywords::NONE);
            t.types.artifact = true;
            t.toxic = 1;
            t.cant_block = true;
            t
        },
        {
            // 154, lane T: Heliod, God of the Sun's "2/1 white Cleric enchantment creature token".
            let mut t = token("Cleric", "Cleric", 2, 1, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t.types.enchantment = true;
            t
        },
        {
            // 155, lane S: Felidar Retreat's "2/2 white Cat Beast creature token".
            let mut t = token("Cat Beast", "Cat Beast", 2, 2, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 156, lane H: Hydra Broodmaster's "X/X green Hydra creature token" (0/0, its P/T set
            // from X).
            let mut t = token("Hydra", "Hydra", 0, 0, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 157, lane H: Polukranos, Engine of Ruin's "3/3 green and white Phyrexian Hydra
            // creature token with reach".
            let mut t = token("Phyrexian Hydra", "Phyrexian Hydra", 3, 3, Keywords::REACH);
            t.colors = [true, false, false, false, true];
            t
        },
        {
            // 158, lane H: Polukranos, Engine of Ruin's "3/3 green and white Phyrexian Hydra
            // creature token with lifelink".
            let mut t = token("Phyrexian Hydra", "Phyrexian Hydra", 3, 3, Keywords::LIFELINK);
            t.colors = [true, false, false, false, true];
            t
        },
        {
            // 159, lane B: Circle of Power's "0/1 black Wizard creature token with 'Whenever you
            // cast a noncreature spell, this token deals 1 damage to each opponent.'"
            let mut t = black(token("Wizard", "Wizard", 0, 1, Keywords::NONE));
            let ping = damage(1, Recipient::EachOpponent);
            on(&mut t, When::YouCastNoncreature, vec![], vec![ping]);
            t
        },
        {
            // 160, lane B: incubate's Incubator, an artifact with "{2}: Transform this token." Its
            // back face is a 0/0 Phyrexian artifact creature (CR 701.53).
            let mut d = artifact_token("Incubator");
            activated(&mut d, "{2}", false, vec![], vec![Effect::TransformSelf]);
            let mut back = token("Phyrexian Token", "Phyrexian", 0, 0, Keywords::NONE);
            back.types.artifact = true;
            d.back = Some(Box::new(back));
            d
        },
        // 161, lane B: Kher Keep's "0/1 red Kobold creature token named Kobolds of Kher Keep".
        red(token("Kobolds of Kher Keep", "Kobold", 0, 1, Keywords::NONE)),
        {
            // 162, lane B: Farmer Cotton's "1/1 white Halfling creature token".
            let mut t = token("Halfling", "Halfling", 1, 1, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 163, lane B: Wildfire Awakener's "1/1 red Elemental creature token with 'Whenever this
            // token becomes tapped, it deals 1 damage to target player.'"
            let mut t = red(token("Elemental", "Elemental", 1, 1, Keywords::NONE));
            on(
                &mut t,
                When::BecomesTapped,
                vec![Filter::PLAYER],
                vec![damage(1, Recipient::Target(0))],
            );
            t
        },
        {
            // 164, lane W: Szat's Will's "0/1 black Thrull creature token".
            black(token("Thrull", "Thrull", 0, 1, Keywords::NONE))
        },
        {
            // 165, lane W: Defend the Rider's "1/1 colorless Pilot creature token with "This token
            // saddles Mounts and crews Vehicles as though its power were 2 greater."".
            let mut t = token("Pilot", "Pilot", 1, 1, Keywords::NONE);
            t.zones.crews_as_power_plus = 2;
            t
        },
        {
            // 166, lane J: Assemble the Legion's "1/1 red and white Soldier creature token with
            // haste".
            let mut t = token("Soldier", "Soldier", 1, 1, Keywords::HASTE);
            t.colors = [true, false, false, true, false];
            t
        },
        {
            // 167, lane J: Anim Pakal's "1/1 colorless Gnome artifact creature token".
            let mut t = token("Gnome", "Gnome", 1, 1, Keywords::NONE);
            t.types.artifact = true;
            t
        },
        {
            // 168, lane R: Gild's Gold, "an artifact with \"Sacrifice this token: Add one mana of
            // any color.\"" (CR 111.10s): a Treasure's mana ability without the {T}.
            let mut t = treasure();
            t.name = "Gold".to_string();
            t.subtypes = vec!["Gold".to_string()];
            t.mana_ext.sac_mana_no_tap = true;
            t
        },
        {
            // 169, lane G: Titania, Protector of Argoth's "5/3 green Elemental creature token".
            let mut t = token("Elemental", "Elemental", 5, 3, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        // 170, lane N: Zellix, Sanity Flayer's "1/1 black Horror creature token".
        black(token("Horror", "Horror", 1, 1, Keywords::NONE)),
        // 171, lane N: Screeching Scorchbeast's "2/2 black Zombie Mutant creature tokens".
        black(token("Zombie Mutant", "Zombie Mutant", 2, 2, Keywords::NONE)),
        // 172, lane F: For Mirrodin!'s "2/2 red Rebel creature token" (Hexplate Wallbreaker).
        red(token("Rebel", "Rebel", 2, 2, Keywords::NONE)),
        {
            // 173, lane A: Griffin Aerie's "2/2 white Griffin creature token with flying".
            let mut t = token("Griffin", "Griffin", 2, 2, Keywords::FLYING);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 174, lane A: The Book of Exalted Deeds' "3/3 white Angel creature token with flying".
            let mut t = token("Angel", "Angel", 3, 3, Keywords::FLYING);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 175, lane A: Valkyrie Harbinger's "4/4 white Angel creature token with flying and
            // vigilance".
            let mut t = token("Angel", "Angel", 4, 4, Keywords::FLYING.with(Keywords::VIGILANCE));
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 176, lane O: Ancient Stone Idol's "6/12 colorless Construct artifact creature token
            // with trample".
            let mut t = token("Construct", "Construct", 6, 12, Keywords::TRAMPLE);
            t.types.artifact = true;
            t
        },
        {
            // 177, lane O: Kazuul, Tyrant of the Cliffs' "3/3 red Ogre creature token".
            let mut t = token("Ogre", "Ogre", 3, 3, Keywords::NONE);
            t.colors = [false, false, false, true, false];
            t
        },
        {
            // 178, lane O: Rite of the Raging Storm's "5/1 red Elemental creature token named
            // Lightning Rager. It has trample, haste, and "At the beginning of the end step,
            // sacrifice this token.""
            let mut t = token(
                "Lightning Rager",
                "Elemental",
                5,
                1,
                Keywords::TRAMPLE.with(Keywords::HASTE),
            );
            t.colors = [false, false, false, true, false];
            on(
                &mut t,
                When::EndStep {
                    your_turn_only: false,
                },
                vec![],
                vec![Effect::SacrificeSource],
            );
            t
        },
        {
            // 179, lane Q: Ajani Goldmane's "white Avatar creature token. It has \"This token's
            // power and toughness are each equal to your life total.\"" (a 0/0 with the CDA).
            let mut t = token("Avatar", "Avatar", 0, 0, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t.lp_q.pt_controller_life = true;
            t
        },
        // 180, lane Q: Sekki, Seasons' Guide's "1/1 colorless Spirit creature tokens".
        token("Spirit", "Spirit", 1, 1, Keywords::NONE),
        // 181, lane V:
        // Bloodline Keeper's "2/2 black Vampire creature token with flying".
        black(token("Vampire", "Vampire", 2, 2, Keywords::FLYING)),
        // 182, lane V: Edgar Markov's "1/1 black Vampire creature token".
        black(token("Vampire", "Vampire", 1, 1, Keywords::NONE)),
        {
            // 183, lane JN: Jinnie Fay, Jetmir's Second's "2/2 green Cat creature tokens with haste".
            let mut t = token("Cat", "Cat", 2, 2, Keywords::HASTE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 184, lane JN: Jinnie Fay's "3/1 green Dog creature tokens with vigilance".
            let mut t = token("Dog", "Dog", 3, 1, Keywords::VIGILANCE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 185, lane GU: Myr Battlesphere's "1/1 colorless Myr artifact creature tokens".
            let mut t = token("Myr", "Myr", 1, 1, Keywords::NONE);
            t.types.artifact = true;
            t
        },
        // Lane PA's tokens: 186-191, 195-196 and 199-200 (no identical earlier token exists:
        // checked against every Elf, Worm, Insect and Bird above).
        {
            // 186, lane PA: Unforgiving Aim, Morcant's Eyes: "a 2/2 black and green Elf creature
            // token".
            let mut t = token("Elf", "Elf", 2, 2, Keywords::NONE);
            t.colors = [false, false, true, false, true];
            t
        },
        {
            // 187, lane PA: Lluwen, Imperfect Naturalist's "1/1 black and green Worm creature token".
            let mut t = token("Worm", "Worm", 1, 1, Keywords::NONE);
            t.colors = [false, false, true, false, true];
            t
        },
        {
            // 188, lane PA: Canoptek Scarab Swarm's "1/1 colorless Insect artifact creature token
            // with flying".
            let mut t = token("Insect", "Insect", 1, 1, Keywords::FLYING);
            t.types.artifact = true;
            t
        },
        // 189, lane PA: Rendmaw's "2/2 black Bird creature token with flying".
        black(token("Bird", "Bird", 2, 2, Keywords::FLYING)),
        {
            // 190, lane PA: Overlord of the Hauntwoods' "colorless land token named Everywhere that
            // is every basic land type" (so it taps for any color, CR 305.6).
            CardDef {
                name: "Everywhere".to_string(),
                types: Types {
                    land: true,
                    ..Types::default()
                },
                subtypes: ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                    .map(String::from)
                    .to_vec(),
                mana: Some(ManaSource::of(&[
                    Color::White,
                    Color::Blue,
                    Color::Black,
                    Color::Red,
                    Color::Green,
                ])),
                token: true,
                ..CardDef::default()
            }
        },
        {
            // 191, lane PA: Tend the Sprigs' "3/4 green Treefolk creature token with reach".
            let mut t = token("Treefolk", "Treefolk", 3, 4, Keywords::REACH);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 192, lane PB: The Locust God's "1/1 blue and red Insect creature token with flying
            // and haste".
            let mut t = token("Insect", "Insect", 1, 1, Keywords::FLYING.with(Keywords::HASTE));
            t.colors = [false, true, false, true, false];
            t
        },
        {
            // 193, lane PB: Xyris's "1/1 green Snake creature token".
            let mut t = token("Snake", "Snake", 1, 1, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            t
        },
        {
            // 194, lane PB: Ominous Seas' "8/8 blue Kraken creature token".
            let mut t = token("Kraken", "Kraken", 8, 8, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t
        },
        {
            // 195, lane PA: Docent of Perfection's "1/1 blue Human Wizard creature token".
            let mut t = token("Human Wizard", "Human Wizard", 1, 1, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t
        },
        {
            // 196, lane PA: Biotransference's "2/2 black Necron Warrior artifact creature token".
            let mut t = token("Necron Warrior", "Necron Warrior", 2, 2, Keywords::NONE);
            t.colors = [false, false, true, false, false];
            t.types.artifact = true;
            t
        },
        {
            // 197, lane PB: Go-Shintai of Life's Origin's "1/1 colorless Shrine enchantment
            // creature token".
            let mut t = token("Shrine", "Shrine", 1, 1, Keywords::NONE);
            t.types.enchantment = true;
            t
        },
        {
            // 198, lane PC: Hunted Bonebrute's "1/1 white Dog creature tokens".
            let mut t = token("Dog", "Dog", 1, 1, Keywords::NONE);
            t.colors = [true, false, false, false, false];
            t
        },
        {
            // 199, lane PA: Tomb of Urami's "Urami, a legendary 5/5 black Demon Spirit creature
            // token with flying".
            let mut t = black(token("Urami", "Demon Spirit", 5, 5, Keywords::FLYING));
            t.types.legendary = true;
            t
        },
        {
            // 200, lane PA: Brudiclad, Telchor Engineer's "2/1 blue Phyrexian Myr artifact creature
            // token".
            let mut t = token("Phyrexian Myr", "Phyrexian Myr", 2, 1, Keywords::NONE);
            t.colors = [false, true, false, false, false];
            t.types.artifact = true;
            t
        },
        {
            // 201, lane PB: Chocobo Camp's "2/2 green Bird creature token with \"Whenever a land
            // you control enters, this token gets +1/+0 until end of turn.\""
            let mut t = token("Bird", "Bird", 2, 2, Keywords::NONE);
            t.colors = [false, false, false, false, true];
            on(
                &mut t,
                When::LandYouControlEnters,
                vec![],
                vec![Effect::PumpSelf {
                    power: 1,
                    toughness: 0,
                }],
            );
            t
        },
        // 202, lane PD: The Lonely Mountain's "2/2 red Dwarf creature token".
        red(token("Dwarf", "Dwarf", 2, 2, Keywords::NONE)),
        {
            // 203, lane PD: Realm of Koh's "1/1 colorless Spirit creature token with \"This token
            // can't block or be blocked by non-Spirit creatures.\""
            let mut t = token("Spirit", "Spirit", 1, 1, Keywords::NONE);
            t.lp_pd.spirit_only_combat = true;
            t
        },
    ];
    // Push 3 retint: these shared tokens were colorless, but every card that makes one prints this
    // colour (assets/CMD_oracle*.json; handoff/push3/core_changed_cards_retint.txt lists them).
    for &(i, name, colors) in RETINT {
        assert_eq!(defs[i].name, name, "token {i}");
        defs[i].colors = colors;
    }
    defs
}

/// Push 3 retint: (token number among `token_defs`, its name, the printed colours WUBRG).
const RETINT: &[(usize, &str, [bool; 5])] = &[
    (1, "Knight", [true, false, false, false, false]), // knight: white
    (2, "Cat", [true, false, false, false, false]),    // cat: white
    (3, "Dragon", [false, false, false, true, false]), // dragon: red 4/4
    (4, "Soldier", [true, false, false, false, false]), // soldier: white
    (6, "Human", [true, false, false, false, false]),  // human: white
    (7, "Rabbit", [true, false, false, false, false]), // rabbit: white
    (10, "Faerie", [false, true, false, false, false]), // faerie: blue
    (11, "Goblin", [false, false, false, true, false]), // goblin: red
    (12, "Dragon", [false, false, false, true, false]), // dragon_5: red 5/5
    (13, "Scion of the Deep", [false, true, false, false, false]), // scion: blue
    (15, "Koma's Coil", [false, true, false, false, false]), // komas_coil: blue
    (16, "Drake", [false, true, false, false, false]), // drake: blue
    (21, "Ninja", [false, true, false, false, false]), // ninja: blue
    (23, "Warrior", [false, false, false, true, false]), // warrior: red (mobilize too)
    (24, "Spirit", [true, false, false, false, false]), // spirit_endure: white
    (25, "Bird", [true, false, false, false, false]),  // bird: white 1/1 flier
    (26, "Zombie Druid", [false, false, true, false, false]), // zombie_druid: black
    (27, "Elephant", [false, false, false, false, true]), // elephant: green 5/5
    (28, "Soldier", [true, false, false, false, false]), // soldier_2: white 2/2
    (29, "Spirit", [true, false, false, false, false]), // spirit_1: white
    (30, "Monk", [true, false, false, false, false]),  // monk: white
    (32, "Beast", [false, false, false, false, true]), // beast_3: green
    (33, "Human Soldier", [true, false, false, false, false]), // human_soldier: white
    (35, "Elephant", [false, false, false, false, true]), // elephant_3: green
    (36, "Beast", [false, false, false, false, true]), // beast_4: green
    (37, "Frog Lizard", [false, false, false, false, true]), // frog_lizard: green
    (38, "Squirrel", [false, false, false, false, true]), // squirrel: green
    (39, "Spider", [false, false, false, false, true]), // spider: green
    (41, "Storm Crow", [false, true, false, false, false]), // storm_crow: blue
    (42, "Squid", [false, true, false, false, false]), // squid: blue
    (43, "Citizen", [true, false, false, false, true]), // citizen: green and white
    (45, "Illusion", [false, true, false, false, false]), // illusion: blue
    (46, "Saproling", [false, false, false, false, true]), // saproling: green
    (47, "Wolf", [false, false, true, false, true]),   // garruk_wolf: black and green
    (48, "Pest", [false, false, true, false, true]),   // pest: black and green
    (50, "Elemental", [true, false, false, false, false]), // elemental_4: white
    (51, "Dinosaur Beast", [false, false, false, false, true]), // dinosaur_beast: green
    (53, "Insect", [false, false, false, false, true]), // insect_green: green
    (54, "Badger", [false, false, false, false, true]), // badger: green
    (56, "Bird", [false, true, false, false, false]),  // bird_2: blue
    (59, "Wurm", [false, false, false, false, true]),  // wurm_5: green
    (60, "Satyr", [false, false, false, true, true]),  // satyr: red and green
    (61, "Pegasus", [true, false, false, false, false]), // pegasus: white
    (62, "Spirit", [true, false, false, false, false]), // spirit_3_1: white
    (63, "Phyrexian Beast", [false, false, false, false, true]), // phyrexian_beast: green
    (67, "Spawn", [false, false, false, true, false]), // spawn_3: red
    (68, "Elf Druid", [false, false, false, false, true]), // elf_druid: green
    (69, "Frog", [false, false, false, false, true]),  // frog: green
    (76, "Goat", [true, false, false, false, false]),  // goat: white
    // Cards push 4, lane tokens (handoff/push4/core_changed_cards_retint2.txt): green, as Wrenn and
    // Seven, Awaken the Woods and Staff of Titania, and Nissa, Sage Animist print them.
    (55, "Treefolk", [false, false, false, false, true]),
    (57, "Forest Dryad", [false, false, false, false, true]),
    (58, "Ashaya, the Awoken World", [false, false, false, false, true]),
];

/// The Wicked Role (CR 111.10j): an Aura token, "Enchanted creature gets +1/+1. When this Aura is put
/// into a graveyard, each opponent loses 1 life."
fn wicked_role() -> CardDef {
    let mut d = CardDef {
        name: "Wicked Role".to_string(),
        types: Types {
            enchantment: true,
            ..Types::default()
        },
        subtypes: vec!["Aura".to_string(), "Role".to_string()],
        token: true,
        aura: true,
        ..CardDef::default()
    };
    attached(&mut d, false, 1, 1, Keywords::NONE);
    on(
        &mut d,
        When::ThisPutIntoGraveyardFromBattlefield,
        vec![],
        vec![Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        }],
    );
    d
}

/// A red token.
fn red(mut d: CardDef) -> CardDef {
    d.colors = [false, false, false, true, false];
    d
}

/// Blood: "{1}, {T}, Discard a card, Sacrifice this token: Draw a card." (CR 111.10g)
fn blood() -> CardDef {
    let mut d = artifact_token("Blood");
    d.activated.push(Activated {
        mana: ManaCost::parse("{1}").expect("cost"),
        tap: true,
        sacrifice_self: true,
        discard_any_card: true,
        ability: Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
        ..Activated::default()
    });
    d
}

/// A black token.
fn black(mut d: CardDef) -> CardDef {
    d.colors = [false, false, true, false, false];
    d
}

/// "{2}, Sacrifice this artifact: Draw a card." (CR 111.10f)
fn clue() -> CardDef {
    let mut d = artifact_token("Clue");
    d.activated.push(Activated {
        mana: ManaCost::parse("{2}").expect("cost"),
        sacrifice_self: true,
        ability: Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
        ..Activated::default()
    });
    d
}

fn artifact_token(name: &str) -> CardDef {
    CardDef {
        name: name.to_string(),
        types: Types {
            artifact: true,
            ..Types::default()
        },
        subtypes: vec![name.to_string()],
        token: true,
        ..CardDef::default()
    }
}

/// "{2}, {T}, Sacrifice this token: You gain 3 life." (CR 111.10b)
fn food() -> CardDef {
    let mut d = artifact_token("Food");
    d.activated.push(Activated {
        mana: ManaCost::parse("{2}").expect("cost"),
        tap: true,
        sacrifice_self: true,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]),
        ..Activated::default()
    });
    d
}

/// "{T}, Sacrifice this token: Add one mana of any color." A mana ability, so it never uses the
/// stack; the automatic payer spends it only when nothing else works (CR 111.10a).
fn treasure() -> CardDef {
    let mut d = artifact_token("Treasure");
    d.mana = Some(ManaSource::of(&Color::ALL));
    d.sac_for_mana = true;
    d
}

/// Where each token definition lives in the full definition list.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub insect: usize,
    pub knight: usize,
    pub cat: usize,
    pub dragon: usize,
    pub soldier: usize,
    pub elf_warrior: usize,
    pub human: usize,
    pub rabbit: usize,
    pub food: usize,
    pub treasure: usize,
    pub faerie: usize,
    pub goblin: usize,
    pub dragon_5: usize,
    pub scion: usize,
    pub raccoon: usize,
    pub komas_coil: usize,
    pub zombie: usize,
    pub ninja: usize,
    pub cat_2: usize,
    pub drake: usize,
    pub spirit: usize,
    pub fish: usize,
    pub rat: usize,
    pub warrior: usize,
    pub spirit_endure: usize,
    pub bird: usize,
    pub zombie_druid: usize,
    pub elephant: usize,
    pub soldier_2: usize,
    pub spirit_1: usize,
    pub monk: usize,
    pub reliquary_dragon: usize,
    pub beast_3: usize,
    pub human_soldier: usize,
    pub golem: usize,
    pub elephant_3: usize,
    pub beast_4: usize,
    pub frog_lizard: usize,
    pub squirrel: usize,
    pub spider: usize,
    pub thopter: usize,
    pub storm_crow: usize,
    pub squid: usize,
    pub citizen: usize,
    pub eldrazi: usize,
    pub illusion: usize,
    pub saproling: usize,
    pub garruk_wolf: usize,
    pub pest: usize,
    pub octopus: usize,
    pub elemental_4: usize,
    pub dinosaur_beast: usize,
    pub plant: usize,
    pub insect_green: usize,
    pub badger: usize,
    pub treefolk: usize,
    pub bird_2: usize,
    pub forest_dryad: usize,
    pub ashaya: usize,
    pub wurm_5: usize,
    pub satyr: usize,
    pub pegasus: usize,
    pub spirit_3_1: usize,
    pub phyrexian_beast: usize,
    pub shapeshifter: usize,
    pub clue: usize,
    pub frog: usize,
    pub horse_5: usize,
    pub soldier_lifelink: usize,
    pub ajanis_pridemate: usize,
    pub bird_illusion: usize,
    pub soldier_artifact: usize,
    pub construct_x: usize,
    pub eldrazi_spawn: usize,
    pub spawn_3: usize,
    pub elf_druid: usize,
    pub skeleton: usize,
    pub skeleton_menace: usize,
    pub god_horror: usize,
    pub faerie_dragon: usize,
    pub spider_menace: usize,
    pub saga_construct: usize,
    pub elemental_1: usize,
    pub blood: usize,
    pub hamster: usize,
    pub goat: usize,
    pub illusion_flying: usize,
    pub bear: usize,
    pub orc_army: usize,
    pub eldrazi_scion: usize,
    pub bat: usize,
    pub angel_4: usize,
    pub pincher: usize,
    pub servo: usize,
    /// 94: d2's Walker (a 2/2 black Zombie named Walker).
    pub walker: usize,
    /// 95: Smaug, a legendary 6/6 red Dragon with flying and haste (There and Back Again).
    pub smaug: usize,
    /// 96: d2's Utvara Hellkite Dragon, a 6/6 red flier.
    pub dragon_6_6: usize,
    pub wicked_role: usize,
    pub spirit_2: usize,
    pub shark: usize,
    /// 100: Pride of the Clouds' 1/1 white and blue Bird with flying.
    pub bird_flying_wu: usize,
    /// 101: a 1/1 green Insect with flying and deathtouch (Hornet Queen).
    pub insect_deathtouch: usize,
    /// 102: a 3/3 colorless Phyrexian Wurm artifact creature with deathtouch (Wurmcoil Engine).
    pub wurm_deathtouch: usize,
    /// 103: a 3/3 colorless Phyrexian Wurm artifact creature with lifelink (Wurmcoil Engine).
    pub wurm_lifelink: usize,
    pub faerie_ub: usize,
    pub inkling: usize,
    pub warrior_white: usize,
    /// 107: d2's Hallowed Haunting Spirit Cleric, white, */* the Spirits you control.
    pub spirit_cleric: usize,
    /// 108: d2's Currency Converter Rogue, a 2/2 black.
    pub rogue_2: usize,
    /// 109: d2's Toxrill Slug, a 1/1 black.
    pub slug: usize,
    /// 110: Nissa, Ascended Animist's X/X green Phyrexian Horror (0/0, P/T set from X).
    pub phyrexian_horror_x: usize,
    /// 111: d2's Lander (Horizon Explorer): "{2}, {T}, Sacrifice: fetch a basic land, tapped".
    pub lander: usize,
    /// 112: d2's Kinbinding Kithkin, a 1/1 green and white.
    pub kithkin: usize,
    /// 113: d2's Jadar Zombie, a 2/2 black with decayed.
    pub zombie_decayed: usize,
    /// 114: d2's Ophiomancer Snake, a 1/1 black with deathtouch.
    pub snake_deathtouch: usize,
    /// 115: d2's Bitterblossom Faerie Rogue, a 1/1 black flier.
    pub faerie_rogue: usize,
    /// 116: d2's Atla Palani Egg, a 0/1 green with defender.
    pub egg: usize,
    /// 117: d2's Palani's Hatcher Dinosaur Egg, a 0/1 green.
    pub dinosaur_egg: usize,
    /// 118: d2's Palani's Hatcher Dinosaur, a 3/3 green.
    pub dinosaur_3: usize,
    /// 119: d3's Crib Swap Shapeshifter, a 1/1 colorless with changeling.
    pub shapeshifter_changeling_1: usize,
    /// 120: lane C's Ashiok Nightmare, a 2/3 blue and black (attacks or blocks: each opponent exiles
    /// the top two).
    pub nightmare: usize,
    /// 121: d3's Maskwood Nexus Shapeshifter, a 2/2 blue with changeling.
    pub shapeshifter_changeling_blue: usize,
    /// 122: d1's Westvale Abbey Human Cleric, a 1/1 white and black.
    pub human_cleric: usize,
    /// 123: lane C's Nesting Dragon Egg, a 0/2 red with defender (dies: token 124).
    pub dragon_egg: usize,
    /// 124: lane C's 2/2 red flying Dragon with "{R}: +1/+0".
    pub dragon_2_firebreathing: usize,
    /// 125, lane d3: Skycat Sovereign's 1/1 white Cat Bird with flying.
    pub cat_bird: usize,
    /// 126, lane d2: Soaring Lightbringer's 1/1 white Glimmer enchantment creature.
    pub glimmer: usize,
    /// 127: d1's Dragon Broodmother Dragon, a 1/1 red and green with flying and devour 2.
    pub dragon_devour: usize,
    /// 128, lane d2: Charismatic Conqueror's 1/1 white Vampire with lifelink.
    pub vampire_lifelink: usize,
    /// 129, lane d2: G'raha Tia's 1/1 colorless Hero.
    pub hero: usize,
    /// 130, lane d2: Hermes's 1/1 blue Bird with flying and vigilance.
    pub bird_flying_vigilance: usize,
    /// 131, lane d2: Irregular Cohort's 2/2 colorless Shapeshifter with changeling.
    pub shapeshifter_changeling_2: usize,
    /// 132, lane d3: Lathliss, Dragon Queen's 5/5 red Dragon with flying.
    pub red_dragon_5: usize,
    /// 133: lane C's Forth Eorlingas! Human Knight, a 2/2 red with trample and haste.
    pub human_knight_2_trample_haste: usize,
    /// 134: d1's Wolfwillow Haven Wolf, a plain 2/2 green.
    pub wolf_green: usize,
    /// 135, lane d3: Garruk, Primal Hunter's 6/6 green Wurm.
    pub wurm_6: usize,
    /// 136, lane d3: Song of Totentanz's 1/1 black Rat with "This token can't block."
    pub rat_cant_block: usize,
    /// 137, lane d2: Spawning Pit's 2/2 colorless Spawn artifact creature.
    pub spawn_artifact_2: usize,
    /// 138, lane d2: Rise of the Dread Marn's 2/2 black Zombie Berserker.
    pub zombie_berserker: usize,
    /// 139, lane d1: Pink Horror's Blue Horror, a 2/2 blue and red Demon Horror that pings any
    /// target whenever you cast an instant or sorcery spell.
    pub blue_horror: usize,
    /// 140: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_140: usize,
    /// 141: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_141: usize,
    /// 142: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_142: usize,
    /// 143: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_143: usize,
    /// 144: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_144: usize,
    /// 145: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_145: usize,
    /// 146: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_146: usize,
    /// 147: the desktop lanes' block, a placeholder until it lands on tarkir.
    pub placeholder_147: usize,
    /// 148: lane C's Bonehoard Dracosaur Dinosaur, a 3/1 red.
    pub dinosaur_3_1_red: usize,
    /// 149, lane B: Kaya's Guile's 1/1 white and black Spirit with flying.
    pub spirit_wb: usize,
    /// 150, lane C: living weapon's 0/0 black Phyrexian Germ.
    pub germ: usize,
    /// 151, lane C: a Powerstone ({C}, not for nonartifact spells).
    pub powerstone: usize,
    /// 152, lane T: Phyrexian Swarmlord's 1/1 green Phyrexian Insect with infect.
    pub phyrexian_insect_infect: usize,
    /// 153, lane T: Skrelv's Hive's 1/1 colorless Phyrexian Mite artifact with toxic 1, can't block.
    pub phyrexian_mite: usize,
    /// 154, lane T: Heliod, God of the Sun's 2/1 white Cleric enchantment creature.
    pub cleric_enchantment: usize,
    /// 155, lane S: Felidar Retreat's 2/2 white Cat Beast.
    pub cat_beast: usize,
    /// 156, lane H: Hydra Broodmaster's X/X green Hydra (printed 0/0).
    pub hydra_x: usize,
    /// 157, lane H: Polukranos, Engine of Ruin's 3/3 green and white Phyrexian Hydra with reach.
    pub phyrexian_hydra_reach: usize,
    /// 158, lane H: Polukranos, Engine of Ruin's 3/3 green and white Phyrexian Hydra with lifelink.
    pub phyrexian_hydra_lifelink: usize,
    /// 159, lane B: the 0/1 black Wizard that pings each opponent when you cast a noncreature spell
    /// (Circle of Power, Cornered by Black Mages, Transpose).
    pub wizard_ping: usize,
    /// 160, lane B: incubate's Incubator artifact (transforms into a 0/0 Phyrexian artifact creature).
    pub incubator: usize,
    /// 161, lane B: Kher Keep's 0/1 red Kobold named Kobolds of Kher Keep.
    pub kobold: usize,
    /// 162, lane B: Farmer Cotton's 1/1 white Halfling.
    pub halfling: usize,
    /// 163, lane B: Wildfire Awakener's 1/1 red Elemental that pings a player when it becomes tapped.
    pub elemental_tapped_ping: usize,
    /// 164, lane W: Szat's Will's 0/1 black Thrull.
    pub thrull: usize,
    /// 165, lane W: Defend the Rider's 1/1 colorless Pilot (crews as though its power were 2 greater).
    pub pilot: usize,
    /// 166, lane J: Assemble the Legion's 1/1 red and white Soldier with haste.
    pub soldier_rw_haste: usize,
    /// 167, lane J: Anim Pakal's 1/1 colorless Gnome artifact creature.
    pub gnome: usize,
    /// 168, lane R: Gild's Gold (an artifact: "Sacrifice this token: Add one mana of any color.").
    pub gold: usize,
    /// 169, lane G: Titania, Protector of Argoth's 5/3 green Elemental.
    pub elemental_5_3_green: usize,
    /// 170, lane N: Zellix, Sanity Flayer's 1/1 black Horror.
    pub horror_black: usize,
    /// 171, lane N: Screeching Scorchbeast's 2/2 black Zombie Mutant.
    pub zombie_mutant: usize,
    /// 172, lane F: For Mirrodin!'s 2/2 red Rebel (Hexplate Wallbreaker).
    pub rebel: usize,
    /// 173, lane A: Griffin Aerie's 2/2 white Griffin with flying.
    pub griffin_flying: usize,
    /// 174, lane A: The Book of Exalted Deeds' 3/3 white Angel with flying.
    pub angel_3: usize,
    /// 175, lane A: Valkyrie Harbinger's 4/4 white Angel with flying and vigilance.
    pub angel_4_vigilance: usize,
    /// 176, lane O: Ancient Stone Idol's 6/12 colorless Construct artifact with trample.
    pub construct_6_12: usize,
    /// 177, lane O: Kazuul's 3/3 red Ogre.
    pub ogre_3: usize,
    /// 178, lane O: Rite of the Raging Storm's Lightning Rager (5/1 red Elemental, trample, haste,
    /// sacrificed at the beginning of the end step).
    pub lightning_rager: usize,
    /// 179, lane Q: Ajani Goldmane's white Avatar, power and toughness equal to your life total.
    pub avatar_life: usize,
    /// 180, lane Q: Sekki, Seasons' Guide's 1/1 colorless Spirit.
    pub spirit_colorless: usize,
    /// 181, lane V: Bloodline Keeper's 2/2 black Vampire with flying.
    pub vampire_flying_black: usize,
    /// 182, lane V: Edgar Markov's 1/1 black Vampire.
    pub vampire_black: usize,
    /// 183, lane JN: Jinnie Fay, Jetmir's Second's 2/2 green Cat with haste.
    pub cat_green_haste: usize,
    /// 184, lane JN: Jinnie Fay, Jetmir's Second's 3/1 green Dog with vigilance.
    pub dog_green_vigilance: usize,
    /// 185, lane GU: Myr Battlesphere's 1/1 colorless Myr artifact creature.
    pub myr: usize,
    /// 186, lane PA: Unforgiving Aim and Morcant's Eyes's 2/2 black and green Elf.
    pub elf_black_green: usize,
    /// 187, lane PA: Lluwen's 1/1 black and green Worm.
    pub worm_black_green: usize,
    /// 188, lane PA: Canoptek Scarab Swarm's 1/1 colorless Insect artifact creature with flying.
    pub insect_artifact_flying: usize,
    /// 189, lane PA: Rendmaw's 2/2 black Bird with flying.
    pub bird_black_flying_2: usize,
    /// 190, lane PA: Overlord of the Hauntwoods' Everywhere land.
    pub everywhere: usize,
    /// 191, lane PA: Tend the Sprigs' 3/4 green Treefolk with reach.
    pub treefolk_reach_3_4: usize,
    /// 192, lane PB: The Locust God's 1/1 blue and red Insect with flying and haste.
    pub insect_ur_flying_haste: usize,
    /// 193, lane PB: Xyris's 1/1 green Snake.
    pub snake_green: usize,
    /// 194, lane PB: Ominous Seas' 8/8 blue Kraken.
    pub kraken_8: usize,
    /// 195, lane PA: Docent of Perfection's 1/1 blue Human Wizard.
    pub human_wizard_blue: usize,
    /// 196, lane PA: Biotransference's 2/2 black Necron Warrior artifact.
    pub necron_warrior: usize,
    /// 197, lane PB: Go-Shintai of Life's Origin's 1/1 colorless Shrine enchantment creature.
    pub shrine_enchantment: usize,
    /// 198, lane PC: Hunted Bonebrute's 1/1 white Dog.
    pub dog_white: usize,
    /// 199, lane PA: Tomb of Urami's Urami, a legendary 5/5 black Demon Spirit with flying.
    pub urami: usize,
    /// 200, lane PA: Brudiclad's 2/1 blue Phyrexian Myr artifact.
    pub phyrexian_myr: usize,
    /// 201, lane PB: Chocobo Camp's 2/2 green Bird with "whenever a land you control enters, this
    /// token gets +1/+0 until end of turn".
    pub bird_landfall: usize,
    /// 202, lane PD: The Lonely Mountain's 2/2 red Dwarf.
    pub dwarf_red: usize,
    /// 203, lane PD: Realm of Koh's 1/1 colorless Spirit that can't block or be blocked by
    /// non-Spirits.
    pub spirit_koh: usize,
    /// Tokens grown after the pool's cards and tokens (pool-grow, `GROWN_TOKENS`): each one's card
    /// number by its place in `GROWN_TOKENS`, or `usize::MAX` while the set doesn't list it.
    pub grown: [usize; MAX_GROWN_TOKENS],
}

impl Tokens {
    pub fn starting_at(base: usize) -> Tokens {
        Tokens {
            insect: base,
            knight: base + 1,
            cat: base + 2,
            dragon: base + 3,
            soldier: base + 4,
            elf_warrior: base + 5,
            human: base + 6,
            rabbit: base + 7,
            food: base + 8,
            treasure: base + 9,
            faerie: base + 10,
            goblin: base + 11,
            dragon_5: base + 12,
            scion: base + 13,
            raccoon: base + 14,
            komas_coil: base + 15,
            drake: base + 16,
            spirit: base + 17,
            fish: base + 18,
            rat: base + 19,
            zombie: base + 20,
            ninja: base + 21,
            cat_2: base + 22,
            warrior: base + 23,
            spirit_endure: base + 24,
            bird: base + 25,
            zombie_druid: base + 26,
            elephant: base + 27,
            soldier_2: base + 28,
            spirit_1: base + 29,
            monk: base + 30,
            reliquary_dragon: base + 31,
            beast_3: base + 32,
            human_soldier: base + 33,
            golem: base + 34,
            elephant_3: base + 35,
            beast_4: base + 36,
            frog_lizard: base + 37,
            squirrel: base + 38,
            spider: base + 39,
            thopter: base + 40,
            storm_crow: base + 41,
            squid: base + 42,
            citizen: base + 43,
            eldrazi: base + 44,
            illusion: base + 45,
            saproling: base + 46,
            garruk_wolf: base + 47,
            pest: base + 48,
            octopus: base + 49,
            elemental_4: base + 50,
            dinosaur_beast: base + 51,
            plant: base + 52,
            insect_green: base + 53,
            badger: base + 54,
            treefolk: base + 55,
            bird_2: base + 56,
            forest_dryad: base + 57,
            ashaya: base + 58,
            wurm_5: base + 59,
            satyr: base + 60,
            pegasus: base + 61,
            spirit_3_1: base + 62,
            phyrexian_beast: base + 63,
            shapeshifter: base + 64,
            clue: base + 65,
            frog: base + 69,
            horse_5: base + 70,
            soldier_lifelink: base + 71,
            ajanis_pridemate: base + 72,
            bird_illusion: base + 73,
            soldier_artifact: base + 74,
            construct_x: base + 75,
            eldrazi_spawn: base + 66,
            spawn_3: base + 67,
            elf_druid: base + 68,
            skeleton: base + 77,
            skeleton_menace: base + 78,
            god_horror: base + 79,
            faerie_dragon: base + 80,
            spider_menace: base + 81,
            saga_construct: base + 82,
            elemental_1: base + 84,
            blood: base + 89,
            hamster: base + 90,
            goat: base + 76,
            illusion_flying: base + 88,
            bear: base + 85,
            orc_army: base + 86,
            eldrazi_scion: base + 87,
            bat: base + 83,
            angel_4: base + 91,
            pincher: base + 92,
            servo: base + 93,
            walker: base + 94,
            smaug: base + 95,
            dragon_6_6: base + 96,
            wicked_role: base + 97,
            spirit_2: base + 98,
            shark: base + 99,
            bird_flying_wu: base + 100,
            insect_deathtouch: base + 101,
            wurm_deathtouch: base + 102,
            wurm_lifelink: base + 103,
            faerie_ub: base + 104,
            inkling: base + 105,
            warrior_white: base + 106,
            spirit_cleric: base + 107,
            rogue_2: base + 108,
            slug: base + 109,
            phyrexian_horror_x: base + 110,
            lander: base + 111,
            kithkin: base + 112,
            zombie_decayed: base + 113,
            snake_deathtouch: base + 114,
            faerie_rogue: base + 115,
            egg: base + 116,
            dinosaur_egg: base + 117,
            dinosaur_3: base + 118,
            shapeshifter_changeling_1: base + 119,
            nightmare: base + 120,
            shapeshifter_changeling_blue: base + 121,
            human_cleric: base + 122,
            dragon_egg: base + 123,
            dragon_2_firebreathing: base + 124,
            cat_bird: base + 125,
            glimmer: base + 126,
            dragon_devour: base + 127,
            vampire_lifelink: base + 128,
            hero: base + 129,
            bird_flying_vigilance: base + 130,
            shapeshifter_changeling_2: base + 131,
            red_dragon_5: base + 132,
            human_knight_2_trample_haste: base + 133,
            wolf_green: base + 134,
            wurm_6: base + 135,
            rat_cant_block: base + 136,
            spawn_artifact_2: base + 137,
            zombie_berserker: base + 138,
            blue_horror: base + 139,
            placeholder_140: base + 140,
            placeholder_141: base + 141,
            placeholder_142: base + 142,
            placeholder_143: base + 143,
            placeholder_144: base + 144,
            placeholder_145: base + 145,
            placeholder_146: base + 146,
            placeholder_147: base + 147,
            dinosaur_3_1_red: base + 148,
            spirit_wb: base + 149,
            germ: base + 150,
            powerstone: base + 151,
            phyrexian_insect_infect: base + 152,
            phyrexian_mite: base + 153,
            cleric_enchantment: base + 154,
            cat_beast: base + 155,
            hydra_x: base + 156,
            phyrexian_hydra_reach: base + 157,
            phyrexian_hydra_lifelink: base + 158,
            wizard_ping: base + 159,
            incubator: base + 160,
            kobold: base + 161,
            halfling: base + 162,
            elemental_tapped_ping: base + 163,
            thrull: base + 164,
            pilot: base + 165,
            soldier_rw_haste: base + 166,
            gnome: base + 167,
            gold: base + 168,
            elemental_5_3_green: base + 169,
            horror_black: base + 170,
            zombie_mutant: base + 171,
            rebel: base + 172,
            griffin_flying: base + 173,
            angel_3: base + 174,
            angel_4_vigilance: base + 175,
            construct_6_12: base + 176,
            ogre_3: base + 177,
            lightning_rager: base + 178,
            avatar_life: base + 179,
            spirit_colorless: base + 180,
            vampire_flying_black: base + 181,
            vampire_black: base + 182,
            cat_green_haste: base + 183,
            dog_green_vigilance: base + 184,
            myr: base + 185,
            elf_black_green: base + 186,
            worm_black_green: base + 187,
            insect_artifact_flying: base + 188,
            bird_black_flying_2: base + 189,
            everywhere: base + 190,
            treefolk_reach_3_4: base + 191,
            insect_ur_flying_haste: base + 192,
            snake_green: base + 193,
            kraken_8: base + 194,
            human_wizard_blue: base + 195,
            necron_warrior: base + 196,
            shrine_enchantment: base + 197,
            dog_white: base + 198,
            urami: base + 199,
            phyrexian_myr: base + 200,
            bird_landfall: base + 201,
            dwarf_red: base + 202,
            spirit_koh: base + 203,
            grown: [usize::MAX; MAX_GROWN_TOKENS],
        }
    }
}

/// Shared tokens recoloured in one set, where every card that makes one prints that colour:
/// (set, token number among `token_defs`, its name, the colours WUBRG).
pub const SET_RETINT: &[(&str, usize, &str, [bool; 5])] = &[
    ("FDN", 0, "Insect", [false, false, true, false, true]), // Infestation Sage: black and green
    ("FDN", 22, "Cat", [true, false, false, false, false]),  // Ajani, Caller of the Pride: white
    ("CMD", 0, "Insect", [false, false, true, false, true]), // Infestation Sage: black and green
    ("CMD", 22, "Cat", [false, false, false, false, true]),  // Jolrael, Esika's Chariot: green
    ("BLC", 22, "Cat", [false, false, false, false, true]),  // Jolrael, Esika's Chariot: green
];

/// How many tokens pool-grow can add (`Tokens::grown`).
pub const MAX_GROWN_TOKENS: usize = 512;

/// Tokens grown into a pool after its existing tokens (pool-grow), by key, append-only. A set lists
/// one with a `{"token": "<key>"}` row in `assets/{SET}_oracle_ext.json`, which gives it the next
/// card number there; scripts name it with `Tokens::grown`.
pub const GROWN_TOKENS: &[&str] = &[
    "ape_3_3_green", // Pongify: "a 3/3 green Ape creature token"
    // Round 2 (lane PC): Additive Evolution, Slash, Reptile Rampager, Sandwurm Convergence.
    "fractal",
    "mutant",
    "wurm_5_no_trample",
    // Round 3 (lane PD): Peter Parker.
    "spider_2_1_green_reach",
    // Round 5 (lane PB): Resculpt.
    "elemental_4_4_blue_red",
    // Round 6 (lane PC): Twitching Doll.
    "spider_2_2_reach",
    // Round 7 (lane PC): Endrek Sahr, Gisa, Infernal Genesis, Moseo, The Skullspore Nexus.
    "thrull_1_1_black",
    "zombie_rogue_ub",
    "minion_1_1_black",
    "pest_bg_attack_life",
    "fungus_dinosaur_x",
    // Round 8 (lane PD): Vivien on the Hunt.
    "rhino_warrior_4_4_green",
    // Round 9 (lane PB): Vraska, Soul of Stone.
    "sculpture_treasure_1_1",
    // Round 10 (lane PA): Ral, Crackling Wit; Sokka, Tenacious Tactician; Shark Typhoon.
    "otter_ur_prowess",
    "ally_1_1_white",
    "shark_x_flying",
    // Round 12 (lane PD): Dreadhorde Invasion, Great Unclean One, Teferi, Temporal Pilgrim, The
    // Council of Four.
    "zombie_army",
    "plaguebearer_of_nurgle",
    "spirit_2_2_blue_vigilance_draws",
    "knight_2_2_white",
    // Round 13 (lane PF): The Theorist, Minn, Dollmaker's Shop, Fatehold Charm.
    "illusion_1_1_blue", // The Theorist, Jace Beleren: "a 1/1 blue Illusion creature token"
    "illusion_minn", // Minn, Wily Illusionist: a 1/1 blue Illusion, +1/+0 for each other Illusion you control
    "toy_1_1_white", // Dollmaker's Shop: "a 1/1 white Toy artifact creature token"
    "jace_empower",  // Empower Jace (Fatehold Charm): the blue Jace planeswalker token
    // 12-14 wanted batch (f3): Phyrexian Rebirth, Wurmquake.
    "horror_x_artifact_colorless", // "an X/X colorless Phyrexian Horror artifact creature token"
    "wurm_x_green_trample_toxic1", // "an X/X green Phyrexian Wurm creature token with trample and toxic 1"
    // Cards week 12-20, lane WB: Omnath, Locus of Rage; Hammer of Purphoros; Verix Bladewing.
    "elemental_5_5_red_green", // "a 5/5 red and green Elemental creature token"
    "golem_3_3_enchantment_artifact", // "a 3/3 colorless Golem enchantment artifact creature token"
    "karox_bladewing",         // "Karox Bladewing, a legendary 4/4 red Dragon creature token with flying"
    // Cards week 12-20, lane WB: Faerie Formation; Elemental Eruption.
    "faerie_1_1_blue_flying", // "a 1/1 blue Faerie creature token with flying"
    "dragon_elemental_4_4_red_flying_prowess", // "a 4/4 red Dragon Elemental creature token with flying and prowess"
    // Cards week 12-20, lane WB: Urza's Factory.
    "assembly_worker_2_2_artifact", // "a 2/2 colorless Assembly-Worker artifact creature token"
    // Cards week 12-20, lane WB: the Vibranium makers (The Great Mound, Vibranium Mining Mech);
    // Falcon and Redwing.
    "vibranium",             // "a Vibranium token" (an indestructible Powerstone)
    "bird_1_1_white_flying", // "1/1 white Bird creature tokens with flying"
    // Cards week 12-20, lane WB: lane WA's token parks.
    "merfolk_1_1_blue_hexproof",         // Deeproot Waters
    "knight_2_2_white_blue_vigilance",   // Chivalric Alliance, Xerex Strobe-Knight
    "zombie_knight_2_2_black_menace",    // Josu Vess, Lich Knight
    "villain_2_1_black_menace",          // Madame Hydra
    "ape_villain_3_3_red_haste",         // Red Ghost, Intangible Genius
    "vampire_knight_1_1_black_lifelink", // Call the Bloodline
    "crab_0_3_blue",                     // Scuttletide
    // Star Trek lane TB (trc): Klingon Fury, We Are the Borg.
    "klingon_warrior_2_1_red_haste", // Cha'DIch Investigator
    "borg_1_1_artifact",             // Stratagem Emulator
    // Lane TA's token parks (Federation Fleet, Landing Party).
    "officer_1_1_red", // Captain Janeway, M'Ress, Shuttlecraft Galileo, Worf, Son of Mogh
    "tribble_1_1_white_cant_block", // Tribble Cluster
    // Precon lane PB (Deep Clue Sea).
    "tentacle_1_1_blue",        // Nadir Kraken
    "detective_2_2_white_blue", // Detective of the Month
    // Precon lane RD: lane SA's token parks.
    "dinosaur_3_3_green_trample",     // Regisaur Alpha, Thundering Spineback
    "fungus_beast_4_4_green_trample", // Trudge Garden
    "golem_3_3_artifact_flying",      // Triplicate Titan
    "golem_3_3_artifact_vigilance",   // Triplicate Titan
    "golem_3_3_artifact_trample",     // Triplicate Titan
    // Precon lane QB (round 4): Hunted Lammasu, Golem Foundry, Titan Forge.
    "horror_4_4_black",   // "a 4/4 black Horror creature token"
    "golem_3_3_artifact", // "a 3/3 colorless Golem artifact creature token"
    "golem_9_9_artifact", // "a 9/9 colorless Golem artifact creature token"
    // Precon lane RB (round 6): Selesnya Charm.
    "knight_2_2_white_vigilance", // "a 2/2 white Knight creature token with vigilance"
    // Precon lane RE: lane RA's token parks.
    "pegasus_1_1_white_flying",     // Storm Herd
    "spider_2_4_black_reach",       // Penumbra Spider
    "gargoyle_3_4_artifact_flying", // Gargoyle Castle
    "kithkin_soldier_1_1_white",    // Gwyllion Hedge-Mage
    // Cards push 2, lane L1: the colour fixes (White Sun's Zenith, Hordeling Outburst, Kazandu
    // Tuskcaller, Acorn Catapult).
    "cat_2_2_white",      // "2/2 white Cat creature tokens"
    "goblin_1_1_red",     // "1/1 red Goblin creature tokens"
    "elephant_3_3_green", // "a 3/3 green Elephant creature token"
    "squirrel_1_1_green", // "a 1/1 green Squirrel creature token"
    // Cards push 2, lane L1: token parks (Finale of Glory, God-Eternal Oketra, Maja, Hunted Horror,
    // Rin and Seri).
    "soldier_2_2_white_vigilance", // "2/2 white Soldier creature tokens with vigilance"
    "zombie_warrior_4_4_black_vigilance", // "a 4/4 black Zombie Warrior creature token with vigilance"
    "human_warrior_1_1_white",     // "a 1/1 white Human Warrior creature token"
    "centaur_3_3_green_pro_black", // "3/3 green Centaur creature tokens with protection from black"
    "cat_1_1_green",               // "a 1/1 green Cat creature token"
    // Cards push 2, lane L1: other lanes' token parks (Hunting Pack, Myr Sire).
    "beast_4_4_green",            // "a 4/4 green Beast creature token"
    "phyrexian_myr_1_1_artifact", // "a 1/1 colorless Phyrexian Myr artifact creature token"
    // Cards push 2, lane L1: lane L7's token parks (Pentavus, Regal Caracal).
    "pentavite_1_1_artifact_flying", // "a 1/1 colorless Pentavite artifact creature token with flying"
    "cat_1_1_white_lifelink",        // "1/1 white Cat creature tokens with lifelink"
    "sliver_1_1_colorless",          // Thrumming Hivepool: "two 1/1 colorless Sliver creature tokens"
    // Cards push 2, lane L1: lane L5's token park (Mabel, Heir to Cragflame).
    "cragflame", // "Cragflame, a legendary colorless Equipment artifact token"
    // Cards push 2, lane L1: lanes L2 and L3's token parks (Dwarven Mine, Bovine Intervention,
    // Conqueror's Pledge).
    "dwarf_1_1_red",         // "a 1/1 red Dwarf creature token"
    "ox_2_2_white",          // "a 2/2 white Ox creature token"
    "kor_soldier_1_1_white", // "1/1 white Kor Soldier creature tokens"
    // Cards push 2, lane L1: lane L8's token park (Tuktuk the Explorer).
    "tuktuk_the_returned", // "a legendary 5/5 colorless Goblin Golem artifact creature token"
    // Cards push 2, lane L6: its own token parks.
    "elemental_5_5_blue_red_flying", // Call the Skybreaker: "a 5/5 blue and red Elemental creature token with flying"
    "knight_2_2_white_first_strike", // Hunted Dragon: "2/2 white Knight creature tokens with first strike"
    "construct_4_4_artifact", // Retrofitter Foundry: "a 4/4 colorless Construct artifact creature token"
    "mouse_1_1_white",        // Three Blind Mice: "a 1/1 white Mouse creature token"
    "dragon_6_6_black_red_wake", // Wake the Dragon: the 6/6 flying, menace artifact-stealing Dragon
    // Cards push 2 merge: Thragtusk and Garruk Wildspeaker ("a 3/3 green Beast creature token").
    "beast_3_3_green",
    // Cards push 3, lane T (the token lane).
    "demon_5_5_black_flying",               // Skirsdag High Priest
    "astartes_warrior_2_2_white_vigilance", // Marneus Calgar, Thunderhawk Gunship, Belisarius Cawl, Birth of the Imperium
    "human_soldier_1_1_white",              // Sigarda, Trynn, Oath of Eorl, Vault 101, White Glove Gourmand
    "soldier_1_1_white", // Captain of the Watch, Company Commander, Mobilization, Kimoyo Beads, ...
    "carnivore",         // Tooth and Claw: "a 3/1 red Beast creature token named Carnivore"
    "robot_1_1_artifact", // Big Mother Mouser
    "beast_6_6_artifact", // Architect of the Untamed
    "bird_2_2_blue_flying", // Song of Earendil, Radagast, Wizard of Wilds
    "spirit_3_2_red_white", // Quintorius
    "bear_4_4_green",    // The Earth King
    "centaur_3_3_green", // Trostani's Summoner, Vitu-Ghazi Guildmage
    "rhino_4_4_green_trample", // Trostani's Summoner, Ghired
    "alien_0_0_blue",    // Recon Craft Theta
    "human_1_1_white",   // Visions of Glory
    "warrior_2_1_black", // Mardu Strike Leader
    "horror_x_black",    // Spoils of Blood: "an X/X black Horror creature token"
    "junk",              // Fallout's Junk
    "elf_1_1_green",     // Thranduil, Down in the Valley
    "scrap",             // Farid: "a colorless artifact token named Scrap"
    "elemental_1_1_blue_red", // Prismari Pianist
    "elemental_8_8_green_white_vigilance", // Grove of the Guardian
    "graveborn_3_1_black_red_haste", // Sek'Kuar
    "saproling_1_1_green", // Sprouting Thrinax
    "ragavan",           // Kari Zev: "Ragavan, a legendary 2/1 red Monkey creature token"
    "dalek_3_3_black_artifact_menace", // Doomsday Confluence
    "bird_3_3_white_flying", // Roc Egg
    "bird_3_4_white_flying", // Wingmate Roc
    "cat_soldier_1_1_white_vigilance", // Brimaz, King of Oreskos
    "insect_1_1_green",  // Broodhatch Nantuko
    "robot_3_3_artifact", // Automated Assembly Line
    "tiny",              // Sophia: "Tiny, a legendary 2/2 green Dog Detective creature token with trample"
    "elemental_2_2_green", // Zendikar's Roil
    "elemental_4_4_green", // Walker of the Grove
    "elemental_7_7_green_trample", // Voice of the Woods
    "wraith_3_3_black_menace", // Lord of the Nazgul, In the Darkness Bind Them
    "map",               // Map (Topography Tracker, Restless Anchorage, Storm Fleet Negotiator)
    "cat_dragon_3_3_brg_flying", // Wasitora, Nekoru Queen
    "scarecrow_2_2_artifact", // Wickersmith's Tools
    "settlement",        // Preston Garvey: the green Settlement Aura
    "ooze_2_2_green",    // Biogenic Ooze
    "tyranid_1_1_green", // Termagant Swarm
    "monster_role",      // Syr Armont: the Monster Role
    // Cards push 3, lane T, round 2.
    "spirit_2_2_red_menace", // Chishiro: "a 2/2 red Spirit creature token with menace"
    "alien_warrior_2_2_red", // Iraxxa: "a 2/2 red Alien Warrior creature token"
    "astartes_warrior_2_2_black_menace", // Mortarion: "2/2 black Astartes Warrior creature tokens with menace"
    "new_planet", // "a tapped Planet land token named New Planet with "{T}: Add one mana of any color.""
    "heartwood",  // Aerid Konstrari: "a red and green artifact with "{T}: Add {R} or {G}.""
    "cadet",      // "a 2/2 colorless Wizard Soldier creature token named Cadet"
    "axe",        // Iron Hills Blacksmith: the colorless Equipment Axe, +1/+0, equip {2}
    "doombot",    // Doctor Doom: "3/3 colorless Robot Villain artifact creature tokens named Doombot"
    "beast_4_4_green_trample", // Way of the Deathbringer, Garruk, Veiled Butcher
    "mutagen", // Splinter: '{1}, {T}, Sacrifice this token: Put a +1/+1 counter on target creature. Activate only as a sorcery.'
    "goblin_1_1_red_haste", // Ardoz: "a 1/1 red Goblin creature token with haste"
    "plant_1_1_green", // Grismold: "a 1/1 green Plant creature token"
    // Cards push 3, lane T2.
    "devil_1_1_red_dies_damage", // Spiked Corridor: the 1/1 red Devil that deals 1 damage when it dies
    "robot_4_4_artifact_cant_block", // Cybernetica Datasmith: the 4/4 colorless Robot that can't block
    "spider_1_2_green_reach",    // Ishkanah: "1/2 green Spider creature tokens with reach"
    "golem_x_artifact_haste", // Vulshok Factory: "an X/X colorless Golem artifact creature token with haste"
    "kor_ally_1_1_white",     // Retreat to Emeria: "a 1/1 white Kor Ally creature token"
    "snake_1_1_green_deathtouch", // Hapatra: "a 1/1 green Snake creature token with deathtouch"
    "tyranid_warrior_3_3_green_trample", // Tyranid Invasion: "3/3 green Tyranid Warrior creature tokens with trample"
    "insect_1_1_black_green",            // Izoni: "a 1/1 black and green Insect creature token"
    "drake_2_2_blue_flying",             // Talrand's Invocation: "2/2 blue Drake creature tokens with flying"
    "insect_2_1_white_flying", // Overlord of the Mistmoors: "2/1 white Insect creature tokens with flying"
    "snake_1_1_green_blue",    // Patagia Viper: "1/1 green and blue Snake creature tokens"
    "cat_warrior_2_2_green_forestwalk", // Jedit Ojanen of Efrava: "a 2/2 green Cat Warrior creature token with forestwalk"
    "wizard_1_1_blue_counters", // Mage's Attendant: the 1/1 blue Wizard that counters a noncreature spell unless {1} is paid
    "goblin_rogue_1_1_black",   // Marsh Flitter: "1/1 black Goblin Rogue creature tokens"
    // Cards push 3, lane T3.
    "tyranid_gargoyle_1_1_blue_flying", // Tyranid Harridan: "a 1/1 blue Tyranid Gargoyle creature token with flying"
    "sand_warrior_1_1_red_green_white", // Sand Scout: "a 1/1 red, green, and white Sand Warrior creature token"
    "pirate_2_2_black_menace", // Fathom Fleet Captain: "a 2/2 black Pirate creature token with menace"
    "stoneforged_blade", // Nahiri, the Lithomancer: the indestructible Equipment, +5/+5 and double strike, equip {0}
    "eldrazi_angel_4_4_flying_vigilance", // Angelic Aberration: "4/4 colorless Eldrazi Angel creature tokens with flying and vigilance"
    "royal_role",                         // Gylwain: the Royal Role, +1/+1 and ward {1}
    "beast_5_5_green",                    // One Dozen Eyes: "a 5/5 green Beast creature token"
    "robot_2_2_artifact", // Melded Moxite, Wedgelight Rammer, Biomechan Engineer: "a 2/2 colorless Robot artifact creature token"
    "human_citizen_1_1_green_white", // Friendly Neighborhood, Spider-Girl: "1/1 green and white Human Citizen creature tokens"
    "moogle_1_2_white_lifelink",     // Moogles' Valor: "a 1/2 white Moogle creature token with lifelink"
    "merfolk_1_1_white_blue",        // Merrow Skyswimmer: "a 1/1 white and blue Merfolk creature token"
    // Cards push 3, token lane T4.
    "spirit_2_2_red_white",           // Strife Scholar, Garrison Excavator
    "illusion_3_3_artifact",          // Hologram Stalker
    "stone_boulder",                  // Stone-Giant of High Pass
    "wall_0_4_defender",              // Super-Skrull
    "moloid",                         // Mole Man
    "redwing",                        // Falcon
    "lotus",                          // Kwia Vigorbloom
    "zabu",                           // Ka-Zar
    "hero_3_2_white_vigilance",       // Borough Backup
    "romulan_2_2_black",              // Sela
    "worm_2_2_red_green_cant_block",  // Cleveland Booker
    "the_void",                       // The Sentry
    "inkling_1_1_white_black_flying", // Eternal Student
    "elemental_3_3_blue_red_flying",  // Artistic Process
    "mutavault",                      // Mutable Explorer
    "goblin_1_1_black_red",           // Boggart Mischief, Elder Auntie, Sourbread Auntie
    // Cards push 3, token lane T5.
    "angelo",                          // Rinoa Heartilly
    "ninja_1_1_black",                 // Endless Foot Assault, Foot Mystic, Dark Leo & Shredder, ...
    "insect_warrior_1_1_black_flying", // Lord Dregg, Insect Invader
    // Push 3 retint (core train): the cards whose shared token printed another colour.
    "bird_1_1_blue_flying", // Alrund's Epiphany, Ravenform: "1/1 blue Bird creature token(s) with flying"
    "insect_1_1_black_flying", // Eumidian Hatchery: "1/1 black Insect creature token with flying"
    // Push 4 core, lane restrict2.
    "pirate_1_1_red_cant_block_yours_attack", // Pursued Whale
    // Cards push 4, lane tokens (texts at `grown_token_def`).
    "sword",                                   // Blacksmith's Talent
    "kraken_9_9_blue",                         // Spawning Kraken
    "merfolk_1_1_blue",                        // Emperor Mihail II
    "monk_1_1_red_prowess",                    // Crescent Island Temple
    "dinosaur_dragon_4_4_red_flying",          // Draconautics Engineer
    "robot_1_1_artifact_flying",               // Robotics Mastery
    "avacyn",                                  // Battle at the Helvault
    "munitions",                               // Weapons Manufacturing
    "beast_5_5_green_trample",                 // Spawning Grounds
    "spirit_3_3_white_flying",                 // Oyobi, Who Split the Heavens
    "elemental_green_white_your_creatures",    // Voice of Resurgence
    "bird_3_3_white_flying_attack",            // Gwaihir, Greatest of the Eagles
    "elemental_1_1_red_haste",                 // Elemental Mastery (lane phases)
    "dragon_illusion_x_red_flying_haste",      // Manaform Hellkite (lane phases)
    "spacecraft_illusion_4_3_artifact_flying", // U.S.S. Stargazer, Here and There (lane trek)
    // The precon lanes' tokens (pieces/tokens_wanted.md).
    "mercenary_1_1_red_pump",                // Angelic Sell-Sword
    "triskelavite_1_1_artifact_flying",      // Triskelavus
    "plant_0_2_green_defender",              // Dowsing Dagger
    "drake_2_2_green_blue_flying",           // Leafdrake Roost
    "ooze_1_1_green",                        // Mitotic Slime
    "ooze_2_2_green_dies_oozes",             // Mitotic Slime
    "whale_6_6_blue_dies_kraken",            // Reef Worm
    "fish_3_3_blue_dies_whale",              // Reef Worm
    "human_noble_1_1_white_vanishing_3",     // The Girl in the Fireplace (lane suspend)
    "dinosaur_2_2_red_white_flying_haste",   // Dinosaurs on a Spaceship (lane suspend)
    "demon_6_6_black_flying",                // Unholy Annex // Ritual Chamber (lane oneoff)
    "nalaar_aetherjet",                      // Pia Nalaar, Chief Mechanic
    "wall_1_3_white_defender",               // Rampart Architect
    "beast_3_3_black_deathtouch",            // Garruk, Apex Predator
    "alien_2_2_white",                       // Adipose Offspring
    "human_1_1_white_ward_2",                // Fugitive of the Judoon
    "alien_rhino_4_4_white",                 // Fugitive of the Judoon
    "alien_salamander_2_2_green_islandwalk", // The Sea Devils
    "human_1_1_red",                         // Saint Traft and Rem Karolus; also Hanweir Garrison
    "spirit_1_1_blue_flying",                // Saint Traft and Rem Karolus
    "zombie_x_blue",                         // Stitcher Geralf
    "elemental_3_1_red_haste",               // Chandra, Flamecaller
    "goblin_warrior_1_1_red_green",          // Wort, the Raidmother
    "soldier_1_1_red_haste",                 // Frontline Heroism
    "rat_1_1_black_deathtouch",              // Hungry Lynx
    "sculpture_per_sculpture",               // Doomed Artisan
    "thopter_1_1_blue_artifact_flying", // Sharding Sphinx: "a 1/1 blue Thopter artifact creature token with flying"
    "elf_warrior_1_1_green_white", // Rhys the Redeemed: "a 1/1 green and white Elf Warrior creature token"
    // Cards push 4, lane tokens, after the merge.
    "the_blackjack",               // Setzer, Wandering Gambler
    "salamander_warrior_4_3_blue", // Amphin Mutineer
    "feather",                     // Everquill Phoenix (nygaard)
    // Cards push 4, lane tokens: the second wanted list.
    "shapeshifter_x_changeling_deathtouch",    // Formless Genesis
    "gremlin_1_1_red",                         // Scurry of Gremlins
    "alien_insect_1_1_green_white_flying",     // Vrestin, Menoptra Leader
    "human_1_1_white_doctors_cost_less",       // The Eleventh Hour
    "mark_of_the_rani",                        // The Rani
    "mutant_3_3_green_deathtouch",             // The Curse of Fenric
    "horror_2_2_black_enchantment",            // Phenomenon Investigators
    "aetherborn_x_black",                      // Aether Refinery
    "marit_lage",                              // Dark Depths
    "tarmogoyf",                               // Tarmogoyf Nest, Disa the Restless
    "human_knight_2_2_white_artifact_entered", // The Prydwen, Steel Flagship
    "ooze_x_green_trample",                    // Printlifter Ooze
    "vampire_demon_4_3_white_black_flying",    // March of the Canonized, Clavileño
    "skeleton_pirate_2_2_black",               // Skeleton Crew
    "zombie_1_1_white",                        // On Wings of Gold, Wizened Mentor
    "vampire_1_1_black_lifelink",              // Sorin, Lord of Innistrad
    "construct_1_1_artifact",                  // Oni-Cult Anvil
    "plant_warrior_4_2_green_reach",           // Vengeful Regrowth
    "assassin_1_1_black_deathtouch_haste",     // Queen Marchesa
    "human_monk_1_1_green_mana",               // Careful Cultivation
    "pirate_4_2_red_cant_block",               // Nettling Nuisance
    "wall_0_4_white_defender_flying",          // Teyo, Geometric Tactician
    "construct_4_4_flying_haste",              // The Fantasticar (nygaard)
    "goblin_army", // amass Goblins: Fearsome Goblin Pair, Goblin-town Flunkies, Misty Mountains Raider, Gathering of Darkness, Rage into the Valley
    // Cards push 4, lane tokens: the third wanted list.
    "replicated_ring",                 // Replicating Ring
    "tyranid_5_5_green",               // Old One Eye
    "eldrazi_horror_3_2",              // Wharf Infiltrator
    "kor_warrior_1_1_white",           // Squad Commander
    "first_mate_ragavan",              // Baral and Kari Zev
    "horror_x_artifact_not_phyrexian", // Profane Transfusion
    "primo_the_indivisible",           // Zimone, All-Questioning
    "survivor_1_1_red",                // Varchild, Betrayer of Kjeldor
    "assassin_1_1_black_lose",         // Vraska the Unseen
    "elemental_shaman_3_1_red_haste",  // Hostility
    "samurai_2_2_white_double_strike", // The Eternal Wanderer
    // Cards push 4, lane tokpieces.
    "goblin_1_1_red_attack_each_combat",            // Goblin Spymaster
    "elemental_0_1_red_returns_rekindling_phoenix", // Rekindling Phoenix
    "pilot_1_1_colorless_crews",                    // Prodigy's Prototype
    "smoke_blessing",                               // Smoke Spirits' Aid
    "the_tiger_god",                                // White Tiger, Ava Ayala
    "robot_villain_2_2_artifact",                   // Ultron Drone, Age of Ultron
    "leviathan_6_5_blue_hexproof",                  // Atlantis Attacks
    "ninja_turtle_spirit_1_1_white",                // The Last Ronin's Technique
    "ox_2_4_white",                                 // Transmogrifying Wand
];

/// Grown tokens with "When this token dies, create N [other grown token]": (token, what it makes, N).
/// `CardSet::load` adds the trigger, since a definition can't name another token's number.
pub const GROWN_DIES_INTO: &[(&str, &str, u8)] = &[
    ("ooze_2_2_green_dies_oozes", "ooze_1_1_green", 2), // Mitotic Slime
    ("fish_3_3_blue_dies_whale", "whale_6_6_blue_dies_kraken", 1), // Reef Worm
    ("whale_6_6_blue_dies_kraken", "kraken_9_9_blue", 1),
];

/// "This token's power and toughness are each equal to the number of [these] you control" (CR 604.3).
fn equal_to_your(what: W3cAWhat) -> (Option<W3cACount>, Option<W3cACount>) {
    let n = Some(W3cACount::Permanents(W3cAWho::You, what));
    (n, n)
}

/// The definition of the grown token `key` (see [`GROWN_TOKENS`]).
pub fn grown_token_def(key: &str) -> Option<CardDef> {
    let token = |name: &str, sub: &str, p, t, k, colors: [bool; 5]| {
        let mut d = CardDef::creature(name, "", p, t, k);
        d.token = true;
        d.subtypes = sub.split(' ').map(String::from).collect();
        d.colors = colors;
        d
    };
    // Colors WUBRG.
    match key {
        "ape_3_3_green" => Some(token(
            "Ape",
            "Ape",
            3,
            3,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Additive Evolution's 0/0 green and blue Fractal (it enters with three +1/+1 counters).
        "fractal" => Some(token(
            "Fractal",
            "Fractal",
            0,
            0,
            Keywords::NONE,
            [false, true, false, false, true],
        )),
        // Slash, Reptile Rampager's 2/2 red Mutant.
        "mutant" => Some(token(
            "Mutant",
            "Mutant",
            2,
            2,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Sandwurm Convergence's 5/5 green Wurm, without trample (`Tokens::wurm_5` has it).
        "wurm_5_no_trample" => Some(token(
            "Wurm",
            "Wurm",
            5,
            5,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Peter Parker's 2/1 green Spider with reach.
        "spider_2_1_green_reach" => Some(token(
            "Spider",
            "Spider",
            2,
            1,
            Keywords::REACH,
            [false, false, false, false, true],
        )),
        // Ral, Crackling Wit's "1/1 blue and red Otter creature token with prowess".
        "otter_ur_prowess" => {
            let mut d = token(
                "Otter",
                "Otter",
                1,
                1,
                Keywords::NONE,
                [false, true, false, true, false],
            );
            on(
                &mut d,
                When::YouCastNoncreature,
                vec![],
                vec![Effect::PumpSelf {
                    power: 1,
                    toughness: 1,
                }],
            );
            Some(d)
        }
        // Sokka, Tenacious Tactician's "1/1 white Ally creature token".
        "ally_1_1_white" => Some(token(
            "Ally",
            "Ally",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Shark Typhoon's "X/X blue Shark creature token with flying" (0/0, given X as it's made).
        "shark_x_flying" => Some(token(
            "Shark",
            "Shark",
            0,
            0,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        "elemental_4_4_blue_red" => {
            let t = token(
                "Elemental",
                "Elemental",
                4,
                4,
                Keywords::NONE,
                [false, true, false, true, false],
            );
            Some(t)
        }
        "sculpture_treasure_1_1" => {
            // '... with "{T}, Sacrifice this token: Add one mana of any color."' (CR 111.10a)
            let mut t = token(
                "Sculpture Treasure",
                "Sculpture Treasure",
                1,
                1,
                Keywords::NONE,
                [false; 5],
            );
            t.types.artifact = true;
            t.mana = Some(ManaSource::of(&Color::ALL));
            t.sac_for_mana = true;
            Some(t)
        }
        // Twitching Doll's "2/2 green Spider creature token with reach".
        "spider_2_2_reach" => Some(token(
            "Spider",
            "Spider",
            2,
            2,
            Keywords::REACH,
            [false, false, false, false, true],
        )),
        // Endrek Sahr's 1/1 black Thrull.
        "thrull_1_1_black" => Some(token(
            "Thrull",
            "Thrull",
            1,
            1,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Gisa, the Hellraiser's 2/2 blue and black Zombie Rogue.
        "zombie_rogue_ub" => Some(token(
            "Zombie Rogue",
            "Zombie Rogue",
            2,
            2,
            Keywords::NONE,
            [false, true, true, false, false],
        )),
        // Infernal Genesis's 1/1 black Minion.
        "minion_1_1_black" => Some(token(
            "Minion",
            "Minion",
            1,
            1,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Moseo's 1/1 black and green Pest with "Whenever this token attacks, you gain 1 life."
        "pest_bg_attack_life" => {
            let mut d = token(
                "Pest",
                "Pest",
                1,
                1,
                Keywords::NONE,
                [false, false, true, false, true],
            );
            d.triggers.push(Trigger {
                when: When::Attacks,
                ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
            });
            Some(d)
        }
        // The Skullspore Nexus's green Fungus Dinosaur: its base power and toughness are set as it's
        // created (`Effect::CreateTokenXxAmount`).
        "fungus_dinosaur_x" => Some(token(
            "Fungus Dinosaur",
            "Fungus Dinosaur",
            0,
            0,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Vivien on the Hunt's 4/4 green Rhino Warrior.
        "rhino_warrior_4_4_green" => Some(token(
            "Rhino Warrior",
            "Rhino Warrior",
            4,
            4,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Amass Zombies (Dreadhorde Invasion): "a 0/0 black Zombie Army creature token".
        "zombie_army" => Some(token(
            "Zombie Army",
            "Zombie Army",
            0,
            0,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Great Unclean One: "a 1/3 black Demon creature token named Plaguebearer of Nurgle".
        "plaguebearer_of_nurgle" => Some(token(
            "Plaguebearer of Nurgle",
            "Demon",
            1,
            3,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Teferi, Temporal Pilgrim's −2: a 2/2 blue Spirit with vigilance and "Whenever you draw a
        // card, put a +1/+1 counter on this token."
        "spirit_2_2_blue_vigilance_draws" => {
            let mut d = token(
                "Spirit",
                "Spirit",
                2,
                2,
                Keywords::VIGILANCE,
                [false, true, false, false, false],
            );
            on(&mut d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
            Some(d)
        }
        // The Council of Four: "a 2/2 white Knight creature token".
        "knight_2_2_white" => Some(token(
            "Knight",
            "Knight",
            2,
            2,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        "illusion_1_1_blue" => Some(token(
            "Illusion",
            "Illusion",
            1,
            1,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        "illusion_minn" => {
            // '... with "This token gets +1/+0 for each other Illusion you control."': a 0/1 that
            // gets +1/+0 for each Illusion you control, itself included.
            let mut t = token(
                "Illusion",
                "Illusion",
                0,
                1,
                Keywords::NONE,
                [false, true, false, false, false],
            );
            static_on(&mut t, Scope::This, false, Keywords::NONE);
            let st = t.statics.last_mut().expect("just added");
            st.power = 1;
            st.scale = Some(Scale::PerYouControlSubtype("Illusion"));
            Some(t)
        }
        // 12-14 wanted batch: 0/0, P/T set from X as created (`copy_base_pt`).
        "horror_x_artifact_colorless" => {
            let mut t = token(
                "Phyrexian Horror",
                "Phyrexian Horror",
                0,
                0,
                Keywords::NONE,
                [false; 5],
            );
            t.types.artifact = true;
            Some(t)
        }
        "wurm_x_green_trample_toxic1" => {
            let mut t = token(
                "Phyrexian Wurm",
                "Phyrexian Wurm",
                0,
                0,
                Keywords::TRAMPLE,
                [false, false, false, false, true],
            );
            t.toxic = 1;
            Some(t)
        }
        "toy_1_1_white" => {
            let mut t = token(
                "Toy",
                "Toy",
                1,
                1,
                Keywords::NONE,
                [true, false, false, false, false],
            );
            t.types.artifact = true;
            Some(t)
        }
        "jace_empower" => {
            // Empower Jace's token: "a blue Jace planeswalker token with 0 loyalty and
            // '−1: Surveil 1.' and '−3: Draw a card.'" (Reality Fracture). Not legendary.
            let mut t = token(
                "Jace",
                "Jace",
                0,
                0,
                Keywords::NONE,
                [false, true, false, false, false],
            );
            t.types.creature = false;
            t.types.planeswalker = true;
            t.loyalty = Some(0);
            loyalty(&mut t, -1, Ability::new(vec![], vec![Effect::Surveil { n: 1 }]));
            loyalty(&mut t, -3, Ability::new(vec![], vec![draw(1)]));
            Some(t)
        }
        // Omnath, Locus of Rage's landfall token.
        "elemental_5_5_red_green" => Some(token(
            "Elemental",
            "Elemental",
            5,
            5,
            Keywords::NONE,
            [false, false, false, true, true],
        )),
        // Hammer of Purphoros: "a 3/3 colorless Golem enchantment artifact creature token".
        // "It's an artifact with indestructible and "{T}: Add {C}. This mana can't be spent to cast a
        // nonartifact spell."" (The Great Mound): the Powerstone's mana.
        "vibranium" => {
            let mut d = artifact_token("Vibranium");
            d.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            d.zones.mana_not_for_nonartifact_spells = true;
            d.keywords = Keywords::INDESTRUCTIBLE;
            Some(d)
        }
        // Deeproot Waters: "a 1/1 blue Merfolk creature token with hexproof".
        "merfolk_1_1_blue_hexproof" => Some(token(
            "Merfolk",
            "Merfolk",
            1,
            1,
            Keywords::HEXPROOF,
            [false, true, false, false, false],
        )),
        // Chivalric Alliance, Xerex Strobe-Knight: "a 2/2 white and blue Knight creature token with
        // vigilance".
        "knight_2_2_white_blue_vigilance" => Some(token(
            "Knight",
            "Knight",
            2,
            2,
            Keywords::VIGILANCE,
            [true, true, false, false, false],
        )),
        // Josu Vess: "2/2 black Zombie Knight creature tokens with menace".
        "zombie_knight_2_2_black_menace" => Some(token(
            "Zombie Knight",
            "Zombie Knight",
            2,
            2,
            Keywords::MENACE,
            [false, false, true, false, false],
        )),
        // Madame Hydra: "a 2/1 black Villain creature token with menace".
        "villain_2_1_black_menace" => Some(token(
            "Villain",
            "Villain",
            2,
            1,
            Keywords::MENACE,
            [false, false, true, false, false],
        )),
        // Red Ghost: "a 3/3 red Ape Villain creature token with haste".
        "ape_villain_3_3_red_haste" => Some(token(
            "Ape Villain",
            "Ape Villain",
            3,
            3,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // Call the Bloodline: "a 1/1 black Vampire Knight creature token with lifelink".
        "vampire_knight_1_1_black_lifelink" => Some(token(
            "Vampire Knight",
            "Vampire Knight",
            1,
            1,
            Keywords::LIFELINK,
            [false, false, true, false, false],
        )),
        // Cha'DIch Investigator: "a 2/1 red Klingon Warrior creature token with haste".
        "klingon_warrior_2_1_red_haste" => Some(token(
            "Klingon Warrior",
            "Klingon Warrior",
            2,
            1,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // We Are the Borg: "a 1/1 colorless Borg artifact creature token".
        "borg_1_1_artifact" => {
            let mut t = token("Borg", "Borg", 1, 1, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Captain Janeway, M'Ress, Shuttlecraft Galileo, Worf: "a 1/1 red Officer creature token".
        "officer_1_1_red" => Some(token(
            "Officer",
            "Officer",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Tribble Cluster: "1/1 white Tribble creature tokens with \"This token can't block.\"".
        "tribble_1_1_white_cant_block" => {
            let mut t = token(
                "Tribble",
                "Tribble",
                1,
                1,
                Keywords::NONE,
                [true, false, false, false, false],
            );
            t.cant_block = true;
            Some(t)
        }
        // Scuttletide: "a 0/3 blue Crab creature token".
        "crab_0_3_blue" => Some(token(
            "Crab",
            "Crab",
            0,
            3,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Falcon and Redwing: "1/1 white Bird creature tokens with flying".
        "bird_1_1_white_flying" => Some(token(
            "Bird",
            "Bird",
            1,
            1,
            Keywords::FLYING,
            [true, false, false, false, false],
        )),
        // Urza's Factory: "a 2/2 colorless Assembly-Worker artifact creature token".
        "assembly_worker_2_2_artifact" => {
            let mut t = token(
                "Assembly-Worker",
                "Assembly-Worker",
                2,
                2,
                Keywords::NONE,
                [false; 5],
            );
            t.types.artifact = true;
            Some(t)
        }
        "golem_3_3_enchantment_artifact" => {
            let mut t = token("Golem", "Golem", 3, 3, Keywords::NONE, [false; 5]);
            t.types.enchantment = true;
            t.types.artifact = true;
            Some(t)
        }
        // Verix Bladewing: "Karox Bladewing, a legendary 4/4 red Dragon creature token with flying".
        "karox_bladewing" => {
            let mut t = token(
                "Karox Bladewing",
                "Dragon",
                4,
                4,
                Keywords::FLYING,
                [false, false, false, true, false],
            );
            t.types.legendary = true;
            Some(t)
        }
        // Faerie Formation: "a 1/1 blue Faerie creature token with flying".
        "faerie_1_1_blue_flying" => Some(token(
            "Faerie",
            "Faerie",
            1,
            1,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        // Elemental Eruption: "a 4/4 red Dragon Elemental creature token with flying and prowess"
        // (prowess as the Otter's).
        "dragon_elemental_4_4_red_flying_prowess" => {
            let mut d = token(
                "Dragon Elemental",
                "Dragon Elemental",
                4,
                4,
                Keywords::FLYING,
                [false, false, false, true, false],
            );
            on(
                &mut d,
                When::YouCastNoncreature,
                vec![],
                vec![Effect::PumpSelf {
                    power: 1,
                    toughness: 1,
                }],
            );
            Some(d)
        }
        // Nadir Kraken: "a 1/1 blue Tentacle creature token".
        "tentacle_1_1_blue" => Some(token(
            "Tentacle",
            "Tentacle",
            1,
            1,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Detective of the Month: "a 2/2 white and blue Detective creature token".
        "detective_2_2_white_blue" => Some(token(
            "Detective",
            "Detective",
            2,
            2,
            Keywords::NONE,
            [true, true, false, false, false],
        )),
        // Regisaur Alpha, Thundering Spineback: "a 3/3 green Dinosaur creature token with trample".
        "dinosaur_3_3_green_trample" => Some(token(
            "Dinosaur",
            "Dinosaur",
            3,
            3,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // Trudge Garden: "a 4/4 green Fungus Beast creature token with trample".
        "fungus_beast_4_4_green_trample" => Some(token(
            "Fungus Beast",
            "Fungus Beast",
            4,
            4,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // Triplicate Titan: "a 3/3 colorless Golem artifact creature token with flying" (and with
        // vigilance, and with trample).
        "golem_3_3_artifact_flying" | "golem_3_3_artifact_vigilance" | "golem_3_3_artifact_trample" => {
            let k = match key {
                "golem_3_3_artifact_flying" => Keywords::FLYING,
                "golem_3_3_artifact_vigilance" => Keywords::VIGILANCE,
                _ => Keywords::TRAMPLE,
            };
            let mut t = token("Golem", "Golem", 3, 3, k, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Hunted Lammasu: "a 4/4 black Horror creature token".
        "horror_4_4_black" => Some(token(
            "Horror",
            "Horror",
            4,
            4,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Golem Foundry: "a 3/3 colorless Golem artifact creature token".
        "golem_3_3_artifact" => {
            let mut t = token("Golem", "Golem", 3, 3, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Titan Forge: "a 9/9 colorless Golem artifact creature token".
        "golem_9_9_artifact" => {
            let mut t = token("Golem", "Golem", 9, 9, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Selesnya Charm: "a 2/2 white Knight creature token with vigilance".
        "knight_2_2_white_vigilance" => Some(token(
            "Knight",
            "Knight",
            2,
            2,
            Keywords::VIGILANCE,
            [true, false, false, false, false],
        )),
        // Storm Herd: "1/1 white Pegasus creature tokens with flying".
        "pegasus_1_1_white_flying" => Some(token(
            "Pegasus",
            "Pegasus",
            1,
            1,
            Keywords::FLYING,
            [true, false, false, false, false],
        )),
        // Penumbra Spider: "a 2/4 black Spider creature token with reach".
        "spider_2_4_black_reach" => Some(token(
            "Spider",
            "Spider",
            2,
            4,
            Keywords::REACH,
            [false, false, true, false, false],
        )),
        // Gargoyle Castle: "a 3/4 colorless Gargoyle artifact creature token with flying".
        "gargoyle_3_4_artifact_flying" => {
            let mut t = token("Gargoyle", "Gargoyle", 3, 4, Keywords::FLYING, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Gwyllion Hedge-Mage: "a 1/1 white Kithkin Soldier creature token".
        "kithkin_soldier_1_1_white" => Some(token(
            "Kithkin Soldier",
            "Kithkin Soldier",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        "cat_2_2_white" => Some(token(
            "Cat",
            "Cat",
            2,
            2,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        "goblin_1_1_red" => Some(token(
            "Goblin",
            "Goblin",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        "elephant_3_3_green" => Some(token(
            "Elephant",
            "Elephant",
            3,
            3,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        "squirrel_1_1_green" => Some(token(
            "Squirrel",
            "Squirrel",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        "soldier_2_2_white_vigilance" => Some(token(
            "Soldier",
            "Soldier",
            2,
            2,
            Keywords::VIGILANCE,
            [true, false, false, false, false],
        )),
        "zombie_warrior_4_4_black_vigilance" => Some(token(
            "Zombie Warrior",
            "Zombie Warrior",
            4,
            4,
            Keywords::VIGILANCE,
            [false, false, true, false, false],
        )),
        "human_warrior_1_1_white" => Some(token(
            "Human Warrior",
            "Human Warrior",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        "centaur_3_3_green_pro_black" => {
            // Protection from black: a static on itself, as Karmic Guide's.
            let mut d = token(
                "Centaur",
                "Centaur",
                3,
                3,
                Keywords::NONE,
                [false, false, false, false, true],
            );
            static_on(&mut d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, false, true, false, false];
            Some(d)
        }
        "cat_1_1_green" => Some(token(
            "Cat",
            "Cat",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        "beast_4_4_green" => Some(token(
            "Beast",
            "Beast",
            4,
            4,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        "phyrexian_myr_1_1_artifact" => {
            let mut t = token("Phyrexian Myr", "Phyrexian Myr", 1, 1, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        "pentavite_1_1_artifact_flying" => {
            let mut t = token("Pentavite", "Pentavite", 1, 1, Keywords::FLYING, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        "cat_1_1_white_lifelink" => Some(token(
            "Cat",
            "Cat",
            1,
            1,
            Keywords::LIFELINK,
            [true, false, false, false, false],
        )),
        "sliver_1_1_colorless" => Some(token("Sliver", "Sliver", 1, 1, Keywords::NONE, [false; 5])),
        // Mabel, Heir to Cragflame: "Cragflame, a legendary colorless Equipment artifact token with
        // 'Equipped creature gets +1/+1 and has vigilance, trample, and haste' and equip {2}".
        "cragflame" => {
            let mut d = artifact_token("Cragflame");
            d.subtypes = vec!["Equipment".to_string()];
            d.types.legendary = true;
            let kw = Keywords::VIGILANCE.with(Keywords::TRAMPLE).with(Keywords::HASTE);
            attached(&mut d, false, 1, 1, kw);
            equip(&mut d, "{2}");
            Some(d)
        }
        "dwarf_1_1_red" => Some(token(
            "Dwarf",
            "Dwarf",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        "ox_2_2_white" => Some(token(
            "Ox",
            "Ox",
            2,
            2,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        "kor_soldier_1_1_white" => Some(token(
            "Kor Soldier",
            "Kor Soldier",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Tuktuk the Explorer: "Tuktuk the Returned, a legendary 5/5 colorless Goblin Golem artifact
        // creature token".
        "tuktuk_the_returned" => {
            let mut t = token(
                "Tuktuk the Returned",
                "Goblin Golem",
                5,
                5,
                Keywords::NONE,
                [false; 5],
            );
            t.types.artifact = true;
            t.types.legendary = true;
            Some(t)
        }
        // Call the Skybreaker: "a 5/5 blue and red Elemental creature token with flying".
        "elemental_5_5_blue_red_flying" => Some(token(
            "Elemental",
            "Elemental",
            5,
            5,
            Keywords::FLYING,
            [false, true, false, true, false],
        )),
        // Hunted Dragon: "2/2 white Knight creature tokens with first strike".
        "knight_2_2_white_first_strike" => Some(token(
            "Knight",
            "Knight",
            2,
            2,
            Keywords::FIRST_STRIKE,
            [true, false, false, false, false],
        )),
        // Retrofitter Foundry: "a 4/4 colorless Construct artifact creature token".
        "construct_4_4_artifact" => {
            let mut t = token("Construct", "Construct", 4, 4, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Three Blind Mice: "a 1/1 white Mouse creature token".
        "mouse_1_1_white" => Some(token(
            "Mouse",
            "Mouse",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Wake the Dragon: 'a 6/6 black and red Dragon creature token with flying, menace, and
        // "Whenever this token deals combat damage to a player, gain control of target artifact
        // that player controls."' ("That player": the defending player, game/mp_pd.rs.)
        "dragon_6_6_black_red_wake" => {
            let mut t = token(
                "Dragon",
                "Dragon",
                6,
                6,
                Keywords::FLYING.with(Keywords::MENACE),
                [false, false, true, true, false],
            );
            let theirs = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                artifacts: true,
                controller: Controller::Opponent,
                mp_that_player: true,
                ..Filter::ANY
            };
            t.triggers.push(Trigger {
                when: When::DealsCombatDamageToPlayer,
                ability: Ability::new(
                    vec![theirs],
                    vec![Effect::LaneLpPa(bolt_core::LpPaEffect::GainControl(0))],
                ),
            });
            Some(t)
        }
        // Thragtusk, Garruk Wildspeaker: "a 3/3 green Beast creature token".
        "beast_3_3_green" => Some(token(
            "Beast",
            "Beast",
            3,
            3,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Skirsdag High Priest: "a 5/5 black Demon creature token with flying".
        "demon_5_5_black_flying" => Some(token(
            "Demon",
            "Demon",
            5,
            5,
            Keywords::FLYING,
            [false, false, true, false, false],
        )),
        // "2/2 white Astartes Warrior creature tokens with vigilance".
        "astartes_warrior_2_2_white_vigilance" => Some(token(
            "Astartes Warrior",
            "Astartes Warrior",
            2,
            2,
            Keywords::VIGILANCE,
            [true, false, false, false, false],
        )),
        // "a 1/1 white Human Soldier creature token".
        "human_soldier_1_1_white" => Some(token(
            "Human Soldier",
            "Human Soldier",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // "a 1/1 white Soldier creature token".
        "soldier_1_1_white" => Some(token(
            "Soldier",
            "Soldier",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Tooth and Claw: "a 3/1 red Beast creature token named Carnivore".
        "carnivore" => Some(token(
            "Carnivore",
            "Beast",
            3,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Big Mother Mouser: "1/1 colorless Robot artifact creature tokens".
        "robot_1_1_artifact" => {
            let mut t = token("Robot", "Robot", 1, 1, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Architect of the Untamed: "a 6/6 colorless Beast artifact creature token".
        "beast_6_6_artifact" => {
            let mut t = token("Beast", "Beast", 6, 6, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // "a 2/2 blue Bird creature token with flying".
        "bird_2_2_blue_flying" => Some(token(
            "Bird",
            "Bird",
            2,
            2,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        // Quintorius: "a 3/2 red and white Spirit creature token".
        "spirit_3_2_red_white" => Some(token(
            "Spirit",
            "Spirit",
            3,
            2,
            Keywords::NONE,
            [true, false, false, true, false],
        )),
        // The Earth King: "a 4/4 green Bear creature token".
        "bear_4_4_green" => Some(token(
            "Bear",
            "Bear",
            4,
            4,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // "a 3/3 green Centaur creature token".
        "centaur_3_3_green" => Some(token(
            "Centaur",
            "Centaur",
            3,
            3,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // "a 4/4 green Rhino creature token with trample".
        "rhino_4_4_green_trample" => Some(token(
            "Rhino",
            "Rhino",
            4,
            4,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // Recon Craft Theta: "a 0/0 blue Alien creature token".
        "alien_0_0_blue" => Some(token(
            "Alien",
            "Alien",
            0,
            0,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Visions of Glory: "a 1/1 white Human creature token".
        "human_1_1_white" => Some(token(
            "Human",
            "Human",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Mardu Strike Leader: "a 2/1 black Warrior creature token".
        "warrior_2_1_black" => Some(token(
            "Warrior",
            "Warrior",
            2,
            1,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Spoils of Blood: "an X/X black Horror creature token" (0/0, P/T set from X).
        "horror_x_black" => Some(token(
            "Horror",
            "Horror",
            0,
            0,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Fallout's Junk: 'an artifact with "{T}, Sacrifice this token: Exile the top card of your
        // library. You may play that card this turn. Activate only as a sorcery."' (CR 111.10s)
        "junk" => {
            let mut d = artifact_token("Junk");
            d.activated.push(Activated {
                tap: true,
                sacrifice_self: true,
                sorcery: true,
                ability: Ability::new(vec![], vec![Effect::ExileTopToPlayThisTurn(1)]),
                ..Activated::default()
            });
            Some(d)
        }
        // Farid: "a colorless artifact token named Scrap" (no subtype, no abilities).
        "scrap" => {
            let mut d = artifact_token("Scrap");
            d.subtypes.clear();
            Some(d)
        }
        // "a 1/1 green Elf creature token".
        "elf_1_1_green" => Some(token(
            "Elf",
            "Elf",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Prismari Pianist: "a 1/1 blue and red Elemental creature token".
        "elemental_1_1_blue_red" => Some(token(
            "Elemental",
            "Elemental",
            1,
            1,
            Keywords::NONE,
            [false, true, false, true, false],
        )),
        // Grove of the Guardian: "an 8/8 green and white Elemental creature token with vigilance".
        "elemental_8_8_green_white_vigilance" => Some(token(
            "Elemental",
            "Elemental",
            8,
            8,
            Keywords::VIGILANCE,
            [true, false, false, false, true],
        )),
        // Sek'Kuar: "a 3/1 black and red Graveborn creature token with haste".
        "graveborn_3_1_black_red_haste" => Some(token(
            "Graveborn",
            "Graveborn",
            3,
            1,
            Keywords::HASTE,
            [false, false, true, true, false],
        )),
        // Sprouting Thrinax: "1/1 green Saproling creature tokens".
        "saproling_1_1_green" => Some(token(
            "Saproling",
            "Saproling",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Kari Zev: "Ragavan, a legendary 2/1 red Monkey creature token".
        "ragavan" => {
            let mut t = token(
                "Ragavan",
                "Monkey",
                2,
                1,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            t.types.legendary = true;
            Some(t)
        }
        // Doomsday Confluence: "a 3/3 black Dalek artifact creature token with menace".
        "dalek_3_3_black_artifact_menace" => {
            let mut t = token(
                "Dalek",
                "Dalek",
                3,
                3,
                Keywords::MENACE,
                [false, false, true, false, false],
            );
            t.types.artifact = true;
            Some(t)
        }
        // Roc Egg: "a 3/3 white Bird creature token with flying".
        "bird_3_3_white_flying" => Some(token(
            "Bird",
            "Bird",
            3,
            3,
            Keywords::FLYING,
            [true, false, false, false, false],
        )),
        // Wingmate Roc: "a 3/4 white Bird creature token with flying".
        "bird_3_4_white_flying" => Some(token(
            "Bird",
            "Bird",
            3,
            4,
            Keywords::FLYING,
            [true, false, false, false, false],
        )),
        // Brimaz: "a 1/1 white Cat Soldier creature token with vigilance".
        "cat_soldier_1_1_white_vigilance" => Some(token(
            "Cat Soldier",
            "Cat Soldier",
            1,
            1,
            Keywords::VIGILANCE,
            [true, false, false, false, false],
        )),
        // Broodhatch Nantuko: "1/1 green Insect creature tokens".
        "insect_1_1_green" => Some(token(
            "Insect",
            "Insect",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Automated Assembly Line: "a tapped 3/3 colorless Robot artifact creature token".
        // Pursued Whale: "a 1/1 red Pirate creature token with \"This token can't block\" and \"Creatures
        // you control attack each combat if able.\""
        "pirate_1_1_red_cant_block_yours_attack" => {
            use bolt_core::{
                W4cRestrictGoal as Goal, W4cRestrictRule as Rule, W4cRestrictWhen as When,
                W4cRestrictWho as Who, W4cRestrictWhom as Whom,
            };
            let mut t = token(
                "Pirate",
                "Pirate",
                1,
                1,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            t.mana_ext.w4c_restrict.rules = vec![
                (When::Always, Rule::CantBlock(Who::THIS, Whom::Anyone)),
                (When::Always, Rule::MustAttack(Who::YOURS, Goal::Any)),
            ];
            Some(t)
        }
        "robot_3_3_artifact" => {
            let mut t = token("Robot", "Robot", 3, 3, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Sophia: "Tiny, a legendary 2/2 green Dog Detective creature token with trample".
        "tiny" => {
            let mut t = token(
                "Tiny",
                "Dog Detective",
                2,
                2,
                Keywords::TRAMPLE,
                [false, false, false, false, true],
            );
            t.types.legendary = true;
            Some(t)
        }
        // Zendikar's Roil: "a 2/2 green Elemental creature token".
        "elemental_2_2_green" => Some(token(
            "Elemental",
            "Elemental",
            2,
            2,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Walker of the Grove: "a 4/4 green Elemental creature token".
        "elemental_4_4_green" => Some(token(
            "Elemental",
            "Elemental",
            4,
            4,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Voice of the Woods: "a 7/7 green Elemental creature token with trample".
        "elemental_7_7_green_trample" => Some(token(
            "Elemental",
            "Elemental",
            7,
            7,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // "a 3/3 black Wraith creature token with menace".
        "wraith_3_3_black_menace" => Some(token(
            "Wraith",
            "Wraith",
            3,
            3,
            Keywords::MENACE,
            [false, false, true, false, false],
        )),
        // Map: 'an artifact with "{1}, {T}, Sacrifice this token: Target creature you control
        // explores. Activate only as a sorcery."' (CR 111.10r)
        "map" => {
            let mut d = artifact_token("Map");
            d.activated.push(Activated {
                mana: ManaCost::parse("{1}").expect("cost"),
                tap: true,
                sacrifice_self: true,
                sorcery: true,
                ability: Ability::new(vec![YOUR_CREATURE], vec![Effect::Explore(0)]),
                ..Activated::default()
            });
            Some(d)
        }
        // Wasitora: "a 3/3 black, red, and green Cat Dragon creature token with flying".
        "cat_dragon_3_3_brg_flying" => Some(token(
            "Cat Dragon",
            "Cat Dragon",
            3,
            3,
            Keywords::FLYING,
            [false, false, true, true, true],
        )),
        // Wickersmith's Tools: "2/2 colorless Scarecrow artifact creature tokens".
        "scarecrow_2_2_artifact" => {
            let mut t = token("Scarecrow", "Scarecrow", 2, 2, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Preston Garvey: 'a green Aura enchantment token named Settlement ... It has enchant land and
        // "Enchanted land has '{T}: Add one mana of any color.'"' (as Abundant Growth's grant).
        "settlement" => {
            let mut d = CardDef {
                name: "Settlement".to_string(),
                types: Types {
                    enchantment: true,
                    ..Types::default()
                },
                subtypes: vec!["Aura".to_string()],
                token: true,
                aura: true,
                ..CardDef::default()
            };
            d.colors = [false, false, false, false, true];
            d.gr_pd.enchanted_land_any_color = true;
            Some(d)
        }
        // Biogenic Ooze: "a 2/2 green Ooze creature token".
        "ooze_2_2_green" => Some(token(
            "Ooze",
            "Ooze",
            2,
            2,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Termagant Swarm: "1/1 green Tyranid creature tokens".
        "tyranid_1_1_green" => Some(token(
            "Tyranid",
            "Tyranid",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // The Monster Role (CR 111.10j): an Aura token, "Enchanted creature gets +1/+1 and has trample."
        "monster_role" => {
            let mut d = CardDef {
                name: "Monster Role".to_string(),
                types: Types {
                    enchantment: true,
                    ..Types::default()
                },
                subtypes: vec!["Aura".to_string(), "Role".to_string()],
                token: true,
                aura: true,
                ..CardDef::default()
            };
            attached(&mut d, false, 1, 1, Keywords::TRAMPLE);
            Some(d)
        }
        // Chishiro: "a 2/2 red Spirit creature token with menace".
        "spirit_2_2_red_menace" => Some(token(
            "Spirit",
            "Spirit",
            2,
            2,
            Keywords::MENACE,
            [false, false, false, true, false],
        )),
        // Iraxxa: "a 2/2 red Alien Warrior creature token".
        "alien_warrior_2_2_red" => Some(token(
            "Alien Warrior",
            "Alien Warrior",
            2,
            2,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Mortarion: "2/2 black Astartes Warrior creature tokens with menace".
        "astartes_warrior_2_2_black_menace" => Some(token(
            "Astartes Warrior",
            "Astartes Warrior",
            2,
            2,
            Keywords::MENACE,
            [false, false, true, false, false],
        )),
        // 'a tapped Planet land token named New Planet with "{T}: Add one mana of any color."' (the
        // makers create it tapped; the token itself has no enters-tapped).
        "new_planet" => Some(CardDef {
            name: "New Planet".to_string(),
            types: Types {
                land: true,
                ..Types::default()
            },
            subtypes: vec!["Planet".to_string()],
            mana: Some(ManaSource::of(&Color::ALL)),
            token: true,
            ..CardDef::default()
        }),
        // Aerid Konstrari: 'a Heartwood token (a red and green artifact with "{T}: Add {R} or {G}.")'.
        "heartwood" => {
            let mut d = artifact_token("Heartwood");
            d.colors = [false, false, false, true, true];
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            Some(d)
        }
        // "a 2/2 colorless Wizard Soldier creature token named Cadet".
        "cadet" => Some(token("Cadet", "Wizard Soldier", 2, 2, Keywords::NONE, [false; 5])),
        // Iron Hills Blacksmith: 'a colorless Equipment artifact token named Axe with "Equipped
        // creature gets +1/+0" and equip {2}'.
        "axe" => {
            let mut d = artifact_token("Axe");
            d.subtypes = vec!["Equipment".to_string()];
            attached(&mut d, false, 1, 0, Keywords::NONE);
            equip(&mut d, "{2}");
            Some(d)
        }
        // Doctor Doom: "3/3 colorless Robot Villain artifact creature tokens named Doombot".
        "doombot" => {
            let mut t = token("Doombot", "Robot Villain", 3, 3, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // "a 4/4 green Beast creature token with trample".
        "beast_4_4_green_trample" => Some(token(
            "Beast",
            "Beast",
            4,
            4,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // Mutagen: 'an artifact with "{1}, {T}, Sacrifice this token: Put a +1/+1 counter on target
        // creature. Activate only as a sorcery."' (Shellshock's reminder text).
        "mutagen" => {
            let mut d = artifact_token("Mutagen");
            d.activated.push(Activated {
                mana: ManaCost::parse("{1}").expect("cost"),
                tap: true,
                sacrifice_self: true,
                sorcery: true,
                ability: Ability::new(vec![Filter::CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                ..Activated::default()
            });
            Some(d)
        }
        // Ardoz: "a 1/1 red Goblin creature token with haste".
        "goblin_1_1_red_haste" => Some(token(
            "Goblin",
            "Goblin",
            1,
            1,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // Grismold: "a 1/1 green Plant creature token".
        "plant_1_1_green" => Some(token(
            "Plant",
            "Plant",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Spiked Corridor: '1/1 red Devil creature tokens with "When this token dies, it deals 1 damage
        // to any target."'
        "devil_1_1_red_dies_damage" => {
            let mut t = token(
                "Devil",
                "Devil",
                1,
                1,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            on(
                &mut t,
                When::Dies,
                vec![Filter::ANY],
                vec![damage(1, Recipient::Target(0))],
            );
            Some(t)
        }
        // Cybernetica Datasmith: 'a 4/4 colorless Robot artifact creature token with "This token can't
        // block."'
        "robot_4_4_artifact_cant_block" => {
            let mut t = token("Robot", "Robot", 4, 4, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            t.cant_block = true;
            Some(t)
        }
        // Ishkanah: "1/2 green Spider creature tokens with reach".
        "spider_1_2_green_reach" => Some(token(
            "Spider",
            "Spider",
            1,
            2,
            Keywords::REACH,
            [false, false, false, false, true],
        )),
        // Vulshok Factory: "an X/X colorless Golem artifact creature token with haste" (0/0, P/T set
        // from X as it's created).
        "golem_x_artifact_haste" => {
            let mut t = token("Golem", "Golem", 0, 0, Keywords::HASTE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Retreat to Emeria: "a 1/1 white Kor Ally creature token".
        "kor_ally_1_1_white" => Some(token(
            "Kor Ally",
            "Kor Ally",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Hapatra: "a 1/1 green Snake creature token with deathtouch".
        "snake_1_1_green_deathtouch" => Some(token(
            "Snake",
            "Snake",
            1,
            1,
            Keywords::DEATHTOUCH,
            [false, false, false, false, true],
        )),
        // Tyranid Invasion: "3/3 green Tyranid Warrior creature tokens with trample".
        "tyranid_warrior_3_3_green_trample" => Some(token(
            "Tyranid Warrior",
            "Tyranid Warrior",
            3,
            3,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // Izoni: "a 1/1 black and green Insect creature token".
        "insect_1_1_black_green" => Some(token(
            "Insect",
            "Insect",
            1,
            1,
            Keywords::NONE,
            [false, false, true, false, true],
        )),
        // Talrand's Invocation: "2/2 blue Drake creature tokens with flying".
        "drake_2_2_blue_flying" => Some(token(
            "Drake",
            "Drake",
            2,
            2,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        // Overlord of the Mistmoors: "2/1 white Insect creature tokens with flying".
        "insect_2_1_white_flying" => Some(token(
            "Insect",
            "Insect",
            2,
            1,
            Keywords::FLYING,
            [true, false, false, false, false],
        )),
        // Patagia Viper: "1/1 green and blue Snake creature tokens".
        "snake_1_1_green_blue" => Some(token(
            "Snake",
            "Snake",
            1,
            1,
            Keywords::NONE,
            [false, true, false, false, true],
        )),
        // Jedit Ojanen of Efrava: "a 2/2 green Cat Warrior creature token with forestwalk".
        "cat_warrior_2_2_green_forestwalk" => Some(token(
            "Cat Warrior",
            "Cat Warrior",
            2,
            2,
            Keywords::FORESTWALK,
            [false, false, false, false, true],
        )),
        // Mage's Attendant: 'a 1/1 blue Wizard creature token with "{1}, Sacrifice this token: Counter
        // target noncreature spell unless its controller pays {1}."'
        "wizard_1_1_blue_counters" => {
            let mut t = token(
                "Wizard",
                "Wizard",
                1,
                1,
                Keywords::NONE,
                [false, true, false, false, false],
            );
            let noncreature = Filter {
                spell_creature: Some(false),
                ..SPELL
            };
            let n = activated(
                &mut t,
                "{1}",
                false,
                vec![noncreature],
                vec![Effect::CounterUnlessPays(0, 1, 1)],
            );
            t.activated[n].sacrifice_self = true;
            Some(t)
        }
        // Marsh Flitter: "1/1 black Goblin Rogue creature tokens".
        "goblin_rogue_1_1_black" => Some(token(
            "Goblin Rogue",
            "Goblin Rogue",
            1,
            1,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Tyranid Harridan: "a 1/1 blue Tyranid Gargoyle creature token with flying".
        "tyranid_gargoyle_1_1_blue_flying" => Some(token(
            "Tyranid Gargoyle",
            "Tyranid Gargoyle",
            1,
            1,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        // Sand Scout: "a 1/1 red, green, and white Sand Warrior creature token".
        "sand_warrior_1_1_red_green_white" => Some(token(
            "Sand Warrior",
            "Sand Warrior",
            1,
            1,
            Keywords::NONE,
            [true, false, false, true, true],
        )),
        // Fathom Fleet Captain: "a 2/2 black Pirate creature token with menace".
        "pirate_2_2_black_menace" => Some(token(
            "Pirate",
            "Pirate",
            2,
            2,
            Keywords::MENACE,
            [false, false, true, false, false],
        )),
        // Nahiri, the Lithomancer: the indestructible Equipment, +5/+5 and double strike, equip {0}.
        "stoneforged_blade" => {
            let mut d = artifact_token("Stoneforged Blade");
            d.subtypes = vec!["Equipment".to_string()];
            d.keywords = Keywords::INDESTRUCTIBLE;
            attached(&mut d, false, 5, 5, Keywords::DOUBLE_STRIKE);
            equip(&mut d, "{0}");
            Some(d)
        }
        // Angelic Aberration: "4/4 colorless Eldrazi Angel creature tokens with flying and vigilance".
        "eldrazi_angel_4_4_flying_vigilance" => Some(token(
            "Eldrazi Angel",
            "Eldrazi Angel",
            4,
            4,
            Keywords::FLYING.with(Keywords::VIGILANCE),
            [false, false, false, false, false],
        )),
        // Gylwain: the Royal Role, +1/+1 and ward {1}.
        "royal_role" => {
            let mut d = CardDef {
                name: "Royal Role".to_string(),
                types: Types {
                    enchantment: true,
                    ..Types::default()
                },
                subtypes: vec!["Aura".to_string(), "Role".to_string()],
                token: true,
                aura: true,
                enchanted_ward: ManaCost::parse("{1}"),
                ..CardDef::default()
            };
            attached(&mut d, false, 1, 1, Keywords::NONE);
            Some(d)
        }
        // One Dozen Eyes: "a 5/5 green Beast creature token".
        "beast_5_5_green" => Some(token(
            "Beast",
            "Beast",
            5,
            5,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Melded Moxite, Wedgelight Rammer, Biomechan Engineer: "a 2/2 colorless Robot artifact creature token".
        "robot_2_2_artifact" => {
            let mut t = token(
                "Robot",
                "Robot",
                2,
                2,
                Keywords::NONE,
                [false, false, false, false, false],
            );
            t.types.artifact = true;
            Some(t)
        }
        // Friendly Neighborhood, Spider-Girl: "1/1 green and white Human Citizen creature tokens".
        "human_citizen_1_1_green_white" => Some(token(
            "Human Citizen",
            "Human Citizen",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, true],
        )),
        // Moogles' Valor: "a 1/2 white Moogle creature token with lifelink".
        "moogle_1_2_white_lifelink" => Some(token(
            "Moogle",
            "Moogle",
            1,
            2,
            Keywords::LIFELINK,
            [true, false, false, false, false],
        )),
        // Merrow Skyswimmer: "a 1/1 white and blue Merfolk creature token".
        "merfolk_1_1_white_blue" => Some(token(
            "Merfolk",
            "Merfolk",
            1,
            1,
            Keywords::NONE,
            [true, true, false, false, false],
        )),
        // Strife Scholar, Garrison Excavator: "a 2/2 red and white Spirit creature token"
        "spirit_2_2_red_white" => Some(token(
            "Spirit",
            "Spirit",
            2,
            2,
            Keywords::NONE,
            [true, false, false, true, false],
        )),
        // Hologram Stalker: "a 3/3 colorless Illusion artifact creature token"
        "illusion_3_3_artifact" => {
            let mut t = token("Illusion", "Illusion", 3, 3, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Stone-Giant of High Pass: "a 3/1 colorless Wall artifact creature token with defender named Stone Boulder"
        "stone_boulder" => {
            let mut t = token("Stone Boulder", "Wall", 3, 1, Keywords::DEFENDER, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Super-Skrull: "a 0/4 colorless Wall creature token with defender"
        "wall_0_4_defender" => Some(token("Wall", "Wall", 0, 4, Keywords::DEFENDER, [false; 5])),
        // Mole Man: 'a 1/1 green Minion creature token named Moloid with "Whenever this token attacks, you may mill a card."'
        "moloid" => {
            let mut t = token(
                "Moloid",
                "Minion",
                1,
                1,
                Keywords::NONE,
                [false, false, false, false, true],
            );
            may(
                &mut t,
                When::Attacks,
                vec![],
                vec![Effect::Mill { who: Who::You, n: 1 }],
            );
            Some(t)
        }
        // Falcon: 'Redwing, a legendary 1/1 blue Bird Scout creature token with flying and "Whenever Redwing attacks, surveil 1."'
        "redwing" => {
            let mut t = token(
                "Redwing",
                "Bird Scout",
                1,
                1,
                Keywords::FLYING,
                [false, true, false, false, false],
            );
            t.types.legendary = true;
            on(&mut t, When::Attacks, vec![], vec![Effect::Surveil { n: 1 }]);
            Some(t)
        }
        // Kwia Vigorbloom: 'a colorless artifact token named Lotus with "{T}, Sacrifice this token: Add three mana of any one color."'
        "lotus" => {
            let mut d = artifact_token("Lotus");
            d.subtypes.clear();
            // A mana ability (CR 605.1a), as Lion's Eye Diamond's.
            let n = activated(&mut d, "", true, vec![], vec![Effect::AddManaOneColor(3)]);
            d.activated[n].sacrifice_self = true;
            Some(d)
        }
        // Ka-Zar: 'Zabu, a legendary 2/2 green Cat creature token with "Landfall — Whenever a land you control enters, put a +1/+1 counter on Zabu."'
        "zabu" => {
            let mut t = token(
                "Zabu",
                "Cat",
                2,
                2,
                Keywords::NONE,
                [false, false, false, false, true],
            );
            t.types.legendary = true;
            on(
                &mut t,
                When::LandYouControlEnters,
                vec![],
                vec![Effect::CountersSelf { n: 1 }],
            );
            Some(t)
        }
        // Borough Backup: "3/2 white Hero creature tokens with vigilance"
        "hero_3_2_white_vigilance" => Some(token(
            "Hero",
            "Hero",
            3,
            2,
            Keywords::VIGILANCE,
            [true, false, false, false, false],
        )),
        // Sela: "a tapped 2/2 black Romulan creature token" (its maker taps it)
        "romulan_2_2_black" => Some(token(
            "Romulan",
            "Romulan",
            2,
            2,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Cleveland Booker: 'a 2/2 red and green Worm creature token with "This token can't block."'
        "worm_2_2_red_green_cant_block" => {
            let mut t = token(
                "Worm",
                "Worm",
                2,
                2,
                Keywords::NONE,
                [false, false, false, true, true],
            );
            t.cant_block = true;
            Some(t)
        }
        // The Sentry: 'The Void, a legendary 5/5 black Horror Villain creature token with flying, indestructible, and "The Void attacks each combat if able."'
        "the_void" => {
            let mut t = token(
                "The Void",
                "Horror Villain",
                5,
                5,
                Keywords::FLYING.with(Keywords::INDESTRUCTIBLE),
                [false, false, true, false, false],
            );
            t.types.legendary = true;
            t.must_attack = true;
            Some(t)
        }
        // Eternal Student: "1/1 white and black Inkling creature tokens with flying"
        "inkling_1_1_white_black_flying" => Some(token(
            "Inkling",
            "Inkling",
            1,
            1,
            Keywords::FLYING,
            [true, false, true, false, false],
        )),
        // Artistic Process: "a 3/3 blue and red Elemental creature token with flying"
        "elemental_3_3_blue_red_flying" => Some(token(
            "Elemental",
            "Elemental",
            3,
            3,
            Keywords::FLYING,
            [false, true, false, true, false],
        )),
        // Mutable Explorer: 'a Mutavault token' (a land with "{T}: Add {C}" and "{1}: This token becomes a 2/2 creature with all creature types until end of turn. It's still a land.")
        "mutavault" => {
            let mut d = CardDef {
                name: "Mutavault".to_string(),
                types: Types {
                    land: true,
                    ..Types::default()
                },
                mana: Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                }),
                token: true,
                ..CardDef::default()
            };
            let animate = Effect::BecomeCreatureUntilEotWith {
                power: 2,
                toughness: 2,
                subtypes: &[],
                keywords: Keywords::NONE,
                colors: None,
                artifact: false,
                all_creature_types: true,
            };
            activated(&mut d, "{1}", false, vec![], vec![animate]);
            Some(d)
        }
        // Boggart Mischief, Elder Auntie, Sourbread Auntie: "a 1/1 black and red Goblin creature token"
        "goblin_1_1_black_red" => Some(token(
            "Goblin",
            "Goblin",
            1,
            1,
            Keywords::NONE,
            [false, false, true, true, false],
        )),
        // Rinoa Heartilly: "Angelo, a legendary 1/1 green and white Dog creature token"
        "angelo" => {
            let mut t = token(
                "Angelo",
                "Dog",
                1,
                1,
                Keywords::NONE,
                [true, false, false, false, true],
            );
            t.types.legendary = true;
            Some(t)
        }
        // Endless Foot Assault, Foot Mystic: "a 1/1 black Ninja creature token"
        "ninja_1_1_black" => Some(token(
            "Ninja",
            "Ninja",
            1,
            1,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Lord Dregg, Insect Invader: "a 1/1 black Insect Warrior creature token with flying"
        "insect_warrior_1_1_black_flying" => Some(token(
            "Insect Warrior",
            "Insect Warrior",
            1,
            1,
            Keywords::FLYING,
            [false, false, true, false, false],
        )),
        // Alrund's Epiphany, Ravenform: "1/1 blue Bird creature tokens with flying".
        "bird_1_1_blue_flying" => Some(token(
            "Bird",
            "Bird",
            1,
            1,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        // Eumidian Hatchery: "1/1 black Insect creature token with flying".
        "insect_1_1_black_flying" => Some(token(
            "Insect",
            "Insect",
            1,
            1,
            Keywords::FLYING,
            [false, false, true, false, false],
        )),
        // Blacksmith's Talent: 'a colorless Equipment artifact token named Sword with "Equipped creature
        // gets +1/+1" and equip {2}'.
        "sword" => {
            let mut d = artifact_token("Sword");
            d.subtypes = vec!["Equipment".to_string()];
            attached(&mut d, false, 1, 1, Keywords::NONE);
            equip(&mut d, "{2}");
            Some(d)
        }
        // Spawning Kraken: "a 9/9 blue Kraken creature token".
        "kraken_9_9_blue" => Some(token(
            "Kraken",
            "Kraken",
            9,
            9,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Emperor Mihail II: "a 1/1 blue Merfolk creature token".
        "merfolk_1_1_blue" => Some(token(
            "Merfolk",
            "Merfolk",
            1,
            1,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Crescent Island Temple: "a 1/1 red Monk creature token with prowess".
        "monk_1_1_red_prowess" => {
            let mut t = token(
                "Monk",
                "Monk",
                1,
                1,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            let grow = Effect::PumpSelf {
                power: 1,
                toughness: 1,
            };
            on(&mut t, When::YouCastNoncreature, vec![], vec![grow]);
            Some(t)
        }
        // Draconautics Engineer: "a 4/4 red Dinosaur Dragon creature token with flying".
        "dinosaur_dragon_4_4_red_flying" => Some(token(
            "Dinosaur Dragon",
            "Dinosaur Dragon",
            4,
            4,
            Keywords::FLYING,
            [false, false, false, true, false],
        )),
        // Robotics Mastery: "two 1/1 colorless Robot artifact creature tokens with flying".
        "robot_1_1_artifact_flying" => {
            let mut t = token(
                "Robot",
                "Robot",
                1,
                1,
                Keywords::FLYING,
                [false, false, false, false, false],
            );
            t.types.artifact = true;
            Some(t)
        }
        // Battle at the Helvault: "Avacyn, a legendary 8/8 white Angel creature token with flying,
        // vigilance, and indestructible".
        "avacyn" => {
            let kw = Keywords::FLYING
                .with(Keywords::VIGILANCE)
                .with(Keywords::INDESTRUCTIBLE);
            let mut t = token("Avacyn", "Angel", 8, 8, kw, [true, false, false, false, false]);
            t.types.legendary = true;
            Some(t)
        }
        // Weapons Manufacturing: 'a colorless artifact token named Munitions with "When this token leaves
        // the battlefield, it deals 2 damage to any target."'.
        "munitions" => {
            let mut d = artifact_token("Munitions");
            d.subtypes.clear();
            let boom = vec![damage(2, Recipient::Target(0))];
            on(&mut d, When::LeavesBattlefield, vec![Filter::ANY], boom);
            Some(d)
        }
        // Spawning Grounds: "a 5/5 green Beast creature token with trample".
        "beast_5_5_green_trample" => Some(token(
            "Beast",
            "Beast",
            5,
            5,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // Oyobi, Who Split the Heavens: "a 3/3 white Spirit creature token with flying".
        "spirit_3_3_white_flying" => Some(token(
            "Spirit",
            "Spirit",
            3,
            3,
            Keywords::FLYING,
            [true, false, false, false, false],
        )),
        // Voice of Resurgence: 'a green and white Elemental creature token with "This token's power and
        // toughness are each equal to the number of creatures you control."'.
        "elemental_green_white_your_creatures" => {
            let mut t = token(
                "Elemental",
                "Elemental",
                0,
                0,
                Keywords::NONE,
                [true, false, false, false, true],
            );
            t.subsystems.w3c_a.cda = Some(equal_to_your(W3cAWhat::CREATURE));
            Some(t)
        }
        // Gwaihir, Greatest of the Eagles: 'a 3/3 white Bird creature token with flying and "Whenever this
        // token attacks, target attacking creature gains flying until end of turn."'.
        "bird_3_3_white_flying_attack" => {
            let mut t = token(
                "Bird",
                "Bird",
                3,
                3,
                Keywords::FLYING,
                [true, false, false, false, false],
            );
            let attacker = Filter {
                attacking: true,
                ..Filter::CREATURE
            };
            let fly = Effect::Grant {
                slot: 0,
                keywords: Keywords::FLYING,
            };
            on(&mut t, When::Attacks, vec![attacker], vec![fly]);
            Some(t)
        }
        // Elemental Mastery: "1/1 red Elemental creature tokens with haste".
        "elemental_1_1_red_haste" => Some(token(
            "Elemental",
            "Elemental",
            1,
            1,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // Manaform Hellkite: "an X/X red Dragon Illusion creature token with flying and haste" (0/0 here:
        // the effect that makes it sets X, as for `shark_x_flying`).
        "dragon_illusion_x_red_flying_haste" => Some(token(
            "Dragon Illusion",
            "Dragon Illusion",
            0,
            0,
            Keywords::FLYING.with(Keywords::HASTE),
            [false, false, false, true, false],
        )),
        // U.S.S. Stargazer, Here and There: "a tapped and attacking 4/3 colorless Spacecraft Illusion
        // artifact creature token with flying". How it enters and its exile are the card's.
        "spacecraft_illusion_4_3_artifact_flying" => {
            let mut t = token(
                "Spacecraft Illusion",
                "Spacecraft Illusion",
                4,
                3,
                Keywords::FLYING,
                [false; 5],
            );
            t.types.artifact = true;
            Some(t)
        }
        // Angelic Sell-Sword: a 1/1 red Mercenary creature token with "{T}: Target creature you control
        // gets +1/+0 until end of turn. Activate only as a sorcery.".
        "mercenary_1_1_red_pump" => {
            let mut t = token(
                "Mercenary",
                "Mercenary",
                1,
                1,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            let pump = Effect::Pump {
                slot: 0,
                power: 1,
                toughness: 0,
            };
            let n = activated(&mut t, "", true, vec![YOUR_CREATURE], vec![pump]);
            t.activated[n].sorcery = true;
            Some(t)
        }
        // Triskelavus: a 1/1 colorless Triskelavite artifact creature token with flying. It has "Sacrifice
        // this token: This token deals 1 damage to any target.".
        "triskelavite_1_1_artifact_flying" => {
            let mut t = token("Triskelavite", "Triskelavite", 1, 1, Keywords::FLYING, [false; 5]);
            t.types.artifact = true;
            let n = activated(
                &mut t,
                "",
                false,
                vec![Filter::ANY],
                vec![damage(1, Recipient::Target(0))],
            );
            t.activated[n].sacrifice_self = true;
            Some(t)
        }
        // Dowsing Dagger: two 0/2 green Plant creature tokens with defender.
        "plant_0_2_green_defender" => Some(token(
            "Plant",
            "Plant",
            0,
            2,
            Keywords::DEFENDER,
            [false, false, false, false, true],
        )),
        // Leafdrake Roost: a 2/2 green and blue Drake creature token with flying.
        "drake_2_2_green_blue_flying" => Some(token(
            "Drake",
            "Drake",
            2,
            2,
            Keywords::FLYING,
            [false, true, false, false, true],
        )),
        // Mitotic Slime: two 1/1 green Ooze creature tokens.
        "ooze_1_1_green" => Some(token(
            "Ooze",
            "Ooze",
            1,
            1,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Mitotic Slime: two 2/2 green Ooze creature tokens. They have "When this token dies, create two
        // 1/1 green Ooze creature tokens." (the ability: `GROWN_DIES_INTO`).
        "ooze_2_2_green_dies_oozes" => Some(token(
            "Ooze",
            "Ooze",
            2,
            2,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Reef Worm: a 6/6 blue Whale creature token with 'When this token dies, create a 9/9 blue Kraken
        // creature token.' (the ability: `GROWN_DIES_INTO`).
        "whale_6_6_blue_dies_kraken" => Some(token(
            "Whale",
            "Whale",
            6,
            6,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Reef Worm: a 3/3 blue Fish creature token with "When this token dies, create a 6/6 blue Whale
        // creature token with ..." (the ability: `GROWN_DIES_INTO`).
        "fish_3_3_blue_dies_whale" => Some(token(
            "Fish",
            "Fish",
            3,
            3,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // The Girl in the Fireplace (lane suspend): a 1/1 white Human Noble creature token with vanishing 3
        // and "Prevent all damage that would be dealt to this token.".
        "human_noble_1_1_white_vanishing_3" => {
            let mut t = token(
                "Human Noble",
                "Human Noble",
                1,
                1,
                Keywords::NONE,
                [true, false, false, false, false],
            );
            t.vanishing = 3;
            let upkeep = When::Upkeep { your_turn_only: true };
            on(&mut t, upkeep, vec![], vec![Effect::VanishingTick]);
            t.gr_pd.prevent_all_damage_to_self = true;
            Some(t)
        }
        // Dinosaurs on a Spaceship (lane suspend): a 2/2 red and white Dinosaur creature token with flying
        // and haste.
        "dinosaur_2_2_red_white_flying_haste" => Some(token(
            "Dinosaur",
            "Dinosaur",
            2,
            2,
            Keywords::FLYING.with(Keywords::HASTE),
            [true, false, false, true, false],
        )),
        // Unholy Annex // Ritual Chamber (lane oneoff): a 6/6 black Demon creature token with flying.
        "demon_6_6_black_flying" => Some(token(
            "Demon",
            "Demon",
            6,
            6,
            Keywords::FLYING,
            [false, false, true, false, false],
        )),
        // Pia Nalaar, Chief Mechanic: an X/X colorless Vehicle artifact token named Nalaar Aetherjet with
        // flying and crew 2 (0/0 here: the effect that makes it sets X).
        "nalaar_aetherjet" => {
            let mut d = artifact_token("Nalaar Aetherjet");
            d.subtypes = vec!["Vehicle".to_string()];
            d.keywords = Keywords::FLYING;
            let n = activated(&mut d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
            Some(d)
        }
        // Rampart Architect: a 1/3 white Wall creature token with defender.
        "wall_1_3_white_defender" => Some(token(
            "Wall",
            "Wall",
            1,
            3,
            Keywords::DEFENDER,
            [true, false, false, false, false],
        )),
        // Garruk, Apex Predator: a 3/3 black Beast creature token with deathtouch.
        "beast_3_3_black_deathtouch" => Some(token(
            "Beast",
            "Beast",
            3,
            3,
            Keywords::DEATHTOUCH,
            [false, false, true, false, false],
        )),
        // Adipose Offspring: a 2/2 white Alien creature token.
        "alien_2_2_white" => Some(token(
            "Alien",
            "Alien",
            2,
            2,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Fugitive of the Judoon: a 1/1 white Human creature token with ward {2}.
        "human_1_1_white_ward_2" => {
            let mut t = token(
                "Human",
                "Human",
                1,
                1,
                Keywords::NONE,
                [true, false, false, false, false],
            );
            t.ward = ManaCost::parse("{2}");
            Some(t)
        }
        // Fugitive of the Judoon: a 4/4 white Alien Rhino creature token.
        "alien_rhino_4_4_white" => Some(token(
            "Alien Rhino",
            "Alien Rhino",
            4,
            4,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // The Sea Devils: a 2/2 green Alien Salamander creature token with islandwalk.
        "alien_salamander_2_2_green_islandwalk" => Some(token(
            "Alien Salamander",
            "Alien Salamander",
            2,
            2,
            Keywords::ISLANDWALK,
            [false, false, false, false, true],
        )),
        // Saint Traft and Rem Karolus; also Hanweir Garrison: a 1/1 red Human creature token.
        "human_1_1_red" => Some(token(
            "Human",
            "Human",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Saint Traft and Rem Karolus: a 1/1 blue Spirit creature token with flying.
        "spirit_1_1_blue_flying" => Some(token(
            "Spirit",
            "Spirit",
            1,
            1,
            Keywords::FLYING,
            [false, true, false, false, false],
        )),
        // Stitcher Geralf: an X/X blue Zombie creature token (0/0 here: the effect that makes it sets X).
        "zombie_x_blue" => Some(token(
            "Zombie",
            "Zombie",
            0,
            0,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Chandra, Flamecaller: two 3/1 red Elemental creature tokens with haste.
        "elemental_3_1_red_haste" => Some(token(
            "Elemental",
            "Elemental",
            3,
            1,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // Wort, the Raidmother: two 1/1 red and green Goblin Warrior creature tokens.
        "goblin_warrior_1_1_red_green" => Some(token(
            "Goblin Warrior",
            "Goblin Warrior",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, true],
        )),
        // Frontline Heroism: a 1/1 red Soldier creature token with haste.
        "soldier_1_1_red_haste" => Some(token(
            "Soldier",
            "Soldier",
            1,
            1,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // Hungry Lynx: a 1/1 black Rat creature token with deathtouch.
        "rat_1_1_black_deathtouch" => Some(token(
            "Rat",
            "Rat",
            1,
            1,
            Keywords::DEATHTOUCH,
            [false, false, true, false, false],
        )),
        // Doomed Artisan: a colorless Sculpture artifact creature token with "This token's power and
        // toughness are each equal to the number of Sculptures you control.".
        "sculpture_per_sculpture" => {
            let mut t = token("Sculpture", "Sculpture", 0, 0, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            t.subsystems.w3c_a.cda = Some(equal_to_your(W3cAWhat::sub(&["Sculpture"])));
            Some(t)
        }
        // Sharding Sphinx: "a 1/1 blue Thopter artifact creature token with flying".
        "thopter_1_1_blue_artifact_flying" => {
            let mut t = token(
                "Thopter",
                "Thopter",
                1,
                1,
                Keywords::FLYING,
                [false, true, false, false, false],
            );
            t.types.artifact = true;
            Some(t)
        }
        // Rhys the Redeemed: "a 1/1 green and white Elf Warrior creature token".
        "elf_warrior_1_1_green_white" => Some(token(
            "Elf Warrior",
            "Elf Warrior",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, true],
        )),
        // Setzer, Wandering Gambler: "The Blackjack, a legendary 3/3 colorless Vehicle artifact token with
        // flying and crew 2".
        "the_blackjack" => {
            let mut d = artifact_token("The Blackjack");
            d.subtypes = vec!["Vehicle".to_string()];
            d.types.legendary = true;
            (d.power, d.toughness) = (3, 3);
            d.keywords = Keywords::FLYING;
            let n = activated(&mut d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
            Some(d)
        }
        // Amphin Mutineer: "a 4/3 blue Salamander Warrior creature token".
        "salamander_warrior_4_3_blue" => Some(token(
            "Salamander Warrior",
            "Salamander Warrior",
            4,
            3,
            Keywords::NONE,
            [false, true, false, false, false],
        )),
        // Everquill Phoenix: 'a red artifact token named Feather with "{1}, Sacrifice this token: Return
        // target Phoenix card from your graveyard to the battlefield tapped."'
        "feather" => {
            let mut d = artifact_token("Feather");
            d.subtypes.clear();
            d.colors = [false, false, false, true, false];
            let phoenix = Filter {
                subtype: Some("Phoenix"),
                ..graveyard_cards(false, Controller::You)
            };
            let n = activated(
                &mut d,
                "{1}",
                false,
                vec![phoenix],
                vec![Effect::ReanimateTapped(0)],
            );
            d.activated[n].sacrifice_self = true;
            Some(d)
        }
        // Formless Genesis: an X/X colorless Shapeshifter creature token with changeling and deathtouch.
        "shapeshifter_x_changeling_deathtouch" => {
            let mut d = token(
                "Shapeshifter",
                "Shapeshifter",
                0,
                0,
                Keywords::DEATHTOUCH,
                [false, false, false, false, false],
            );
            d.changeling = true;
            Some(d)
        }
        // Scurry of Gremlins: 1/1 red Gremlin creature tokens.
        "gremlin_1_1_red" => Some(token(
            "Gremlin",
            "Gremlin",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Vrestin, Menoptra Leader: 1/1 green and white Alien Insect creature tokens with flying.
        "alien_insect_1_1_green_white_flying" => Some(token(
            "Alien Insect",
            "Alien Insect",
            1,
            1,
            Keywords::FLYING,
            [true, false, false, false, true],
        )),
        // The Eleventh Hour: 'a 1/1 white Human creature token with "Doctor spells you cast cost {1} less
        // to cast."'
        "human_1_1_white_doctors_cost_less" => {
            let mut d = token(
                "Human",
                "Human",
                1,
                1,
                Keywords::NONE,
                [true, false, false, false, false],
            );
            let less = bolt_core::W3cDSpellCost::less(
                bolt_core::W3cDSpells::Subtype("Doctor"),
                bolt_core::W3cDAmount::Flat(1),
            );
            d.mana_ext.w3c_d.spell_costs.push(less);
            Some(d)
        }
        // The Rani: 'a red Aura enchantment token named Mark of the Rani ... enchant creature and
        // "Enchanted creature gets +2/+2 and is goaded."'
        "mark_of_the_rani" => {
            let mut d = CardDef {
                name: "Mark of the Rani".to_string(),
                types: Types {
                    enchantment: true,
                    ..Types::default()
                },
                subtypes: vec!["Aura".to_string()],
                colors: [false, false, false, true, false],
                token: true,
                aura: true,
                goads_enchanted: true,
                spell: Some(Ability::new(vec![CREATURE], vec![])),
                ..CardDef::default()
            };
            attached(&mut d, false, 2, 2, Keywords::NONE);
            Some(d)
        }
        // The Curse of Fenric: a 3/3 green Mutant creature token with deathtouch.
        "mutant_3_3_green_deathtouch" => Some(token(
            "Mutant",
            "Mutant",
            3,
            3,
            Keywords::DEATHTOUCH,
            [false, false, false, false, true],
        )),
        // Phenomenon Investigators: a 2/2 black Horror enchantment creature token.
        "horror_2_2_black_enchantment" => {
            let mut d = token(
                "Horror",
                "Horror",
                2,
                2,
                Keywords::NONE,
                [false, false, true, false, false],
            );
            d.types.enchantment = true;
            Some(d)
        }
        // Aether Refinery: an X/X black Aetherborn creature token.
        "aetherborn_x_black" => Some(token(
            "Aetherborn",
            "Aetherborn",
            0,
            0,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Dark Depths: Marit Lage, a legendary 20/20 black Avatar creature token with flying and
        // indestructible.
        "marit_lage" => {
            let mut d = token(
                "Avatar",
                "Avatar",
                20,
                20,
                Keywords::FLYING.with(Keywords::INDESTRUCTIBLE),
                [false, false, true, false, false],
            );
            d.types.legendary = true;
            d.name = "Marit Lage".to_string();
            Some(d)
        }
        // Tarmogoyf Nest, Disa the Restless: a Tarmogoyf token (a {1}{G} Lhurgoyf creature with the card's
        // */1+*, as w3_s6.rs scripts it).
        "tarmogoyf" => {
            let mut d = CardDef::creature("Tarmogoyf", "{1}{G}", 0, 1, Keywords::NONE);
            d.subtypes = vec!["Lhurgoyf".to_string()];
            d.colors = [false, false, false, false, true];
            d.token = true;
            d.gr_pd.pt_card_types_in_graveyards = true;
            Some(d)
        }
        // The Prydwen, Steel Flagship: 'a 2/2 white Human Knight creature token with "This token gets
        // +2/+2 as long as an artifact entered the battlefield under your control this turn."'
        "human_knight_2_2_white_artifact_entered" => {
            let mut d = token(
                "Human Knight",
                "Human Knight",
                2,
                2,
                Keywords::NONE,
                [true, false, false, false, false],
            );
            static_on(&mut d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (2, 2);
            st.condition = Some(StaticCondition::W3cFArtifactEntered);
            Some(d)
        }
        // Printlifter Ooze: a 0/0 green Ooze creature token with trample.
        "ooze_x_green_trample" => Some(token(
            "Ooze",
            "Ooze",
            0,
            0,
            Keywords::TRAMPLE,
            [false, false, false, false, true],
        )),
        // March of the Canonized, Clavileño: a 4/3 white and black Vampire Demon creature token with
        // flying.
        "vampire_demon_4_3_white_black_flying" => Some(token(
            "Vampire Demon",
            "Vampire Demon",
            4,
            3,
            Keywords::FLYING,
            [true, false, true, false, false],
        )),
        // Skeleton Crew: a 2/2 black Skeleton Pirate creature token.
        "skeleton_pirate_2_2_black" => Some(token(
            "Skeleton Pirate",
            "Skeleton Pirate",
            2,
            2,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // On Wings of Gold, Wizened Mentor: a 1/1 white Zombie creature token.
        "zombie_1_1_white" => Some(token(
            "Zombie",
            "Zombie",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Sorin, Lord of Innistrad: a 1/1 black Vampire creature token with lifelink.
        "vampire_1_1_black_lifelink" => Some(token(
            "Vampire",
            "Vampire",
            1,
            1,
            Keywords::LIFELINK,
            [false, false, true, false, false],
        )),
        // Oni-Cult Anvil: a 1/1 colorless Construct artifact creature token.
        "construct_1_1_artifact" => {
            let mut d = token(
                "Construct",
                "Construct",
                1,
                1,
                Keywords::NONE,
                [false, false, false, false, false],
            );
            d.types.artifact = true;
            Some(d)
        }
        // Vengeful Regrowth: 4/2 green Plant Warrior creature tokens with reach.
        "plant_warrior_4_2_green_reach" => Some(token(
            "Plant Warrior",
            "Plant Warrior",
            4,
            2,
            Keywords::REACH,
            [false, false, false, false, true],
        )),
        // Queen Marchesa: a 1/1 black Assassin creature token with deathtouch and haste.
        "assassin_1_1_black_deathtouch_haste" => Some(token(
            "Assassin",
            "Assassin",
            1,
            1,
            Keywords::DEATHTOUCH.with(Keywords::HASTE),
            [false, false, true, false, false],
        )),
        // Careful Cultivation: 'a 1/1 green Human Monk creature token with "{T}: Add {G}."'.
        "human_monk_1_1_green_mana" => {
            let mut d = token(
                "Human Monk",
                "Human Monk",
                1,
                1,
                Keywords::NONE,
                [false, false, false, false, true],
            );
            d.mana = Some(ManaSource::of(&[Color::Green]));
            Some(d)
        }
        // Nettling Nuisance: 'a 4/2 red Pirate creature token with "This token can't block."'.
        "pirate_4_2_red_cant_block" => {
            let mut d = token(
                "Pirate",
                "Pirate",
                4,
                2,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            d.cant_block = true;
            Some(d)
        }
        // Teyo, Geometric Tactician: a 0/4 white Wall creature token with defender and flying.
        "wall_0_4_white_defender_flying" => Some(token(
            "Wall",
            "Wall",
            0,
            4,
            Keywords::DEFENDER.with(Keywords::FLYING),
            [true, false, false, false, false],
        )),
        // The Fantasticar: a 4/4 colorless Construct artifact creature token with flying and haste.
        "construct_4_4_flying_haste" => {
            let mut d = token(
                "Construct",
                "Construct",
                4,
                4,
                Keywords::FLYING.with(Keywords::HASTE),
                [false; 5],
            );
            d.types.artifact = true;
            Some(d)
        }
        // Amass Goblins (CR 701.47a): a 0/0 black Goblin Army creature token.
        "goblin_army" => Some(token(
            "Goblin Army",
            "Goblin Army",
            0,
            0,
            Keywords::NONE,
            [false, false, true, false, false],
        )),
        // Replicating Ring: a colorless snow artifact token named Replicated Ring with "{T}: Add one mana
        // of any color."
        "replicated_ring" => {
            let mut d = artifact_token("Replicated Ring");
            d.subtypes.clear();
            d.types.snow = true;
            d.mana = Some(ManaSource::of(&Color::ALL));
            Some(d)
        }
        // Old One Eye: a 5/5 green Tyranid creature token.
        "tyranid_5_5_green" => Some(token(
            "Tyranid",
            "Tyranid",
            5,
            5,
            Keywords::NONE,
            [false, false, false, false, true],
        )),
        // Wharf Infiltrator: a 3/2 colorless Eldrazi Horror creature token.
        "eldrazi_horror_3_2" => Some(token(
            "Eldrazi Horror",
            "Eldrazi Horror",
            3,
            2,
            Keywords::NONE,
            [false; 5],
        )),
        // Squad Commander: a 1/1 white Kor Warrior creature token.
        "kor_warrior_1_1_white" => Some(token(
            "Kor Warrior",
            "Kor Warrior",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Baral and Kari Zev: First Mate Ragavan, a legendary 2/1 red Monkey Pirate creature token.
        "first_mate_ragavan" => {
            let mut d = token(
                "First Mate Ragavan",
                "Monkey Pirate",
                2,
                1,
                Keywords::NONE,
                [false, false, false, true, false],
            );
            d.types.legendary = true;
            Some(d)
        }
        // Profane Transfusion: an X/X colorless Horror artifact creature token (0/0 here: the effect that
        // makes it sets X). `horror_x_artifact_colorless` is a Phyrexian Horror.
        "horror_x_artifact_not_phyrexian" => {
            let mut d = token("Horror", "Horror", 0, 0, Keywords::NONE, [false; 5]);
            d.types.artifact = true;
            Some(d)
        }
        // Zimone, All-Questioning: Primo, the Indivisible, a legendary 0/0 green and blue Fractal creature
        // token.
        "primo_the_indivisible" => {
            let mut d = token(
                "Primo, the Indivisible",
                "Fractal",
                0,
                0,
                Keywords::NONE,
                [false, true, false, false, true],
            );
            d.types.legendary = true;
            Some(d)
        }
        // Varchild, Betrayer of Kjeldor: 1/1 red Survivor creature tokens.
        "survivor_1_1_red" => Some(token(
            "Survivor",
            "Survivor",
            1,
            1,
            Keywords::NONE,
            [false, false, false, true, false],
        )),
        // Vraska the Unseen: '1/1 black Assassin creature tokens with "Whenever this token deals combat
        // damage to a player, that player loses the game."'
        "assassin_1_1_black_lose" => {
            let mut d = token(
                "Assassin",
                "Assassin",
                1,
                1,
                Keywords::NONE,
                [false, false, true, false, false],
            );
            let lose = Effect::LaneW3cH(bolt_core::W3cHEffect::ThatPlayerLoses);
            on(&mut d, When::DealsCombatDamageToPlayer, vec![], vec![lose]);
            Some(d)
        }
        // Hostility: 3/1 red Elemental Shaman creature tokens with haste.
        "elemental_shaman_3_1_red_haste" => Some(token(
            "Elemental Shaman",
            "Elemental Shaman",
            3,
            1,
            Keywords::HASTE,
            [false, false, false, true, false],
        )),
        // The Eternal Wanderer: a 2/2 white Samurai creature token with double strike.
        "samurai_2_2_white_double_strike" => Some(token(
            "Samurai",
            "Samurai",
            2,
            2,
            Keywords::DOUBLE_STRIKE,
            [true, false, false, false, false],
        )),
        // Goblin Spymaster: "a 1/1 red Goblin creature token with "Creatures you control attack each
        // combat if able.""
        "goblin_1_1_red_attack_each_combat" => {
            static YOURS_ATTACK: bolt_core::W4cTokExt = bolt_core::W4cTokExt {
                rally: Some(bolt_core::W4cRally::Yours),
                crews_plus: 0,
                wants: "",
            };
            let red = [false, false, false, true, false];
            let mut d = token("Goblin", "Goblin", 1, 1, Keywords::NONE, red);
            d.mana_ext.w4c_tok = Some(&YOURS_ATTACK);
            Some(d)
        }
        // Rekindling Phoenix: "a 0/1 red Elemental creature token with "At the beginning of your upkeep,
        // sacrifice this token and return target card named Rekindling Phoenix from your graveyard to
        // the battlefield. It gains haste until end of turn.""
        "elemental_0_1_red_returns_rekindling_phoenix" => {
            static WANTS_PHOENIX: bolt_core::W4cTokExt = bolt_core::W4cTokExt {
                rally: None,
                crews_plus: 0,
                wants: "Rekindling Phoenix",
            };
            let red = [false, false, false, true, false];
            let mut d = token("Elemental", "Elemental", 0, 1, Keywords::NONE, red);
            d.mana_ext.w4c_tok = Some(&WANTS_PHOENIX);
            let phoenix = Filter {
                w3cc: bolt_core::effect::W3cOnly::NamedAsWanted,
                ..graveyard_cards(false, Controller::You)
            };
            let back = bolt_core::W4cTokEffect::SacrificeSelfReturnWithHaste(0);
            let upkeep = When::Upkeep { your_turn_only: true };
            on(&mut d, upkeep, vec![phoenix], vec![Effect::LaneW4cTok(back)]);
            Some(d)
        }
        // Prodigy's Prototype: "a 1/1 colorless Pilot creature token with "This token crews Vehicles as
        // though its power were 2 greater."" (Defend the Rider's saddles Mounts that way too.)
        "pilot_1_1_colorless_crews" => {
            static CREWS: bolt_core::W4cTokExt = bolt_core::W4cTokExt {
                rally: None,
                crews_plus: 2,
                wants: "",
            };
            let mut d = token("Pilot", "Pilot", 1, 1, Keywords::NONE, [false; 5]);
            d.mana_ext.w4c_tok = Some(&CREWS);
            Some(d)
        }
        // Smoke Spirits' Aid: "a red Aura enchantment token named Smoke Blessing" with enchant creature
        // and "When enchanted creature dies, it deals 1 damage to its controller and you create a
        // Treasure token."
        "smoke_blessing" => {
            let mut d = CardDef {
                name: "Smoke Blessing".to_string(),
                types: Types {
                    enchantment: true,
                    ..Types::default()
                },
                subtypes: vec!["Aura".to_string()],
                colors: [false, false, false, true, false],
                token: true,
                aura: true,
                ..CardDef::default()
            };
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            let controller = Filter {
                triggering: true,
                ..Filter::ANY
            };
            let hit = bolt_core::W4cTokEffect::DeadCreatureHitsItsController(1);
            let treasure = bolt_core::W4cTokEffect::Treasure;
            let effects = vec![Effect::LaneW4cTok(hit), Effect::LaneW4cTok(treasure)];
            on(&mut d, When::EnchantedCreatureDies, vec![controller], effects);
            Some(d)
        }
        // White Tiger, Ava Ayala: 'The Tiger God, a legendary 4/4 green Cat God creature token with "The Tiger God can't be blocked by more than one creature."'
        "the_tiger_god" => {
            let mut t = token(
                "The Tiger God",
                "Cat God",
                4,
                4,
                Keywords::NONE,
                [false, false, false, false, true],
            );
            t.types.legendary = true;
            t.zones.lph_max_one_blocker = true; // as Hungering Hydra
            Some(t)
        }
        // Ultron Drone, Age of Ultron: "a 2/2 colorless Robot Villain artifact creature token"
        "robot_villain_2_2_artifact" => {
            let mut t = token("Robot Villain", "Robot Villain", 2, 2, Keywords::NONE, [false; 5]);
            t.types.artifact = true;
            Some(t)
        }
        // Atlantis Attacks: "a 6/5 blue Leviathan creature token with hexproof"
        "leviathan_6_5_blue_hexproof" => Some(token(
            "Leviathan",
            "Leviathan",
            6,
            5,
            Keywords::HEXPROOF,
            [false, true, false, false, false],
        )),
        // The Last Ronin's Technique: "three 1/1 white Ninja Turtle Spirit creature tokens"
        "ninja_turtle_spirit_1_1_white" => Some(token(
            "Ninja Turtle Spirit",
            "Ninja Turtle Spirit",
            1,
            1,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        // Transmogrifying Wand: "a 2/4 white Ox creature token"
        "ox_2_4_white" => Some(token(
            "Ox",
            "Ox",
            2,
            4,
            Keywords::NONE,
            [true, false, false, false, false],
        )),
        _ => None,
    }
}

impl Tokens {
    /// The grown token `key` where the set lists it, else the shared token `base`. For cards of a base
    /// oracle, whose set can also load without the extension (`CardSet::load`).
    pub fn grown_or(&self, key: &str, base: usize) -> usize {
        let slot = GROWN_TOKENS
            .iter()
            .position(|&k| k == key)
            .unwrap_or_else(|| panic!("{key} is not in GROWN_TOKENS"));
        match self.grown[slot] {
            usize::MAX => base,
            n => n,
        }
    }

    /// The card number of the grown token `key`; panics if the set doesn't list it (a script using it
    /// needs its `{"token": key}` row first).
    pub fn grown(&self, key: &str) -> usize {
        let slot = GROWN_TOKENS
            .iter()
            .position(|&k| k == key)
            .unwrap_or_else(|| panic!("{key} is not in GROWN_TOKENS"));
        let n = self.grown[slot];
        assert!(n != usize::MAX, "{key} has no row in the oracle extension");
        n
    }
}

pub struct Script {
    pub lines: &'static [&'static str],
    pub build: fn(&mut CardDef, &Tokens),
}

fn spell(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.spell = Some(Ability::new(targets, effects));
}

fn on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(targets, effects),
    });
}

fn on_if(d: &mut CardDef, condition: Condition, targets: Vec<Filter>, effects: Vec<Effect>) {
    let mut ability = Ability::new(targets, effects);
    ability.condition = Some(condition);
    d.triggers.push(Trigger {
        when: When::Enters,
        ability,
    });
}

fn damage(amount: i32, to: Recipient) -> Effect {
    Effect::Damage {
        amount,
        kicked: None,
        to,
    }
}

const CREATURE: Filter = Filter::CREATURE;
const CREATURE_OR_PLANESWALKER: Filter = Filter {
    players: false,
    spells: false,
    ..Filter::ANY
};
const OPP_CREATURE: Filter = Filter::CREATURE.controlled_by(Controller::Opponent);
const YOUR_CREATURE: Filter = Filter::CREATURE.controlled_by(Controller::You);
const ART_ENCH: Filter = Filter {
    players: false,
    creatures: true,
    planeswalkers: false,
    artifacts: true,
    enchantments: true,
    ..Filter::ANY
};

fn may(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(targets, effects).optional(),
    });
}

/// A Siege battle (CR 310) with this printed defense: the reminder text's "When it's defeated,
/// exile it, then cast it transformed" as its trigger (cast it free, or don't).
fn siege_battle(d: &mut CardDef, defense: i32) {
    d.defense = Some(defense);
    on(
        d,
        When::BattleDefeated,
        vec![],
        vec![Effect::ExileSelfCastTransformed],
    );
}

const SPELL: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    spells: true,
    ..Filter::ANY
};
const OPP_NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    controller: Controller::Opponent,
    ..Filter::ANY
};
const ARTIFACT_OR_ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    enchantments: true,
    ..Filter::ANY
};

/// Cards in a graveyard: creature cards only, or any card.
const fn graveyard_cards(creatures_only: bool, controller: Controller) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(creatures_only),
        controller,
        ..Filter::ANY
    }
}

/// Lane PD: per-player target slots (`Filter::lp_pd_slot`, game/lp_pd.rs): `f` once per possible
/// player (one fewer for opponents). In a two-player game they offer exactly what one target `f`
/// did: the slots after the first have nothing left to choose.
fn per_player(f: Filter, slot: bolt_core::LpPdSlot) -> Vec<Filter> {
    let n = if f.controller == Controller::Opponent {
        bolt_core::game::MAX_SEATS - 1
    } else {
        bolt_core::game::MAX_SEATS
    };
    vec![
        Filter {
            lp_pd_slot: slot,
            ..f
        };
        n
    ]
}

/// `effect(k)` for each per-player slot `k` of `per_player(f, _)`.
fn per_slot(f: Filter, effect: impl Fn(u8) -> Effect) -> Vec<Effect> {
    (0..per_player(f, bolt_core::LpPdSlot::EachUpTo).len() as u8)
        .map(effect)
        .collect()
}

fn up_to(targets: Vec<Filter>, effects: Vec<Effect>) -> Ability {
    let mut a = Ability::new(targets, effects);
    a.min_targets = Some(0);
    a
}

fn draw(n: u8) -> Effect {
    Effect::Draw { who: Who::You, n }
}

fn discard(n: u8) -> Effect {
    Effect::Discard { who: Who::You, n }
}

fn search(what: SearchFor, to: SearchTo) -> Effect {
    Effect::Search {
        what,
        to,
        n: 1,
        kicked_n: None,
    }
}

fn activated(d: &mut CardDef, cost: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    d.activated.push(Activated {
        mana: ManaCost::parse(cost).expect("cost"),
        tap,
        ability: Ability::new(targets, effects),
        ..Activated::default()
    });
    d.activated.len() - 1
}

/// A gain land: enters tapped, gains 1 life, taps for either of two colors.
fn gain_land(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
    on(
        d,
        When::Enters,
        vec![],
        vec![Effect::GainLife { who: Who::You, n: 1 }],
    );
}

const GAIN_LAND: [&str; 2] = [
    "This land enters tapped.",
    "When this land enters, you gain 1 life.",
];

fn static_on(d: &mut CardDef, scope: Scope, your_turn_only: bool, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only,
        condition: None,
        power: 0,
        toughness: 0,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

/// "Mobilize N": whenever this creature attacks, N 1/1 red Warrior tokens tapped and attacking, sacrificed
/// at the next end step. `None` for "Mobilize X, where X is the number of creature cards in your graveyard."
fn mobilize(d: &mut CardDef, t: &Tokens, n: Option<u8>) {
    on(
        d,
        When::Attacks,
        vec![],
        vec![Effect::Mobilize { def: t.warrior, n }],
    );
}

/// "{1}: Add {A}, {B}, or {C}. Activate only once each turn." (the Devotees), colors in WUBRG order.
fn devotee(d: &mut CardDef, colors: &[Color]) {
    let mut m = [false; 5];
    for &c in colors {
        m[c as usize] = true;
    }
    d.filter_mana = Some(m);
}

/// "Flurry — Whenever you cast your second spell each turn, ..."
fn flurry(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, When::YouCastSecondSpell, targets, effects);
}

fn endure(n: u8, t: &Tokens) -> Effect {
    Effect::Endure {
        n,
        spirit: t.spirit_endure,
    }
}

/// "Renew — {cost}, Exile this card from your graveyard: <effect>. Activate only as a sorcery."
fn renew(d: &mut CardDef, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) {
    let n = activated(d, cost, false, targets, effects);
    let a = &mut d.activated[n];
    a.from_graveyard = true;
    a.exile_self = true;
    a.sorcery = true;
}

/// "Harmonize {cost}": cast from the graveyard for it, optionally tapping a creature for {X} less.
fn harmonize(d: &mut CardDef, cost: &str) {
    d.flashback = ManaCost::parse(cost);
    d.harmonize = true;
}

/// An Omen card's spell half (its name, cost and type come from the card data).
fn omen(d: &mut CardDef, spell: Ability) {
    d.omen = Some(bolt_core::Omen {
        name: String::new(),
        cost: ManaCost::default(),
        instant: false,
        spell,
    });
}

/// Basic land types by name, for `SearchFor::LandTypes`.
fn land_types(names: &[&str]) -> [bool; 5] {
    let all = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let mut t = [false; 5];
    for n in names {
        t[all.iter().position(|a| a == n).expect("a basic land type")] = true;
    }
    t
}

/// "When this artifact enters, search your library for a basic A, B, or C card, reveal it, put it into
/// your hand, then shuffle." plus "{cost}, {T}, Sacrifice this artifact: <effects>. Activate only as a
/// sorcery." (the Monuments).
fn monument(d: &mut CardDef, types: &[&str], cost: &str, effects: Vec<Effect>) {
    let what = SearchFor::LandTypes {
        types: land_types(types),
        basic: true,
    };
    on(d, When::Enters, vec![], vec![search(what, SearchTo::Hand)]);
    let n = activated(d, cost, true, vec![], effects);
    d.activated[n].sacrifice_self = true;
    d.activated[n].sorcery = true;
}

/// "{T}, Pay 1 life, Sacrifice this land: Search your library for an A or B card, put it onto the
/// battlefield, then shuffle." (the fetch lands)
fn fetch_land(d: &mut CardDef, types: &[&str]) {
    let what = SearchFor::LandTypes {
        types: land_types(types),
        basic: false,
    };
    let n = activated(
        d,
        "",
        true,
        vec![],
        vec![search(what, SearchTo::Battlefield { tapped: false })],
    );
    d.activated[n].sacrifice_self = true;
    d.activated[n].life = 1;
}

/// "When a Dragon you control enters, return this enchantment to its owner's hand." (the Dragonstorms)
fn dragonstorm_return(d: &mut CardDef) {
    on(
        d,
        When::AnotherYouControlEntersWithSubtype("Dragon"),
        vec![],
        vec![Effect::BounceSelf],
    );
}

const DRAGONSTORM_RETURN: &str =
    "When a Dragon you control enters, return this enchantment to its owner's hand.";

/// A Saga chapter ability ("I — ...").
fn chapter(d: &mut CardDef, n: u8, ability: Ability) {
    d.triggers.push(Trigger {
        when: When::Chapter(n),
        ability,
    });
}

fn modes(d: &mut CardDef, modes: Vec<Ability>) {
    d.modes = modes;
}

/// "Equip {cost}": attach to target creature you control, as a sorcery (CR 702.6a).
fn equip(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![YOUR_CREATURE],
        vec![Effect::Attach { slot: 0 }],
    );
    d.activated[n].sorcery = true;
}

fn attached(d: &mut CardDef, your_turn_only: bool, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::Attached,
        your_turn_only,
        condition: None,
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

const ARTIFACT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

fn threshold(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::Threshold),
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

/// A modal triggered ability: "choose one —" (CR 700.2b).
fn on_modal(d: &mut CardDef, when: When, condition: Option<Condition>, modes: Vec<Ability>) {
    let mut ability = Ability::new(vec![], vec![]);
    ability.condition = condition;
    ability.modes = modes;
    d.triggers.push(Trigger { when, ability });
}

fn conditional(
    d: &mut CardDef,
    when: When,
    condition: Condition,
    targets: Vec<Filter>,
    effects: Vec<Effect>,
) {
    let mut ability = Ability::new(targets, effects);
    ability.condition = Some(condition);
    d.triggers.push(Trigger { when, ability });
}

fn lord(d: &mut CardDef, sub: &'static str) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::OtherYourSubtype(sub),
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

fn loyalty(d: &mut CardDef, cost: i32, ability: Ability) {
    d.loyalty_abilities.push((cost, ability));
}

/// The script for a card, if one exists.
/// The script for a card, by name: the core scripts here, then the Tarkir lanes' modules.
pub fn script(name: &str) -> Option<Script> {
    script_core(name)
        .or_else(|| tdm_b::script(name))
        .or_else(|| tdm_c::script(name))
        .or_else(|| blc_b::script(name))
        .or_else(|| blc_c::script(name))
        .or_else(|| pg_b::script(name))
        .or_else(|| pg_c::script(name))
        .or_else(|| pg_d1::script(name))
        .or_else(|| pg_d2::script(name))
        .or_else(|| pg_d3::script(name))
        .or_else(|| pg_m::script(name))
        .or_else(|| pg_d4::script(name))
        .or_else(|| pg_s13::script(name))
        .or_else(|| pg_s15::script(name))
        .or_else(|| pg_s16::script(name))
        .or_else(|| pg_lp_s::script(name))
        .or_else(|| pg_t7::script(name))
        .or_else(|| pg_lp_t::script(name))
        .or_else(|| pg_lp_e::script(name))
        .or_else(|| pg_lp_k::script(name))
        .or_else(|| pg_lp_h::script(name))
        .or_else(|| pg_lp_b::script(name))
        .or_else(|| pg_lp_w::script(name))
        .or_else(|| pg_lp_c::script(name))
        .or_else(|| pg_lp_d::script(name))
        .or_else(|| pg_lp_j::script(name))
        .or_else(|| pg_lp_r::script(name))
        .or_else(|| pg_lp_g::script(name))
        .or_else(|| pg_lp_p::script(name))
        .or_else(|| pg_lp_n::script(name))
        .or_else(|| pg_lp_f::script(name))
        .or_else(|| pg_lp_x::script(name))
        .or_else(|| pg_lp_a::script(name))
        .or_else(|| pg_lp_o::script(name))
        .or_else(|| pg_lp_u::script(name))
        .or_else(|| pg_lp_q::script(name))
        .or_else(|| pg_lp_v::script(name))
        .or_else(|| pg_lp_life::script(name))
        .or_else(|| pg_lp_mill::script(name))
        .or_else(|| pg_lp_tax::script(name))
        .or_else(|| pg_lp_dk::script(name))
        .or_else(|| pg_lp_cl::script(name))
        .or_else(|| pg_lp_jn::script(name))
        .or_else(|| pg_lp_ns::script(name))
        .or_else(|| pg_lp_hz::script(name))
        .or_else(|| pg_lp_gu::script(name))
        .or_else(|| pg_lp_pd::script(name))
        .or_else(|| pg_pd_vote::script(name))
        .or_else(|| pg_p3_lands::script(name))
        .or_else(|| pg_p3_rocks::script(name))
        .or_else(|| pg_p3_interact::script(name))
        .or_else(|| pg_lp_pa::script(name))
        .or_else(|| pg_p3_search::script(name))
        .or_else(|| pg_p3_lands2::script(name))
        .or_else(|| pg_lp_pb::script(name))
        .or_else(|| pg_p3_dorks::script(name))
        .or_else(|| pg_p3_gainlands::script(name))
        .or_else(|| pg_p3_reanimate::script(name))
        .or_else(|| pg_p3_staples::script(name))
        .or_else(|| pg_p3_exhaust::script(name))
        .or_else(|| pg_p3_wizards::script(name))
        .or_else(|| pg_p3_ycomb::script(name))
        .or_else(|| pg_p3_marisi::script(name))
        .or_else(|| pg_p3_reconfig::script(name))
        .or_else(|| pg_p3_chaos::script(name))
        .or_else(|| pg_p3_church::script(name))
        .or_else(|| pg_p3_mech::script(name))
        .or_else(|| pg_lp_pc::script(name))
        .or_else(|| pg_p3_misc::script(name))
        .or_else(|| pg_p3_chaos2::script(name))
        .or_else(|| pg_p3_wide_pa::script(name))
        .or_else(|| pg_p3_mana::script(name))
        .or_else(|| pg_p3_wide::script(name))
        .or_else(|| pg_grow_r1_pb::script(name))
        .or_else(|| pg_grow_r5_pb::script(name))
        .or_else(|| pg_grow_r9_pb::script(name))
        .or_else(|| pg_grow_r13_pb::script(name))
        .or_else(|| pg_p3_final::script(name))
        .or_else(|| pg_p4_inpool::script(name))
        .or_else(|| pg_p3_ctl_pa::script(name))
        .or_else(|| pg_grow_r1_pa::script(name))
        .or_else(|| pg_grow_r2_pc::script(name))
        .or_else(|| pg_grow_r3_pd::script(name))
        .or_else(|| pg_grow_r4_pa::script(name))
        .or_else(|| pg_grow_r10_pa::script(name))
        .or_else(|| pg_grow_r6_pc::script(name))
        .or_else(|| pg_grow_r7_pc::script(name))
        .or_else(|| pg_grow_r8_pd::script(name))
        .or_else(|| pg_grow_r11_pc::script(name))
        .or_else(|| pg_grow_r12_pd::script(name))
        .or_else(|| pg_grow_r14_cs::script(name))
        .or_else(|| unban_1214::script(name))
        .or_else(|| wanted_a::script(name))
        .or_else(|| wanted_b::script(name))
        .or_else(|| wanted_c::script(name))
        .or_else(|| wanted_d::script(name))
        .or_else(|| wanted_core::script(name))
        .or_else(|| week_wa::script(name))
        .or_else(|| week_wb::script(name))
        .or_else(|| trc_ta::script(name))
        .or_else(|| trc_tb::script(name))
        .or_else(|| pre_pa::script(name))
        .or_else(|| pre_pb::script(name))
        .or_else(|| pre_sa::script(name))
        .or_else(|| pre_qb::script(name))
        .or_else(|| pre_rb::script(name))
        .or_else(|| pre_sb::script(name))
        .or_else(|| pre_qa::script(name))
        .or_else(|| pre_ra::script(name))
        .or_else(|| pre_rc::script(name))
        .or_else(|| nl_na::script(name))
        .or_else(|| w2_l1::script(name))
        .or_else(|| w2_l6::script(name))
        .or_else(|| w2_l2::script(name))
        .or_else(|| w2_l3::script(name))
        .or_else(|| w2_l4::script(name))
        .or_else(|| w2_l5::script(name))
        .or_else(|| w2_l7::script(name))
        .or_else(|| w2_l8::script(name))
        .or_else(|| w3_l1::script(name))
        .or_else(|| w3_l2::script(name))
        .or_else(|| w3_l3::script(name))
        .or_else(|| w3_l4::script(name))
        .or_else(|| w3_l5::script(name))
        .or_else(|| w3_l6::script(name))
        .or_else(|| w3_l7::script(name))
        .or_else(|| w3_l8::script(name))
        .or_else(|| w3_l9::script(name))
        .or_else(|| w3_l10::script(name))
        .or_else(|| w3_l11::script(name))
        .or_else(|| w3_l12::script(name))
        .or_else(|| w3_l13::script(name))
        .or_else(|| w3_l14::script(name))
        .or_else(|| w3_l15::script(name))
        .or_else(|| w3_l16::script(name))
        .or_else(|| w3_d1::script(name))
        .or_else(|| w3_d2::script(name))
        .or_else(|| w3_d3::script(name))
        .or_else(|| w3_d4::script(name))
        .or_else(|| w3_d5::script(name))
        .or_else(|| w3_d6::script(name))
        .or_else(|| w3_d7::script(name))
        .or_else(|| w3_d8::script(name))
        .or_else(|| w3_d9::script(name))
        .or_else(|| w3_d10::script(name))
        .or_else(|| w3_d11::script(name))
        .or_else(|| w3_d12::script(name))
        .or_else(|| w3_d13::script(name))
        .or_else(|| w3_d14::script(name))
        .or_else(|| w3_d15::script(name))
        .or_else(|| w3_d16::script(name))
        .or_else(|| w3_s1::script(name))
        .or_else(|| w3_s2::script(name))
        .or_else(|| w3_s3::script(name))
        .or_else(|| w3_s4::script(name))
        .or_else(|| w3_s5::script(name))
        .or_else(|| w3_s6::script(name))
        .or_else(|| w3_s7::script(name))
        .or_else(|| w3_s8::script(name))
        .or_else(|| w3_s9::script(name))
        .or_else(|| w3_s10::script(name))
        .or_else(|| w3_s11::script(name))
        .or_else(|| w3_s12::script(name))
        .or_else(|| w3_s13::script(name))
        .or_else(|| w3_s14::script(name))
        .or_else(|| w3_s15::script(name))
        .or_else(|| w3_s16::script(name))
        .or_else(|| w3_s17::script(name))
        .or_else(|| w3_s18::script(name))
        .or_else(|| w3_s19::script(name))
        .or_else(|| w3_s20::script(name))
        .or_else(|| w3_s21::script(name))
        .or_else(|| w3_s22::script(name))
        .or_else(|| w3_s23::script(name))
        .or_else(|| w3_s24::script(name))
        .or_else(|| w4_u1::script(name))
        .or_else(|| w4_u2::script(name))
        .or_else(|| w4_u3::script(name))
        .or_else(|| w4_u4::script(name))
        .or_else(|| w4_u5::script(name))
        .or_else(|| w4_u6::script(name))
        .or_else(|| w4_u7::script(name))
        .or_else(|| w4_u8::script(name))
        .or_else(|| w4_u9::script(name))
        .or_else(|| w4_u10::script(name))
        .or_else(|| w4_u11::script(name))
        .or_else(|| w4_u12::script(name))
        .or_else(|| w4_u13::script(name))
        .or_else(|| w4_u14::script(name))
        .or_else(|| w4_u15::script(name))
        .or_else(|| w4_u16::script(name))
        .or_else(|| w4_u17::script(name))
        .or_else(|| w4_u18::script(name))
        .or_else(|| w4_u19::script(name))
        .or_else(|| w4_u20::script(name))
        .or_else(|| w4_c_restrict::script(name))
        .or_else(|| w4_c_restrict2::script(name))
        .or_else(|| w4_c_actcost::script(name))
        .or_else(|| w4_c_actcost2::script(name))
        .or_else(|| w4_c_p2::script(name))
        .or_else(|| w4_c_tokens::script(name))
        .or_else(|| w4_c_ready4::script(name))
        .or_else(|| w4_c_p1::script(name))
        .or_else(|| w4_c_dietrig::script(name))
        .or_else(|| w4_c_p4::script(name))
        .or_else(|| w3_tok::script(name))
        .or_else(|| w3_c_k::script(name))
        .or_else(|| w3_c_p::script(name))
        .or_else(|| w3_c_b::script(name))
        .or_else(|| w3_c_a::script(name))
        .or_else(|| w3_c_c::script(name))
        .or_else(|| w3_c_d::script(name))
        .or_else(|| w3_c_e::script(name))
        .or_else(|| w3_c_f::script(name))
        .or_else(|| w3_c_g::script(name))
        .or_else(|| w3_c_h::script(name))
        .or_else(|| w4_c_p5::script(name))
        .or_else(|| w4_c_fromexile::script(name))
        .or_else(|| w4_c_addcost::script(name))
        .or_else(|| w4_c_dmgmod::script(name))
        .or_else(|| w4_c_prevent::script(name))
        .or_else(|| w4_c_batch::script(name))
        .or_else(|| w4_c_p11::script(name))
        .or_else(|| w4_c_dmgtrig::script(name))
        .or_else(|| w4_c_p11b::script(name))
        .or_else(|| w4_c_c2::script(name))
        .or_else(|| w4_c_p5b::script(name))
        .or_else(|| w4_c_singles::script(name))
        .or_else(|| w4_c_tokpieces::script(name))
        .or_else(|| w4_c_copy2::script(name))
        .or_else(|| w4_c_gypick::script(name))
        .or_else(|| w4_c_mana::script(name))
        .or_else(|| w4_c_becomes2::script(name))
        .or_else(|| w4_c_asl::script(name))
        .or_else(|| w4_c_gyreturn::script(name))
        .or_else(|| w4_c_types2::script(name))
        .or_else(|| w4_c_p3::script(name))
        .or_else(|| w4_c_convoke::script(name))
        .or_else(|| w3_tok5::script(name))
        .or_else(|| w4_c_type::script(name))
        .or_else(|| w4_c_singles2::script(name))
        .or_else(|| w4_c_rest3::script(name))
}

// Parallel lanes for plain Tarkir cards (no engine-core changes): each owns its module and test file.
mod tdm_b;
mod tdm_c;
pub use tdm_b::TDM_B_SCRIPTED;
pub use tdm_c::TDM_C_SCRIPTED;
// Bloomburrow Commander, lane B.
mod blc_b;
pub use blc_b::BLC_B_SCRIPTED;
// Bloomburrow Commander, lane C (shared order 150-299).
mod blc_c;
pub use blc_c::BLC_C_SCRIPTED;
// The playgroup's Commander decks (Nerd Leagues), lanes B and C; cards in the CMD pool.
mod pg_b;
mod pg_c;
pub use pg_b::PG_B_SCRIPTED;
pub use pg_c::PG_C_SCRIPTED;
// The desktop's lanes (docs/lane-brief.md): one module each, never edited by another lane.
mod pg_d1;
mod pg_d2;
mod pg_d3;
// The merger's own cards (core hooks and the cards that test them).
mod pg_d4;
mod pg_m;
pub use pg_d1::PG_D1_SCRIPTED;
pub use pg_d2::PG_D2_SCRIPTED;
pub use pg_d3::PG_D3_SCRIPTED;
pub use pg_d4::PG_D4_SCRIPTED;
pub use pg_m::PG_M_SCRIPTED;
// Mac lane S, round 13: Kenrith (NL 426).
mod pg_s13;
pub use pg_s13::PG_S13_SCRIPTED;
// Mac lane S, round 15: Galadriel (NL 470).
mod pg_s15;
pub use pg_s15::PG_S15_SCRIPTED;
mod pg_s16;
pub use pg_s16::PG_S16_SCRIPTED;
// Mac lane S: Light-Paws (NL 160).
mod pg_lp_s;
pub use pg_lp_s::PG_LP_S_SCRIPTED;
// Lane T (Mac), round 7: Patient Zero's poison half.
mod pg_t7;
pub use pg_t7::PG_T7_SCRIPTED;
// Lane T (Mac): Light-Paws (NL 160), the Auras that needed engine pieces.
mod pg_lp_t;
pub use pg_lp_t::PG_LP_T_SCRIPTED;
// Lane E (Mac): Light-Paws (NL 160), damage redirection, toughness damage, protection Auras.
mod pg_lp_e;
pub use pg_lp_e::PG_LP_E_SCRIPTED;
// Lane K (Mac): Kynaios and Tiro, Bribery and Selvala's Stampede.
mod pg_lp_k;
pub use pg_lp_k::PG_LP_K_SCRIPTED;
// Lane H (Mac): Polukranos, Hail Hydra (NL 130).
mod pg_lp_h;
pub use pg_lp_h::PG_LP_H_SCRIPTED;
// Lane B (Mac): Sythis (NL 2293), Y'shtola (NL 1367), Baylen (NL 427).
mod pg_lp_b;
pub use pg_lp_b::PG_LP_B_SCRIPTED;
// Lane W (Mac): Witherbloom, the Balancer (NL 608), RuricMo's creatures-are-friends-and-food deck.
mod pg_lp_w;
pub use pg_lp_w::PG_LP_W_SCRIPTED;
// Lane C (Mac): Dakkon Blackblade (NL 475).
mod pg_lp_c;
pub use pg_lp_c::PG_LP_C_SCRIPTED;
// Lane D (Mac): Faerie Tribal (NL 103) and Prosper (NL 2346).
mod pg_lp_d;
pub use pg_lp_d::PG_LP_D_SCRIPTED;
// Lane J (Mac): Jetmir, Nexus of Revels (NL 225).
mod pg_lp_j;
pub use pg_lp_j::PG_LP_J_SCRIPTED;
// Lane R (Mac): K'rrik, Son of Yawgmoth (NL 99).
mod pg_lp_r;
pub use pg_lp_r::PG_LP_R_SCRIPTED;
// Lane G (Mac): The Gitrog Monster (NL 305).
mod pg_lp_g;
pub use pg_lp_g::PG_LP_G_SCRIPTED;
// Lane P (Mac): Phenax mill (NL 65), half of it.
mod pg_lp_p;
pub use pg_lp_p::PG_LP_P_SCRIPTED;
// Lane N (Mac): Phenax mill (NL 65), lane N's half.
mod pg_lp_n;
pub use pg_lp_n::PG_LP_N_SCRIPTED;
// Lane F (Mac): Cloud Strife (NL 398), equipment voltron.
mod pg_lp_f;
pub use pg_lp_f::PG_LP_F_SCRIPTED;
// Lane X (Mac): meld (Gisela and Bruna, Titania and Argoth), for Sythis (NL 2293) and Gitrog (NL 305).
mod pg_lp_x;
pub use pg_lp_x::PG_LP_X_SCRIPTED;
// Lane A (Mac): Adam's Angels (NL 101, Giada, Font of Hope).
mod pg_lp_a;
pub use pg_lp_a::PG_LP_A_SCRIPTED;
// Lane O (Mac): RuricMo's goad deck (NL 1602, Nelly Borca, Impulsive Accuser).
mod pg_lp_o;
pub use pg_lp_o::PG_LP_O_SCRIPTED;
// Lane U (Mac): The Ur-Dragon (NL 100), Adam's Dragons.
mod pg_lp_u;
pub use pg_lp_u::PG_LP_U_SCRIPTED;
// Lane Q (Mac): Counter Proliferation (Atraxa, NL 102).
mod pg_lp_q;
pub use pg_lp_q::PG_LP_Q_SCRIPTED;
// Lane V (Mac): Edgar Markov's Vampires (NL 96).
mod pg_lp_v;
pub use pg_lp_v::PG_LP_V_SCRIPTED;
// Lane LIFE (Mac): "whenever you pay life" (K'rrik, Son of Yawgmoth, NL 99).
mod pg_lp_life;
pub use pg_lp_life::PG_LP_LIFE_SCRIPTED;
// Lane MILL (Mac): Bruvac the Grandiloquent, the mill replacement every mill now goes through.
mod pg_lp_mill;
pub use pg_lp_mill::PG_LP_MILL_SCRIPTED;
// Lane TAX (Mac): attack and block taxes (Norn's Annex for NL 103, Archangel of Tithes for NL 101).
mod pg_lp_tax;
pub use pg_lp_tax::PG_LP_TAX_SCRIPTED;
// Lane DK (Mac, engine-wide): disturb (Katilda) and granted foretell (Dream Devourer).
mod pg_lp_dk;
pub use pg_lp_dk::PG_LP_DK_SCRIPTED;
// Lane CL (Mac): Cloud Strife's parked cards (ninjutsu, must-block, The Aetherspark).
mod pg_lp_cl;
pub use pg_lp_cl::PG_LP_CL_SCRIPTED;
// Lane JN (Mac): Jinnie Fay, Jetmir's Second (Baylen NL 427, Jetmir NL 225) and New Blood
// (Vampires NL 96).
mod pg_lp_jn;
pub use pg_lp_jn::PG_LP_JN_SCRIPTED;
// Lane NS (Mac): parked cards needing an engine-wide mechanism (Selfless Squire, Feather, miracle).
mod pg_lp_ns;
pub use pg_lp_ns::PG_LP_NS_SCRIPTED;
// Lane HZ (Mac): the last four cards of Adam's Hazel (NL 3546).
mod pg_lp_hz;
pub use pg_lp_hz::PG_LP_HZ_SCRIPTED;
// Lane GU (Mac): the missing cards of Adam's Gears of Urza (NL 5).
mod pg_lp_gu;
pub use pg_lp_gu::PG_LP_GU_SCRIPTED;
// Lane PD (Mac): the missing cards of DonSpider's The Goat (NL 55).
mod pg_lp_pd;
pub use pg_lp_pd::PG_LP_PD_SCRIPTED;
mod pg_pd_vote;
pub use pg_pd_vote::PG_PD_VOTE_SCRIPTED;
// Part 3 land families (lane PD): check/slow/fast/conditional lands and cycling lands.
mod pg_p3_lands;
pub use pg_p3_lands::PG_P3_LANDS_SCRIPTED;
mod pg_p3_rocks;
pub use pg_p3_rocks::PG_P3_ROCKS_SCRIPTED;
mod pg_p3_interact;
pub use pg_p3_interact::PG_P3_INTERACT_SCRIPTED;
// Lane PA (Mac): Grande's Maralen (NL 553) and DonSpider's Lasagna Fritters (NL 343).
mod pg_lp_pa;
pub use pg_lp_pa::PG_LP_PA_SCRIPTED;
mod pg_p3_search;
pub use pg_p3_search::PG_P3_SEARCH_SCRIPTED;
mod pg_p3_lands2;
pub use pg_p3_lands2::PG_P3_LANDS2_SCRIPTED;
// Lane PB (Mac): the missing cards of DonSpider's The Lich King (NL 138) and Spr3adsh33t's Wheel
// of Snakes (NL 82).
mod pg_lp_pb;
pub use pg_lp_pb::PG_LP_PB_SCRIPTED;
mod pg_p3_dorks;
pub use pg_p3_dorks::PG_P3_DORKS_SCRIPTED;
mod pg_p3_gainlands;
pub use pg_p3_gainlands::PG_P3_GAINLANDS_SCRIPTED;
mod pg_p3_reanimate;
pub use pg_p3_reanimate::PG_P3_REANIMATE_SCRIPTED;
mod pg_p3_staples;
pub use pg_p3_staples::PG_P3_STAPLES_SCRIPTED;
mod pg_p3_exhaust;
pub use pg_p3_exhaust::PG_P3_EXHAUST_SCRIPTED;
mod pg_p3_wizards;
pub use pg_p3_wizards::PG_P3_WIZARDS_SCRIPTED;
mod pg_p3_ycomb;
pub use pg_p3_ycomb::PG_P3_YCOMB_SCRIPTED;
mod pg_p3_wide_pa;
pub use pg_p3_wide_pa::PG_P3_WIDE_PA_SCRIPTED;
mod pg_p3_marisi;
pub use pg_p3_marisi::PG_P3_MARISI_SCRIPTED;
mod pg_p3_reconfig;
pub use pg_p3_reconfig::PG_P3_RECONFIG_SCRIPTED;
mod pg_p3_chaos;
pub use pg_p3_chaos::PG_P3_CHAOS_SCRIPTED;
mod pg_p3_church;
pub use pg_p3_church::PG_P3_CHURCH_SCRIPTED;
mod pg_p3_mech;
pub use pg_p3_mech::PG_P3_MECH_SCRIPTED;
// Lane PC (Mac): the missing cards of DonSpider's Hoo'se Turn is it? (NL 487).
mod pg_lp_pc;
pub use pg_lp_pc::PG_LP_PC_SCRIPTED;
// Part 3, lane PC: other mana rocks, charms, airbend.
mod pg_p3_misc;
pub use pg_p3_misc::PG_P3_MISC_SCRIPTED;
// Lane PC: Adam's Chaos deck (NL 44, Yidris), the cards lane PB parked.
mod pg_p3_chaos2;
pub use pg_p3_chaos2::PG_P3_CHAOS2_SCRIPTED;
mod pg_p3_mana;
pub use pg_p3_mana::PG_P3_MANA_SCRIPTED;
mod pg_p3_wide;
pub use pg_p3_wide::PG_P3_WIDE_SCRIPTED;
mod pg_grow_r1_pb;
pub use pg_grow_r1_pb::PG_GROW_R1_PB_SCRIPTED;
mod pg_grow_r5_pb;
pub use pg_grow_r5_pb::PG_GROW_R5_PB_SCRIPTED;
mod pg_grow_r9_pb;
pub use pg_grow_r9_pb::PG_GROW_R9_PB_SCRIPTED;
mod pg_grow_r13_pb;
pub use pg_grow_r13_pb::PG_GROW_R13_PB_SCRIPTED;
mod pg_p3_final;
pub use pg_p3_final::PG_P3_FINAL_SCRIPTED;
mod pg_p4_inpool;
pub use pg_p4_inpool::PG_P4_INPOOL_SCRIPTED;
mod pg_p3_ctl_pa;
pub use pg_p3_ctl_pa::PG_P3_CTL_PA_SCRIPTED;
mod pg_grow_r1_pa;
pub use pg_grow_r1_pa::PG_GROW_R1_PA_SCRIPTED;
// Pool-grow round 2, lane PC (game/gr_pc.rs).
mod pg_grow_r2_pc;
pub use pg_grow_r2_pc::PG_GROW_R2_PC_SCRIPTED;
// Pool-grow round 3 (lane PD): grow_rounds.json[2].
mod pg_grow_r3_pd;
pub use pg_grow_r3_pd::PG_GROW_R3_PD_SCRIPTED;
// Pool-grow round 4, lane PA.
mod pg_grow_r4_pa;
pub use pg_grow_r4_pa::PG_GROW_R4_PA_SCRIPTED;
mod pg_grow_r10_pa;
pub use pg_grow_r10_pa::PG_GROW_R10_PA_SCRIPTED;
// Pool-grow round 6, lane PC (game/gr_pc.rs, game/gr_pc6.rs).
mod pg_grow_r6_pc;
pub use pg_grow_r6_pc::PG_GROW_R6_PC_SCRIPTED;
mod pg_grow_r7_pc;
pub use pg_grow_r7_pc::PG_GROW_R7_PC_SCRIPTED;
mod pg_grow_r8_pd;
pub use pg_grow_r8_pd::PG_GROW_R8_PD_SCRIPTED;
// Pool-grow round 11, lane PC (game/gr_pc11.rs).
mod pg_grow_r11_pc;
pub use pg_grow_r11_pc::PG_GROW_R11_PC_SCRIPTED;
mod pg_grow_r12_pd;
pub use pg_grow_r12_pd::PG_GROW_R12_PD_SCRIPTED;
mod pg_grow_r14_cs;
pub use pg_grow_r14_cs::PG_GROW_R14_CS_SCRIPTED;
mod unban_1214;
pub use unban_1214::UNBAN_1214_SCRIPTED;
mod wanted_a;
pub use wanted_a::WANTED_A_SCRIPTED;
mod wanted_b;
pub use wanted_b::WANTED_B_SCRIPTED;
mod wanted_c;
pub use wanted_c::WANTED_C_SCRIPTED;
mod wanted_d;
pub use wanted_d::WANTED_D_SCRIPTED;
mod wanted_core;
pub use wanted_core::WANTED_CORE_SCRIPTED;
mod week_wa;
pub use week_wa::WEEK_WA_SCRIPTED;
mod week_wb;
pub use week_wb::WEEK_WB_SCRIPTED;
mod trc_ta;
pub use trc_ta::TRC_TA_SCRIPTED;
mod trc_tb;
pub use trc_tb::TRC_TB_SCRIPTED;
mod pre_pa;
pub use pre_pa::PRE_PA_SCRIPTED;
mod pre_pb;
pub use pre_pb::PRE_PB_SCRIPTED;
mod pre_sa;
pub use pre_sa::PRE_SA_SCRIPTED;
mod pre_qb;
pub use pre_qb::PRE_QB_SCRIPTED;
mod pre_rb;
pub use pre_rb::PRE_RB_SCRIPTED;
mod pre_sb;
pub use pre_sb::PRE_SB_SCRIPTED;
mod pre_qa;
pub use pre_qa::PRE_QA_SCRIPTED;
mod pre_ra;
pub use pre_ra::PRE_RA_SCRIPTED;
mod pre_rc;
pub use pre_rc::PRE_RC_SCRIPTED;
mod nl_na;
pub use nl_na::NL_NA_SCRIPTED;
mod w2_l1;
pub use w2_l1::W2_L1_SCRIPTED;
mod w2_l6;
pub use w2_l6::W2_L6_SCRIPTED;
mod w2_l2;
pub use w2_l2::W2_L2_SCRIPTED;
mod w2_l3;
pub use w2_l3::W2_L3_SCRIPTED;
mod w2_l4;
pub use w2_l4::W2_L4_SCRIPTED;
mod w2_l5;
pub use w2_l5::W2_L5_SCRIPTED;
mod w2_l7;
pub use w2_l7::W2_L7_SCRIPTED;
mod w2_l8;
pub use w2_l8::W2_L8_SCRIPTED;
mod w3_l1;
pub use w3_l1::W3_L1_SCRIPTED;
mod w3_l2;
pub use w3_l2::W3_L2_SCRIPTED;
mod w3_l3;
pub use w3_l3::W3_L3_SCRIPTED;
mod w3_l4;
pub use w3_l4::W3_L4_SCRIPTED;
mod w3_l5;
pub use w3_l5::W3_L5_SCRIPTED;
mod w3_l6;
pub use w3_l6::W3_L6_SCRIPTED;
mod w3_l7;
pub use w3_l7::W3_L7_SCRIPTED;
mod w3_l8;
pub use w3_l8::W3_L8_SCRIPTED;
mod w3_l9;
pub use w3_l9::W3_L9_SCRIPTED;
mod w3_l10;
pub use w3_l10::W3_L10_SCRIPTED;
mod w3_l11;
pub use w3_l11::W3_L11_SCRIPTED;
mod w3_l12;
pub use w3_l12::W3_L12_SCRIPTED;
mod w3_l13;
pub use w3_l13::W3_L13_SCRIPTED;
mod w3_l14;
pub use w3_l14::W3_L14_SCRIPTED;
mod w3_l15;
pub use w3_l15::W3_L15_SCRIPTED;
mod w3_l16;
pub use w3_l16::W3_L16_SCRIPTED;
mod w3_d1;
pub use w3_d1::W3_D1_SCRIPTED;
mod w3_d2;
pub use w3_d2::W3_D2_SCRIPTED;
mod w3_d3;
pub use w3_d3::W3_D3_SCRIPTED;
mod w3_d4;
pub use w3_d4::W3_D4_SCRIPTED;
mod w3_d5;
pub use w3_d5::W3_D5_SCRIPTED;
mod w3_d6;
pub use w3_d6::W3_D6_SCRIPTED;
mod w3_d7;
pub use w3_d7::W3_D7_SCRIPTED;
mod w3_d8;
pub use w3_d8::W3_D8_SCRIPTED;
mod w3_d9;
pub use w3_d9::W3_D9_SCRIPTED;
mod w3_d10;
pub use w3_d10::W3_D10_SCRIPTED;
mod w3_d11;
pub use w3_d11::W3_D11_SCRIPTED;
mod w3_d12;
pub use w3_d12::W3_D12_SCRIPTED;
mod w3_d13;
pub use w3_d13::W3_D13_SCRIPTED;
mod w3_d14;
pub use w3_d14::W3_D14_SCRIPTED;
mod w3_d15;
pub use w3_d15::W3_D15_SCRIPTED;
mod w3_d16;
pub use w3_d16::W3_D16_SCRIPTED;
mod w3_s1;
pub use w3_s1::W3_S1_SCRIPTED;
mod w3_s2;
pub use w3_s2::W3_S2_SCRIPTED;
mod w3_s3;
pub use w3_s3::W3_S3_SCRIPTED;
mod w3_s4;
pub use w3_s4::W3_S4_SCRIPTED;
mod w3_s5;
pub use w3_s5::W3_S5_SCRIPTED;
mod w3_s6;
pub use w3_s6::W3_S6_SCRIPTED;
mod w3_s7;
pub use w3_s7::W3_S7_SCRIPTED;
mod w3_s8;
pub use w3_s8::W3_S8_SCRIPTED;
mod w3_s9;
pub use w3_s9::W3_S9_SCRIPTED;
mod w3_s10;
pub use w3_s10::W3_S10_SCRIPTED;
mod w3_s11;
pub use w3_s11::W3_S11_SCRIPTED;
mod w3_s12;
pub use w3_s12::W3_S12_SCRIPTED;
mod w3_s13;
pub use w3_s13::W3_S13_SCRIPTED;
mod w3_s14;
pub use w3_s14::W3_S14_SCRIPTED;
mod w3_s15;
pub use w3_s15::W3_S15_SCRIPTED;
mod w3_s16;
pub use w3_s16::W3_S16_SCRIPTED;
mod w3_s17;
pub use w3_s17::W3_S17_SCRIPTED;
mod w3_s18;
pub use w3_s18::W3_S18_SCRIPTED;
mod w3_s19;
pub use w3_s19::W3_S19_SCRIPTED;
mod w3_s20;
pub use w3_s20::W3_S20_SCRIPTED;
mod w3_s21;
pub use w3_s21::W3_S21_SCRIPTED;
mod w3_s22;
pub use w3_s22::W3_S22_SCRIPTED;
mod w3_s23;
pub use w3_s23::W3_S23_SCRIPTED;
mod w3_s24;
pub use w3_s24::W3_S24_SCRIPTED;
mod w4_u1;
pub use w4_u1::W4_U1_SCRIPTED;
mod w4_u2;
pub use w4_u2::W4_U2_SCRIPTED;
mod w4_u3;
pub use w4_u3::W4_U3_SCRIPTED;
mod w4_u4;
pub use w4_u4::W4_U4_SCRIPTED;
mod w4_u5;
pub use w4_u5::W4_U5_SCRIPTED;
mod w4_u6;
pub use w4_u6::W4_U6_SCRIPTED;
mod w4_u7;
pub use w4_u7::W4_U7_SCRIPTED;
mod w4_u8;
pub use w4_u8::W4_U8_SCRIPTED;
mod w4_u9;
pub use w4_u9::W4_U9_SCRIPTED;
mod w4_u10;
pub use w4_u10::W4_U10_SCRIPTED;
mod w4_u11;
pub use w4_u11::W4_U11_SCRIPTED;
mod w4_u12;
pub use w4_u12::W4_U12_SCRIPTED;
mod w4_u13;
pub use w4_u13::W4_U13_SCRIPTED;
mod w4_u14;
pub use w4_u14::W4_U14_SCRIPTED;
mod w4_u15;
pub use w4_u15::W4_U15_SCRIPTED;
mod w4_u16;
pub use w4_u16::W4_U16_SCRIPTED;
mod w4_u17;
pub use w4_u17::W4_U17_SCRIPTED;
mod w4_u18;
pub use w4_u18::W4_U18_SCRIPTED;
mod w4_u19;
pub use w4_u19::W4_U19_SCRIPTED;
mod w4_u20;
pub use w4_u20::W4_U20_SCRIPTED;
mod w4_c_restrict;
pub use w4_c_restrict::W4_C_RESTRICT_SCRIPTED;
mod w4_c_restrict2;
pub use w4_c_restrict2::W4_C_RESTRICT2_SCRIPTED;
mod w4_c_actcost;
pub use w4_c_actcost::W4_C_ACTCOST_SCRIPTED;
mod w4_c_actcost2;
pub use w4_c_actcost2::W4_C_ACTCOST2_SCRIPTED;
mod w4_c_p2;
pub use w4_c_p2::W4_C_P2_SCRIPTED;
mod w4_c_tokens;
pub use w4_c_tokens::W4_C_TOKENS_SCRIPTED;
mod w4_c_ready4;
pub use w4_c_ready4::W4_C_READY4_SCRIPTED;
mod w4_c_p1;
pub use w4_c_p1::W4_C_P1_SCRIPTED;
mod w4_c_dietrig;
pub use w4_c_dietrig::W4_C_DIETRIG_SCRIPTED;
mod w4_c_p4;
pub use w4_c_p4::W4_C_P4_SCRIPTED;
mod w3_tok;
pub use w3_tok::W3_TOK_SCRIPTED;
mod w3_c_k;
pub use w3_c_k::W3_C_K_SCRIPTED;
mod w3_c_p;
pub use w3_c_p::W3_C_P_SCRIPTED;
mod w3_c_b;
pub use w3_c_b::W3_C_B_SCRIPTED;
mod w3_c_a;
pub use w3_c_a::W3_C_A_SCRIPTED;
mod w3_c_c;
pub use w3_c_c::W3_C_C_SCRIPTED;
mod w3_c_d;
pub use w3_c_d::W3_C_D_SCRIPTED;
mod w3_c_e;
pub use w3_c_e::W3_C_E_SCRIPTED;
mod w3_c_f;
pub use w3_c_f::W3_C_F_SCRIPTED;
mod w3_c_g;
pub use w3_c_g::W3_C_G_SCRIPTED;
mod w3_c_h;
pub use w3_c_h::W3_C_H_SCRIPTED;
mod w4_c_p5;
pub use w4_c_p5::W4_C_P5_SCRIPTED;
mod w4_c_fromexile;
pub use w4_c_fromexile::W4_C_FROMEXILE_SCRIPTED;
mod w4_c_addcost;
pub use w4_c_addcost::W4_C_ADDCOST_SCRIPTED;
mod w4_c_dmgmod;
pub use w4_c_dmgmod::W4_C_DMGMOD_SCRIPTED;
mod w4_c_prevent;
pub use w4_c_prevent::W4_C_PREVENT_SCRIPTED;
mod w4_c_batch;
pub use w4_c_batch::W4_C_BATCH_SCRIPTED;
mod w4_c_p11;
pub use w4_c_p11::W4_C_P11_SCRIPTED;
mod w4_c_dmgtrig;
pub use w4_c_dmgtrig::W4_C_DMGTRIG_SCRIPTED;
mod w4_c_p11b;
pub use w4_c_p11b::W4_C_P11B_SCRIPTED;
mod w4_c_c2;
pub use w4_c_c2::W4_C_C2_SCRIPTED;
mod w4_c_p5b;
pub use w4_c_p5b::W4_C_P5B_SCRIPTED;
mod w4_c_singles;
pub use w4_c_singles::W4_C_SINGLES_SCRIPTED;
mod w4_c_tokpieces;
pub use w4_c_tokpieces::W4_C_TOKPIECES_SCRIPTED;
mod w4_c_copy2;
pub use w4_c_copy2::W4_C_COPY2_SCRIPTED;
mod w4_c_gypick;
pub use w4_c_gypick::W4_C_GYPICK_SCRIPTED;
mod w4_c_mana;
pub use w4_c_mana::W4_C_MANA_SCRIPTED;
mod w4_c_becomes2;
pub use w4_c_becomes2::W4_C_BECOMES2_SCRIPTED;
mod w4_c_asl;
pub use w4_c_asl::W4_C_ASL_SCRIPTED;
mod w4_c_gyreturn;
pub use w4_c_gyreturn::W4_C_GYRETURN_SCRIPTED;
mod w4_c_types2;
pub use w4_c_types2::W4_C_TYPES2_SCRIPTED;
mod w4_c_p3;
pub use w4_c_p3::W4_C_P3_SCRIPTED;
mod w4_c_convoke;
pub use w4_c_convoke::W4_C_CONVOKE_SCRIPTED;
mod w3_tok5;
pub use w3_tok5::W3_TOK5_SCRIPTED;
mod w4_c_type;
pub use w4_c_type::W4_C_TYPE_SCRIPTED;
mod w4_c_singles2;
pub use w4_c_singles2::W4_C_SINGLES2_SCRIPTED;
mod w4_c_rest3;
pub use w4_c_rest3::W4_C_REST3_SCRIPTED;

fn script_core(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Stab" => s(&["Target creature gets -2/-2 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }])
        }),
        "Giant Growth" => s(&["Target creature gets +3/+3 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }])
        }),
        "Hero's Downfall" => s(&["Destroy target creature or planeswalker."], |d, _| {
            let f = Filter { players: false, ..Filter::ANY };
            spell(d, vec![f], vec![Effect::Destroy(0)])
        }),
        "Boltwave" => s(&["Boltwave deals 3 damage to each opponent."], |d, _| {
            spell(d, vec![], vec![damage(3, Recipient::EachOpponent)])
        }),
        "Burst Lightning" => s(
            &[
                "Kicker {4}",
                "Burst Lightning deals 2 damage to any target. If this spell was kicked, it deals 4 damage instead.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{4}");
                spell(
                    d,
                    vec![Filter::ANY],
                    vec![Effect::Damage { amount: 2, kicked: Some(4), to: Recipient::Target(0) }],
                )
            },
        ),
        "Joust Through" => s(
            &["Joust Through deals 3 damage to target attacking or blocking creature. You gain 1 life."],
            |d, _| {
                let f = Filter { in_combat: true, ..CREATURE };
                spell(d, vec![f], vec![damage(3, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 1 }])
            },
        ),
        "Seismic Rupture" => s(&["Seismic Rupture deals 2 damage to each creature without flying."], |d, _| {
            spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: true })])
        }),
        "Hidetsugu's Second Rite" => s(
            &["If target player has exactly 10 life, Hidetsugu's Second Rite deals 10 damage to that player."],
            |d, _| spell(d, vec![Filter::PLAYER], vec![Effect::DamageIfLifeIs { slot: 0, life: 10, amount: 10 }]),
        ),
        "Make Your Move" => s(
            &["Destroy target artifact, enchantment, or creature with power 4 or greater."],
            |d, _| {
                let f = Filter { creature_min_power: Some(4), ..ART_ENCH };
                spell(d, vec![f], vec![Effect::Destroy(0)])
            },
        ),
        "Broken Wings" => s(&["Destroy target artifact, enchantment, or creature with flying."], |d, _| {
            let f = Filter { creature_needs_flying: true, ..ART_ENCH };
            spell(d, vec![f], vec![Effect::Destroy(0)])
        }),
        "Helpful Hunter" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Draw { who: Who::You, n: 1 }])
        }),
        "Fleeting Distraction" => s(&["Target creature gets -1/-0 until end of turn.", "Draw a card."], |d, _| {
            spell(
                d,
                vec![CREATURE],
                vec![Effect::Pump { slot: 0, power: -1, toughness: 0 }, Effect::Draw { who: Who::You, n: 1 }],
            )
        }),
        "Felling Blow" => s(
            &["Put a +1/+1 counter on target creature you control. Then that creature deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                spell(
                    d,
                    vec![YOUR_CREATURE, OPP_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Bite { from: 0, to: 1 }],
                )
            },
        ),
        "Infestation Sage" => s(
            &["When this creature dies, create a 1/1 black and green Insect creature token with flying."],
            |d, t| on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.insect, n: 1 }]),
        ),
        "Guarded Heir" => s(&["When this creature enters, create two 3/3 white Knight creature tokens."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.knight, n: 2 }])
        }),
        "Prideful Parent" => s(&["When this creature enters, create a 1/1 white Cat creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.cat, n: 1 }])
        }),
        "Dragon Trainer" => s(
            &["When this creature enters, create a 4/4 red Dragon creature token with flying."],
            |d, t| on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dragon, n: 1 }]),
        ),
        "Resolute Reinforcements" => s(
            &["When this creature enters, create a 1/1 white Soldier creature token."],
            |d, t| on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier, n: 1 }]),
        ),
        "Angel of Finality" => s(&["When this creature enters, exile target player's graveyard."], |d, _| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }])
        }),
        "Gorehorn Raider" => s(
            &["Raid — When this creature enters, if you attacked this turn, this creature deals 2 damage to any target."],
            |d, _| on_if(d, Condition::Attacked, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]),
        ),
        "Skyship Buccaneer" => s(
            &["Raid — When this creature enters, if you attacked this turn, draw a card."],
            |d, _| on_if(d, Condition::Attacked, vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
        ),
        "Dwynen's Elite" => s(
            &["When this creature enters, if you control another Elf, create a 1/1 green Elf Warrior creature token."],
            |d, t| {
                on_if(
                    d,
                    Condition::ControlAnother("Elf".into()),
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }],
                )
            },
        ),
        "Burglar Rat" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }])
        }),
        "Icewind Elemental" => s(&["When this creature enters, draw a card, then discard a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), discard(1)])
        }),
        "Incinerating Blast" => s(
            &["Incinerating Blast deals 6 damage to target creature.", "You may discard a card. If you do, draw a card."],
            |d, _| spell(d, vec![CREATURE], vec![damage(6, Recipient::Target(0)), Effect::MayDiscardToDraw]),
        ),
        "Wary Thespian" => s(&["When this creature enters or dies, surveil 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
            on(d, When::Dies, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Lightshell Duo" => s(&["Prowess", "When this creature enters, surveil 2."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        "Uncharted Voyage" => s(
            &["Target creature's owner puts it on their choice of the top or bottom of their library.", "Surveil 1."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::Tuck(0), Effect::Surveil { n: 1 }]),
        ),
        "Refute" => s(&["Counter target spell. Draw a card, then discard a card."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), draw(1), discard(1)])
        }),
        "Essence Scatter" => s(&["Counter target creature spell."], |d, _| {
            spell(d, vec![Filter { spell_creature: Some(true), ..SPELL }], vec![Effect::Counter(0)])
        }),
        "Reclamation Sage" => s(
            &["When this creature enters, you may destroy target artifact or enchantment."],
            |d, _| may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
        ),
        "Affectionate Indrik" => s(
            &["When this creature enters, you may have it fight target creature you don't control."],
            |d, _| may(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Fight(0)]),
        ),
        "Meteor Golem" => s(
            &["When this creature enters, destroy target nonland permanent an opponent controls."],
            |d, _| on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::Destroy(0)]),
        ),
        "Bigfin Bouncer" => s(
            &["When this creature enters, return target creature an opponent controls to its owner's hand."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Bounce(0)]),
        ),
        "Campus Guide" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, then shuffle and put that card on top."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Top)]),
        ),
        "Solemn Simulacrum" => s(
            &[
                "When this creature enters, you may search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.",
                "When this creature dies, you may draw a card.",
            ],
            |d, _| {
                let to = SearchTo::Battlefield { tapped: true };
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, to)]);
                may(d, When::Dies, vec![], vec![draw(1)]);
            },
        ),
        "Micromancer" => s(
            &["When this creature enters, you may search your library for an instant or sorcery card with mana value 1, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let what = SearchFor::InstantOrSorceryWithManaValue(1);
                may(d, When::Enters, vec![], vec![search(what, SearchTo::Hand)])
            },
        ),
        "Rune-Scarred Demon" => s(
            &["When this creature enters, search your library for a card, put it into your hand, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]),
        ),
        "Grim Tutor" => s(
            &["Search your library for a card, put that card into your hand, then shuffle. You lose 3 life."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![search(SearchFor::Any, SearchTo::Hand), Effect::LoseLife { who: Who::You, n: 3 }],
                )
            },
        ),
        "Grow from the Ashes" => s(
            &[
                "Kicker {2}",
                "Search your library for a basic land card, put it onto the battlefield, then shuffle. If this spell was kicked, instead search your library for two basic land cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![Effect::Search { what: SearchFor::BasicLand, to, n: 1, kicked_n: Some(2) }])
            },
        ),
        "Pilfer" => s(
            &["Target opponent reveals their hand. You choose a nonland card from it. That player discards that card."],
            |d, _| {
                let f = Filter::PLAYER.controlled_by(Controller::Opponent);
                spell(d, vec![f], vec![Effect::ChooseDiscard { slot: 0 }])
            },
        ),
        "Hare Apparent" => s(
            &[
                "When this creature enters, create a number of 1/1 white Rabbit creature tokens equal to the number of other creatures you control named Hare Apparent.",
                "A deck can have any number of cards named Hare Apparent.",
            ],
            |d, t| on(d, When::Enters, vec![], vec![Effect::CreateTokenPerNamesake { def: t.rabbit }]),
        ),
        "Snakeskin Veil" => s(
            &["Put a +1/+1 counter on target creature you control. It gains hexproof until end of turn."],
            |d, _| {
                spell(
                    d,
                    vec![YOUR_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }],
                )
            },
        ),
        "Stroke of Midnight" => s(
            &["Destroy target nonland permanent. Its controller creates a 1/1 white Human creature token."],
            |d, t| {
                let f = Filter { controller: Controller::Any, ..OPP_NONLAND };
                spell(
                    d,
                    vec![f],
                    vec![Effect::Destroy(0), Effect::CreateToken { who: Who::ControllerOf(0), def: t.human, n: 1 }],
                )
            },
        ),
        "Bake into a Pie" => s(&["Destroy target creature. Create a Food token."], |d, t| {
            spell(
                d,
                vec![CREATURE],
                vec![Effect::Destroy(0), Effect::CreateToken { who: Who::You, def: t.food, n: 1 }],
            )
        }),
        "Gleaming Barrier" => s(&["When this creature dies, create a Treasure token."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }])
        }),
        "An Offer You Can't Refuse" => s(
            &["Counter target noncreature spell. Its controller creates two Treasure tokens."],
            |d, t| {
                spell(
                    d,
                    vec![Filter { spell_creature: Some(false), ..SPELL }],
                    vec![Effect::Counter(0), Effect::CreateToken { who: Who::ControllerOf(0), def: t.treasure, n: 2 }],
                )
            },
        ),
        "Arbiter of Woe" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "When this creature enters, each opponent discards a card and loses 2 life. You draw a card and gain 2 life.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![
                        Effect::Discard { who: Who::EachOpponent, n: 1 },
                        Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                        draw(1),
                        Effect::GainLife { who: Who::You, n: 2 },
                    ],
                )
            },
        ),
        "Eaten Alive" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature or pay {3}{B}.",
                "Exile target creature or planeswalker.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreatureOrPay(ManaCost::parse("{3}{B}").expect("cost")));
                spell(d, vec![Filter { players: false, ..Filter::ANY }], vec![Effect::Exile(0)])
            },
        ),
        "Thrill of Possibility" => s(
            &["As an additional cost to cast this spell, discard a card.", "Draw two cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Discard);
                spell(d, vec![], vec![draw(2)])
            },
        ),
        "Arcane Epiphany" => s(
            &["This spell costs {1} less to cast if you control a Wizard.", "Draw three cards."],
            |d, _| {
                d.reduction = Some(Reduction::IfYouControl("Wizard".into(), 1));
                spell(d, vec![], vec![draw(3)])
            },
        ),
        "Luminous Rebuke" => s(
            &["This spell costs {3} less to cast if it targets a tapped creature.", "Destroy target creature."],
            |d, _| {
                d.reduction = Some(Reduction::IfTargetsTapped(3));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)])
            },
        ),
        "Think Twice" => s(&["Draw a card.", "Flashback {2}{U}"], |d, _| {
            d.flashback = ManaCost::parse("{2}{U}");
            spell(d, vec![], vec![draw(1)])
        }),
        "Felidar Savior" => s(
            &["When this creature enters, put a +1/+1 counter on each of up to two other target creatures you control."],
            |d, _| {
                let f = Filter { other: true, ..YOUR_CREATURE };
                let ability =
                    up_to(vec![f, f], vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }]);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Macabre Waltz" => s(
            &["Return up to two target creature cards from your graveyard to your hand, then discard a card."],
            |d, _| {
                let f = graveyard_cards(true, Controller::You);
                d.spell = Some(up_to(vec![f, f], vec![Effect::Bounce(0), Effect::Bounce(1), discard(1)]));
            },
        ),
        "Soul-Shackled Zombie" => s(
            &["When this creature enters, exile up to two target cards from a single graveyard. If at least one creature card was exiled this way, each opponent loses 2 life and you gain 2 life."],
            |d, _| {
                let f = graveyard_cards(false, Controller::Any);
                let mut ability = up_to(
                    vec![f, f],
                    vec![Effect::Exile(0), Effect::Exile(1), Effect::DrainIfCreatureExiled { n: 2 }],
                );
                ability.same_graveyard = true;
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Faebloom Trick" => s(
            &["Create two 1/1 blue Faerie creature tokens with flying. When you do, tap target creature an opponent controls."],
            |d, t| {
                spell(
                    d,
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.faerie, n: 2 }, Effect::Reflexive(0)],
                );
                on(d, When::Never, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Banishing Light" => s(
            &["When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."],
            |d, _| on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        "Fake Your Own Death" => s(
            &["Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield tapped under its owner's control and you create a Treasure token.\""],
            |d, t| {
                spell(
                    d,
                    vec![CREATURE],
                    vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::GrantDiesTrigger { slot: 0, trigger: 0 }],
                );
                on(
                    d,
                    When::Never,
                    vec![graveyard_cards(true, Controller::Any)],
                    vec![Effect::ReturnTapped(0), Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }],
                );
            },
        ),
        "Bloodfell Caves" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {R}."],
            |d, _| gain_land(d, Color::Black, Color::Red),
        ),
        "Blossoming Sands" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {W}."],
            |d, _| gain_land(d, Color::Green, Color::White),
        ),
        "Dismal Backwater" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {U} or {B}."],
            |d, _| gain_land(d, Color::Blue, Color::Black),
        ),
        "Jungle Hollow" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {B} or {G}."],
            |d, _| gain_land(d, Color::Black, Color::Green),
        ),
        "Rugged Highlands" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {R} or {G}."],
            |d, _| gain_land(d, Color::Red, Color::Green),
        ),
        "Scoured Barrens" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {B}."],
            |d, _| gain_land(d, Color::White, Color::Black),
        ),
        "Swiftwater Cliffs" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {U} or {R}."],
            |d, _| gain_land(d, Color::Blue, Color::Red),
        ),
        "Thornwood Falls" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {G} or {U}."],
            |d, _| gain_land(d, Color::Green, Color::Blue),
        ),
        "Tranquil Cove" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {W} or {U}."],
            |d, _| gain_land(d, Color::White, Color::Blue),
        ),
        "Wind-Scarred Crag" => s(
            &[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {R} or {W}."],
            |d, _| gain_land(d, Color::Red, Color::White),
        ),
        "Evolving Wilds" => s(
            &["{T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Rogue's Passage" => s(
            &["{T}: Add {C}.", "{4}, {T}: Target creature can't be blocked this turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{4}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Llanowar Elves" => s(&["{T}: Add {G}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Green]))),
        "Dazzling Angel" => s(&["Whenever another creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }])
        }),
        "Beast-Kin Ranger" => s(
            &["Whenever another creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        "Hungry Ghoul" => s(
            &["{1}, Sacrifice another creature: Put a +1/+1 counter on this creature."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Cathar Commando" => s(
            &["{1}, Sacrifice this creature: Destroy target artifact or enchantment."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Strix Lookout" => s(&["{1}{U}, {T}: Draw a card, then discard a card."], |d, _| {
            activated(d, "{1}{U}", true, vec![], vec![draw(1), discard(1)]);
        }),
        "Spectral Sailor" => s(&["{3}{U}: Draw a card."], |d, _| {
            activated(d, "{3}{U}", false, vec![], vec![draw(1)]);
        }),
        "Treetop Snarespinner" => s(
            &["{2}{G}: Put a +1/+1 counter on target creature you control. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{2}{G}", false, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Bite Down" => s(
            &["Target creature you control deals damage equal to its power to target creature or planeswalker you don't control."],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }])
            },
        ),
        "Vampire Soulcaller" => s(
            &["This creature can't block.", "When this creature enters, return target creature card from your graveyard to your hand."],
            |d, _| {
                d.cant_block = true;
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            },
        ),
        "Elementalist Adept" => s(&["Prowess"], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "Ambush Wolf" => s(&["When this creature enters, exile up to one target card from a graveyard."], |d, _| {
            let ability = up_to(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
            d.triggers.push(Trigger { when: When::Enters, ability });
        }),
        "Goblin Boarders" => s(
            &["Raid — This creature enters with a +1/+1 counter on it if you attacked this turn."],
            |d, _| d.enters_counters = Some((1, Condition::Attacked)),
        ),
        "Gnarlid Colony" => s(
            &[
                "Kicker {2}{G}",
                "If this creature was kicked, it enters with two +1/+1 counters on it.",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}{G}");
                d.enters_counters = Some((2, Condition::Kicked));
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        "Inspiring Paladin" => s(
            &[
                "During your turn, this creature has first strike.",
                "During your turn, creatures you control with +1/+1 counters on them have first strike.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                static_on(d, Scope::YourCreaturesWithCounters, true, Keywords::FIRST_STRIKE);
            },
        ),
        "Courageous Goblin" => s(
            &["Whenever this creature attacks while you control a creature with power 4 or greater, this creature gets +1/+0 and gains menace until end of turn."],
            |d, _| {
                let mut ability = Ability::new(
                    vec![],
                    vec![Effect::PumpSelf { power: 1, toughness: 0 }, Effect::GrantSelf { keywords: Keywords::MENACE }],
                );
                ability.condition = Some(Condition::ControlPowerAtLeast(4));
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Sun-Blessed Healer" => s(
            &[
                "Kicker {1}{W}",
                "When this creature enters, if it was kicked, return target nonland permanent card with mana value 2 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{W}");
                let f = Filter {
                    nonland_permanents: true,
                    max_mana_value: Some(2),
                    ..graveyard_cards(false, Controller::You)
                };
                on_if(d, Condition::Kicked, vec![f], vec![Effect::Reanimate(0)]);
            },
        ),
        "Vanguard Seraph" => s(&["Whenever you gain life for the first time each turn, surveil 1."], |d, _| {
            on(d, When::YouGainLifeFirstTime { your_turn_only: false }, vec![], vec![Effect::Surveil { n: 1 }])
        }),
        "Cat Collector" => s(
            &[
                "When this creature enters, create a Food token.",
                "Whenever you gain life for the first time during each of your turns, create a 1/1 white Cat creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                on(
                    d,
                    When::YouGainLifeFirstTime { your_turn_only: true },
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.cat, n: 1 }],
                );
            },
        ),
        "Mischievous Mystic" => s(
            &["Whenever you draw your second card each turn, create a 1/1 blue Faerie creature token with flying."],
            |d, t| on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.faerie, n: 1 }]),
        ),
        "Abrade" => s(
            &["Choose one —", "• Abrade deals 3 damage to target creature.", "• Destroy target artifact."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![damage(3, Recipient::Target(0))]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                )
            },
        ),
        "Bushwhack" => s(
            &[
                "Choose one —",
                "• Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "• Target creature you control fights target creature you don't control.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]),
                    ],
                )
            },
        ),
        "Goblin Surprise" => s(
            &[
                "Choose one —",
                "• Creatures you control get +2/+0 until end of turn.",
                "• Create two 1/1 red Goblin creature tokens.",
            ],
            |d, t| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 0 }]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 2 }]),
                    ],
                )
            },
        ),
        "Seeker's Folly" => s(
            &[
                "Choose one —",
                "• Target opponent discards two cards.",
                "• Creatures your opponents control get -1/-1 until end of turn.",
            ],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                modes(
                    d,
                    vec![
                        Ability::new(vec![opp], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }]),
                        Ability::new(vec![], vec![Effect::PumpAll { who: Who::EachOpponent, power: -1, toughness: -1 }]),
                    ],
                )
            },
        ),
        "Slagstorm" => s(
            &[
                "Choose one —",
                "• Slagstorm deals 3 damage to each creature.",
                "• Slagstorm deals 3 damage to each player.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![damage(3, Recipient::EachCreature { without_flying: false })]),
                        Ability::new(vec![], vec![damage(3, Recipient::EachPlayer)]),
                    ],
                )
            },
        ),
        "Run Away Together" => s(
            &["Choose two target creatures controlled by different players. Return those creatures to their owners' hands."],
            |d, _| spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bounce(0), Effect::Bounce(1)]),
        ),
        "Goldvein Pick" => s(
            &[
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature deals combat damage to a player, create a Treasure token.",
                "Equip {1}",
            ],
            |d, t| {
                attached(d, false, 1, 1, Keywords::NONE);
                on(
                    d,
                    When::EquippedDealsCombatDamageToPlayer,
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }],
                );
                equip(d, "{1}");
            },
        ),
        "Quick-Draw Katana" => s(
            &["During your turn, equipped creature gets +2/+0 and has first strike.", "Equip {2}"],
            |d, _| {
                attached(d, true, 2, 0, Keywords::FIRST_STRIKE);
                equip(d, "{2}");
            },
        ),
        "Swiftfoot Boots" => s(&["Equipped creature has hexproof and haste.", "Equip {1}"], |d, _| {
            attached(d, false, 0, 0, Keywords::HEXPROOF.with(Keywords::HASTE));
            equip(d, "{1}");
        }),
        "Adventuring Gear" => s(
            &["Landfall — Whenever a land you control enters, equipped creature gets +2/+2 until end of turn.", "Equip {1}"],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpAttached { power: 2, toughness: 2 }]);
                equip(d, "{1}");
            },
        ),
        "Celestial Armor" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains hexproof and indestructible until end of turn.",
                "Equipped creature gets +2/+0 and has flying.",
                "Equip {3}{W}",
            ],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![YOUR_CREATURE],
                    vec![
                        Effect::Attach { slot: 0 },
                        Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE) },
                    ],
                );
                attached(d, false, 2, 0, Keywords::FLYING);
                equip(d, "{3}{W}");
            },
        ),
        "Twinblade Blessing" => s(&["Enchant creature", "Enchanted creature has double strike."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
        }),
                "Sanguine Syphoner" => s(
            &["Whenever this creature attacks, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                on(
                    d,
                    When::Attacks,
                    vec![],
                    vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }],
                )
            },
        ),
        "Ajani's Pridemate" => s(&["Whenever you gain life, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }])
        }),
        "Marauding Blight-Priest" => s(&["Whenever you gain life, each opponent loses 1 life."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }])
        }),
        "Elfsworn Giant" => s(
            &["Landfall — Whenever a land you control enters, create a 1/1 green Elf Warrior creature token."],
            |d, t| on(d, When::LandYouControlEnters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }]),
        ),
        "Tatyova, Benthic Druid" => s(
            &["Landfall — Whenever a land you control enters, you gain 1 life and draw a card."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)]),
        ),
        "Eager Trufflesnout" => s(
            &["Whenever this creature deals combat damage to a player, create a Food token."],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]),
        ),
        "Elvish Regrower" => s(
            &["When this creature enters, return target permanent card from your graveyard to your hand."],
            |d, _| {
                let f = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![f], vec![Effect::Bounce(0)])
            },
        ),
        "Erudite Wizard" => s(
            &["Whenever you draw your second card each turn, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Fanatical Firebrand" => s(&["{T}, Sacrifice this creature: It deals 1 damage to any target."], |d, _| {
            let n = activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            d.activated[n].sacrifice_self = true;
        }),
        "Axgard Cavalry" => s(&["{T}: Target creature gains haste until end of turn."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
        }),
        "Sure Strike" => s(&["Target creature gets +3/+0 and gains first strike until end of turn."], |d, _| {
            spell(
                d,
                vec![CREATURE],
                vec![Effect::Pump { slot: 0, power: 3, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }],
            )
        }),
        "Overrun" => s(&["Creatures you control get +3/+3 and gain trample until end of turn."], |d, _| {
            spell(
                d,
                vec![],
                vec![
                    Effect::PumpAll { who: Who::You, power: 3, toughness: 3 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE },
                ],
            )
        }),
        "Heroic Reinforcements" => s(
            &["Create two 1/1 white Soldier creature tokens. Until end of turn, creatures you control get +1/+1 and gain haste."],
            |d, t| {
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::CreateToken { who: Who::You, def: t.soldier, n: 2 },
                        Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE },
                    ],
                )
            },
        ),
        "Battlesong Berserker" => s(
            &["Whenever you attack, target creature you control gets +1/+0 and gains menace until end of turn."],
            |d, _| {
                on(
                    d,
                    When::YouAttack,
                    vec![YOUR_CREATURE],
                    vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::MENACE }],
                )
            },
        ),
        "Youthful Valkyrie" => s(
            &["Whenever another Angel you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::AnotherYouControlEntersWithSubtype("Angel"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Vengeful Bloodwitch" => s(
            &["Whenever this creature or another creature you control dies, target opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(
                    d,
                    When::CreatureYouControlDies,
                    vec![opp],
                    vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }],
                )
            },
        ),
        "Nessian Hornbeetle" => s(
            &["At the beginning of combat on your turn, if you control another creature with power 4 or greater, put a +1/+1 counter on this creature."],
            |d, _| {
                let mut ability = Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]);
                ability.condition = Some(Condition::ControlAnotherPowerAtLeast(4));
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
            },
        ),
        "Brineborn Cutthroat" => s(
            &["Whenever you cast a spell during an opponent's turn, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouCastOnOpponentsTurn, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Firebrand Archer" => s(
            &["Whenever you cast a noncreature spell, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::YouCastNoncreature, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        "Empyrean Eagle" => s(&["Other creatures you control with flying get +1/+1."], |d, _| {
            d.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: None,
                scope: Scope::OtherYourFliers,
                your_turn_only: false,
                condition: None,
                power: 1,
                toughness: 1,
                keywords: Keywords::NONE, set_colors: None, becomes_land: false,
            });
        }),
        "Mocking Sprite" => s(&["Instant and sorcery spells you cast cost {1} less to cast."], |d, _| {
            d.spell_discount = 1;
        }),
        "Slumbering Cerberus" => s(
            &[
                "This creature doesn't untap during your untap step.",
                "Morbid — At the beginning of each end step, if a creature died this turn, untap this creature.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                let mut ability = Ability::new(vec![], vec![Effect::UntapSelf]);
                ability.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability });
            },
        ),
        "Needletooth Pack" => s(
            &["Morbid — At the beginning of your end step, if a creature died this turn, put two +1/+1 counters on target creature you control."],
            |d, _| {
                let mut ability = Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                ability.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
            },
        ),
        "Billowing Shriekmass" => s(
            &[
                "When this creature enters, mill three cards.",
                "Threshold — This creature gets +2/+1 as long as there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                threshold(d, 2, 1, Keywords::NONE);
            },
        ),
        "Dreadwing Scavenger" => s(
            &[
                "Whenever this creature enters or attacks, draw a card, then discard a card.",
                "Threshold — This creature gets +1/+1 and has deathtouch as long as there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
                on(d, When::Attacks, vec![], vec![draw(1), discard(1)]);
                threshold(d, 1, 1, Keywords::DEATHTOUCH);
            },
        ),
                "Diregraf Ghoul" => s(&["This creature enters tapped."], |d, _| d.enters_tapped = true),
        "Dauntless Veteran" => s(
            &["Whenever this creature attacks, creatures you control get +1/+1 until end of turn."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]),
        ),
        "Shivan Dragon" => s(&["{R}: This creature gets +1/+0 until end of turn."], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
        }),
        "Zombify" => s(&["Return target creature card from your graveyard to the battlefield."], |d, _| {
            spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)])
        }),
        "Day of Judgment" => s(&["Destroy all creatures."], |d, _| spell(d, vec![], vec![Effect::DestroyAllCreatures])),
        "Phyrexian Arena" => s(&["At the beginning of your upkeep, you draw a card and lose 1 life."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }])
        }),
        "Scrawling Crawler" => s(
            &[
                "At the beginning of your upkeep, each player draws a card.",
                "Whenever an opponent draws a card, that player loses 1 life.",
            ],
            |d, _| {
                on(
                    d,
                    When::Upkeep { your_turn_only: true },
                    vec![],
                    vec![draw(1), Effect::Draw { who: Who::EachOpponent, n: 1 }],
                );
                on(d, When::OpponentDraws, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        "Rune-Sealed Wall" => s(&["{T}: Surveil 1."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Searslicer Goblin" => s(
            &["Raid — At the beginning of your end step, if you attacked this turn, create a 1/1 red Goblin creature token."],
            |d, t| {
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::Attacked,
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 1 }],
                )
            },
        ),
        "Good-Fortune Unicorn" => s(
            &["Whenever another creature you control enters, put a +1/+1 counter on that creature."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Counters { slot: 0, n: 1 }])
            },
        ),
        "Clinquant Skymage" => s(&["Whenever you draw a card, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }])
        }),
        "Archmage of Runes" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "Whenever you cast an instant or sorcery spell, draw a card.",
            ],
            |d, _| {
                d.spell_discount = 1;
                on(d, When::YouCastInstantOrSorcery, vec![], vec![draw(1)]);
            },
        ),
        "Balmor, Battlemage Captain" => s(
            &["Whenever you cast an instant or sorcery spell, creatures you control get +1/+0 and gain trample until end of turn."],
            |d, _| {
                on(
                    d,
                    When::YouCastInstantOrSorcery,
                    vec![],
                    vec![
                        Effect::PumpAll { who: Who::You, power: 1, toughness: 0 },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE },
                    ],
                )
            },
        ),
        "Firespitter Whelp" => s(
            &["Whenever you cast a noncreature or Dragon spell, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::YouCastNoncreatureOrSubtype("Dragon"), vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        "Sower of Chaos" => s(&["{2}{R}: Target creature can't block this turn."], |d, _| {
            activated(d, "{2}{R}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
        }),
        "Heartfire Immolator" => s(
            &["Prowess", "{R}, Sacrifice this creature: It deals damage equal to its power to target creature or planeswalker."],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let f = Filter { players: false, ..Filter::ANY };
                let n = activated(d, "{R}", false, vec![f], vec![Effect::DamageEqualSourcePower(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Cackling Prowler" => s(
            &[
                "Ward {2}",
                "Morbid — At the beginning of your end step, if a creature died this turn, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::CreatureDiedThisTurn,
                    vec![],
                    vec![Effect::CountersSelf { n: 1 }],
                );
            },
        ),
        "Apothecary Stomper" => s(
            &[
                "When this creature enters, choose one —",
                "• Put two +1/+1 counters on target creature you control.",
                "• You gain 4 life.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
                    ],
                )
            },
        ),
        "Wardens of the Cycle" => s(
            &[
                "Morbid — At the beginning of your end step, if a creature died this turn, choose one —",
                "• You gain 2 life.",
                "• You draw a card and you lose 1 life.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::EndStep { your_turn_only: true },
                    Some(Condition::CreatureDiedThisTurn),
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
                        Ability::new(vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]),
                    ],
                )
            },
        ),
        "Ruby, Daring Tracker" => s(
            &[
                "Whenever Ruby attacks while you control a creature with power 4 or greater, Ruby gets +2/+2 until end of turn.",
                "{T}: Add {R} or {G}.",
            ],
            |d, _| {
                conditional(
                    d,
                    When::Attacks,
                    Condition::ControlPowerAtLeast(4),
                    vec![],
                    vec![Effect::PumpSelf { power: 2, toughness: 2 }],
                );
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            },
        ),
                "Anthem of Champions" => s(&["Creatures you control get +1/+1."], |d, _| {
            d.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: None,
                scope: Scope::YourCreatures,
                your_turn_only: false,
                condition: None,
                power: 1,
                toughness: 1,
                keywords: Keywords::NONE, set_colors: None, becomes_land: false,
            });
        }),
        "Crackling Cyclops" => s(
            &["Whenever you cast a noncreature spell, this creature gets +3/+0 until end of turn."],
            |d, _| on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 3, toughness: 0 }]),
        ),
        "Spitfire Lagac" => s(
            &["Landfall — Whenever a land you control enters, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        "Preposterous Proportions" => s(
            &["Creatures you control get +10/+10 and gain vigilance until end of turn."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::PumpAll { who: Who::You, power: 10, toughness: 10 },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                    ],
                )
            },
        ),
        "Goblin Bushwhacker" => s(
            &[
                "Kicker {R}",
                "When this creature enters, if it was kicked, creatures you control get +1/+0 and gain haste until end of turn.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{R}");
                on_if(
                    d,
                    Condition::Kicked,
                    vec![],
                    vec![
                        Effect::PumpAll { who: Who::You, power: 1, toughness: 0 },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE },
                    ],
                );
            },
        ),
        "Burnished Hart" => s(
            &["{3}, Sacrifice this creature: Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let to = SearchTo::Battlefield { tapped: true };
                let n = activated(d, "{3}", false, vec![], vec![Effect::Search { what: SearchFor::BasicLand, to, n: 2, kicked_n: None }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Rite of the Dragoncaller" => s(
            &["Whenever you cast an instant or sorcery spell, create a 5/5 red Dragon creature token with flying."],
            |d, t| on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dragon_5, n: 1 }]),
        ),
        "Crypt Feaster" => s(
            &["Threshold — Whenever this creature attacks, if there are seven or more cards in your graveyard, this creature gets +2/+0 until end of turn."],
            |d, _| conditional(d, When::Attacks, Condition::Threshold, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]),
        ),
        "Paradise Druid" => s(
            &["This creature has hexproof as long as it's untapped.", "{T}: Add one mana of any color."],
            |d, _| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::This,
                    your_turn_only: false,
                    condition: Some(StaticCondition::Untapped),
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HEXPROOF, set_colors: None, becomes_land: false,
                });
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Condemn" => s(
            &["Put target attacking creature on the bottom of its owner's library. Its controller gains life equal to its toughness."],
            |d, _| spell(d, vec![Filter { in_combat: true, ..CREATURE }], vec![Effect::BottomAndGainToughness(0)]),
        ),
        "Aetherize" => s(&["Return all attacking creatures to their owner's hand."], |d, _| {
            spell(d, vec![], vec![Effect::BounceAttackers])
        }),
        "Juggernaut" => s(
            &["This creature attacks each combat if able.", "This creature can't be blocked by Walls."],
            |d, _| {
                d.must_attack = true;
                d.not_blocked_by = Some("Wall");
            },
        ),
        "Raise the Past" => s(
            &["Return all creature cards with mana value 2 or less from your graveyard to the battlefield."],
            |d, _| spell(d, vec![], vec![Effect::ReanimateAll { all_graveyards: false, max_mana_value: Some(2) }]),
        ),
        "Rise of the Dark Realms" => s(
            &["Put all creature cards from all graveyards onto the battlefield under your control."],
            |d, _| spell(d, vec![], vec![Effect::ReanimateAll { all_graveyards: true, max_mana_value: None }]),
        ),
        "Authority of the Consuls" => s(
            &[
                "Creatures your opponents control enter tapped.",
                "Whenever a creature an opponent controls enters, you gain 1 life.",
            ],
            |d, _| {
                d.opponents_creatures_enter_tapped = true;
                on(d, When::CreatureOpponentControlsEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Mossborn Hydra" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "Landfall — Whenever a land you control enters, double the number of +1/+1 counters on this creature.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                on(d, When::LandYouControlEnters, vec![], vec![Effect::DoubleCountersSelf]);
            },
        ),
        "Herald of Eternal Dawn" => s(&["You can't lose the game and your opponents can't win the game."], |d, _| {
            d.cant_lose = true;
        }),
        "Bulk Up" => s(&["Double target creature's power until end of turn.", "Flashback {4}{R}{R}"], |d, _| {
            d.flashback = ManaCost::parse("{4}{R}{R}");
            spell(d, vec![CREATURE], vec![Effect::DoublePower(0)])
        }),
                "Vampire Gourmand" => s(
            &["Whenever this creature attacks, you may sacrifice another creature. If you do, draw a card and this creature can't be blocked this turn."],
            |d, _| {
                on(
                    d,
                    When::Attacks,
                    vec![],
                    vec![Effect::MaySacrificeAnother, draw(1), Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }],
                )
            },
        ),
        "High-Society Hunter" => s(
            &[
                "Whenever this creature attacks, you may sacrifice another creature. If you do, put a +1/+1 counter on this creature.",
                "Whenever another nontoken creature dies, draw a card.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::MaySacrificeAnother, Effect::CountersSelf { n: 1 }]);
                on(d, When::AnotherNontokenCreatureDies, vec![], vec![draw(1)]);
            },
        ),
        "Reassembling Skeleton" => s(&["{1}{B}: Return this card from your graveyard to the battlefield tapped."], |d, _| {
            let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
            d.activated[n].from_graveyard = true;
        }),
        "Gutless Plunderer" => s(
            &["Raid — When this creature enters, if you attacked this turn, look at the top three cards of your library. You may put one of those cards back on top of your library. Put the rest into your graveyard."],
            |d, _| {
                on_if(
                    d,
                    Condition::Attacked,
                    vec![],
                    vec![Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Top, rest_to: LookRest::Graveyard }],
                )
            },
        ),
        "Squad Rallier" => s(
            &["{2}{W}: Look at the top four cards of your library. You may reveal a creature card with power 2 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::CreaturePowerAtMost(2),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                activated(d, "{2}{W}", false, vec![], vec![look]);
            },
        ),
        "Inspiration from Beyond" => s(
            &[
                "Mill three cards, then return an instant or sorcery card from your graveyard to your hand.",
                "Flashback {5}{U}{U}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{5}{U}{U}");
                spell(
                    d,
                    vec![],
                    vec![Effect::Mill { who: Who::You, n: 3 }, Effect::ReturnFromGraveyard { pick: Pick::InstantOrSorcery }],
                )
            },
        ),
        "Alesha, Who Laughs at Fate" => s(
            &[
                "Whenever Alesha attacks, put a +1/+1 counter on it.",
                "Raid — At the beginning of your end step, if you attacked this turn, return target creature card with mana value less than or equal to Alesha's power from your graveyard to the battlefield.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let f = Filter { mana_value_at_most_source_power: true, ..graveyard_cards(true, Controller::You) };
                conditional(d, When::EndStep { your_turn_only: true }, Condition::Attacked, vec![f], vec![Effect::Reanimate(0)]);
            },
        ),
        "Fiendish Panda" => s(
            &[
                "Whenever you gain life, put a +1/+1 counter on this creature.",
                "When this creature dies, return another target non-Bear creature card with mana value less than or equal to this creature's power from your graveyard to the battlefield.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let f = Filter {
                    other: true,
                    not_subtype: Some("Bear"),
                    mana_value_at_most_source_power: true,
                    ..graveyard_cards(true, Controller::You)
                };
                on(d, When::Dies, vec![f], vec![Effect::Reanimate(0)]);
            },
        ),
        "Kiora, the Rising Tide" => s(
            &[
                "When Kiora enters, draw two cards, then discard two cards.",
                "Threshold — Whenever Kiora attacks, if there are seven or more cards in your graveyard, you may create Scion of the Deep, a legendary 8/8 blue Octopus creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![draw(2), discard(2)]);
                let mut ability = Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.scion, n: 1 }]).optional();
                ability.condition = Some(Condition::Threshold);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Cephalid Inkmage" => s(
            &[
                "When this creature enters, surveil 3.",
                "Threshold — This creature can't be blocked as long as there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 3 }]);
                threshold(d, 0, 0, Keywords::UNBLOCKABLE);
            },
        ),
        "Stromkirk Bloodthief" => s(
            &["At the beginning of your end step, if an opponent lost life this turn, put a +1/+1 counter on target Vampire you control."],
            |d, _| {
                let f = Filter { subtype: Some("Vampire"), ..YOUR_CREATURE };
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::OpponentLostLifeThisTurn,
                    vec![f],
                    vec![Effect::Counters { slot: 0, n: 1 }],
                )
            },
        ),
                "Mischievous Pup" => s(
            &["When this creature enters, return up to one other target permanent you control to its owner's hand."],
            |d, _| {
                let f = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![f], vec![Effect::Bounce(0)]) });
            },
        ),
        "Arahbo, the First Fang" => s(
            &[
                "Other Cats you control get +1/+1.",
                "Whenever Arahbo or another nontoken Cat you control enters, create a 1/1 white Cat creature token.",
            ],
            |d, t| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::OtherYourSubtype("Cat"),
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE, set_colors: None, becomes_land: false,
                });
                on(
                    d,
                    When::NontokenYouControlEntersWithSubtype("Cat"),
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.cat, n: 1 }],
                );
            },
        ),
        "Scavenging Ooze" => s(
            &["{G}: Exile target card from a graveyard. If it was a creature card, put a +1/+1 counter on this creature and you gain 1 life."],
            |d, _| {
                activated(
                    d,
                    "{G}",
                    false,
                    vec![graveyard_cards(false, Controller::Any)],
                    vec![Effect::Exile(0), Effect::CounterAndGainIfCreatureExiled { life: 1 }],
                );
            },
        ),
        "Garruk's Uprising" => s(
            &[
                "When this enchantment enters, if you control a creature with power 4 or greater, draw a card.",
                "Creatures you control have trample.",
                "Whenever a creature you control with power 4 or greater enters, draw a card.",
            ],
            |d, _| {
                on_if(d, Condition::ControlPowerAtLeast(4), vec![], vec![draw(1)]);
                static_on(d, Scope::YourCreatures, false, Keywords::TRAMPLE);
                on(d, When::YourCreatureEntersWithPowerAtLeast(4), vec![], vec![draw(1)]);
            },
        ),
        "Armasaur Guide" => s(
            &["Whenever you attack with three or more creatures, put a +1/+1 counter on target creature you control."],
            |d, _| on(d, When::YouAttackWithAtLeast(3), vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        "Grappling Kraken" => s(
            &["Landfall — Whenever a land you control enters, tap target creature an opponent controls and put a stun counter on it."],
            |d, _| on(d, When::LandYouControlEnters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]),
        ),
        "Sylvan Scavenging" => s(
            &[
                "At the beginning of your end step, choose one —",
                "• Put a +1/+1 counter on target creature you control.",
                "• Create a 3/3 green Raccoon creature token if you control a creature with power 4 or greater.",
            ],
            |d, t| {
                on_modal(
                    d,
                    When::EndStep { your_turn_only: true },
                    None,
                    vec![
                        Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(
                            vec![],
                            vec![
                                Effect::GateControlPowerAtLeast(4),
                                Effect::CreateToken { who: Who::You, def: t.raccoon, n: 1 },
                            ],
                        ),
                    ],
                )
            },
        ),
        "Frenzied Goblin" => s(
            &["Whenever this creature attacks, you may pay {R}. If you do, target creature can't block this turn."],
            |d, _| {
                let r = ManaCost::parse("{R}").expect("cost");
                on(
                    d,
                    When::Attacks,
                    vec![CREATURE],
                    vec![Effect::MayPay(r), Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }],
                )
            },
        ),
        "Sire of Seven Deaths" => s(&["Ward—Pay 7 life."], |d, _| d.ward_life = Some(7)),
        "Koma, World-Eater" => s(
            &[
                "This spell can't be countered.",
                "Trample, ward {4}",
                "Whenever Koma deals combat damage to a player, create four 3/3 blue Serpent creature tokens named Koma's Coil.",
            ],
            |d, t| {
                d.uncounterable = true;
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.ward = ManaCost::parse("{4}");
                on(
                    d,
                    When::DealsCombatDamageToPlayer,
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.komas_coil, n: 4 }],
                );
            },
        ),
        "Drakuseth, Maw of Flames" => s(
            &["Whenever Drakuseth attacks, Drakuseth deals 4 damage to any target and 3 damage to each of up to two other targets."],
            |d, _| {
                let mut ability = Ability::new(
                    vec![Filter::ANY, Filter::ANY, Filter::ANY],
                    vec![damage(4, Recipient::Target(0)), damage(3, Recipient::Target(1)), damage(3, Recipient::Target(2))],
                );
                ability.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Painful Quandary" => s(
            &["Whenever an opponent casts a spell, that player loses 5 life unless they discard a card."],
            |d, _| on(d, When::OpponentCasts, vec![], vec![Effect::LoseUnlessDiscard { n: 5 }]),
        ),
        "Exemplar of Light" => s(
            &[
                "Whenever you gain life, put a +1/+1 counter on this creature.",
                "Whenever you put one or more +1/+1 counters on this creature, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::CountersPutOnThis, vec![], vec![draw(1)]);
            },
        ),
        "Claws Out" => s(&["Affinity for Cats", "Creatures you control get +2/+2 until end of turn."], |d, _| {
            d.reduction = Some(Reduction::PerYouControl("Cat"));
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 2 }])
        }),
        "Spinner of Souls" => s(
            &["Whenever another nontoken creature you control dies, you may reveal cards from the top of your library until you reveal a creature card. Put that card into your hand and the rest on the bottom of your library in a random order."],
            |d, _| may(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![Effect::RevealUntilCreature]),
        ),
        "Zimone, Paradox Sculptor" => s(
            &[
                "At the beginning of combat on your turn, put a +1/+1 counter on each of up to two target creatures you control.",
                "{G}{U}, {T}: Double the number of each kind of counter on up to two target creatures and/or artifacts you control.",
            ],
            |d, _| {
                d.triggers.push(Trigger {
                    when: When::BeginCombatYourTurn,
                    ability: up_to(
                        vec![YOUR_CREATURE, YOUR_CREATURE],
                        vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }],
                    ),
                });
                let f = Filter { artifacts: true, ..YOUR_CREATURE };
                d.activated.push(Activated {
                    mana: ManaCost::parse("{G}{U}").expect("cost"),
                    tap: true,
                    ability: up_to(vec![f, f], vec![Effect::DoubleCounters(0), Effect::DoubleCounters(1)]),
                    ..Activated::default()
                });
            },
        ),
                "Bloodthirsty Conqueror" => s(&["Whenever an opponent loses life, you gain that much life."], |d, _| {
            on(d, When::OpponentLosesLife, vec![], vec![Effect::GainLifeAmount])
        }),
        "Niv-Mizzet, Visionary" => s(
            &[
                "You have no maximum hand size.",
                "Whenever a source you control deals noncombat damage to an opponent, you draw that many cards.",
            ],
            |d, _| {
                d.no_max_hand_size = true;
                on(d, When::YourSourceDealsNoncombatDamageToOpponent, vec![], vec![Effect::DrawAmount]);
            },
        ),
        "Drake Hatcher" => s(
            &[
                "Vigilance, prowess",
                "Whenever this creature deals combat damage to a player, put that many incubation counters on it.",
                "Remove three incubation counters from this creature: Create a 2/2 blue Drake creature token with flying.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::VIGILANCE);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::IncubationAmount]);
                let n = activated(d, "", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.drake, n: 1 }]);
                d.activated[n].remove_incubation = 3;
            },
        ),
        "Infernal Vessel" => s(
            &["When this creature dies, if it wasn't a Demon, return it to the battlefield under its owner's control with two +1/+1 counters on it. It's a Demon in addition to its other types."],
            |d, _| {
                conditional(
                    d,
                    When::Dies,
                    Condition::SourceWasNot("Demon"),
                    vec![],
                    vec![Effect::ReturnWith { slot: None, counters: 2, subtype: Some("Demon"), keywords: Keywords::NONE }],
                )
            },
        ),
        "Valkyrie's Call" => s(
            &["Whenever a nontoken, non-Angel creature you control dies, return that card to the battlefield under its owner's control with a +1/+1 counter on it. It has flying and is an Angel in addition to its other types."],
            |d, _| {
                let that = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                on(
                    d,
                    When::YourNontokenCreatureDiesWithout("Angel"),
                    vec![that],
                    vec![Effect::ReturnWith { slot: Some(0), counters: 1, subtype: Some("Angel"), keywords: Keywords::FLYING }],
                )
            },
        ),
        "Skyknight Squire" => s(
            &[
                "Whenever another creature you control enters, put a +1/+1 counter on this creature.",
                "As long as this creature has three or more +1/+1 counters on it, it has flying and is a Knight in addition to its other types.",
            ],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.statics.push(Static {
                    subtype: Some("Knight"),
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::This,
                    your_turn_only: false,
                    condition: Some(StaticCondition::CountersAtLeast(3)),
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::FLYING, set_colors: None, becomes_land: false,
                });
            },
        ),
        "Mild-Mannered Librarian" => s(
            &["{3}{G}: This creature becomes a Werewolf. Put two +1/+1 counters on it and you draw a card. Activate only once."],
            |d, _| {
                let n = activated(
                    d,
                    "{3}{G}",
                    false,
                    vec![],
                    vec![Effect::BecomeSubtype("Werewolf"), Effect::CountersSelf { n: 2 }, draw(1)],
                );
                d.activated[n].once = true;
            },
        ),
        "Divine Resilience" => s(
            &[
                "Kicker {2}{W}",
                "Target creature you control gains indestructible until end of turn. If this spell was kicked, instead any number of target creatures you control gain indestructible until end of turn.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}{W}");
                let grant = |slot| Effect::Grant { slot, keywords: Keywords::INDESTRUCTIBLE };
                spell(d, vec![YOUR_CREATURE], vec![grant(0)]);
                // "Any number": up to eight targets (see docs/engine/QUESTIONS.md).
                d.kicked_spell = Some(up_to(vec![YOUR_CREATURE; 8], (0..8).map(grant).collect()));
            },
        ),
        "Loot, Exuberant Explorer" => s(
            &[
                "You may play an additional land on each of your turns.",
                "{4}{G}{G}, {T}: Look at the top six cards of your library. You may reveal a creature card with mana value less than or equal to the number of lands you control from among them and put it onto the battlefield. Put the rest on the bottom in a random order.",
            ],
            |d, _| {
                d.extra_land_drops = 1;
                let look = Effect::LookAtTop {
                    n: 6,
                    pick: Pick::CreatureMvAtMostLands,
                    chosen_to: LookTo::Battlefield,
                    rest_to: LookRest::BottomRandom,
                };
                activated(d, "{4}{G}{G}", true, vec![], vec![look]);
            },
        ),
        "Perforating Artist" => s(
            &["Raid — At the beginning of your end step, if you attacked this turn, each opponent loses 3 life unless that player sacrifices a nonland permanent of their choice or discards a card."],
            |d, _| {
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::Attacked,
                    vec![],
                    vec![Effect::LoseUnlessSacrificeOrDiscard { n: 3 }],
                )
            },
        ),
        "Consuming Aberration" => s(
            &[
                "Consuming Aberration's power and toughness are each equal to the number of cards in your opponents' graveyards.",
                "Whenever you cast a spell, each opponent reveals cards from the top of their library until they reveal a land card, then puts those cards into their graveyard.",
            ],
            |d, _| {
                d.pt_opponents_graveyards = true;
                on(d, When::YouCast, vec![], vec![Effect::OpponentsMillUntilLand]);
            },
        ),
        "Elenda, Saint of Dusk" => s(
            &[
                "Lifelink, hexproof from instants",
                "As long as your life total is greater than your starting life total, Elenda gets +1/+1 and has menace. Elenda gets an additional +5/+5 as long as your life total is at least 10 greater than your starting life total.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::LIFELINK);
                d.hexproof_from_instants = true;
                let life = |at_least, power, keywords| Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::This,
                    your_turn_only: false,
                    condition: Some(StaticCondition::LifeAtLeast(at_least)),
                    power,
                    toughness: power,
                    keywords, set_colors: None, becomes_land: false,
                };
                d.statics.push(life(21, 1, Keywords::MENACE));
                d.statics.push(life(30, 5, Keywords::NONE));
            },
        ),
                "Blasphemous Edict" => s(
            &[
                "You may pay {B} rather than pay this spell's mana cost if there are thirteen or more creatures on the battlefield.",
                "Each player sacrifices thirteen creatures of their choice.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{B}").expect("cost"), 13));
                spell(
                    d,
                    vec![],
                    vec![
                        // APNAP (CR 101.4): the active player chooses first.
                        Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 13 },
                        Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 13 },
                    ],
                )
            },
        ),
        "Leyline Axe" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "Equipped creature gets +1/+1 and has double strike and trample.",
                "Equip {3}",
            ],
            |d, _| {
                d.leyline = true;
                attached(d, false, 1, 1, Keywords::DOUBLE_STRIKE.with(Keywords::TRAMPLE));
                equip(d, "{3}");
            },
        ),
        "High Fae Trickster" => s(&["You may cast spells as though they had flash."], |d, _| d.grants_flash = true),
        "Flamewake Phoenix" => s(
            &[
                "This creature attacks each combat if able.",
                "Ferocious — At the beginning of combat on your turn, if you control a creature with power 4 or greater, you may pay {R}. If you do, return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.must_attack = true;
                conditional(
                    d,
                    When::BeginCombatYourTurnFromGraveyard,
                    Condition::ControlPowerAtLeast(4),
                    vec![],
                    vec![
                        Effect::MayPay(ManaCost::parse("{R}").expect("cost")),
                        Effect::ReturnWith { slot: None, counters: 0, subtype: None, keywords: Keywords::NONE },
                    ],
                );
            },
        ),
        "Sphinx of Forgotten Lore" => s(
            &["Whenever this creature attacks, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to that card's mana cost."],
            |d, _| {
                let f = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Attacks, vec![f], vec![Effect::GrantFlashback(0)]);
            },
        ),
        "Ravenous Amulet" => s(
            &[
                "{1}, {T}, Sacrifice a creature: Draw a card and put a soul counter on this artifact. Activate only as a sorcery.",
                "{4}, {T}, Sacrifice this artifact: Each opponent loses life equal to the number of soul counters on this artifact.",
            ],
            |d, _| {
                let n = activated(d, "{1}", true, vec![], vec![draw(1), Effect::SoulCounterSelf]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].sorcery = true;
                let m = activated(d, "{4}", true, vec![], vec![Effect::OpponentsLoseSoul]);
                d.activated[m].sacrifice_self = true;
            },
        ),
        "Lathril, Blade of the Elves" => s(
            &[
                "Whenever Lathril deals combat damage to a player, create that many 1/1 green Elf Warrior creature tokens.",
                "{T}, Tap ten untapped Elves you control: Each opponent loses 10 life and you gain 10 life.",
            ],
            |d, t| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.elf_warrior }]);
                let n = activated(
                    d,
                    "",
                    true,
                    vec![],
                    vec![Effect::LoseLife { who: Who::EachOpponent, n: 10 }, Effect::GainLife { who: Who::You, n: 10 }],
                );
                d.activated[n].tap_untapped = Some(("Elf", 10));
            },
        ),
                "Kykar, Zephyr Awakener" => s(
            &[
                "Whenever you cast a noncreature spell, choose one —",
                "• Exile another target creature you control. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
                "• Create a 1/1 white Spirit creature token with flying.",
            ],
            |d, t| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                on_modal(
                    d,
                    When::YouCastNoncreature,
                    None,
                    vec![
                        Ability::new(vec![another], vec![Effect::Flicker(0)]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]),
                    ],
                )
            },
        ),
        "Nine-Lives Familiar" => s(
            &[
                "This creature enters with eight revival counters on it if you cast it.",
                "When this creature dies, if it had a revival counter on it, return it to the battlefield with one fewer revival counter on it at the beginning of the next end step.",
            ],
            |d, _| {
                d.revival_on_cast = true;
                conditional(d, When::Dies, Condition::HadRevival, vec![], vec![Effect::ReturnNextEndStepWithFewerRevival]);
            },
        ),
        "Time Stop" => s(&["End the turn."], |d, _| spell(d, vec![], vec![Effect::EndTheTurn])),
        "Witness Protection" => s(
            &[
                "Enchant creature",
                "Enchanted creature loses all abilities and is a green and white Citizen creature with base power and toughness 1/1 named Legitimate Businessperson.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: true,
                    base_pt: Some((1, 1)),
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::Attached,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE, set_colors: Some([true, false, false, false, true]), becomes_land: false,
                });
            },
        ),
        "Heraldic Banner" => s(
            &[
                "As this artifact enters, choose a color.",
                "Creatures you control of the chosen color get +1/+0.",
                "{T}: Add one mana of the chosen color.",
            ],
            |d, _| {
                d.choose_color = true;
                d.mana_of_chosen_color = true;
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::YourCreaturesOfChosenColor,
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 0,
                    keywords: Keywords::NONE, set_colors: None, becomes_land: false,
                });
            },
        ),
        "Strongbox Raider" => s(
            &["Raid — When this creature enters, if you attacked this turn, exile the top two cards of your library. Choose one of them. Until the end of your next turn, you may play that card."],
            |d, _| on_if(d, Condition::Attacked, vec![], vec![Effect::ExileTopChooseOneToPlay { n: 2, this_turn: false }]),
        ),
        "Curator of Destinies" => s(
            &[
                "This spell can't be countered.",
                "When this creature enters, look at the top five cards of your library and separate them into a face-down pile and a face-up pile. An opponent chooses one of those piles. Put that pile into your hand and the other into your graveyard.",
            ],
            |d, _| {
                d.uncounterable = true;
                on(d, When::Enters, vec![], vec![Effect::Piles { n: 5 }]);
            },
        ),
                "Akroma's Memorial" => s(
            &["Creatures you control have flying, first strike, vigilance, trample, haste, and protection from black and from red."],
            |d, _| {
                let k = Keywords::FLYING
                    .with(Keywords::FIRST_STRIKE)
                    .with(Keywords::VIGILANCE)
                    .with(Keywords::TRAMPLE)
                    .with(Keywords::HASTE);
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false, false, true, true, false],
                    scale: None,
                    scope: Scope::YourCreatures,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: k, set_colors: None, becomes_land: false,
                });
            },
        ),
        "Sphinx's Tutelage" => s(
            &[
                "Whenever you draw a card, target opponent mills two cards. If two nonland cards that share a color were milled this way, repeat this process.",
                "{5}{U}: Draw a card, then discard a card.",
            ],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::YouDraw, vec![opp], vec![Effect::TutelageMill(0)]);
                activated(d, "{5}{U}", false, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Fishing Pole" => s(
            &[
                "Equipped creature has \"{1}, {T}, Tap Fishing Pole: Put a bait counter on Fishing Pole.\"",
                "Whenever equipped creature becomes untapped, remove a bait counter from this Equipment. If you do, create a 1/1 blue Fish creature token.",
                "Equip {2}",
            ],
            |d, t| {
                let n = activated(d, "{1}", true, vec![], vec![Effect::BaitCounterSelf]);
                d.activated[n].tap_attached = true;
                on(d, When::EquippedBecomesUntapped, vec![], vec![Effect::RemoveBaitForToken { def: t.fish }]);
                equip(d, "{2}");
            },
        ),
        "Tinybones, Bauble Burglar" => s(
            &[
                "Whenever an opponent discards a card, exile it from their graveyard with a stash counter on it.",
                "During your turn, you may play cards you don't own with stash counters on them from exile, and mana of any type can be spent to cast those spells.",
                "{3}{B}, {T}: Each opponent discards a card. Activate only as a sorcery.",
            ],
            |d, _| {
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::OpponentDiscards, vec![that], vec![Effect::ExileWithStash(0)]);
                d.stash_player = true;
                let n = activated(d, "{3}{B}", true, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                d.activated[n].sorcery = true;
            },
        ),
                "Fleeting Flight" => s(
            &["Put a +1/+1 counter on target creature. It gains flying until end of turn. Prevent all combat damage that would be dealt to it this turn."],
            |d, _| {
                spell(
                    d,
                    vec![CREATURE],
                    vec![
                        Effect::Counters { slot: 0, n: 1 },
                        Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                        Effect::PreventCombatDamageTo(0),
                    ],
                )
            },
        ),
        "Tragic Banshee" => s(
            &["Morbid — When this creature enters, target creature an opponent controls gets -1/-1 until end of turn. If a creature died this turn, that creature gets -13/-13 until end of turn instead."],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![OPP_CREATURE],
                    vec![Effect::PumpMorbid { slot: 0, power: -1, toughness: -1, morbid_power: -13, morbid_toughness: -13 }],
                )
            },
        ),
        "Tolarian Terror" => s(
            &["This spell costs {1} less to cast for each instant and sorcery card in your graveyard.", "Ward {2}"],
            |d, _| {
                d.reduction = Some(Reduction::PerInstantSorceryInGraveyard);
                d.ward = ManaCost::parse("{2}");
            },
        ),
        "Dwynen, Gilt-Leaf Daen" => s(
            &[
                "Other Elf creatures you control get +1/+1.",
                "Whenever Dwynen attacks, you gain 1 life for each attacking Elf you control.",
            ],
            |d, _| {
                lord(d, "Elf");
                on(d, When::Attacks, vec![], vec![Effect::GainLifePerAttacking("Elf")]);
            },
        ),
        "Krenko, Mob Boss" => s(
            &["{T}: Create X 1/1 red Goblin creature tokens, where X is the number of Goblins you control."],
            |d, t| {
                activated(d, "", true, vec![], vec![Effect::CreateTokensPerYouControl { def: t.goblin, sub: "Goblin" }]);
            },
        ),
        "Revenge of the Rats" => s(
            &["Create a tapped 1/1 black Rat creature token for each creature card in your graveyard.", "Flashback {2}{B}{B}"],
            |d, t| {
                d.flashback = ManaCost::parse("{2}{B}{B}");
                spell(d, vec![], vec![Effect::CreateTokensPerGraveyardCreature { def: t.rat, tapped: true }])
            },
        ),
        "Elvish Archdruid" => s(
            &["Other Elf creatures you control get +1/+1.", "{T}: Add {G} for each Elf you control."],
            |d, _| {
                lord(d, "Elf");
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.mana_per_subtype = Some("Elf");
            },
        ),
        "Lunar Insight" => s(
            &["Draw a card for each different mana value among nonland permanents you control."],
            |d, _| spell(d, vec![], vec![Effect::DrawPerDistinctManaValue]),
        ),
        "Inspiring Call" => s(
            &["Draw a card for each creature you control with a +1/+1 counter on it. Those creatures gain indestructible until end of turn."],
            |d, _| spell(d, vec![], vec![Effect::InspiringCall]),
        ),
        "Midnight Snack" => s(
            &[
                "Raid — At the beginning of your end step, if you attacked this turn, create a Food token.",
                "{2}{B}, Sacrifice this enchantment: Target opponent loses X life, where X is the amount of life you gained this turn.",
            ],
            |d, t| {
                conditional(
                    d,
                    When::EndStep { your_turn_only: true },
                    Condition::Attacked,
                    vec![],
                    vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }],
                );
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let n = activated(d, "{2}{B}", false, vec![opp], vec![Effect::LoseLifeEqualGainedThisTurn(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Crystal Barricade" => s(
            &["You have hexproof.", "Prevent all noncombat damage that would be dealt to other creatures you control."],
            |d, _| {
                d.player_hexproof = true;
                d.prevent_noncombat_to_others = true;
            },
        ),
        "Blanchwood Armor" => s(&["Enchant creature", "Enchanted creature gets +1/+1 for each Forest you control."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            d.statics.push(Static {
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: Some(Scale::PerYouControlSubtype("Forest")),
                scope: Scope::Attached,
                your_turn_only: false,
                condition: None,
                power: 1,
                toughness: 1,
                keywords: Keywords::NONE, set_colors: None, becomes_land: false,
            });
        }),
        "Brass's Bounty" => s(&["For each land you control, create a Treasure token."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensPerLand { def: t.treasure }])
        }),
        "Temporal Manipulation" => s(&["Take an extra turn after this one."], |d, _| {
            spell(d, vec![], vec![Effect::ExtraTurn])
        }),
        "Ghalta, Primal Hunger" => s(
            &["This spell costs {X} less to cast, where X is the total power of creatures you control."],
            |d, _| d.reduction = Some(Reduction::TotalPowerOfYourCreatures),
        ),
        "Ashroot Animist" => s(
            &["Whenever this creature attacks, another target creature you control gains trample and gets +X/+X until end of turn, where X is this creature's power."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                on(
                    d,
                    When::Attacks,
                    vec![another],
                    vec![Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }, Effect::PumpBySourcePower(0)],
                )
            },
        ),
        "Embercleave" => s(
            &[
                "This spell costs {1} less to cast for each attacking creature you control.",
                "When Embercleave enters, attach it to target creature you control.",
                "Equipped creature gets +1/+1 and has double strike and trample.",
                "Equip {3}",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerAttackingCreature);
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 1, 1, Keywords::DOUBLE_STRIKE.with(Keywords::TRAMPLE));
                equip(d, "{3}");
            },
        ),
                "Wildwood Scourge" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "Whenever one or more +1/+1 counters are put on another non-Hydra creature you control, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                on(d, When::CountersOnAnotherNonHydraYouControl, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Goblin Negotiation" => s(
            &["Goblin Negotiation deals X damage to target creature. Create a number of 1/1 red Goblin creature tokens equal to the amount of excess damage dealt to that creature this way."],
            |d, t| spell(d, vec![CREATURE], vec![Effect::DamageXExcessTokens { slot: 0, def: t.goblin }]),
        ),
        "Exsanguinate" => s(
            &["Each opponent loses X life. You gain life equal to the life lost this way."],
            |d, _| spell(d, vec![], vec![Effect::DrainX]),
        ),
        "Genesis Wave" => s(
            &["Reveal the top X cards of your library. You may put any number of permanent cards with mana value X or less from among them onto the battlefield. Then put all cards revealed this way that weren't put onto the battlefield into your graveyard."],
            |d, _| spell(d, vec![], vec![Effect::GenesisWave]),
        ),
        "Fiend Artisan" => s(
            &[
                "This creature gets +1/+1 for each creature card in your graveyard.",
                "{X}{B/G}, {T}, Sacrifice another creature: Search your library for a creature card with mana value X or less, put it onto the battlefield, then shuffle. Activate only as a sorcery.",
            ],
            |d, _| {
                d.pt_per_graveyard_creature = true;
                let to = SearchTo::Battlefield { tapped: false };
                let n = activated(
                    d,
                    "{X}{B/G}",
                    true,
                    vec![],
                    vec![Effect::Search { what: SearchFor::CreatureMvAtMostX, to, n: 1, kicked_n: None }],
                );
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
                "Self-Reflection" => s(
            &["Create a token that's a copy of target creature you control.", "Flashback {3}{U}"],
            |d, _| {
                d.flashback = ManaCost::parse("{3}{U}");
                spell(
                    d,
                    vec![YOUR_CREATURE],
                    vec![Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None }],
                )
            },
        ),
        "Electroduplicate" => s(
            &[
                "Create a token that's a copy of target creature you control, except it has haste and \"At the beginning of the end step, sacrifice this token.\"",
                "Flashback {2}{R}{R}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{2}{R}{R}");
                spell(
                    d,
                    vec![YOUR_CREATURE],
                    vec![Effect::CopyToken { slot: Some(0), haste_and_sacrifice: true, extra_subtype: None }],
                )
            },
        ),
        "Homunculus Horde" => s(
            &["Whenever you draw your second card each turn, create a token that's a copy of this creature."],
            |d, _| {
                on(
                    d,
                    When::YouDrawSecond,
                    vec![],
                    vec![Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None }],
                )
            },
        ),
        "Extravagant Replication" => s(
            &["At the beginning of your upkeep, create a token that's a copy of another target nonland permanent you control."],
            |d, _| {
                let f = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                on(
                    d,
                    When::Upkeep { your_turn_only: true },
                    vec![f],
                    vec![Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None }],
                )
            },
        ),
        "Abyssal Harvester" => s(
            &["{T}: Exile target creature card from a graveyard that was put there this turn. Create a token that's a copy of it, except it's a Nightmare in addition to its other types. Then exile all other Nightmare tokens you control."],
            |d, _| {
                let f = Filter { put_there_this_turn: true, ..graveyard_cards(true, Controller::Any) };
                activated(
                    d,
                    "",
                    true,
                    vec![f],
                    vec![
                        Effect::Exile(0),
                        Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: Some("Nightmare") },
                        Effect::ExileOtherTokensWithSubtype("Nightmare"),
                    ],
                );
            },
        ),
                "Liliana, Dreadhorde General" => s(
            &[
                "Whenever a creature you control dies, draw a card.",
                "+1: Create a 2/2 black Zombie creature token.",
                "−4: Each player sacrifices two creatures of their choice.",
                "−9: Each opponent chooses a permanent they control of each permanent type and sacrifices the rest.",
            ],
            |d, t| {
                on(d, When::CreatureYouControlDies, vec![], vec![draw(1)]);
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 }]));
                loyalty(
                    d,
                    -4,
                    Ability::new(
                        vec![],
                        vec![
                            // APNAP (CR 101.4): the active player chooses first.
                            Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 2 },
                            Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 2 },
                        ],
                    ),
                );
                loyalty(d, -9, Ability::new(vec![], vec![Effect::KeepOneOfEachType]));
            },
        ),
        "Kaito, Cunning Infiltrator" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, put a loyalty counter on Kaito.",
                "+1: Up to one target creature you control can't be blocked this turn. Draw a card, then discard a card.",
                "−2: Create a 2/1 blue Ninja creature token.",
                "−9: You get an emblem with \"Whenever a player casts a spell, you create a 2/1 blue Ninja creature token.\"",
            ],
            |d, t| {
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![Effect::LoyaltySelf(1)]);
                // Trigger 1 belongs to the emblem.
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def: t.ninja, n: 1 }]);
                loyalty(
                    d,
                    1,
                    up_to(vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }, draw(1), discard(1)]),
                );
                loyalty(d, -2, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.ninja, n: 1 }]));
                loyalty(d, -9, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::OnAnySpellCast { trigger: 1 })]));
            },
        ),
        "Ajani, Caller of the Pride" => s(
            &[
                "+1: Put a +1/+1 counter on up to one target creature.",
                "−3: Target creature gains flying and double strike until end of turn.",
                "−8: Create X 2/2 white Cat creature tokens, where X is your life total.",
            ],
            |d, t| {
                loyalty(d, 1, up_to(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]));
                loyalty(
                    d,
                    -3,
                    Ability::new(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING.with(Keywords::DOUBLE_STRIKE) }]),
                );
                loyalty(d, -8, Ability::new(vec![], vec![Effect::CreateTokensPerLife { def: t.grown_or("cat_2_2_white", t.cat_2) }]));
            },
        ),
        "Chandra, Flameshaper" => s(
            &[
                "+2: Add {R}{R}{R}. Exile the top three cards of your library. Choose one. You may play that card this turn.",
                "+1: Create a token that's a copy of target creature you control, except it has haste and \"At the beginning of the end step, sacrifice this token.\"",
                "−4: Chandra deals 8 damage divided as you choose among any number of target creatures and/or planeswalkers.",
            ],
            |d, _| {
                let mana = Effect::AddMana { color: Color::Red, n: 3 };
                let exile = Effect::ExileTopChooseOneToPlay { n: 3, this_turn: true };
                loyalty(d, 2, Ability::new(vec![], vec![mana, exile]));
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: true, extra_subtype: None };
                loyalty(d, 1, Ability::new(vec![YOUR_CREATURE], vec![copy]));
                // "Any number": up to eight targets, each getting at least 1 of the 8 (see
                // docs/engine/QUESTIONS.md).
                let creature_or_walker = Filter { players: false, ..Filter::ANY };
                let mut divided = up_to(vec![creature_or_walker; 8], vec![Effect::DividedDamage]);
                divided.divide = 8;
                loyalty(d, -4, divided);
            },
        ),
        "Doubling Season" => s(
            &[
                "If an effect would create one or more tokens under your control, it creates twice that many of those tokens instead.",
                "If an effect would put one or more counters on a permanent you control, it puts twice that many of those counters on that permanent instead.",
            ],
            |d, _| d.doubles_tokens_and_counters = true,
        ),
        "Twinflame Tyrant" => s(
            &["If a source you control would deal damage to an opponent or a permanent an opponent controls, it deals double that damage instead."],
            |d, _| d.doubles_damage_to_opponents = true,
        ),
        "Omniscience" => s(
            &["You may cast spells from your hand without paying their mana costs."],
            |d, _| d.free_from_hand = true,
        ),
                "Progenitus" => s(
            &[
                "Protection from everything",
                "If Progenitus would be put into a graveyard from anywhere, reveal Progenitus and shuffle it into its owner's library instead.",
            ],
            |d, _| {
                d.protection_from_everything = true;
                d.shuffle_instead_of_graveyard = true;
            },
        ),
        "Zul Ashur, Lich Lord" => s(
            &[
                "Ward—Pay 2 life.",
                "{T}: You may cast target Zombie creature card from your graveyard this turn.",
            ],
            |d, _| {
                d.ward_life = Some(2);
                let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(true, Controller::You) };
                d.activated.push(Activated {
                    tap: true,
                    ability: Ability::new(vec![zombie], vec![Effect::PlayableThisTurn(0)]),
                    ..Activated::default()
                });
            },
        ),
        "Involuntary Employment" => s(
            &["Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn. Create a Treasure token."],
            |d, t| {
                spell(
                    d,
                    vec![CREATURE],
                    vec![
                        Effect::GainControlUntilEot(0),
                        Effect::UntapTarget(0),
                        Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                        Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 },
                    ],
                )
            },
        ),
        "Fiery Annihilation" => s(
            &["Fiery Annihilation deals 5 damage to target creature. Exile up to one target Equipment attached to that creature. If that creature would die this turn, exile it instead."],
            |d, _| {
                let equipment = Filter {
                    creatures: false,
                    artifacts: true,
                    subtype: Some("Equipment"),
                    attached_to_first_target: true,
                    ..Filter::ANY
                };
                let mut a = Ability::new(
                    vec![CREATURE, Filter { players: false, planeswalkers: false, ..equipment }],
                    vec![
                        Effect::Damage { amount: 5, kicked: None, to: Recipient::Target(0) },
                        Effect::Exile(1),
                        Effect::ExileIfDiesThisTurn(0),
                    ],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Bloom Tender" => s(
            &["Vivid — {T}: For each color among permanents you control, add one mana of that color."],
            |d, _| d.vivid_mana = true,
        ),
        "Giada, Font of Hope" => s(
            &[
                "Each other Angel you control enters with an additional +1/+1 counter on it for each Angel you already control.",
                "{T}: Add {W}. Spend this mana only to cast an Angel spell.",
            ],
            |d, _| {
                d.other_subtype_enter_bonus = Some("Angel");
                d.mana = Some(ManaSource::of(&[Color::White]));
                d.mana_only_for_subtype = Some("Angel");
            },
        ),
        "Banner of Kinship" => s(
            &[
                "As this artifact enters, choose a creature type. This artifact enters with a fellowship counter on it for each creature you control of the chosen type.",
                "Creatures you control of the chosen type get +1/+1 for each fellowship counter on this artifact.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: Some(Scale::PerFellowshipCounter),
                    scope: Scope::YourCreaturesOfChosenType,
                    your_turn_only: false,
                    condition: None,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::NONE, set_colors: None, becomes_land: false,
                });
            },
        ),
        "Quilled Greatwurm" => s(
            &[
                "Whenever a creature you control deals combat damage during your turn, put that many +1/+1 counters on it.",
                "You may cast this card from your graveyard by removing six counters from among creatures you control in addition to paying its other costs.",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::YourCreatureDealsCombatDamageOnYourTurn, vec![it], vec![Effect::CountersAmount(0)]);
                d.graveyard_cast_remove_counters = 6;
            },
        ),
                "Thousand-Year Storm" => s(
            &["Whenever you cast an instant or sorcery spell, copy it for each other instant and sorcery spell you've cast before it this turn. You may choose new targets for the copies."],
            // The copies keep the original's targets (see docs/engine/QUESTIONS.md).
            |d, _| on(d, When::YouCastInstantOrSorceryCounted, vec![], vec![Effect::CopySpellPerAmount]),
        ),
                "Etali, Primal Storm" => s(
            &["Whenever Etali attacks, exile the top card of each player's library, then you may cast any number of spells from among those cards without paying their mana costs."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::ExileTopOfEachCastFree]),
        ),
        "Imprisoned in the Moon" => s(
            &[
                "Enchant creature, land, or planeswalker",
                "Enchanted permanent is a colorless land with \"{T}: Add {C}\" and loses all other card types and abilities.",
            ],
            |d, _| {
                d.aura = true;
                let f = Filter { players: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![f], vec![]));
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: true,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::Attached,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    set_colors: Some([false; 5]),
                    becomes_land: true,
                });
            },
        ),
        "Soulstone Sanctuary" => s(
            &[
                "{T}: Add {C}.",
                "{4}: This land becomes a 3/3 creature with vigilance and all creature types. It's still a land.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.activated.push(Activated {
                    mana: ManaCost::parse("{4}").expect("cost"),
                    ability: Ability::new(vec![], vec![Effect::BecomeCreatureSelf { power: 3, toughness: 3 }]),
                    ..Activated::default()
                });
            },
        ),
        "Kellan, Planar Trailblazer" => s(
            &[
                "{1}{R}: If Kellan is a Scout, it becomes a Human Faerie Detective and gains \"Whenever Kellan deals combat damage to a player, exile the top card of your library. You may play that card this turn.\"",
                "{2}{R}: If Kellan is a Detective, it becomes a 3/2 Human Faerie Rogue and gains double strike.",
            ],
            |d, _| {
                d.stages = vec![
                    Stage { subtypes: &["Human", "Faerie", "Detective"], base_pt: None, keywords: Keywords::NONE },
                    Stage { subtypes: &["Human", "Faerie", "Rogue"], base_pt: Some((3, 2)), keywords: Keywords::DOUBLE_STRIKE },
                ];
                for (cost, from, to) in [("{1}{R}", "Scout", 1), ("{2}{R}", "Detective", 2)] {
                    d.activated.push(Activated {
                        mana: ManaCost::parse(cost).expect("cost"),
                        ability: Ability::new(vec![], vec![Effect::AdvanceStage { if_subtype: from, to }]),
                        ..Activated::default()
                    });
                }
                // The gained trigger, live from stage 1 on (it stays once Kellan is a Rogue).
                let mut gained = Ability::new(vec![], vec![Effect::ExileTopChooseOneToPlay { n: 1, this_turn: true }]);
                gained.condition = Some(Condition::StageAtLeast(1));
                d.triggers.push(Trigger { when: When::DealsCombatDamageToPlayer, ability: gained });
            },
        ),
        "Secluded Courtyard" => s(
            &[
                "As this land enters, choose a creature type.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type or activate an ability of a creature source of the chosen type.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.any_color_for_chosen_type = true;
            },
        ),
                "Muldrotha, the Gravetide" => s(
            &["During each of your turns, you may play a land and cast a permanent spell of each permanent type from your graveyard."],
            |d, _| d.graveyard_permanents = true,
        ),
        "Vivien Reid" => s(
            &[
                "+1: Look at the top four cards of your library. You may reveal a creature or land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "−3: Destroy target artifact, enchantment, or creature with flying.",
                "−8: You get an emblem with \"Creatures you control get +2/+2 and have vigilance, trample, and indestructible.\"",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::CreatureOrLand, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                loyalty(d, 1, Ability::new(vec![], vec![look]));
                let f = Filter { creature_needs_flying: true, ..ART_ENCH };
                loyalty(d, -3, Ability::new(vec![f], vec![Effect::Destroy(0)]));
                loyalty(d, -8, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::VivienAnthem)]));
            },
        ),
        // ---- Tarkir: Dragonstorm (TDM), batch 1: the most-picked commons on existing rules ----
        "Sibsig Appraiser" => s(
            &["When this creature enters, look at the top two cards of your library. Put one of them into your hand and the other into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 2, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Iceridge Serpent" => s(
            &["When this creature enters, return target creature an opponent controls to its owner's hand."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Bounce(0)]),
        ),
        "Boulderborn Dragon" => s(&["Whenever this creature attacks, surveil 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Surveil { n: 1 }])
        }),
        "Humbling Elder" => s(
            &["When this creature enters, target creature an opponent controls gets -2/-0 until end of turn."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: 0 }]),
        ),
        "Rebellious Strike" => s(&["Target creature gets +3/+0 until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 0 }, draw(1)])
        }),
        "Sarkhan's Resolve" => s(
            &["Choose one —", "• Target creature gets +3/+3 until end of turn.", "• Destroy target creature with flying."],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }]),
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                    ],
                )
            },
        ),
        "Underfoot Underdogs" => s(
            &[
                "When this creature enters, create a 1/1 red Goblin creature token.",
                "{1}, {T}: Target creature you control with power 2 or less can't be blocked this turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 1 }]);
                let small = Filter { creature_max_power: Some(2), ..YOUR_CREATURE };
                activated(d, "{1}", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Watcher of the Wayside" => s(
            &["When this creature enters, target player mills two cards. You gain 2 life."],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![Filter::PLAYER],
                    vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }, Effect::GainLife { who: Who::You, n: 2 }],
                )
            },
        ),
        "Meticulous Artisan" => s(&["Prowess", "When this creature enters, create a Treasure token."], |d, t| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        "Stormplain Detainment" => s(
            &["When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."],
            |d, _| on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        // ---- TDM batch 2: behold (the Exhale spells) and the next most-picked commons ----
        "Caustic Exhale" => s(
            &["As an additional cost to cast this spell, behold a Dragon or pay {1}.", "Target creature gets -3/-3 until end of turn."],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 1, ..ManaCost::default() });
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -3, toughness: -3 }]);
            },
        ),
        "Dispelling Exhale" => s(
            &[
                "As an additional cost to cast this spell, you may behold a Dragon.",
                "Counter target spell unless its controller pays {2}. If a Dragon was beheld, counter that spell unless its controller pays {4} instead.",
            ],
            |d, _| {
                d.behold = Behold::May;
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 4)]);
            },
        ),
        "Molten Exhale" => s(
            &[
                "You may cast this spell as though it had flash if you behold a Dragon as an additional cost to cast it.",
                "Molten Exhale deals 4 damage to target creature or planeswalker.",
            ],
            |d, _| {
                d.behold = Behold::MayForFlash;
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))]);
            },
        ),
        "Osseous Exhale" => s(
            &[
                "As an additional cost to cast this spell, you may behold a Dragon.",
                "Osseous Exhale deals 5 damage to target attacking or blocking creature. If a Dragon was beheld, you gain 2 life.",
            ],
            |d, _| {
                d.behold = Behold::May;
                let fighting = Filter { in_combat: true, ..CREATURE };
                spell(d, vec![fighting], vec![damage(5, Recipient::Target(0))]);
                d.kicked_spell = Some(Ability::new(
                    vec![fighting],
                    vec![damage(5, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 2 }],
                ));
            },
        ),
        "Piercing Exhale" => s(
            &[
                "As an additional cost to cast this spell, you may behold a Dragon.",
                "Target creature you control deals damage equal to its power to target creature or planeswalker. If a Dragon was beheld, surveil 2.",
            ],
            |d, _| {
                d.behold = Behold::May;
                let targets = vec![YOUR_CREATURE, CREATURE_OR_PLANESWALKER];
                spell(d, targets.clone(), vec![Effect::Bite { from: 0, to: 1 }]);
                d.kicked_spell = Some(Ability::new(targets, vec![Effect::Bite { from: 0, to: 1 }, Effect::Surveil { n: 2 }]));
            },
        ),
        "Riverwalk Technique" => s(
            &[
                "Choose one —",
                "• The owner of target nonland permanent puts it on their choice of the top or bottom of their library.",
                "• Counter target noncreature spell.",
            ],
            |d, _| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                modes(
                    d,
                    vec![
                        Ability::new(vec![nonland], vec![Effect::Tuck(0)]),
                        Ability::new(vec![Filter { spell_creature: Some(false), ..SPELL }], vec![Effect::Counter(0)]),
                    ],
                )
            },
        ),
        "Ainok Wayfarer" => s(
            &["When this creature enters, mill three cards. You may put a land card from among them into your hand. If you don't, put a +1/+1 counter on this creature."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Land, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardElseCounter };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Dragonstorm Globe" => s(
            &["Each Dragon you control enters with an additional +1/+1 counter on it.", "{T}: Add one mana of any color."],
            |d, _| {
                d.subtype_enters_with_counter = Some("Dragon");
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Undergrowth Leopard" => s(&["{1}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Narset's Rebuke" => s(
            &["Narset's Rebuke deals 5 damage to target creature. Add {U}{R}{W}. If that creature would die this turn, exile it instead."],
            |d, _| {
                spell(
                    d,
                    vec![CREATURE],
                    vec![
                        Effect::ExileIfDiesThisTurn(0),
                        damage(5, Recipient::Target(0)),
                        Effect::AddMana { color: Color::Blue, n: 1 },
                        Effect::AddMana { color: Color::Red, n: 1 },
                        Effect::AddMana { color: Color::White, n: 1 },
                    ],
                )
            },
        ),
        // ---- TDM batch 3: {2/C} hybrid costs (the cost parser handles them) and their neighbors ----
        "Defibrillating Current" => s(
            &["Defibrillating Current deals 4 damage to target creature or planeswalker and you gain 2 life."],
            |d, _| {
                spell(
                    d,
                    vec![CREATURE_OR_PLANESWALKER],
                    vec![damage(4, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 2 }],
                )
            },
        ),
        "Dragonclaw Strike" => s(
            &["Double the power and toughness of target creature you control until end of turn. Then it fights up to one target creature an opponent controls."],
            |d, _| {
                let mut a = Ability::new(
                    vec![YOUR_CREATURE, OPP_CREATURE],
                    vec![Effect::DoublePowerToughness(0), Effect::FightBetween { a: 0, b: 1 }],
                );
                a.min_targets = Some(1); // the second target is "up to one"
                d.spell = Some(a);
            },
        ),
        "Gurmag Nightwatch" => s(
            &["When this creature enters, look at the top three cards of your library. You may put one of those cards back on top of your library. Put the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Top, rest_to: LookRest::Graveyard };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Kin-Tree Severance" => s(&["Exile target permanent with mana value 3 or greater."], |d, _| {
            let big = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, min_mana_value: Some(3), ..Filter::ANY };
            spell(d, vec![big], vec![Effect::Exile(0)])
        }),
        "Monastery Messenger" => s(
            &["When this creature enters, put up to one target noncreature, nonland card from your graveyard on top of your library."],
            |d, _| {
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    graveyard: Some(false),
                    noncreature_nonland: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![card], vec![Effect::ToLibrary(0, true)]) });
            },
        ),
        "Rakshasa's Bargain" => s(
            &["Look at the top four cards of your library. Put two of them into your hand and the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeTwo };
                spell(d, vec![], vec![look]);
            },
        ),
        "Reputable Merchant" => s(
            &["When this creature enters or dies, put a +1/+1 counter on target creature you control."],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                on(d, When::Dies, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Riverwheel Sweep" => s(
            &[
                "Tap target creature. Put three stun counters on it.",
                "Exile the top two cards of your library. Choose one of them. Until the end of your next turn, you may play that card.",
            ],
            |d, _| {
                // TapAndStun taps and adds one stun counter; three of them make three counters.
                let stun = Effect::TapAndStun(0);
                spell(
                    d,
                    vec![CREATURE],
                    vec![stun, stun, stun, Effect::ExileTopChooseOneToPlay { n: 2, this_turn: false }],
                )
            },
        ),
        "Temur Tawnyback" => s(&["When this creature enters, draw a card, then discard a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), discard(1)])
        }),
        "Jade-Cast Sentinel" => s(
            &["{2}, {T}: Put target card from a graveyard on the bottom of its owner's library."],
            |d, _| {
                let card = Filter { players: false, creatures: false, planeswalkers: false, graveyard: Some(false), ..Filter::ANY };
                activated(d, "{2}", true, vec![card], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        // ---- TDM batch 4: mobilize ----
        "Dalkovan Packbeasts" => s(&["Mobilize 3"], |d, t| mobilize(d, t, Some(3))),
        "Dragonback Lancer" => s(&["Mobilize 1"], |d, t| mobilize(d, t, Some(1))),
        "Shock Brigade" => s(&["Mobilize 1"], |d, t| mobilize(d, t, Some(1))),
        "Nightblade Brigade" => s(&["Mobilize 1", "When this creature enters, surveil 1."], |d, t| {
            mobilize(d, t, Some(1));
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Reigning Victor" => s(
            &["Mobilize 1", "When this creature enters, target creature gets +1/+0 and gains indestructible until end of turn."],
            |d, t| {
                mobilize(d, t, Some(1));
                on(
                    d,
                    When::Enters,
                    vec![CREATURE],
                    vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }],
                );
            },
        ),
        "Avenger of the Fallen" => s(&["Mobilize X, where X is the number of creature cards in your graveyard."], |d, t| {
            mobilize(d, t, None)
        }),
        "Venerated Stormsinger" => s(
            &["Mobilize 1", "Whenever this creature or another creature you control dies, each opponent loses 1 life and you gain 1 life."],
            |d, t| {
                mobilize(d, t, Some(1));
                on(
                    d,
                    When::CreatureYouControlDies,
                    vec![],
                    vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }],
                );
            },
        ),
        "Bone-Cairn Butcher" => s(&["Mobilize 2", "Attacking tokens you control have deathtouch."], |d, t| {
            mobilize(d, t, Some(2));
            static_on(d, Scope::YourAttackingTokens, false, Keywords::DEATHTOUCH);
        }),
        "Zurgo's Vanguard" => s(
            &["Mobilize 1", "Zurgo's Vanguard's power is equal to the number of creatures you control."],
            |d, t| {
                mobilize(d, t, Some(1));
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
            },
        ),
        // ---- TDM batch 5: the Devotees' mana, costs less (and more), scry ----
        "Abzan Devotee" => s(
            &["{1}: Add {W}, {B}, or {G}. Activate only once each turn.", "{2}{B}: Return this card from your graveyard to your hand."],
            |d, _| {
                devotee(d, &[Color::White, Color::Black, Color::Green]);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Mardu Devotee" => s(
            &["When this creature enters, scry 2.", "{1}: Add {R}, {W}, or {B}. Activate only once each turn."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                devotee(d, &[Color::White, Color::Black, Color::Red]);
            },
        ),
        "Sultai Devotee" => s(&["{1}: Add {B}, {G}, or {U}. Activate only once each turn."], |d, _| {
            devotee(d, &[Color::Blue, Color::Black, Color::Green])
        }),
        "Temur Devotee" => s(&["{1}: Add {G}, {U}, or {R}. Activate only once each turn."], |d, _| {
            devotee(d, &[Color::Blue, Color::Red, Color::Green])
        }),
        "Focus the Mind" => s(
            &["This spell costs {2} less to cast if you've cast another spell this turn.", "Draw three cards, then discard a card."],
            |d, _| {
                d.reduction = Some(Reduction::IfCastAnotherSpell(2));
                spell(d, vec![], vec![draw(3), discard(1)]);
            },
        ),
        "Salt Road Packbeast" => s(&["Affinity for creatures", "When this creature enters, draw a card."], |d, _| {
            d.reduction = Some(Reduction::PerCreatureYouControl);
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Highspire Bell-Ringer" => s(&["The second spell you cast each turn costs {1} less to cast."], |d, _| {
            d.second_spell_discount = 1;
        }),
        "Dragon's Prey" => s(
            &["This spell costs {2} more to cast if it targets a Dragon.", "Destroy target creature."],
            |d, _| {
                d.reduction = Some(Reduction::MoreIfTargetsSubtype("Dragon", 2));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            },
        ),
        "Static Snare" => s(
            &[
                "This spell costs {1} less to cast for each attacking creature.",
                "When this enchantment enters, exile target artifact or creature an opponent controls until this enchantment leaves the battlefield.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerAnyAttackingCreature);
                let f = Filter { artifacts: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        // ---- TDM batch 6a: flurry and endure ----
        "Cori Mountain Stalwart" => s(
            &["Flurry — Whenever you cast your second spell each turn, this creature deals 2 damage to each opponent and you gain 2 life."],
            |d, _| flurry(d, vec![], vec![damage(2, Recipient::EachOpponent), Effect::GainLife { who: Who::You, n: 2 }]),
        ),
        "Devoted Duelist" => s(
            &["Flurry — Whenever you cast your second spell each turn, this creature deals 1 damage to each opponent."],
            |d, _| flurry(d, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        "Equilibrium Adept" => s(
            &[
                "When this creature enters, exile the top card of your library. Until the end of your next turn, you may play that card.",
                "Flurry — Whenever you cast your second spell each turn, this creature gains double strike until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ExileTopChooseOneToPlay { n: 1, this_turn: false }]);
                flurry(d, vec![], vec![Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        "Jeskai Devotee" => s(
            &[
                "Flurry — Whenever you cast your second spell each turn, this creature gets +1/+1 until end of turn.",
                "{1}: Add {U}, {R}, or {W}. Activate only once each turn.",
            ],
            |d, _| {
                flurry(d, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                devotee(d, &[Color::White, Color::Blue, Color::Red]);
            },
        ),
        "Poised Practitioner" => s(
            &["Flurry — Whenever you cast your second spell each turn, put a +1/+1 counter on this creature. Scry 1."],
            |d, _| flurry(d, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::Scry { n: 1 }]),
        ),
        "Wayspeaker Bodyguard" => s(
            &[
                "When this creature enters, return target nonland permanent card with mana value 2 or less from your graveyard to your hand.",
                "Flurry — Whenever you cast your second spell each turn, tap target creature an opponent controls.",
            ],
            |d, _| {
                let card = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    graveyard: Some(false),
                    nonland_permanents: true,
                    max_mana_value: Some(2),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                flurry(d, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Wingblade Disciple" => s(
            &["Flurry — Whenever you cast your second spell each turn, create a 1/1 white Bird creature token with flying."],
            |d, t| flurry(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.bird, n: 1 }]),
        ),
        "Dusyut Earthcarver" => s(&["When this creature enters, it endures 3."], |d, t| on(d, When::Enters, vec![], vec![endure(3, t)])),
        "Fortress Kin-Guard" => s(&["When this creature enters, it endures 1."], |d, t| on(d, When::Enters, vec![], vec![endure(1, t)])),
        "Kin-Tree Nurturer" => s(&["When this creature enters, it endures 1."], |d, t| on(d, When::Enters, vec![], vec![endure(1, t)])),
        "Sandskitter Outrider" => s(&["When this creature enters, it endures 2."], |d, t| on(d, When::Enters, vec![], vec![endure(2, t)])),
        "Inspirited Vanguard" => s(&["Whenever this creature enters or attacks, it endures 2."], |d, t| {
            on(d, When::Enters, vec![], vec![endure(2, t)]);
            on(d, When::Attacks, vec![], vec![endure(2, t)]);
        }),
        "Descendant of Storms" => s(
            &["Whenever this creature attacks, you may pay {1}{W}. If you do, it endures 1."],
            |d, t| {
                let cost = ManaCost::parse("{1}{W}").expect("cost");
                on(d, When::Attacks, vec![], vec![Effect::MayPay(cost), endure(1, t)]);
            },
        ),
        // ---- TDM batch 6b: renew and harmonize ----
        "Adorned Crocodile" => s(
            &[
                "When this creature dies, create a 2/2 black Zombie Druid creature token.",
                "Renew — {B}, Exile this card from your graveyard: Put a +1/+1 counter on target creature. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie_druid, n: 1 }]);
                renew(d, "{B}", vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Agent of Kotis" => s(
            &["Renew — {3}{U}, Exile this card from your graveyard: Put two +1/+1 counters on target creature. Activate only as a sorcery."],
            |d, _| renew(d, "{3}{U}", vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]),
        ),
        "Alchemist's Assistant" => s(
            &["Renew — {1}{B}, Exile this card from your graveyard: Put a lifelink counter on target creature. Activate only as a sorcery."],
            |d, _| renew(d, "{1}{B}", vec![CREATURE], vec![Effect::KeywordCounter { slot: 0, keywords: Keywords::LIFELINK }]),
        ),
        "Champion of Dusan" => s(
            &["Renew — {1}{G}, Exile this card from your graveyard: Put a +1/+1 counter and a trample counter on target creature. Activate only as a sorcery."],
            |d, _| {
                renew(
                    d,
                    "{1}{G}",
                    vec![CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::KeywordCounter { slot: 0, keywords: Keywords::TRAMPLE }],
                )
            },
        ),
        "Constrictor Sage" => s(
            &[
                "When this creature enters, tap target creature an opponent controls and put a stun counter on it.",
                "Renew — {2}{U}, Exile this card from your graveyard: Tap target creature an opponent controls and put a stun counter on it. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                renew(d, "{2}{U}", vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
            },
        ),
        "Sagu Pummeler" => s(
            &["Renew — {4}{G}, Exile this card from your graveyard: Put two +1/+1 counters and a reach counter on target creature. Activate only as a sorcery."],
            |d, _| {
                renew(
                    d,
                    "{4}{G}",
                    vec![CREATURE],
                    vec![Effect::Counters { slot: 0, n: 2 }, Effect::KeywordCounter { slot: 0, keywords: Keywords::REACH }],
                )
            },
        ),
        "Sage of the Fang" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature.",
                "Renew — {3}{G}, Exile this card from your graveyard: Put a +1/+1 counter on target creature, then double the number of +1/+1 counters on that creature. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                renew(d, "{3}{G}", vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]);
            },
        ),
        "Unending Whisper" => s(&["Draw a card.", "Harmonize {5}{U}"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            harmonize(d, "{5}{U}");
        }),
        "Wild Ride" => s(&["Target creature gets +3/+0 and gains haste until end of turn.", "Harmonize {4}{R}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            harmonize(d, "{4}{R}");
        }),
        "Roamer's Routine" => s(
            &["Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.", "Harmonize {4}{G}"],
            |d, _| {
                spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                harmonize(d, "{4}{G}");
            },
        ),
        "Ureni's Rebuff" => s(&["Return target creature to its owner's hand.", "Harmonize {5}{U}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0)]);
            harmonize(d, "{5}{U}");
        }),
        "Channeled Dragonfire" => s(&["Channeled Dragonfire deals 2 damage to any target.", "Harmonize {5}{R}{R}"], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            harmonize(d, "{5}{R}{R}");
        }),
        "Mammoth Bellow" => s(&["Create a 5/5 green Elephant creature token.", "Harmonize {5}{G}{U}{R}"], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elephant, n: 1 }]);
            harmonize(d, "{5}{G}{U}{R}");
        }),
        // ---- TDM batch 7: Omens ----
        "Dirgur Island Dragon" => s(&["Ward {2}", "Omen: Tap up to one target creature. Draw a card."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            omen(d, up_to(vec![CREATURE], vec![Effect::Tap(0), draw(1)]));
        }),
        "Disruptive Stormbrood" => s(
            &[
                "When this creature enters, destroy up to one target artifact or enchantment.",
                "Omen: Destroy target creature with power 3 or less.",
            ],
            |d, _| {
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]) });
                let small = Filter { creature_max_power: Some(3), ..CREATURE };
                omen(d, Ability::new(vec![small], vec![Effect::Destroy(0)]));
            },
        ),
        "Riling Dawnbreaker" => s(
            &[
                "At the beginning of combat on your turn, another target creature you control gets +1/+0 until end of turn.",
                "Omen: Create a 2/2 white Soldier creature token.",
            ],
            |d, t| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::BeginCombatYourTurn, vec![other], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }]);
                omen(d, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier_2, n: 1 }]));
            },
        ),
        "Runescale Stormbrood" => s(
            &[
                "Whenever you cast a noncreature spell or a Dragon spell, this creature gets +2/+0 until end of turn.",
                "Omen: Counter target spell with mana value 2 or less.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreatureOrSubtype("Dragon"), vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
                let cheap = Filter { max_mana_value: Some(2), ..SPELL };
                omen(d, Ability::new(vec![cheap], vec![Effect::Counter(0)]));
            },
        ),
        "Sagu Wildling" => s(
            &[
                "When this creature enters, you gain 3 life.",
                "Omen: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                omen(d, Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]));
            },
        ),
        "Twinmaw Stormbrood" => s(
            &["When this creature enters, you gain 5 life.", "Omen: Charring Bite deals 5 damage to target creature without flying."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                let ground = Filter { creature_without_flying: true, ..CREATURE };
                omen(d, Ability::new(vec![ground], vec![damage(5, Recipient::Target(0))]));
            },
        ),
        "Whirlwing Stormbrood" => s(
            &[
                "You may cast sorcery spells and Dragon spells as though they had flash.",
                "Omen: Put three +1/+1 counters on target creature you control.",
            ],
            |d, _| {
                d.flash_sorceries_and_dragons = true;
                omen(d, Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 3 }]));
            },
        ),
        "Marang River Regent" => s(
            &[
                "When this creature enters, return up to two other target nonland permanents to their owners' hands.",
                "Omen: Draw three cards, then discard a card.",
            ],
            |d, _| {
                let other = Filter { players: false, creatures: false, planeswalkers: false, nonland_permanents: true, other: true, ..Filter::ANY };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other, other], vec![Effect::Bounce(0), Effect::Bounce(1)]) });
                omen(d, Ability::new(vec![], vec![draw(3), discard(1)]));
            },
        ),
        "Stormshriek Feral" => s(
            &["{1}{R}: This creature gets +1/+0 until end of turn.", "Omen: Discard a card. If you do, draw two cards."],
            |d, _| {
                activated(d, "{1}{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                omen(d, Ability::new(vec![], vec![Effect::DiscardThenDraw(2)]));
            },
        ),
        // ---- TDM batch 8: self-bounce (the Dragonstorms), land-type searches (Monuments, fetches) ----
        "Roiling Dragonstorm" => s(
            &["When this enchantment enters, draw two cards, then discard a card.", DRAGONSTORM_RETURN],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(2), discard(1)]);
                dragonstorm_return(d);
            },
        ),
        "Corroding Dragonstorm" => s(
            &["When this enchantment enters, each opponent loses 2 life and you gain 2 life. Surveil 2.", DRAGONSTORM_RETURN],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![
                        Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                        Effect::GainLife { who: Who::You, n: 2 },
                        Effect::Surveil { n: 2 },
                    ],
                );
                dragonstorm_return(d);
            },
        ),
        "Encroaching Dragonstorm" => s(
            &[
                "When this enchantment enters, search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.",
                DRAGONSTORM_RETURN,
            ],
            |d, _| {
                let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                on(d, When::Enters, vec![], vec![two]);
                dragonstorm_return(d);
            },
        ),
        "Teeming Dragonstorm" => s(
            &["When this enchantment enters, create two 2/2 white Soldier creature tokens.", DRAGONSTORM_RETURN],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier_2, n: 2 }]);
                dragonstorm_return(d);
            },
        ),
        "Fleeting Effigy" => s(
            &["At the beginning of your end step, return this creature to its owner's hand.", "{2}{R}: This creature gets +2/+0 until end of turn."],
            |d, _| {
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::BounceSelf]);
                activated(d, "{2}{R}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
            },
        ),
        "Abzan Monument" => s(
            &[
                "When this artifact enters, search your library for a basic Plains, Swamp, or Forest card, reveal it, put it into your hand, then shuffle.",
                "{1}{W}{B}{G}, {T}, Sacrifice this artifact: Create an X/X white Spirit creature token, where X is the greatest toughness among creatures you control. Activate only as a sorcery.",
            ],
            |d, t| monument(d, &["Plains", "Swamp", "Forest"], "{1}{W}{B}{G}", vec![Effect::SpiritGreatestToughness { spirit: t.spirit_endure }]),
        ),
        "Jeskai Monument" => s(
            &[
                "When this artifact enters, search your library for a basic Island, Mountain, or Plains card, reveal it, put it into your hand, then shuffle.",
                "{1}{U}{R}{W}, {T}, Sacrifice this artifact: Create two 1/1 white Bird creature tokens with flying. Activate only as a sorcery.",
            ],
            |d, t| monument(d, &["Island", "Mountain", "Plains"], "{1}{U}{R}{W}", vec![Effect::CreateToken { who: Who::You, def: t.bird, n: 2 }]),
        ),
        "Mardu Monument" => s(
            &[
                "When this artifact enters, search your library for a basic Mountain, Plains, or Swamp card, reveal it, put it into your hand, then shuffle.",
                "{2}{R}{W}{B}, {T}, Sacrifice this artifact: Create three 1/1 red Warrior creature tokens. They gain menace and haste until end of turn. Activate only as a sorcery.",
            ],
            |d, t| {
                monument(
                    d,
                    &["Mountain", "Plains", "Swamp"],
                    "{2}{R}{W}{B}",
                    vec![
                        Effect::CreateToken { who: Who::You, def: t.warrior, n: 3 },
                        Effect::GrantCreated(Keywords::MENACE.with(Keywords::HASTE)),
                    ],
                )
            },
        ),
        "Sultai Monument" => s(
            &[
                "When this artifact enters, search your library for a basic Swamp, Forest, or Island card, reveal it, put it into your hand, then shuffle.",
                "{2}{B}{G}{U}, {T}, Sacrifice this artifact: Create two 2/2 black Zombie Druid creature tokens. Activate only as a sorcery.",
            ],
            |d, t| monument(d, &["Swamp", "Forest", "Island"], "{2}{B}{G}{U}", vec![Effect::CreateToken { who: Who::You, def: t.zombie_druid, n: 2 }]),
        ),
        "Temur Monument" => s(
            &[
                "When this artifact enters, search your library for a basic Forest, Island, or Mountain card, reveal it, put it into your hand, then shuffle.",
                "{3}{G}{U}{R}, {T}, Sacrifice this artifact: Create a 5/5 green Elephant creature token. Activate only as a sorcery.",
            ],
            |d, t| monument(d, &["Forest", "Island", "Mountain"], "{3}{G}{U}{R}", vec![Effect::CreateToken { who: Who::You, def: t.elephant, n: 1 }]),
        ),
        "Misty Rainforest" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a Forest or Island card, put it onto the battlefield, then shuffle."],
            |d, _| fetch_land(d, &["Forest", "Island"]),
        ),
        "Arid Mesa" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a Mountain or Plains card, put it onto the battlefield, then shuffle."],
            |d, _| fetch_land(d, &["Mountain", "Plains"]),
        ),
        "Scalding Tarn" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for an Island or Mountain card, put it onto the battlefield, then shuffle."],
            |d, _| fetch_land(d, &["Island", "Mountain"]),
        ),
        "Verdant Catacombs" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a Swamp or Forest card, put it onto the battlefield, then shuffle."],
            |d, _| fetch_land(d, &["Swamp", "Forest"]),
        ),
        "Marsh Flats" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a Plains or Swamp card, put it onto the battlefield, then shuffle."],
            |d, _| fetch_land(d, &["Plains", "Swamp"]),
        ),
        // ---- TDM batch 9: Sagas, and the rest of the Omens ----
        "Roar of Endless Song" => s(
            &[
                "I, II — Create a 5/5 green Elephant creature token.",
                "III — Double the power and toughness of each creature you control until end of turn.",
            ],
            |d, t| {
                for n in [1, 2] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.elephant, n: 1 }]));
                }
                chapter(d, 3, Ability::new(vec![], vec![Effect::DoublePowerToughnessAll]));
            },
        ),
        "Revival of the Ancestors" => s(
            &[
                "I — Create three 1/1 white Spirit creature tokens.",
                "II — Distribute three +1/+1 counters among one, two, or three target creatures you control.",
                "III — Creatures you control gain trample and lifelink until end of turn.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_1, n: 3 }]));
                let mut two = Ability::new(vec![YOUR_CREATURE; 3], vec![Effect::DividedCounters]);
                two.min_targets = Some(1);
                two.divide = 3;
                chapter(d, 2, two);
                let team = Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE.with(Keywords::LIFELINK) };
                chapter(d, 3, Ability::new(vec![], vec![team]));
            },
        ),
        "Feral Deathgorger" => s(
            &[
                "When this creature enters, exile up to two target cards from a single graveyard.",
                "Omen: Put a +1/+1 counter on up to one target creature. Draw a card.",
            ],
            |d, _| {
                let f = graveyard_cards(false, Controller::Any);
                let mut a = up_to(vec![f, f], vec![Effect::Exile(0), Effect::Exile(1)]);
                a.same_graveyard = true;
                d.triggers.push(Trigger { when: When::Enters, ability: a });
                omen(d, up_to(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, draw(1)]));
            },
        ),
        "Purging Stormbrood" => s(
            &[
                "Ward—Pay 2 life.",
                "When this creature enters, remove all counters from up to one target creature.",
                "Omen: Target creature gets +2/+2 and gains lifelink and hexproof until end of turn.",
            ],
            |d, _| {
                d.ward_life = Some(2);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::RemoveAllCounters(0)]) });
                omen(
                    d,
                    Ability::new(
                        vec![CREATURE],
                        vec![
                            Effect::Pump { slot: 0, power: 2, toughness: 2 },
                            Effect::Grant { slot: 0, keywords: Keywords::LIFELINK.with(Keywords::HEXPROOF) },
                        ],
                    ),
                );
            },
        ),
        // ---- TDM batch 10 (2026-11-25): X in an Omen or harmonize cost, ward—discard ----
        "Scavenger Regent" => s(
            &["Ward—Discard a card.", "Omen: Each non-Dragon creature gets -X/-X until end of turn."],
            |d, _| {
                d.ward_discard = true;
                omen(d, Ability::new(vec![], vec![Effect::ShrinkAllWithoutSubtypeX("Dragon")]));
            },
        ),
        "Taigam, Master Opportunist" => s(
            &["Flurry — Whenever you cast your second spell each turn, copy it, then exile the spell you cast with four time counters on it. If it doesn't have suspend, it gains suspend."],
            |d, _| flurry(d, vec![], vec![Effect::CopyThenSuspendSpell]),
        ),
        "Naga Fleshcrafter" => s(
            &[
                "You may have this creature enter as a copy of any creature on the battlefield.",
                "Renew — {2}{U}, Exile this card from your graveyard: Put a +1/+1 counter on target nonlegendary creature you control. Each other creature you control becomes a copy of that creature until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enter_as_copy = true;
                let target = Filter { nonlegendary: true, ..YOUR_CREATURE };
                renew(d, "{2}{U}", vec![target], vec![Effect::Counters { slot: 0, n: 1 }, Effect::OthersBecomeCopyOfTarget(0)]);
            },
        ),
        "Teval, Arbiter of Virtue" => s(
            &["Spells you cast have delve.", "Whenever you cast a spell, you lose life equal to its mana value."],
            |d, _| {
                d.spells_have_delve = true;
                on(d, When::YouCast, vec![], vec![Effect::LoseLifeCastSpellManaValue]);
            },
        ),
        "Nature's Rhythm" => s(
            &[
                "Search your library for a creature card with mana value X or less, put it onto the battlefield, then shuffle.",
                "Harmonize {X}{G}{G}{G}{G}",
            ],
            |d, _| {
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![Effect::Search { what: SearchFor::CreatureMvAtMostX, to, n: 1, kicked_n: None }]);
                harmonize(d, "{X}{G}{G}{G}{G}");
            },
        ),
        _ => None,
    }
}

/// Every card with a script, for the drift test.
pub const SCRIPTED: &[&str] = &[
    "Stab",
    "Giant Growth",
    "Hero's Downfall",
    "Boltwave",
    "Burst Lightning",
    "Joust Through",
    "Seismic Rupture",
    "Hidetsugu's Second Rite",
    "Make Your Move",
    "Broken Wings",
    "Helpful Hunter",
    "Fleeting Distraction",
    "Felling Blow",
    "Infestation Sage",
    "Guarded Heir",
    "Prideful Parent",
    "Dragon Trainer",
    "Resolute Reinforcements",
    "Angel of Finality",
    "Gorehorn Raider",
    "Skyship Buccaneer",
    "Dwynen's Elite",
    "Burglar Rat",
    "Icewind Elemental",
    "Incinerating Blast",
    "Wary Thespian",
    "Lightshell Duo",
    "Uncharted Voyage",
    "Refute",
    "Essence Scatter",
    "Reclamation Sage",
    "Affectionate Indrik",
    "Meteor Golem",
    "Bigfin Bouncer",
    "Campus Guide",
    "Solemn Simulacrum",
    "Micromancer",
    "Rune-Scarred Demon",
    "Grim Tutor",
    "Grow from the Ashes",
    "Pilfer",
    "Hare Apparent",
    "Snakeskin Veil",
    "Stroke of Midnight",
    "Bake into a Pie",
    "Gleaming Barrier",
    "An Offer You Can't Refuse",
    "Arbiter of Woe",
    "Eaten Alive",
    "Thrill of Possibility",
    "Arcane Epiphany",
    "Luminous Rebuke",
    "Think Twice",
    "Felidar Savior",
    "Macabre Waltz",
    "Soul-Shackled Zombie",
    "Faebloom Trick",
    "Banishing Light",
    "Fake Your Own Death",
    "Bloodfell Caves",
    "Blossoming Sands",
    "Dismal Backwater",
    "Jungle Hollow",
    "Rugged Highlands",
    "Scoured Barrens",
    "Swiftwater Cliffs",
    "Thornwood Falls",
    "Tranquil Cove",
    "Wind-Scarred Crag",
    "Evolving Wilds",
    "Rogue's Passage",
    "Llanowar Elves",
    "Dazzling Angel",
    "Beast-Kin Ranger",
    "Hungry Ghoul",
    "Cathar Commando",
    "Strix Lookout",
    "Spectral Sailor",
    "Treetop Snarespinner",
    "Bite Down",
    "Vampire Soulcaller",
    "Elementalist Adept",
    "Ambush Wolf",
    "Goblin Boarders",
    "Gnarlid Colony",
    "Inspiring Paladin",
    "Courageous Goblin",
    "Sun-Blessed Healer",
    "Vanguard Seraph",
    "Cat Collector",
    "Mischievous Mystic",
    "Abrade",
    "Bushwhack",
    "Goblin Surprise",
    "Seeker's Folly",
    "Slagstorm",
    "Run Away Together",
    "Goldvein Pick",
    "Quick-Draw Katana",
    "Swiftfoot Boots",
    "Adventuring Gear",
    "Celestial Armor",
    "Twinblade Blessing",
    "Sanguine Syphoner",
    "Ajani's Pridemate",
    "Marauding Blight-Priest",
    "Elfsworn Giant",
    "Tatyova, Benthic Druid",
    "Eager Trufflesnout",
    "Elvish Regrower",
    "Erudite Wizard",
    "Fanatical Firebrand",
    "Axgard Cavalry",
    "Sure Strike",
    "Overrun",
    "Heroic Reinforcements",
    "Battlesong Berserker",
    "Youthful Valkyrie",
    "Vengeful Bloodwitch",
    "Nessian Hornbeetle",
    "Brineborn Cutthroat",
    "Firebrand Archer",
    "Empyrean Eagle",
    "Mocking Sprite",
    "Slumbering Cerberus",
    "Needletooth Pack",
    "Billowing Shriekmass",
    "Dreadwing Scavenger",
    "Diregraf Ghoul",
    "Dauntless Veteran",
    "Shivan Dragon",
    "Zombify",
    "Day of Judgment",
    "Phyrexian Arena",
    "Scrawling Crawler",
    "Rune-Sealed Wall",
    "Searslicer Goblin",
    "Good-Fortune Unicorn",
    "Clinquant Skymage",
    "Archmage of Runes",
    "Balmor, Battlemage Captain",
    "Firespitter Whelp",
    "Sower of Chaos",
    "Heartfire Immolator",
    "Cackling Prowler",
    "Apothecary Stomper",
    "Wardens of the Cycle",
    "Ruby, Daring Tracker",
    "Anthem of Champions",
    "Crackling Cyclops",
    "Spitfire Lagac",
    "Preposterous Proportions",
    "Goblin Bushwhacker",
    "Burnished Hart",
    "Rite of the Dragoncaller",
    "Crypt Feaster",
    "Paradise Druid",
    "Condemn",
    "Aetherize",
    "Juggernaut",
    "Raise the Past",
    "Rise of the Dark Realms",
    "Authority of the Consuls",
    "Mossborn Hydra",
    "Herald of Eternal Dawn",
    "Bulk Up",
    "Vampire Gourmand",
    "High-Society Hunter",
    "Reassembling Skeleton",
    "Gutless Plunderer",
    "Squad Rallier",
    "Inspiration from Beyond",
    "Alesha, Who Laughs at Fate",
    "Fiendish Panda",
    "Kiora, the Rising Tide",
    "Cephalid Inkmage",
    "Stromkirk Bloodthief",
    "Mischievous Pup",
    "Arahbo, the First Fang",
    "Scavenging Ooze",
    "Garruk's Uprising",
    "Armasaur Guide",
    "Grappling Kraken",
    "Sylvan Scavenging",
    "Frenzied Goblin",
    "Sire of Seven Deaths",
    "Koma, World-Eater",
    "Drakuseth, Maw of Flames",
    "Painful Quandary",
    "Exemplar of Light",
    "Claws Out",
    "Spinner of Souls",
    "Zimone, Paradox Sculptor",
    "Bloodthirsty Conqueror",
    "Niv-Mizzet, Visionary",
    "Drake Hatcher",
    "Infernal Vessel",
    "Valkyrie's Call",
    "Skyknight Squire",
    "Mild-Mannered Librarian",
    "Divine Resilience",
    "Loot, Exuberant Explorer",
    "Perforating Artist",
    "Consuming Aberration",
    "Elenda, Saint of Dusk",
    "Blasphemous Edict",
    "Leyline Axe",
    "High Fae Trickster",
    "Flamewake Phoenix",
    "Sphinx of Forgotten Lore",
    "Ravenous Amulet",
    "Lathril, Blade of the Elves",
    "Kykar, Zephyr Awakener",
    "Nine-Lives Familiar",
    "Time Stop",
    "Witness Protection",
    "Heraldic Banner",
    "Strongbox Raider",
    "Curator of Destinies",
    "Akroma's Memorial",
    "Sphinx's Tutelage",
    "Fishing Pole",
    "Tinybones, Bauble Burglar",
    "Fleeting Flight",
    "Tragic Banshee",
    "Tolarian Terror",
    "Dwynen, Gilt-Leaf Daen",
    "Krenko, Mob Boss",
    "Revenge of the Rats",
    "Elvish Archdruid",
    "Lunar Insight",
    "Inspiring Call",
    "Midnight Snack",
    "Crystal Barricade",
    "Blanchwood Armor",
    "Brass's Bounty",
    "Temporal Manipulation",
    "Ghalta, Primal Hunger",
    "Ashroot Animist",
    "Embercleave",
    "Wildwood Scourge",
    "Goblin Negotiation",
    "Exsanguinate",
    "Genesis Wave",
    "Fiend Artisan",
    "Self-Reflection",
    "Electroduplicate",
    "Homunculus Horde",
    "Extravagant Replication",
    "Abyssal Harvester",
    "Liliana, Dreadhorde General",
    "Kaito, Cunning Infiltrator",
    "Ajani, Caller of the Pride",
    "Vivien Reid",
    "Chandra, Flameshaper",
    "Doubling Season",
    "Twinflame Tyrant",
    "Omniscience",
    "Progenitus",
    "Zul Ashur, Lich Lord",
    "Involuntary Employment",
    "Fiery Annihilation",
    "Bloom Tender",
    "Giada, Font of Hope",
    "Banner of Kinship",
    "Quilled Greatwurm",
    "Thousand-Year Storm",
    "Etali, Primal Storm",
    "Imprisoned in the Moon",
    "Soulstone Sanctuary",
    "Kellan, Planar Trailblazer",
    "Secluded Courtyard",
    "Muldrotha, the Gravetide",
];

/// Tarkir: Dragonstorm cards with scripts (each with a test in tests/tdm.rs); `lib.rs` checks every one
/// is fully supported in the TDM set. Progress: docs/tdm-progress.md.
pub const TDM_SCRIPTED: &[&str] = &[
    "Scavenger Regent",
    "Nature's Rhythm",
    "Teval, Arbiter of Virtue",
    "Naga Fleshcrafter",
    "Taigam, Master Opportunist",
    "Sibsig Appraiser",
    "Iceridge Serpent",
    "Boulderborn Dragon",
    "Humbling Elder",
    "Rebellious Strike",
    "Sarkhan's Resolve",
    "Underfoot Underdogs",
    "Watcher of the Wayside",
    "Meticulous Artisan",
    "Stormplain Detainment",
    "Caustic Exhale",
    "Dispelling Exhale",
    "Molten Exhale",
    "Osseous Exhale",
    "Piercing Exhale",
    "Riverwalk Technique",
    "Ainok Wayfarer",
    "Dragonstorm Globe",
    "Undergrowth Leopard",
    "Narset's Rebuke",
    "Defibrillating Current",
    "Dragonclaw Strike",
    "Gurmag Nightwatch",
    "Kin-Tree Severance",
    "Monastery Messenger",
    "Rakshasa's Bargain",
    "Reputable Merchant",
    "Riverwheel Sweep",
    "Temur Tawnyback",
    "Jade-Cast Sentinel",
    "Dalkovan Packbeasts",
    "Dragonback Lancer",
    "Shock Brigade",
    "Nightblade Brigade",
    "Reigning Victor",
    "Avenger of the Fallen",
    "Venerated Stormsinger",
    "Bone-Cairn Butcher",
    "Zurgo's Vanguard",
    "Abzan Devotee",
    "Mardu Devotee",
    "Sultai Devotee",
    "Temur Devotee",
    "Focus the Mind",
    "Salt Road Packbeast",
    "Highspire Bell-Ringer",
    "Dragon's Prey",
    "Static Snare",
    "Cori Mountain Stalwart",
    "Devoted Duelist",
    "Equilibrium Adept",
    "Jeskai Devotee",
    "Poised Practitioner",
    "Wayspeaker Bodyguard",
    "Wingblade Disciple",
    "Dusyut Earthcarver",
    "Fortress Kin-Guard",
    "Kin-Tree Nurturer",
    "Sandskitter Outrider",
    "Inspirited Vanguard",
    "Descendant of Storms",
    "Adorned Crocodile",
    "Agent of Kotis",
    "Alchemist's Assistant",
    "Champion of Dusan",
    "Constrictor Sage",
    "Sagu Pummeler",
    "Sage of the Fang",
    "Unending Whisper",
    "Wild Ride",
    "Roamer's Routine",
    "Ureni's Rebuff",
    "Channeled Dragonfire",
    "Mammoth Bellow",
    "Dirgur Island Dragon",
    "Disruptive Stormbrood",
    "Riling Dawnbreaker",
    "Runescale Stormbrood",
    "Sagu Wildling",
    "Twinmaw Stormbrood",
    "Whirlwing Stormbrood",
    "Marang River Regent",
    "Stormshriek Feral",
    "Roiling Dragonstorm",
    "Corroding Dragonstorm",
    "Encroaching Dragonstorm",
    "Teeming Dragonstorm",
    "Fleeting Effigy",
    "Abzan Monument",
    "Jeskai Monument",
    "Mardu Monument",
    "Sultai Monument",
    "Temur Monument",
    "Misty Rainforest",
    "Arid Mesa",
    "Scalding Tarn",
    "Verdant Catacombs",
    "Marsh Flats",
    "Roar of Endless Song",
    "Revival of the Ancestors",
    "Feral Deathgorger",
    "Purging Stormbrood",
];

#[cfg(test)]
mod one_script_per_card {
    use super::*;

    /// Every lane module's scripted names, in `script()`'s order.
    fn lanes() -> Vec<(&'static str, &'static [&'static str])> {
        vec![
            ("tdm_b", TDM_B_SCRIPTED),
            ("tdm_c", TDM_C_SCRIPTED),
            ("blc_b", BLC_B_SCRIPTED),
            ("blc_c", BLC_C_SCRIPTED),
            ("pg_b", PG_B_SCRIPTED),
            ("pg_c", PG_C_SCRIPTED),
            ("pg_d1", PG_D1_SCRIPTED),
            ("pg_d2", PG_D2_SCRIPTED),
            ("pg_d3", PG_D3_SCRIPTED),
            ("pg_m", PG_M_SCRIPTED),
            ("pg_d4", PG_D4_SCRIPTED),
            ("pg_s13", PG_S13_SCRIPTED),
            ("pg_s15", PG_S15_SCRIPTED),
            ("pg_s16", PG_S16_SCRIPTED),
            ("pg_lp_s", PG_LP_S_SCRIPTED),
            ("pg_t7", PG_T7_SCRIPTED),
            ("pg_lp_t", PG_LP_T_SCRIPTED),
            ("pg_lp_e", PG_LP_E_SCRIPTED),
            ("pg_lp_k", PG_LP_K_SCRIPTED),
            ("pg_lp_h", PG_LP_H_SCRIPTED),
            ("pg_lp_b", PG_LP_B_SCRIPTED),
            ("pg_lp_w", PG_LP_W_SCRIPTED),
            ("pg_lp_c", PG_LP_C_SCRIPTED),
            ("pg_lp_d", PG_LP_D_SCRIPTED),
            ("pg_lp_j", PG_LP_J_SCRIPTED),
            ("pg_lp_r", PG_LP_R_SCRIPTED),
            ("pg_lp_g", PG_LP_G_SCRIPTED),
            ("pg_lp_p", PG_LP_P_SCRIPTED),
            ("pg_lp_n", PG_LP_N_SCRIPTED),
            ("pg_lp_f", PG_LP_F_SCRIPTED),
            ("pg_lp_x", PG_LP_X_SCRIPTED),
            ("pg_lp_a", PG_LP_A_SCRIPTED),
            ("pg_lp_o", PG_LP_O_SCRIPTED),
            ("pg_lp_u", PG_LP_U_SCRIPTED),
            ("pg_lp_q", PG_LP_Q_SCRIPTED),
            ("pg_lp_v", PG_LP_V_SCRIPTED),
            ("pg_lp_life", PG_LP_LIFE_SCRIPTED),
            ("pg_lp_mill", PG_LP_MILL_SCRIPTED),
            ("pg_lp_tax", PG_LP_TAX_SCRIPTED),
            ("pg_lp_dk", PG_LP_DK_SCRIPTED),
            ("pg_lp_cl", PG_LP_CL_SCRIPTED),
            ("pg_lp_jn", PG_LP_JN_SCRIPTED),
            ("pg_lp_ns", PG_LP_NS_SCRIPTED),
            ("pg_lp_hz", PG_LP_HZ_SCRIPTED),
            ("pg_lp_gu", PG_LP_GU_SCRIPTED),
            ("pg_lp_pd", PG_LP_PD_SCRIPTED),
            ("pg_pd_vote", PG_PD_VOTE_SCRIPTED),
            ("pg_p3_lands", PG_P3_LANDS_SCRIPTED),
            ("pg_p3_rocks", PG_P3_ROCKS_SCRIPTED),
            ("pg_p3_interact", PG_P3_INTERACT_SCRIPTED),
            ("pg_lp_pa", PG_LP_PA_SCRIPTED),
            ("pg_p3_search", PG_P3_SEARCH_SCRIPTED),
            ("pg_p3_lands2", PG_P3_LANDS2_SCRIPTED),
            ("pg_lp_pb", PG_LP_PB_SCRIPTED),
            ("pg_p3_dorks", PG_P3_DORKS_SCRIPTED),
            ("pg_p3_gainlands", PG_P3_GAINLANDS_SCRIPTED),
            ("pg_p3_reanimate", PG_P3_REANIMATE_SCRIPTED),
            ("pg_p3_staples", PG_P3_STAPLES_SCRIPTED),
            ("pg_p3_exhaust", PG_P3_EXHAUST_SCRIPTED),
            ("pg_p3_wizards", PG_P3_WIZARDS_SCRIPTED),
            ("pg_p3_ycomb", PG_P3_YCOMB_SCRIPTED),
            ("pg_p3_marisi", PG_P3_MARISI_SCRIPTED),
            ("pg_p3_reconfig", PG_P3_RECONFIG_SCRIPTED),
            ("pg_p3_chaos", PG_P3_CHAOS_SCRIPTED),
            ("pg_p3_church", PG_P3_CHURCH_SCRIPTED),
            ("pg_p3_mech", PG_P3_MECH_SCRIPTED),
            ("pg_lp_pc", PG_LP_PC_SCRIPTED),
            ("pg_p3_misc", PG_P3_MISC_SCRIPTED),
            ("pg_p3_chaos2", PG_P3_CHAOS2_SCRIPTED),
            ("pg_p3_wide_pa", PG_P3_WIDE_PA_SCRIPTED),
            ("pg_p3_mana", PG_P3_MANA_SCRIPTED),
            ("pg_p3_wide", PG_P3_WIDE_SCRIPTED),
            ("pg_p3_final", PG_P3_FINAL_SCRIPTED),
            ("pg_p4_inpool", PG_P4_INPOOL_SCRIPTED),
            ("pg_p3_ctl_pa", PG_P3_CTL_PA_SCRIPTED),
            ("pg_grow_r1_pb", PG_GROW_R1_PB_SCRIPTED),
            ("pg_grow_r1_pa", PG_GROW_R1_PA_SCRIPTED),
            ("pg_grow_r2_pc", PG_GROW_R2_PC_SCRIPTED),
            ("pg_grow_r3_pd", PG_GROW_R3_PD_SCRIPTED),
            ("pg_grow_r4_pa", PG_GROW_R4_PA_SCRIPTED),
            ("pg_grow_r10_pa", PG_GROW_R10_PA_SCRIPTED),
            ("pg_grow_r5_pb", PG_GROW_R5_PB_SCRIPTED),
            ("pg_grow_r9_pb", PG_GROW_R9_PB_SCRIPTED),
            ("pg_grow_r6_pc", PG_GROW_R6_PC_SCRIPTED),
            ("pg_grow_r7_pc", PG_GROW_R7_PC_SCRIPTED),
            ("pg_grow_r8_pd", PG_GROW_R8_PD_SCRIPTED),
            ("pg_grow_r11_pc", PG_GROW_R11_PC_SCRIPTED),
            ("pg_grow_r12_pd", PG_GROW_R12_PD_SCRIPTED),
            ("pg_grow_r13_pb", PG_GROW_R13_PB_SCRIPTED),
            ("pg_grow_r14_cs", PG_GROW_R14_CS_SCRIPTED),
            ("unban_1214", UNBAN_1214_SCRIPTED),
            ("wanted_a", WANTED_A_SCRIPTED),
            ("wanted_b", WANTED_B_SCRIPTED),
            ("wanted_c", WANTED_C_SCRIPTED),
            ("wanted_d", WANTED_D_SCRIPTED),
            ("wanted_core", WANTED_CORE_SCRIPTED),
            ("week_wa", WEEK_WA_SCRIPTED),
            ("week_wb", WEEK_WB_SCRIPTED),
            ("trc_ta", TRC_TA_SCRIPTED),
            ("trc_tb", TRC_TB_SCRIPTED),
            ("pre_pa", PRE_PA_SCRIPTED),
            ("pre_pb", PRE_PB_SCRIPTED),
            ("pre_sa", PRE_SA_SCRIPTED),
            ("pre_qb", PRE_QB_SCRIPTED),
            ("pre_rb", PRE_RB_SCRIPTED),
            ("pre_sb", PRE_SB_SCRIPTED),
            ("pre_qa", PRE_QA_SCRIPTED),
            ("pre_ra", PRE_RA_SCRIPTED),
            ("pre_rc", PRE_RC_SCRIPTED),
            ("nl_na", NL_NA_SCRIPTED),
            ("w2_l1", W2_L1_SCRIPTED),
            ("w2_l6", W2_L6_SCRIPTED),
            ("w2_l2", W2_L2_SCRIPTED),
            ("w2_l3", W2_L3_SCRIPTED),
            ("w2_l4", W2_L4_SCRIPTED),
            ("w2_l5", W2_L5_SCRIPTED),
            ("w2_l7", W2_L7_SCRIPTED),
            ("w2_l8", W2_L8_SCRIPTED),
            ("w3_l1", W3_L1_SCRIPTED),
            ("w3_l2", W3_L2_SCRIPTED),
            ("w3_l3", W3_L3_SCRIPTED),
            ("w3_l4", W3_L4_SCRIPTED),
            ("w3_l5", W3_L5_SCRIPTED),
            ("w3_l6", W3_L6_SCRIPTED),
            ("w3_l7", W3_L7_SCRIPTED),
            ("w3_l8", W3_L8_SCRIPTED),
            ("w3_l9", W3_L9_SCRIPTED),
            ("w3_l10", W3_L10_SCRIPTED),
            ("w3_l11", W3_L11_SCRIPTED),
            ("w3_l12", W3_L12_SCRIPTED),
            ("w3_l13", W3_L13_SCRIPTED),
            ("w3_l14", W3_L14_SCRIPTED),
            ("w3_l15", W3_L15_SCRIPTED),
            ("w3_l16", W3_L16_SCRIPTED),
            ("w3_d1", W3_D1_SCRIPTED),
            ("w3_d2", W3_D2_SCRIPTED),
            ("w3_d3", W3_D3_SCRIPTED),
            ("w3_d4", W3_D4_SCRIPTED),
            ("w3_d5", W3_D5_SCRIPTED),
            ("w3_d6", W3_D6_SCRIPTED),
            ("w3_d7", W3_D7_SCRIPTED),
            ("w3_d8", W3_D8_SCRIPTED),
            ("w3_d9", W3_D9_SCRIPTED),
            ("w3_d10", W3_D10_SCRIPTED),
            ("w3_d11", W3_D11_SCRIPTED),
            ("w3_d12", W3_D12_SCRIPTED),
            ("w3_d13", W3_D13_SCRIPTED),
            ("w3_d14", W3_D14_SCRIPTED),
            ("w3_d15", W3_D15_SCRIPTED),
            ("w3_d16", W3_D16_SCRIPTED),
            ("w3_s1", W3_S1_SCRIPTED),
            ("w3_s2", W3_S2_SCRIPTED),
            ("w3_s3", W3_S3_SCRIPTED),
            ("w3_s4", W3_S4_SCRIPTED),
            ("w3_s5", W3_S5_SCRIPTED),
            ("w3_s6", W3_S6_SCRIPTED),
            ("w3_s7", W3_S7_SCRIPTED),
            ("w3_s8", W3_S8_SCRIPTED),
            ("w3_s9", W3_S9_SCRIPTED),
            ("w3_s10", W3_S10_SCRIPTED),
            ("w3_s11", W3_S11_SCRIPTED),
            ("w3_s12", W3_S12_SCRIPTED),
            ("w3_s13", W3_S13_SCRIPTED),
            ("w3_s14", W3_S14_SCRIPTED),
            ("w3_s15", W3_S15_SCRIPTED),
            ("w3_s16", W3_S16_SCRIPTED),
            ("w3_s17", W3_S17_SCRIPTED),
            ("w3_s18", W3_S18_SCRIPTED),
            ("w3_s19", W3_S19_SCRIPTED),
            ("w3_s20", W3_S20_SCRIPTED),
            ("w3_s21", W3_S21_SCRIPTED),
            ("w3_s22", W3_S22_SCRIPTED),
            ("w3_s23", W3_S23_SCRIPTED),
            ("w3_s24", W3_S24_SCRIPTED),
            ("w4_u1", W4_U1_SCRIPTED),
            ("w4_u2", W4_U2_SCRIPTED),
            ("w4_u3", W4_U3_SCRIPTED),
            ("w4_u4", W4_U4_SCRIPTED),
            ("w4_u5", W4_U5_SCRIPTED),
            ("w4_u6", W4_U6_SCRIPTED),
            ("w4_u7", W4_U7_SCRIPTED),
            ("w4_u8", W4_U8_SCRIPTED),
            ("w4_u9", W4_U9_SCRIPTED),
            ("w4_u10", W4_U10_SCRIPTED),
            ("w4_u11", W4_U11_SCRIPTED),
            ("w4_u12", W4_U12_SCRIPTED),
            ("w4_u13", W4_U13_SCRIPTED),
            ("w4_u14", W4_U14_SCRIPTED),
            ("w4_u15", W4_U15_SCRIPTED),
            ("w4_u16", W4_U16_SCRIPTED),
            ("w4_u17", W4_U17_SCRIPTED),
            ("w4_u18", W4_U18_SCRIPTED),
            ("w4_u19", W4_U19_SCRIPTED),
            ("w4_u20", W4_U20_SCRIPTED),
            ("w4_c_restrict", W4_C_RESTRICT_SCRIPTED),
            ("w4_c_restrict2", W4_C_RESTRICT2_SCRIPTED),
            ("w4_c_actcost", W4_C_ACTCOST_SCRIPTED),
            ("w4_c_actcost2", W4_C_ACTCOST2_SCRIPTED),
            ("w4_c_p2", W4_C_P2_SCRIPTED),
            ("w4_c_tokens", W4_C_TOKENS_SCRIPTED),
            ("w4_c_ready4", W4_C_READY4_SCRIPTED),
            ("w4_c_p1", W4_C_P1_SCRIPTED),
            ("w4_c_dietrig", W4_C_DIETRIG_SCRIPTED),
            ("w4_c_p4", W4_C_P4_SCRIPTED),
            ("w3_tok", W3_TOK_SCRIPTED),
            ("w3_c_k", W3_C_K_SCRIPTED),
            ("w3_c_p", W3_C_P_SCRIPTED),
            ("w3_c_b", W3_C_B_SCRIPTED),
            ("w3_c_a", W3_C_A_SCRIPTED),
            ("w3_c_c", W3_C_C_SCRIPTED),
            ("w3_c_d", W3_C_D_SCRIPTED),
            ("w3_c_e", W3_C_E_SCRIPTED),
            ("w3_c_f", W3_C_F_SCRIPTED),
            ("w3_c_g", W3_C_G_SCRIPTED),
            ("w3_c_h", W3_C_H_SCRIPTED),
            ("w4_c_p5", W4_C_P5_SCRIPTED),
            ("w4_c_fromexile", W4_C_FROMEXILE_SCRIPTED),
            ("w4_c_addcost", W4_C_ADDCOST_SCRIPTED),
            ("w4_c_dmgmod", W4_C_DMGMOD_SCRIPTED),
            ("w4_c_prevent", W4_C_PREVENT_SCRIPTED),
            ("w4_c_batch", W4_C_BATCH_SCRIPTED),
            ("w4_c_p11", W4_C_P11_SCRIPTED),
            ("w4_c_dmgtrig", W4_C_DMGTRIG_SCRIPTED),
            ("w4_c_p11b", W4_C_P11B_SCRIPTED),
            ("w4_c_c2", W4_C_C2_SCRIPTED),
            ("w4_c_p5b", W4_C_P5B_SCRIPTED),
            ("w4_c_singles", W4_C_SINGLES_SCRIPTED),
            ("w4_c_tokpieces", W4_C_TOKPIECES_SCRIPTED),
            ("w4_c_copy2", W4_C_COPY2_SCRIPTED),
            ("w4_c_gypick", W4_C_GYPICK_SCRIPTED),
            ("w4_c_mana", W4_C_MANA_SCRIPTED),
            ("w4_c_becomes2", W4_C_BECOMES2_SCRIPTED),
            ("w4_c_asl", W4_C_ASL_SCRIPTED),
            ("w4_c_gyreturn", W4_C_GYRETURN_SCRIPTED),
            ("w4_c_types2", W4_C_TYPES2_SCRIPTED),
            ("w4_c_p3", W4_C_P3_SCRIPTED),
            ("w4_c_convoke", W4_C_CONVOKE_SCRIPTED),
            ("w3_tok5", W3_TOK5_SCRIPTED),
            ("w4_c_type", W4_C_TYPE_SCRIPTED),
            ("w4_c_singles2", W4_C_SINGLES2_SCRIPTED),
            ("w4_c_rest3", W4_C_REST3_SCRIPTED),
        ]
    }

    #[test]
    fn no_card_is_scripted_by_two_lanes() {
        let mut seen = std::collections::HashMap::new();
        let mut dup = vec![];
        for (lane, names) in lanes() {
            for &n in names {
                if let Some(first) = seen.insert(n, lane) {
                    dup.push(format!("{n}: {first} and {lane}"));
                }
            }
        }
        assert!(
            dup.is_empty(),
            "scripted twice (the first one wins silently): {dup:?}"
        );
    }

    #[test]
    fn no_lane_script_is_shadowed_by_the_core() {
        let shadowed: Vec<&str> = lanes()
            .into_iter()
            .flat_map(|(_, names)| names.iter().copied())
            .filter(|n| script_core(n).is_some())
            .collect();
        assert!(
            shadowed.is_empty(),
            "the core script wins over the lane's: {shadowed:?}"
        );
    }
}
