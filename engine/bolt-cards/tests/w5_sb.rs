//! Cards push 5, lane SB. Scripts in src/scripts/w5_sb.rs. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn every_lane_w5_sb_card_is_supported() {
    // Parked, one line per card:
    // Fblthp, Knows the Way: [needs:other] search for up to X basic land cards with different names (the X search and the different-names rule)
    // Flourishing Grapple: [needs:other] a two-colour target restriction ("that's red or white"); no either-colour target filter
    // Ghalta the Immovable: [needs:cost][needs:other] {X} less where X is the greatest toughness; "can attack as though they didn't have defender"; toughness damage for each creature you control
    // Grim Repriser: [needs:zone-cast][needs:other] return from graveyard with a finality counter, only if an opponent was dealt noncombat damage this turn
    // Heartwood Crafter // Soul Tether: [needs:other] mana that "can't be spent to cast spells from your hand"
    // Hexhaven Dueling Arena: [needs:other] "target creature becomes prepared" (only the source can become prepared); "attacked this turn" target
    // Jiang Yanggu, Alone: [needs:count][needs:keyword-trigger] "attacks a player alone" per creature; counters per card discarded this turn
    // Jiang Yanggu, Never Alone: [needs:other] "untap all tokens you control"
    // Kiora of Salt and Sand: [needs:branch][needs:other] "if you've activated a loyalty ability this turn"; granting a loyalty ability with a new token (8/8 blue Leviathan with hexproof)
    // Koth of the Homestead: [needs:keyword-trigger] "Whenever a Plains you control enters" (lands don't fire subtype-enters triggers)
    // Koth, the Geomancer: [needs:branch] "If that land is a Mountain, add {R}"
    // Loot, the Anomaly: [needs:other] negative power assigning combat damage as positive; sacrifice a creature or planeswalker cost
    // Marwyn, the Clearcutter: [needs:cost] "Sacrifice an artifact or land" cost
    // Marwyn, the Preserver: [needs:other] "Lands you control have hexproof" (no lands-you-control scope)
    // Precise Redaction: [needs:other] two-colour target restriction ("white or black spell")
    // Proft, Sinister Mastermind: [needs:cost] "You can't cast this spell unless there are seven or more cards in your graveyard"; discard-this-card activated ability from hand
    // Prophesied End: [needs:branch] "If it wasn't attacking, its controller draws a card"
    // Recursive Recruitment: [needs:branch][needs:count] "if this spell was cast from a graveyard", counters "for every three cards in your graveyard"
    // Refute Destiny: [needs:other] two-colour target restriction ("green or blue")
    // Rewrite Regrets: [needs:other] "target creature or planeswalker card" graveyard target (creature cards only today)
    // Ruric Thar, Magecrusher: [needs:other] hexproof "as long as they haven't dealt combat damage yet" (HasntDealtDamage counts any damage)
    // Terminal Criticism: [needs:other] two-colour target restriction ("blue or red")
    // Tetsuko Umezawa, Pursuer: [needs:keyword-trigger] "Whenever a creature an opponent controls with power or toughness 1 or less blocks"
    // Teyo, Diamondblade Mage: [needs:branch][needs:counters] a loyalty counter on the target "if it's a planeswalker" (no planeswalker check on a slot)
    // Teyo, Lightshield Expert: [needs:branch][needs:counters] as Teyo, Diamondblade Mage
    // Tinybones, Pocket Nuisance: [needs:keyword-trigger] "Whenever a player discards one or more cards"
    // Titanbones, Towering Heart: [needs:keyword-trigger] "When you discard this card"
    // Tomik, Izzet Sparkmage: [needs:other] noncombat damage plus 1 replacement to opponents and their permanents
    // Tomik, Orzhov Lawmage: [needs:other] planeswalkers' "no more than one creature can attack this planeswalker each combat"
    // Violent Echoes: [needs:count] empower Jace X, X the excess damage dealt
    // Warrior's Blades: [needs:cost] equip costing {1} less for each +1/+1 counter on its target
    // Way of the Cryomancer: [needs:copy] a granted planeswalker [−3] "when you next cast an instant or sorcery spell this turn, copy that spell" (the copy trigger lives on the source)
    // Way of the Mind Sculptor: [needs:keyword-trigger] "Whenever you activate a loyalty ability, if you removed two or more loyalty counters"
    // Way of the Paradox: [needs:keyword-trigger] "Whenever you activate a loyalty ability"
    // Whiplash Wordsmith // Vicious Verse: [needs:other] static "as long as an opponent was dealt noncombat damage this turn"
    // Winter, Tormented Loner: [needs:choice] "you may sacrifice a creature or planeswalker" (no creature-or-planeswalker sacrifice)
    // Yuriko, Blade of the Mighty: [needs:other] "During combat, players can't cast spells or activate abilities"; "attacks a player alone"
    // Budding Insurgent: [needs:branch] "If that permanent was a legendary enchantment, draw a card"
    // Compel Brutality: [needs:other] mode 2: a planeswalker deals damage equal to its loyalty
    // Graft Surgeon: [needs:counters] dies: put its counters (every kind) on up to one target creature you control
    // Icy Reception: [needs:other] "creature or legendary spell" target (no either-type spell filter)
    // Infinite Coursework: [needs:other] "It becomes unprepared" (no unprepare effect)
    // Inspired Tethermage: [needs:keyword-trigger] "Whenever you put one or more loyalty counters on a planeswalker"
    // Living Library: [needs:other] "Its owner shuffles it into their library" for a target (no plain shuffle-into-library effect)
    // Silence the Echo: [needs:cost] "sacrifice a creature or planeswalker or pay {3}"
    // Solve for Disappointment: [needs:other] "You choose a nonland permanent card from it" (ChooseDiscard takes any nonland card)
    // Sphinx's Approach: [needs:other] exile four cards named Sphinx's Approach from your graveyard as an option; any number in a deck
    // Surgical Precision: [needs:other] "creature with toughness 4 or greater" target filter
    // Surveillance Phantasm: [needs:other] "as long as you've scried or surveilled this turn" attack-with-defender static
    // Twinned Vision: [needs:branch][needs:cost] "If this spell wasn't cast from your hand"; flashback with a discard cost
    // Wrath of the Bloodmane: [needs:cost] "{1} less to cast if you control a legendary creature"
    // Beorn the Fierce: [needs:counters][needs:other] a trample counter that also makes it a Bear; "Then if you control three or more Bears, draw two"
    // Bilbo, Thief in the Night: [needs:zone-cast] "you may cast an artifact, instant, or sorcery spell from your graveyard" on attack, exiled after
    // Gandalf, Goblins' Bane // Flameshape: [needs:zone-cast] the Adventure: exile the top two face down, playable while you control a Wizard
    // Gollum, Riddle Master: [needs:choice][needs:other] choose odd or even; modes "that haven't been chosen" across triggers
    // Inside Information: [needs:zone-cast][needs:cost] play exiled opponent's cards this turn, paying life equal to mana value
    // Thorin, Mountain-king: [needs:other] attach any number of target Equipment; reflexive trigger when they become attached
    // An Unexpected Party // At the Door: [needs:token=2/2 red Dwarf creature token] At the Door's "Create X 2/2 red Dwarf creature tokens"
    // Azog, Moria's Ruin: [needs:choice][needs:count] its controller amasses Goblins X (that creature's power); draw if you controlled it
    // Balin, Loremaster: [needs:keyword-trigger] storied (enduring story); discard your hand, draw that many
    // Cantankerous Keepers: [needs:other] mill four, then put all Elf cards from among them into your hand
    // Chief Warg's Company: [needs:other] "can't attack unless you control two or more other Wolves"
    // Desert Were-Worm: [needs:keyword-trigger] "attack with creatures with total power 12 or greater for the first time each turn" with untap and an extra combat
    // Down in the Valley: [needs:other] chapter II "This Saga gains" a landfall trigger
    // Dwalin, Weaponmaster: [needs:counters] hone counters on Equipment
    // Dáin Ironfoot: [needs:other] create the Axe token "When you do, attach it to target creature you control"; each equipped attacker gains double strike
    // Elven Passage: [needs:other] "You may behold an Elf. If you do, untap that land"
    // Fíli the Pathfinder: [needs:keyword-trigger] storied (enduring story)
    // Getaway Barrel: [needs:random] a random creature card from the top thirteen
    // Glamdring, Foe-hammer // Gleam of Death: [needs:cost] instants and sorceries cost {X} less, X the equipped creature's power; Adventure mills six, instants and sorceries to hand
    // Head of the Hunt: [needs:other] replacement "If a creature an opponent controls would die, exile it instead. When you do" token
    // Kíli the Resourceful: [needs:keyword-trigger] storied (enduring story); free first equip each turn
    // Last Light of Durin's Day: [needs:counters][needs:other] quest counters on Mountain entering, then search hand and/or library for a Dragon
    // Most Decrepit Old Bird // Speak Secrets: [needs:other] the Adventure: mill four, then put an instant or sorcery card from among them into your hand
    // My Precious // Allure of Power: [needs:cost] the Adventure's additional cost "sacrifice a creature"
    // Part in Friendship: [needs:branch] reveal until a creature; battlefield if its mana value is at most your lands, else hand
    // Roads Go Ever, Ever On: [needs:other] exile two basic Plains with the Saga; return one per chapter; chapter IV "Whenever you attack this turn"
    // Settle the Wreckage: [needs:multiplayer][needs:count] exile all attackers of target player; that player may search for that many basics
    // Sting, Bilbo's Sword: [needs:counters] hone counters
    // Supper for Spiders: [needs:other] opponents' creature cards return as Food artifacts that lose other types
    // The Eagles Are Coming!: [needs:count] kicked "any number of target creatures you own"; next upkeep, a 4/4 white Bird Soldier with flying per creature returned
    // The Lord of the Eagles: [needs:cost] {X} less, X the total power of creatures you control with flying
    // The Master of Lake-town: [needs:keyword-trigger] "Whenever a player loses life, that player mills that many cards"; draw per graveyard with seven or more
    // The Misty Mountains Cold: [needs:branch][needs:token=6/6 red Dragon creature token with flying] sacrifice when four or more Treasures, then a Dragon
    // The Sackville-Bagginses: [needs:keyword-trigger][needs:cost] "Whenever you sacrifice a token"; may sacrifice another creature or artifact
    // Thranduil's Company: [needs:other] extra land each turn only while you control another Elf
    // Thranduil, the Elvenking: [needs:other] has all activated abilities of Elf cards in your graveyard
    // Through the Forest Gate: [needs:choice] look at the top twenty, any number of lands onto the battlefield tapped
    // Tom, Bert, and William: [needs:count][needs:other] draw cards equal to the sacrificed creature's power; return as a noncreature artifact
    // Beorn's Hospitality: [needs:other] becomes a Bear creature with P/T equal to your lands (no end)
    // Bifur, Melodic Rider: [needs:keyword-trigger] storied; Dwarf triggered abilities trigger an additional time
    // Bolg of the North: [needs:choice][needs:count] may sacrifice another creature; excess damage amasses Goblins X
    // Bombur, Gentle Dreamer: [needs:keyword-trigger] storied (enduring story)
    // Dreaded Bat-Cloud: [needs:cost] "{3} less to cast if a creature died this turn"
    // Dáin, Lord of the Iron Hills: [needs:keyword-trigger] storied; attack tax only with an enduring story
    // Eagle's Rescue: [needs:zone-cast] return from graveyard attached to target creature with power 1 or less
    // Galion, Elvenking's Butler: [needs:other] base power and toughness become Galion's until end of turn
    // Key to the Side-Door: [needs:cost] discard a legendary card with the same name as a legendary permanent you control
    // Lake-town Mariners // Gone Fishing: [needs:other] two targets "creatures and/or lands you control" that may not be the same object
    // Lake-town Toymaker: [needs:branch] "if you've drawn two or more cards this turn"
    // Master's Councillors: [needs:count] +2/+0 for each graveyard with seven or more cards
    // Old Fat Spider Can't See Me: [needs:other] hexproof and damage prevention "for as long as this Saga remains on the battlefield"
    // Silvan Reveler: [needs:branch] "If you discard a land card this way, put it onto the battlefield tapped"; may pay to return from graveyard on landfall
    // Sound the Trumpets: [needs:branch] "If that spell's mana value was 2 or less, recruit"
    // The Black Arrow: [needs:branch] "If a Dragon is dealt damage this way, destroy it"
    // Thorin Oakenshield: [needs:keyword-trigger] storied (enduring story)
    // Thranduil, Sindarin Liege // Silvan Rally: [needs:other] the Adventure: mill four, then up to two land cards from among them into your hand
    // Woodland Weavemaster: [needs:other] X mana of one color (X its power) restricted to Elf spells and abilities of Elf sources
    // Duskwatch Hunter: [needs:other] "can't be blocked by tokens"
    // Gandalf, Wandering Wizard: [needs:other] "Gandalf's owner shuffles him into their library"
    // Goblin Plate Mail: [needs:other] amass Goblins 1, then attach this Equipment to the amassed Army
    // Great Fierce Bee: [needs:keyword-trigger] "Whenever one or more other creatures die" (only the once-each-turn version exists)
    // Moment of Glory: [needs:branch] "If this spell was cast from a graveyard"
    // Ori, Keeper of Songs: [needs:keyword-trigger] storied (enduring story)
    // Stir Up Trouble: [needs:cost] "sacrifice an artifact or creature or pay {4}"
    // Uneasy Partings: [needs:cost] "{1} less to cast if it targets an attacking nontoken creature"
    // Vow to Erebor: [needs:branch] "If it's a Dwarf, you may attach an Equipment you control to it"
    // Óin the Brave: [needs:keyword-trigger] storied (enduring story)
    // Avengers Assemble!: [needs:branch] end step "if you attacked with a Hero this turn or a Hero entered the battlefield under your control this turn"
    // Black Widow, Super Spy: [needs:zone-cast][needs:multiplayer] that player exiles until a nonland card; counter or cast it with any mana
    // Bruce Banner // The Incredible Hulk: [needs:other] {X}{X} activated draw X; transform by activation
    // Captain America, Super-Soldier: [needs:counters] "As long as Captain America has a shield counter on him, you and other Heroes you control have hexproof"
    // Captain Marvel, Earth's Protector: [needs:keyword-trigger] power-up (no power-up in the engine)
    // Doctor Doom: [needs:other] indestructible "as long as you control an artifact creature or a Plan"
    // Earth's Mightiest Heroes: [needs:cost] teamwork (no teamwork in the engine)
    // Iron Man Armor: [needs:other] becomes a 0/0 Construct Hero artifact creature with a per-artifact bonus "if this Equipment isn't a creature"
    // Kang the Conqueror: [needs:keyword-trigger] power-up (no power-up in the engine)
    // Mjölnir, Hammer of Thor: [needs:other] equip worthy; double damage dealt by equipped creature; discard-this-card ability
    // Namor the Sub-Mariner: [needs:count] Merfolk tokens equal to the blue mana symbols in the spell's cost
    // Shang-Chi, Master of Kung Fu: [needs:other] activate creatures' abilities as though they had haste; mana for abilities of creature sources only
    // Thanos, the Mad Titan: [needs:keyword-trigger] power-up (no power-up in the engine)
    // The Coming of Galactus: [needs:token=Galactus, a legendary 16/16 black Elder Alien creature token with flying, trample, and "Whenever Galactus attacks, destroy target land."]
    // Thor, God of Thunder: [needs:zone-cast] exiled Equipment, instant or sorcery card playable until the end of your next turn
    // Tony Stark // The Invincible Iron Man: [needs:other] transform by activation
    // Alien Invasion: [needs:token=1/1 red Alien creature token with haste and "This token attacks each combat if able."][needs:counters] invasion counters
    // Ares, God of War: [needs:keyword-trigger] "Whenever an attacking creature you control dies"
    // Baron Helmut Zemo: [needs:copy] boast copies of black cards with fifteen black mana symbols
    // Castle Doom: [needs:other] mana spent only to cast an artifact spell (not abilities)
    // Cloak and Dagger, Entwined: [needs:other] exile a card from a hand or a creature until it leaves
    // Construct a Cosmic Cube: [needs:other] Plan counters; control target opponent during their next turn
    // Daredevil, Man Without Fear: [needs:other] look at the top card any time; exile top on attack, Hero check, play this turn
    // Dark Fortress: [needs:other] "{T}: Add {B} or {R}. Activate only if this land entered this turn or if you control a basic land"
    // Doom Reigns Supreme: [needs:counters][needs:zone-cast] plan counters; cast two of five exiled cards free
    // Gathering Place: [needs:other] as Dark Fortress
    // Gleaming Bastion: [needs:other] as Dark Fortress
    // Hawkeye, Master Marksman: [needs:other] pay {1} up to three times, then choose up to that many modes
    // Heroic Feast: [needs:count] "choose up to that many target creatures you control" (life gained)
    // Hidden Lair: [needs:other] as Dark Fortress
    // Ironheart, Clever Champion: [needs:cost] improvise; noncreature spells you cast have improvise
    // Loki, God of Mischief: [needs:keyword-trigger] "Whenever a player or permanent becomes the target of an ability you control"
    // Ms. Marvel, Kamala Khan: [needs:keyword-trigger] "Whenever you cast a spell that targets a creature you control"; base power equal to hand size
    // Nick Fury, Agent of S.H.I.E.L.D.: [needs:keyword-trigger] power-up (no power-up in the engine)
    // Origin of the Avengers: [needs:branch] chapter II "You may put a Hero creature card with mana value 3 or less from your hand onto the battlefield. If you don't, draw a card"
    // Quicksilver, Brash Blur: [needs:keyword-trigger] power-up (no power-up in the engine)
    // Scientist Supreme of A.I.M.: [needs:copy] copy target activated or triggered ability from an artifact source
    // Secret Invasion: [needs:copy] enchanted creature becomes a copy of the exiled creature
    // Storm, Windrider: [needs:other] "Creatures with flying can't attack you or block creatures you control"; flying to creatures your spells target
    // Super-Adaptoid: [needs:counters] keyword counters copied from another target creature
    // Super-Soldier Serum: [needs:other] "attach any number of target Equipment you control to it" on attack or block; legendary Soldier
    // Taskmaster, Mercenary Mimic: [needs:copy] becomes a copy until your next turn, except name and types
    // The Kingpin of Crime: [needs:other] may pay 2 life: toughness assigns combat damage until end of turn
    // The Mighty Thor, Jane Foster: [needs:other] exile then return "to the battlefield tapped under its owner's control"
    // The Ruinous Wrecking Crew: [needs:count] "choose up to X" modes
    // The Scarlet Witch: [needs:cost] instants and sorceries with mana value 4 or greater cost {X} less, X its power
    // The Serpent Society: [needs:other] ward "get five poison counters"; another creature with deathtouch dies trigger
    // The Super Hero Civil War: [needs:other] gain control of up to two creatures with total mana value 6 or less while the Saga remains
    // The Wondrous Wasp: [needs:other] "It loses all abilities for as long as The Wondrous Wasp remains on the battlefield"
    // Thunderbolts Conspiracy: [needs:other] return a dying Villain with a finality counter as a Hero too
    // Training Compound: [needs:other] as Dark Fortress
    // Vision Quest: [needs:other] search library and/or graveyard for an artifact creature with X counters; haste if X is 4 or more
    // Winter Soldier, Icy Assassin: [needs:zone-cast] return from graveyard with a finality counter, then may attach an Equipment
    // Wolverine, Fierce Fighter: [needs:other] damage replacement that heals all other damage already dealt to him
    // World War Hulk: [needs:zone-cast] chapter I casts the next red or green creature spell free; chapter III doubles power and toughness
    // Worlds Within Worlds: [needs:other] exile all creatures, each player puts creatures from hand, exiled cards to hands
    // Abomination, Terrifying Titan: [needs:keyword-trigger] power-up (no power-up in the engine)
    // Agent Maria Hill: [needs:cost] teamwork ("becomes tapped to pay a teamwork cost")
    // Ant-Man, Colony Commander: [needs:keyword-trigger] "Whenever you put a +1/+1 counter on a creature" (any creature, once each turn); may pay {1} reflexive
    for name in bolt_cards::scripts::W5_SB_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

/// Attacks the opponent with `attackers`, unblocked, answering with `f`, up to Main2.
fn attack_with(g: &mut Game, attackers: &[ObjId], f: impl Fn(&Game) -> Action) {
    let go = |g: &mut Game| {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    };
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        go(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        go(g);
    }
}

/// Casts mode `m` of `card`.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Seat 0 kills `victim` with a Murder.
fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// A modal trigger's mode `m`, then the targets, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            p(g)
        }
    }
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn lib_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

// ---- Batch 1 ----

#[test]
fn paradox_shaper_tucks_a_graveyard_card_and_is_prepared_at_your_upkeep() {
    let mut g = game2();
    let s = put(&mut g, 0, "Paradox Shaper // Omit Variables");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    activate(&mut g, s, 0, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Library);
    assert_eq!(g.players[0].library[0], b, "on the bottom");
    assert!(!g.is_prepared(s));
    turn_of(&mut g, 4, 1);
    assert!(!g.is_prepared(s), "not at the opponent's upkeep");
    turn_of(&mut g, 5, 0);
    assert!(g.is_prepared(s));
    let before = lib_len(&g, 0);
    act(&mut g, Action::CastOmen(s));
    settle(&mut g);
    assert_eq!(before - lib_len(&g, 0), 3, "Omit Variables mills three");
    assert!(!g.is_prepared(s));
}

#[test]
fn woodwork_prodigy_is_prepared_at_your_upkeep_and_makes_a_heartwood() {
    let mut g = game2();
    let w = put(&mut g, 0, "Woodwork Prodigy // Soul Tether");
    assert!(!g.is_prepared(w));
    turn_of(&mut g, 4, 1);
    assert!(!g.is_prepared(w));
    turn_of(&mut g, 5, 0);
    assert!(g.is_prepared(w));
    act(&mut g, Action::CastOmen(w));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Heartwood").len(), 1);
    assert!(!g.is_prepared(w));
}

#[test]
fn theorix_metamage_enters_prepared_and_flies_with_threshold() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Theorix Metamage // Omit Variables");
    cast_with(&mut g, m, first);
    assert!(g.is_prepared(m));
    assert_eq!(g.power(m), 2);
    assert!(!g.keywords(m).has(Keywords::FLYING));
    for _ in 0..4 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    act(&mut g, Action::CastOmen(m));
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), 7);
    assert_eq!(g.power(m), 3);
    assert!(g.keywords(m).has(Keywords::FLYING));
}

#[test]
fn vigorbloom_vanguard_gives_vigilance_to_creatures_with_counters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Savannah Lions");
    let v = hand(&mut g, 0, "Vigorbloom Vanguard // Seed Suture");
    cast_with(&mut g, v, first);
    assert!(g.is_prepared(v));
    assert!(!g.keywords(b).has(Keywords::VIGILANCE));
    act(&mut g, Action::CastOmen(v));
    run(&mut g, pick(t(b)));
    assert_eq!((counters(&g, b), life(&g)[0]), (1, 41));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
    assert!(!g.keywords(other).has(Keywords::VIGILANCE));
}

#[test]
fn nighthowl_pursuer_grows_only_beside_a_four_power_creature() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nighthowl Pursuer");
    attack_with(&mut g, &[n], first);
    assert_eq!(life(&g)[1], 39, "no four-power creature: 1 damage");
    turn_of(&mut g, 5, 0);
    put(&mut g, 0, "Colossal Dreadmaw");
    attack_with(&mut g, &[n], first);
    assert_eq!(life(&g)[1], 36, "+2/+2 with a Dreadmaw");
}

#[test]
fn the_chief_warg_draws_and_loses_one_only_beside_a_four_power_creature() {
    let mut g = game2();
    let w = put(&mut g, 0, "The Chief Warg");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[w], first);
    assert_eq!((hand_len(&g, 0), life(&g)), (h, vec![40, 37]));
    turn_of(&mut g, 5, 0);
    put(&mut g, 0, "Colossal Dreadmaw");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[w], first);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 1, 39));
}

#[test]
fn loot_the_nexus_adds_one_mana_for_each_different_power() {
    let mut g = game2();
    let l = put(&mut g, 0, "Loot, the Nexus");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Llanowar Elves");
    let n = g.players[0].pool.len();
    activate(&mut g, l, 0, first);
    assert_eq!(
        g.players[0].pool.len() - n,
        3,
        "powers 2, 2, 6, 1 and Loot's 2: three different"
    );
    assert!(g.obj(l).tapped);
}

// ---- Batch 2 ----

#[test]
fn fateshaper_aspirant_returns_a_legendary_card() {
    let mut g = game2();
    let legend = graveyard(&mut g, 0, "Loot, the Nexus");
    graveyard(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Fateshaper Aspirant");
    cast_with(&mut g, f, mode_then(0, t(legend)));
    assert_eq!(g.obj(legend).zone, Zone::Hand);
}

#[test]
fn fateshaper_aspirant_grows_and_protects_a_creature_until_end_of_turn() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Fateshaper Aspirant");
    cast_with(&mut g, f, mode_then(1, t(b)));
    assert_eq!(counters(&g, b), 1);
    assert!(g.keywords(b).has(Keywords::VIGILANCE) && g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(counters(&g, b), 1);
}

#[test]
fn the_astonishing_ant_man_grows_on_draws_and_cashes_counters_for_insects() {
    let mut g = game2();
    let a = put(&mut g, 0, "The Astonishing Ant-Man");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(counters(&g, a), 2);
    act(
        &mut g,
        Action::ActivateX {
            id: a,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    settle(&mut g);
    assert_eq!((tokens(&g, 0, "Insect").len(), counters(&g, a)), (2, 0));
    assert!(g.obj(a).tapped);
}

#[test]
fn agent_13_investigates_only_when_one_creature_attacks() {
    let mut g = game2();
    let a = put(&mut g, 0, "Agent 13, Sharon Carter");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    turn_of(&mut g, 5, 0);
    attack_with(&mut g, &[a, b], first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "two attackers: not alone");
}

#[test]
fn elektra_destroys_a_small_creature_of_a_non_adjacent_opponent() {
    let mut g = multi(4);
    let small = put(&mut g, 2, "Grizzly Bears");
    let big = put(&mut g, 2, "Colossal Dreadmaw");
    let mine = put(&mut g, 0, "Savannah Lions");
    let e = hand(&mut g, 0, "Elektra, Daughter of the Hand");
    act(&mut g, Action::Cast(e));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen = object_targets(g);
        }
        pick(t(small))(g)
    });
    assert!(seen.contains(&small) && !seen.contains(&big) && !seen.contains(&mine));
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    assert_eq!(g.obj(big).zone, Zone::Battlefield);
    assert_eq!(
        g.def_of(e).lp_pb.sneak,
        bolt_core::mana::ManaCost::parse("{1}{B}{B}")
    );
}

#[test]
fn hunters_axe_pumps_and_lets_you_choose_deathtouch_on_attack() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let axe = put(&mut g, 0, "Hunter's Axe");
    activate(&mut g, axe, 0, pick(t(b)));
    assert_eq!(g.power(b), 4);
    attack_with(&mut g, &[b], |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH) && !g.keywords(b).has(Keywords::TRAMPLE));
    assert_eq!(life(&g)[1], 36);
}
