//! Cards push 5, lane M. Scripts in src/scripts/w5_m.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Answers with the first of `want` that's legal now (else the first legal action).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

/// Player 0 attacks player `q` with `who`; the attack triggers are answered with `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn red_sources(g: &Game, p: usize, x: ObjId) -> usize {
    g.mana_sources(p)
        .iter()
        .filter(|(y, m)| *y == x && m.colors[3])
        .count()
}

#[test]
fn every_lane_w5_m_card_is_supported() {
    // Parked, one line per card:
    // Spring-Leaf Avenger: [needs:multiplayer] ninjutsu puts the Ninja onto the battlefield attacking the wrong player at 3+ seats (the returned creature attacked seat 2, the Ninja hit seat 1)
    // Ivory Tower: [needs:count] "the number of cards in your hand minus 4": counts can't subtract (`W3cACount::Sum` clamps each term at 0)
    // Gyre Engineer: [needs:other] "{T}: Add {G}{U}." on a creature: the two-mana source (`paid_mana`) has no summoning-sickness check
    // Horn of the Mark: [needs:multiplayer][needs:other] "two or more creatures you control attack a player": no per-defending-player attack count trigger
    // Release to the Wind: [needs:zone-cast] owner may cast the exiled card free for as long as it stays exiled
    // Turnabout: [needs:choice][needs:other] choose a card type, then tap all or untap all of that type a target player controls
    // Rowan, Scholar of Sparks // Will, Scholar of Frost: [needs:count][needs:other] MDFC planeswalker back face; "drawn three or more cards this turn" damage branch
    // Reflector Mage: [needs:other] owner can't cast spells with that name until your next turn
    // Disruptor Flute: [needs:choice][needs:other] choose a card name; tax spells and stop activated abilities by name
    // Solemnity: [needs:counters] counters can't be put on players or on artifacts, creatures, enchantments or lands
    // Sovereign Okinec Ahau: [needs:counters][needs:count] counters equal to power minus base power for each creature
    // Screaming Nemesis: [needs:other] damage equal to damage dealt to it, and "can't gain life for the rest of the game"
    // Sylvan Awakening: [needs:other] all your lands become 2/2 reach/indestructible/haste creatures until your next turn
    // Teferi, Who Slows the Sunset: [needs:other] three up-to-one targets of different types, untap yours/tap theirs; arrange top three; emblem
    // Torens, Fist of the Angels: [needs:token=1/1 green and white Human Soldier creature token with training] not a grown token
    // Sigarda, Font of Blessings: [needs:zone-cast] casting from the top of the library supports one subtype only (needs Angel or Human)
    // Kardur's Vicious Return: [needs:branch] chapter I "may sacrifice a creature. When you do" reflexive damage; chapter II each-player discard
    // Shadow Alley Denizen: [needs:keyword-trigger] "another black creature you control enters" colour filter on the trigger
    // Judith, Carnage Connoisseur: [needs:token=2/2 red Imp creature token with "When this token dies, it deals 2 damage to each opponent."] and the spell gaining deathtouch and lifelink
    // Asmodeus the Archfiend: [needs:other] draw replacement exiling face down, cards exiled with it returned with life loss
    // Phyrexian Devourer: [needs:count] counters equal to the exiled card's mana value; power-7 state trigger
    // Tinybones, Trinket Thief: [needs:branch][needs:multiplayer] "if an opponent discarded a card this turn"; each opponent with no cards in hand
    // Court of Vantress: [needs:copy][needs:branch] monarch branch, copy token of another enchantment or artifact, or become a copy
    // Transmutation Font: [needs:cost] sacrifice three artifact tokens with different names
    // Dosan the Falling Leaf: [needs:other] players can cast spells only during their own turns
    // Nevinyrral, Urborg Tyrant: [needs:other] hexproof from artifacts, creatures and enchantments; tapped Zombies per creature that died this turn
    // Tecton, Malignant Ruin: [needs:cost] fathomless descent cost reduction per permanent card in your graveyard; "another permanent" sacrifice draw
    // Astor, Bearer of Blades: [needs:cost] equip {1} for Equipment you control, crew 1 for Vehicles
    // Wrenn and Realmbreaker: [needs:other] land animation until your next turn; mill-then-pick permanent card
    // Mage Hunter: [needs:copy] trigger on an opponent copying an instant or sorcery
    // Umezawa's Jitte: [needs:counters] charge counters on any combat damage, modal remove-a-counter ability
    // Wedding Invitation: [needs:branch] lifelink only if the target is a Vampire
    // Rinoa, Angel Wing: [needs:other] return one of the attacking creatures that died, batched
    // Genesis Chamber: [needs:multiplayer][needs:other] "that creature's controller" creates the Myr, only if this is untapped
    // Dawn of a New Age: [needs:counters] hope counters per creature, remove-then-draw, sacrifice when empty
    // Andúril, Flame of the West: [needs:token=1/1 white Spirit creature token with flying] tapped (and attacking if legendary)
    // Depala, Pilot Exemplar: [needs:cost] pay {X} when tapped, reveal X and take Dwarves/Vehicles
    // Amy Rose: [needs:count] attach up to one Equipment, then +X/+0 to another attacker equal to her power
    // Lucy MacLean, Positively Armed: [needs:copy][needs:multiplayer] target player other than its controller copies a token, once each turn
    // Old Rutstein: [needs:branch][needs:token=1/1 green Insect creature token] mill a card, branch on its type (Treasure / Insect / Blood)
    // Amzu, Swarm's Hunger: [needs:counters][needs:token=1/1 black and green Insect creature token] counters equal to greatest mana value of cards that left your graveyard
    // Nowhere to Run: [needs:other] opponents' creatures targetable as though without hexproof, ward ignored
    // Unlicensed Hearse: [needs:count] P/T equal to cards exiled with it; up to two targets from a single graveyard
    // Ghost Vacuum: [needs:other] cards exiled with it return with a flying counter as 1/1 Spirits
    // Elspeth's Talent: [needs:other] Aura granting a loyalty ability; trigger on activating loyalty abilities
    // Esoteric Duplicator: [needs:copy] delayed copy token of the sacrificed artifact
    // Teferi's Talent: [needs:other] Aura granting a loyalty ability; instant-speed loyalty emblem
    // Ojer Pakpatiq, Deepest Epoch // Temple of Cyclical Time: [needs:zone-cast][needs:counters] rebound granting, time counters, transform
    // Geosurge: [needs:other] seven red mana spendable only on artifact or creature spells
    // Spider-Man, New Champion: [needs:count] damage equal to the number of cards discarded
    // Bria, Riptide Rogue: [needs:keyword-trigger] grant prowess to other creatures you control
    // Khenra Spellspear // Gitaxian Spellstalker: [needs:other] transform back face; Phyrexian-mana activation cost
    // Stormsplitter: [needs:copy] copy token of itself exiled at the next end step
    // Eluge, the Shoreless Sea: [needs:counters][needs:cost] flood counters making Islands; first instant/sorcery each turn costs less
    // The Watcher in the Water: [needs:other] draws during an opponent's turn; Tentacle tokens; Kraken sacrifice triggers
    // Spellstutter Sprite: [needs:count] counter target spell with mana value up to the number of Faeries you control
    // Candlekeep Sage: [needs:other] Background granting abilities to commander creatures you own
    // Ammit Eternal: [needs:counters] remove all -1/-1 counters from it; afflict
    // Deprive: [needs:choice] return a land as an additional spell cost: the existing return-land cost picks the land for the player
    // Curious Obsession: [needs:branch] sacrifice at end step if you didn't attack with a creature this turn
    // Wren's Run Hydra: [needs:cost] reinforce X from hand; enters with X counters
    // Ascend from Avernus: [needs:count] return all creature and planeswalker cards with mana value X or less
    // Ancient Imperiosaur: [needs:cost][needs:count] convoke, counters per creature that convoked it
    // Static Orb: [needs:other] players can't untap more than two permanents during untap
    // Murktide Regent: [needs:cost][needs:choice] delve exile choice, counters per instant/sorcery exiled with it
    // Dargo, the Shipwrecker: [needs:cost] sacrifice any number as an additional cost, reduction per permanent sacrificed this turn
    // Rogue Class: [needs:other] Class levels; face-down exile of the damaged player's top card
    // Urabrask, Heretic Praetor: [needs:zone-cast][needs:multiplayer] impulse play from exile; each opponent's draw replaced
    // Doctor Strange, Surgeon: [needs:other] double life gain; beginning-of-combat check against starting life
    // Case of the Stashed Skeleton: [needs:other] Case solve condition (no suspected Skeletons), suspect
    // Oakhollow Village: [needs:other] creature-only {G}, counters on listed subtypes that entered this turn
    // Gustcloak Savior: [needs:other] untap and remove from combat when your creature becomes blocked
    // Hall of Storm Giants: [needs:other] enters tapped if you control two or more other lands; manland with ward {3}
    // Quantum Entanglement: [needs:branch] "you may pay {1}{W}. When you do" blink on enter and end step
    // Ravenous Trap: [needs:cost] free if an opponent had three or more cards put into their graveyard this turn
    // Ivy, Gleeful Spellthief: [needs:copy] copy a spell that targets a single creature, retargeting to Ivy
    // Outlaws' Merriment: [needs:random] random token choice
    // Radagast the Brown: [needs:count] look at X equal to the creature's mana value, creature not sharing a type
    // Ultron the Annihilator: [needs:token=2/2 colorless Robot Villain artifact creature token] not grown
    // Forever Young: [needs:other] any number of target creature cards to the top of your library
    // Syr Ginger, the Meal Ender: [needs:other] keywords while an opponent controls a planeswalker
    // Zoyowa Lava-Tongue: [needs:keyword-trigger][needs:multiplayer] descended this turn; each opponent may discard or sacrifice
    // Kellan, Inquisitive Prodigy // Tail the Suspect: [needs:branch] draw if you controlled the destroyed artifact; adventure
    // Forerunner of the Empire: [needs:other] search for a Dinosaur and put it on top; 1 damage to each creature on Dinosaur enter
    // Lost in Memories: [needs:zone-cast] grant flashback to a graveyard card
    // Elephant Grass: [needs:counters] cumulative upkeep; attack tax only for nonblack creatures
    // Gandalf, Shadow's Foe: [needs:other] exile up to three target lands and return them tapped
    // Duke Ulder Ravengard: [needs:keyword-trigger][needs:multiplayer] grant myriad
    // Poetic Ingenuity: [needs:count] Treasures equal to the number of attacking Dinosaurs; once-per-turn Dinosaur token (3/1 red Dinosaur)
    // Huatli, Warrior Poet: [needs:count] divided −X damage, greatest-power life gain
    // Stensia Uprising: [needs:count][needs:branch] exactly thirteen permanents, reflexive 7 damage
    // Emrakul's Influence: [needs:other] cast trigger for Eldrazi creature spells with mana value 7 or greater
    // Signal Pest: [needs:other] can't be blocked except by creatures with flying or reach
    // Automated Artificer: [needs:other] mana spendable only on abilities or artifact spells
    // Thirst for Discovery: [needs:branch] discard two unless you discard a basic land
    // Planar Atlas: [needs:other] reveal a land from the top four onto the top; artifact mana restricted to lands' abilities
    // Plate Armor: [needs:cost] equip costs {1} less per other Equipment you control
    // Hunting Velociraptor: [needs:cost] grant prowl to Dinosaur spells
    // Mirror Shield: [needs:other] destroy a deathtouch creature that blocks or is blocked by it
    // Laughing Jasper Flint: [needs:count][needs:zone-cast] exile X of an opponent's cards and play them
    // Outrageous Robbery: [needs:zone-cast] play face-down exiled cards with any-type mana
    // Rocco, Street Chef: [needs:zone-cast][needs:multiplayer] each player plays their exiled card
    // Galvanic Relay: [needs:copy][needs:zone-cast] storm, play the exiled card next turn
    // Arcbond: [needs:other] damage redistributed to each other creature and each player
    // Nautiloid Ship: [needs:other] put a creature card exiled with this onto the battlefield
    // Deem Inferior: [needs:cost][needs:choice] reduction per card drawn this turn; owner chooses second from top or bottom
    // Bristlebud Farmer: [needs:branch] sacrifice a Food, mill three, return a permanent card
    // Smoke Bomb: [needs:other] all creatures have shroud; reflexive unblockable
    // Wedding Announcement // Wedding Festivity: [needs:counters][needs:branch] invitation counters, attacked-with-two branch, transform
    // Monk Gyatso: [needs:other] airbend
    // Vren, the Relentless: [needs:count][needs:token=1/1 black Rat creature token with "This token gets +1/+1 for each other Rat you control"] exile replacement count
    // Virtus's Maneuver: [needs:choice][needs:multiplayer] friend or foe
    // Oath of Nissa: [needs:other] spend mana as any type for planeswalker spells
    // Kasmina, Enigma Sage: [needs:other] other planeswalkers gain her loyalty abilities; Fractal token (0/0 green and blue Fractal)
    // Call the Gatewatch: [needs:other] no planeswalker-card search
    // Djeru, With Eyes Open: [needs:other] no planeswalker-card search; damage prevention to planeswalkers
    // Jace, Cunning Castaway: [needs:copy][needs:token=2/2 blue Illusion creature token with "When this token becomes the target of a spell, sacrifice it."] and copy-token-of-Jace
    // Kethis, the Hidden Hand: [needs:zone-cast] legendary cards in the graveyard become playable
    // Linvala, Shield of Sea Gate: [needs:other] full party; until your next turn lockdown
    // Caustic Bronco: [needs:count][needs:multiplayer] lose life equal to revealed card's mana value; saddle
    // Soulfire Eruption: [needs:count][needs:zone-cast] any number of targets, damage equal to exiled mana values
    // Agrus Kos, Eternal Soldier: [needs:copy] copy an ability for each other creature
    // Unwanted Remake: [needs:multiplayer][needs:other] its controller manifests dread
    // Rune-Tail, Kitsune Ascendant // Rune-Tail's Essence: [needs:other] flip cards
    // Elminster's Simulacrum: [needs:copy][needs:multiplayer] per opponent copy tokens
    // Stargaze: [needs:count] look at twice X, take X
    // Rootpath Purifier: [needs:other] lands become basic
    // Harried Dronesmith: [needs:other] haste Thopter token sacrificed at your next end step
    // Mauhúr, Uruk-hai Captain: [needs:counters] +1/+1 counter replacement for Army, Goblin or Orc
    // Widespread Brutality: [needs:count] amass then damage equal to the Army's power to each non-Army creature
    // Sauron's Ransom: [needs:choice][needs:multiplayer] an opponent separates piles; Ring tempts
    // Grim Return: [needs:other] target filter for creature cards put into a graveyard from the battlefield this turn (`put_there_this_turn` includes any origin)
    // Territory Culler: [needs:other] look at the top card on landfall, take it if creature else may mill
    // Spell Shrivel: [needs:branch] counter unless pays {4}, exile instead
    // Sunken Citadel: [needs:choice][needs:other] chosen colour; mana only for land abilities
    // Campfire: [needs:other] commanders from command zone and graveyard to hand
    // Phial of Galadriel: [needs:other] double draw with empty hand, double life gain at 5 or less
    // Lorehold Excavation: [needs:branch][needs:multiplayer] mill a card, land or not branch, each opponent damage
    // Deadly Cover-Up: [needs:cost][needs:other] collect evidence, search graveyard/hand/library for same name
    // Rite of Harmony: [needs:zone-cast][needs:other] this-turn delayed draw trigger on creature or enchantment entering; flashback
    // Baneful Omen: [needs:count][needs:multiplayer] each opponent loses life equal to revealed card's mana value
    // Felhide Spiritbinder: [needs:copy] inspired copy token that's an enchantment
    // Indebted Spirit: [needs:other] bestow Aura granting afterlife to the enchanted creature (the token goes to that creature's controller)
    // Amareth, the Lustrous: [needs:other] reveal top if it shares a card type with the entering permanent
    // Game of Chaos: [needs:random] coin flips with doubling stakes
    // Myojin of Cryptic Dreams: [needs:copy][needs:counters] indestructible counter if cast from hand; copy permanent spells
    // Tail Swipe: [needs:other] fight with a main-phase pump
    // Asinine Antics: [needs:token=Cursed Role] Role tokens attached to each opposing creature; pay-more-for-flash
    // Territorial Maro: [needs:count] P/T equal to twice the number of basic land types among your lands
    // Olinda the Oblivious: [needs:counters][needs:multiplayer] odor counters, per-opponent targets
    // Balor: [needs:multiplayer][needs:random] each mode targets a different player; random discard
    // Rakdos, the Showstopper: [needs:random] coin flip per creature
    // Souls of the Lost: [needs:count][needs:cost] discard-or-sacrifice cost; fathomless descent P/T
    for name in bolt_cards::scripts::W5_M_SCRIPTED {
        supported(name);
    }
}

#[test]
fn bloodthrone_vampire_sacrifices_a_creature_for_two_two() {
    let mut g = game2();
    let v = put(&mut g, 0, "Bloodthrone Vampire");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(v, 0, bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(pt(&g, v), (3, 3));
}

#[test]
fn catalyst_elemental_sacrifices_for_two_red() {
    let mut g = game2();
    let c = put(&mut g, 0, "Catalyst Elemental");
    assert_eq!(red_sources(&g, 0, c), 2);
}

#[test]
fn makindi_stampede_pumps_your_team_or_is_played_as_a_tapped_land() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Makindi Stampede // Makindi Mesas");
    cast_with(&mut g, m, first);
    assert_eq!((pt(&g, bears), pt(&g, theirs)), ((4, 4), (2, 2)));
    let mut g = game2();
    let m = hand(&mut g, 0, "Makindi Stampede // Makindi Mesas");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert_eq!(g.def_of(m).name, "Makindi Mesas");
    assert!(g.types_of(m).land && g.obj(m).tapped);
}

#[test]
fn cave_of_the_frost_dragon_enters_tapped_and_becomes_a_white_dragon() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cave of the Frost Dragon");
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.obj(c).tapped, "two or more other lands");
    let c = put(&mut g, 0, "Cave of the Frost Dragon");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    let t = g.types_of(c);
    assert!(t.creature && t.land);
    assert_eq!(pt(&g, c), (3, 4));
    assert!(g.keywords(c).has(Keywords::FLYING));
    assert!(g.has_subtype(c, "Dragon"));
    assert_eq!(g.colors_of(c), [true, false, false, false, false]);
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(c).creature);
}

#[test]
fn pariahs_shield_sends_damage_to_you_to_the_equipped_creature() {
    let mut g = game2();
    let shield = put(&mut g, 0, "Pariah's Shield");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(shield, 0));
    run(&mut g, want(vec![at(bears)]));
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, want(vec![Action::Target(Target::Player(0))]));
    assert_eq!(life(&g), before);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, want(vec![Action::Target(Target::Player(0))]));
    assert_eq!(life(&g)[0], before[0] - 3, "unattached: nothing redirected");
}

#[test]
fn thriss_gives_target_creature_five_five() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thriss, Nantuko Primus");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (7, 7));
    assert!(g.obj(t).tapped);
}

#[test]
fn sparring_mummy_untaps_target_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let m = hand(&mut g, 0, "Sparring Mummy");
    cast_with(&mut g, m, want(vec![at(bears)]));
    assert!(!g.obj(bears).tapped);
}

#[test]
fn adorned_pouncer_eternalizes_into_a_four_four_zombie() {
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Adorned Pouncer");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    let token = tokens(&g, 0, "Adorned Pouncer");
    assert_eq!(token.len(), 1);
    assert_eq!(pt(&g, token[0]), (4, 4));
    assert!(g.keywords(token[0]).has(Keywords::DOUBLE_STRIKE));
    assert!(g.has_subtype(token[0], "Zombie"));
    assert_eq!(zone(&g, p), Zone::Exile);
}

#[test]
fn vindictive_vampire_drains_each_opponent_when_another_creature_of_yours_dies() {
    let mut g = multi(4);
    put(&mut g, 0, "Vindictive Vampire");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(theirs)]));
    assert_eq!(life(&g), vec![40; 4], "not an opponent's creature");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(bears)]));
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

/// Casts `card`, paying its additional cost with `with` if it asks for one, answering with `f`.
fn cast_paying(g: &mut Game, card: ObjId, with: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = if can(g, Action::CastWith(card, with)) {
        Action::CastWith(card, with)
    } else {
        Action::Cast(card)
    };
    act(g, a);
    run(g, f);
}

#[test]
fn basilica_screecher_extorts_each_opponent() {
    let mut g = multi(4);
    put(&mut g, 0, "Basilica Screecher");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(life(&g), vec![43, 39, 39, 39]);
}

#[test]
fn monastery_swiftspear_has_prowess() {
    let mut g = game2();
    let m = put(&mut g, 0, "Monastery Swiftspear");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, want(vec![at(bears)]));
    assert_eq!(pt(&g, m), (2, 3));
}

#[test]
fn holy_day_prevents_combat_damage() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Holy Day");
    cast_with(&mut g, h, first);
    attack(&mut g, &[bears], 1, first);
    to_main2(&mut g);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn angelsong_prevents_combat_damage_and_lull_cycles() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Angelsong");
    cast_with(&mut g, a, first);
    attack(&mut g, &[bears], 1, first);
    to_main2(&mut g);
    assert_eq!(life(&g), vec![40, 40]);
    let mut g = game2();
    let l = hand(&mut g, 0, "Lull");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!((zone(&g, l), hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn great_teachers_decree_pumps_your_team_and_rebounds() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Great Teacher's Decree");
    cast_with(&mut g, c, first);
    assert_eq!((pt(&g, bears), pt(&g, theirs)), ((4, 3), (2, 2)));
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn planar_cleansing_destroys_all_nonland_permanents() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sisay's Ring");
    let lands = g.permanents(0).count() - 1;
    let c = hand(&mut g, 0, "Planar Cleansing");
    cast_with(&mut g, c, first);
    assert_eq!(
        (zone(&g, bears), zone(&g, ring)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.permanents(0).count(), lands);
}

#[test]
fn peek_targets_a_player_and_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Peek");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![Action::Target(Target::Player(1))]));
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn judges_familiar_counters_an_instant_or_sorcery_unless_paid() {
    let mut g = game2();
    let f = put(&mut g, 0, "Judge's Familiar");
    let div = hand(&mut g, 0, "Divination");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, want(vec![at(div), Action::No]));
    assert_eq!((zone(&g, div), zone(&g, f)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(hand_len(&g, 0), n - 1, "countered: no cards drawn");
}

#[test]
fn kindly_customer_draws_on_entering() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Kindly Customer");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn feather_of_flight_draws_and_gives_plus_one_and_flying() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Feather of Flight");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (3, 2));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn fishliver_oil_gives_islandwalk() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fishliver Oil");
    cast_with(&mut g, c, want(vec![at(bears)]));
    assert!(g.keywords(bears).has(Keywords::ISLANDWALK));
}

#[test]
fn archon_of_absolution_has_protection_from_white_and_taxes_attacks() {
    let mut g = game2();
    let archon = put(&mut g, 1, "Archon of Absolution");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.attack_tax(1, false), 1);
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    act(&mut g, Action::Cast(swords));
    let offered = object_targets(&g);
    assert!(!offered.contains(&archon) && offered.contains(&bears));
}

#[test]
fn insolent_neonate_discards_and_sacrifices_to_draw() {
    let mut g = game2();
    let m = put(&mut g, 0, "Insolent Neonate");
    let n = hand_len(&g, 0);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(y, 0) | Action::ActivateWith(y, 0, _) if y == m))
        .expect("a card to discard");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn sisays_ring_taps_for_two_colorless() {
    let mut g = game2();
    let r = put(&mut g, 0, "Sisay's Ring");
    let n = g
        .mana_sources(0)
        .iter()
        .filter(|(y, m)| *y == r && m.colorless)
        .count();
    assert_eq!(n, 2);
}

#[test]
fn costly_plunder_sacrifices_and_draws_two() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Costly Plunder");
    let n = hand_len(&g, 0);
    cast_paying(&mut g, c, bears, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn final_vengeance_sacrifices_and_exiles_target_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Final Vengeance");
    cast_paying(&mut g, c, mine, want(vec![at(theirs)]));
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Graveyard, Zone::Exile));
}

#[test]
fn shambling_shell_sacrifices_for_a_counter() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shambling Shell");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!((zone(&g, s), pt(&g, bears)), (Zone::Graveyard, (3, 3)));
}

#[test]
fn spike_weaver_moves_counters_and_prevents_combat_damage() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Spike Weaver");
    cast_with(&mut g, w, first);
    assert_eq!(pt(&g, w), (3, 3));
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!((pt(&g, w), pt(&g, bears)), ((2, 2), (3, 3)));
    act(&mut g, Action::Activate(w, 1));
    settle(&mut g);
    assert_eq!(pt(&g, w), (1, 1));
    attack(&mut g, &[bears], 1, first);
    to_main2(&mut g);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn leonin_abunas_gives_your_artifacts_hexproof() {
    let mut g = game2();
    put(&mut g, 0, "Leonin Abunas");
    let mine = put(&mut g, 0, "Sisay's Ring");
    let theirs = put(&mut g, 1, "Sisay's Ring");
    assert!(g.keywords(mine).has(Keywords::HEXPROOF));
    assert!(!g.keywords(theirs).has(Keywords::HEXPROOF));
}

#[test]
fn street_riot_pumps_your_creatures_on_your_turn() {
    let mut g = game2();
    put(&mut g, 0, "Street Riot");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, bears), (3, 2));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bears), (2, 2));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn time_of_need_finds_a_legendary_creature() {
    let mut g = game2();
    let t = g.add_card(0, cid("Thriss, Nantuko Primus"), Zone::Library);
    let c = hand(&mut g, 0, "Time of Need");
    cast_with(&mut g, c, want(vec![Action::Pick(t)]));
    assert_eq!(zone(&g, t), Zone::Hand);
}

#[test]
fn wirewood_herald_finds_an_elf_when_it_dies() {
    let mut g = game2();
    let h = put(&mut g, 0, "Wirewood Herald");
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(h), Action::Yes, Action::Pick(elf)]));
    assert_eq!(zone(&g, elf), Zone::Hand);
}

#[test]
fn reki_draws_on_legendary_spells() {
    let mut g = game2();
    put(&mut g, 0, "Reki, the History of Kamigawa");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    cast_with(&mut g, bears, first);
    assert_eq!(hand_len(&g, 0), n - 1, "not legendary");
    let t = hand(&mut g, 0, "Thriss, Nantuko Primus");
    cast_with(&mut g, t, first);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn deduce_draws_and_investigates() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Deduce");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn shadow_rift_gives_shadow_and_draws() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shadow Rift");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(bears)]));
    assert!(g.keywords(bears).has(Keywords::SHADOW));
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn words_of_wisdom_draws_two_and_each_other_player_one() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Words of Wisdom");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![before[0] + 1, before[1] + 1, before[2] + 1, before[3] + 1]
    );
}

#[test]
fn raise_the_alarm_makes_two_white_soldiers() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Raise the Alarm");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 2);
    assert_eq!(pt(&g, s[0]), (1, 1));
    assert_eq!(g.colors_of(s[0]), [true, false, false, false, false]);
}

#[test]
fn call_of_the_conclave_makes_a_green_centaur() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Call of the Conclave");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Centaur");
    assert_eq!(s.len(), 1);
    assert_eq!(pt(&g, s[0]), (3, 3));
    assert_eq!(g.colors_of(s[0]), [false, false, false, false, true]);
}

#[test]
fn vinereap_mentor_makes_food_on_entering_and_dying() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Vinereap Mentor");
    cast_with(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(m)]));
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
}

fn scried(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Scry")
}

/// Taps `n` of player `p`'s lands named `land`.
fn tap_n(g: &mut Game, p: usize, land: &str, n: usize) {
    for x in named(g, p, land).into_iter().take(n) {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn to_end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::Priority(_))
    });
    run(g, first);
}

#[test]
fn ajani_counters_two_different_creatures_reanimates_small_and_makes_cats() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Ajani, Adversary of Tyrants");
    cast_with(&mut g, a, first);
    let b1 = put(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Loyalty(a, 0));
    act(&mut g, at(b1));
    assert!(!object_targets(&g).contains(&b1), "two different creatures");
    act(&mut g, at(b2));
    settle(&mut g);
    assert_eq!((pt(&g, b1), pt(&g, b2)), ((3, 3), (3, 3)));
    let mut g = game2();
    let a = hand(&mut g, 0, "Ajani, Adversary of Tyrants");
    cast_with(&mut g, a, first);
    let elves = graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Loyalty(a, 1));
    assert_eq!(object_targets(&g), vec![elves], "mana value 2 or less");
    run(&mut g, first);
    assert_eq!(zone(&g, elves), Zone::Battlefield);
    let mut g = game2();
    let a = hand(&mut g, 0, "Ajani, Adversary of Tyrants");
    cast_with(&mut g, a, first);
    g.objects[a.0 as usize].loyalty = 7;
    act(&mut g, Action::Loyalty(a, 2));
    settle(&mut g);
    to_end_step(&mut g);
    let cats = tokens(&g, 0, "Cat");
    assert_eq!(cats.len(), 3);
    assert!(g.keywords(cats[0]).has(Keywords::LIFELINK));
    assert_eq!(g.colors_of(cats[0]), [true, false, false, false, false]);
}

#[test]
fn doombot_harbinger_mills_and_trades_itself_for_a_creature_card() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Doombot Harbinger");
    let yard = g.players[0].graveyard.len();
    cast_with(&mut g, h, yes_or_first);
    assert_eq!(g.players[0].graveyard.len(), yard + 4);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(h), Action::Yes, at(bears)]));
    assert_eq!((zone(&g, h), zone(&g, bears)), (Zone::Exile, Zone::Hand));
}

#[test]
fn vogar_grows_only_on_your_turn_and_draws_for_its_counters() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vogar, Necropolis Tyrant");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(theirs)]));
    assert_eq!(pt(&g, v), (5, 5));
    turn_of(&mut g, 4, 1);
    let other = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 1, "Murder");
    cast_with(&mut g, murder, want(vec![at(other)]));
    assert_eq!(pt(&g, v), (5, 5), "not during your turn");
    let n = hand_len(&g, 0);
    let murder = hand(&mut g, 1, "Murder");
    cast_with(&mut g, murder, want(vec![at(v)]));
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn twinferno_copies_the_next_spell_or_gives_double_strike() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Twinferno");
    act(&mut g, Action::CastModal(t, 0));
    run(&mut g, first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, want(vec![Action::Target(Target::Player(1))]));
    assert_eq!(life(&g), vec![40, 34]);
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Twinferno");
    act(&mut g, Action::CastModal(t, 1));
    assert_eq!(object_targets(&g), vec![bears], "a creature you control");
    run(&mut g, first);
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn dragons_desire_adds_red_for_each_opponents_artifact() {
    let mut g = multi(4);
    put(&mut g, 0, "Sisay's Ring");
    put(&mut g, 1, "Sisay's Ring");
    put(&mut g, 1, "Sisay's Ring");
    put(&mut g, 3, "Sisay's Ring");
    let c = hand(&mut g, 0, "Dragon's Desire");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn lapis_orb_scries_two_when_its_mana_casts_a_dragon() {
    let mut g = game2();
    tap_n(&mut g, 0, "Island", 4);
    put(&mut g, 0, "Lapis Orb of Dragonkind");
    let kite = hand(&mut g, 0, "Deceptive Frostkite");
    let mut saw = false;
    cast_with(&mut g, kite, |g: &Game| {
        saw |= scried(g);
        first(g)
    });
    assert!(saw, "scry 2");
    assert_eq!(zone(&g, kite), Zone::Battlefield);
}

#[test]
fn valgavoths_faithful_sacrifices_to_reanimate() {
    let mut g = game2();
    let f = put(&mut g, 0, "Valgavoth's Faithful");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(
        (zone(&g, f), zone(&g, bears)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn reclaim_puts_a_card_on_top_of_your_library() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Reclaim");
    cast_with(&mut g, c, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Library);
    let n = hand_len(&g, 0);
    let opt = hand(&mut g, 0, "Divination");
    cast_with(&mut g, opt, first);
    assert_eq!(
        (hand_len(&g, 0), zone(&g, bears)),
        (n + 2, Zone::Hand),
        "drawn first"
    );
}

#[test]
fn honor_the_fallen_exiles_creature_cards_and_gains_for_each() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 1, "Grizzly Bears");
    let b = graveyard(&mut g, 2, "Llanowar Elves");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Honor the Fallen");
    cast_with(&mut g, c, first);
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, bolt)),
        (Zone::Exile, Zone::Exile, Zone::Graveyard)
    );
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn lightning_rig_crew_pings_each_opponent_and_untaps_on_pirates() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Lightning-Rig Crew");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert!(g.obj(c).tapped);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(g.obj(c).tapped, "not a Pirate");
    let pirate = hand(&mut g, 0, "Spectral Sailor");
    cast_with(&mut g, pirate, first);
    assert!(!g.obj(c).tapped);
}

#[test]
fn priest_of_urabrask_adds_three_red() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Priest of Urabrask");
    cast_with(&mut g, p, first);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn reverent_hoplite_makes_soldiers_for_devotion_to_white() {
    let mut g = game2();
    put(&mut g, 0, "Serra Angel");
    let h = hand(&mut g, 0, "Reverent Hoplite");
    cast_with(&mut g, h, first);
    let made = g.permanents(0).filter(|&x| g.is_token(x)).collect::<Vec<_>>();
    assert_eq!(made.len(), 3, "Serra Angel's two and the Hoplite's one");
    assert!(g.has_subtype(made[0], "Soldier") && g.has_subtype(made[0], "Human"));
    assert_eq!(g.colors_of(made[0]), [true, false, false, false, false]);
}

#[test]
fn fuel_for_the_cause_counters_and_proliferates() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Spike Weaver");
    cast_with(&mut g, w, first);
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    let fuel = hand(&mut g, 0, "Fuel for the Cause");
    act(&mut g, Action::Cast(fuel));
    run(&mut g, want(vec![at(div), at(w), Action::Pick(w), Action::Yes]));
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(pt(&g, w), (4, 4), "proliferated");
}

#[test]
fn burning_prophet_grows_and_scries_on_noncreature_spells() {
    let mut g = game2();
    let p = put(&mut g, 0, "Burning Prophet");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Giant Growth");
    let mut saw = false;
    cast_with(&mut g, growth, |g: &Game| {
        saw |= scried(g);
        want(vec![at(bears)])(g)
    });
    assert!(saw);
    assert_eq!(pt(&g, p), (2, 3));
}

#[test]
fn vastwood_fortification_adds_a_counter_or_is_a_tapped_land() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vastwood Fortification // Vastwood Thicket");
    cast_with(&mut g, v, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (3, 3));
    let mut g = game2();
    let v = hand(&mut g, 0, "Vastwood Fortification // Vastwood Thicket");
    act(&mut g, Action::PlayLand(v));
    settle(&mut g);
    assert_eq!(g.def_of(v).name, "Vastwood Thicket");
    assert!(g.obj(v).tapped);
}

#[test]
fn radiant_counts_other_fliers_on_the_battlefield() {
    let mut g = game2();
    let r = put(&mut g, 0, "Radiant, Archangel");
    put(&mut g, 1, "Serra Angel");
    put(&mut g, 0, "Judge's Familiar");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, r), (5, 5));
}

#[test]
fn crawl_from_the_cellar_returns_a_creature_card_and_feeds_a_zombie() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let shell = put(&mut g, 0, "Shambling Shell");
    let c = hand(&mut g, 0, "Crawl from the Cellar");
    cast_with(&mut g, c, want(vec![at(bears), at(shell)]));
    assert_eq!((zone(&g, bears), pt(&g, shell)), (Zone::Hand, (4, 2)));
}

#[test]
fn lethal_protection_destroys_and_returns_a_creature_card() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let elves = graveyard(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Lethal Protection");
    cast_with(&mut g, c, want(vec![at(theirs), at(elves)]));
    assert_eq!((zone(&g, theirs), zone(&g, elves)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn essence_capture_counters_a_creature_spell_and_grows_yours() {
    let mut g = game2();
    let t = put(&mut g, 0, "Grizzly Bears");
    let bears = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(bears));
    let c = hand(&mut g, 0, "Essence Capture");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(bears), at(t)]));
    assert_eq!((zone(&g, bears), pt(&g, t)), (Zone::Graveyard, (3, 3)));
}

#[test]
fn muster_the_departed_makes_a_spirit_and_populates_with_morbid() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Muster the Departed");
    cast_with(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
    to_end_step(&mut g);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1, "nothing died");
    turn_of(&mut g, 5, 0);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(bears)]));
    to_end_step(&mut g);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
}

/// The first legal way to activate ability `n` of `x` (with or without a chosen cost object).
fn activation(g: &Game, x: ObjId, n: usize) -> Action {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(y, m) | Action::ActivateWith(y, m, _) if y == x && m == n))
        .expect("activatable")
}

#[test]
fn bramblewood_paragon_grows_other_warriors_and_gives_them_trample() {
    let mut g = game2();
    let first_one = put(&mut g, 0, "Bramblewood Paragon");
    let other = hand(&mut g, 0, "Bramblewood Paragon");
    cast_with(&mut g, other, first);
    assert_eq!((pt(&g, first_one), pt(&g, other)), ((2, 2), (3, 3)));
    assert!(g.keywords(other).has(Keywords::TRAMPLE));
    assert!(!g.keywords(first_one).has(Keywords::TRAMPLE));
}

#[test]
fn oliphaunt_pumps_another_attacker_and_mountaincycles() {
    let mut g = game2();
    let o = put(&mut g, 0, "Oliphaunt");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[o], 1, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (4, 2));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    let mut g = game2();
    let m = g.add_card(0, cid("Mountain"), Zone::Library);
    let o = hand(&mut g, 0, "Oliphaunt");
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, want(vec![Action::Pick(m)]));
    assert_eq!((zone(&g, o), zone(&g, m)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn polyraptor_copies_itself_when_dealt_damage() {
    let mut g = game2();
    let p = put(&mut g, 0, "Polyraptor");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(p)]));
    assert_eq!(named(&g, 0, "Polyraptor").len(), 2);
    assert_eq!(tokens(&g, 0, "Polyraptor").len(), 1);
}

#[test]
fn restless_fortress_animates_and_drains_the_defending_player() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Restless Fortress");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(pt(&g, f), (1, 4));
    assert_eq!(g.colors_of(f), [true, false, true, false, false]);
    assert!(g.has_subtype(f, "Nightmare"));
    attack(&mut g, &[f], 2, first);
    to_main2(&mut g);
    assert_eq!(life(&g), vec![42, 40, 37, 40]);
}

#[test]
fn riddle_gate_gargoyle_pays_energy_for_lifelink_when_you_attack() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let garg = hand(&mut g, 0, "Riddle Gate Gargoyle");
    cast_with(&mut g, garg, first);
    attack(&mut g, &[bears], 1, want(vec![Action::Yes, at(bears)]));
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
    to_main2(&mut g);
    assert_eq!(life(&g), vec![42, 38]);
}

#[test]
fn tezzeret_makes_thopters_draws_by_artifacts_and_fetches_from_his_emblem() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tezzeret, Artifice Master");
    cast_with(&mut g, t, first);
    act(&mut g, Action::Loyalty(t, 0));
    settle(&mut g);
    let thopters = tokens(&g, 0, "Thopter");
    assert_eq!(thopters.len(), 1);
    assert!(g.keywords(thopters[0]).has(Keywords::FLYING));
    for (rings, drawn) in [(2, 1), (3, 2)] {
        let mut g = game2();
        for _ in 0..rings {
            put(&mut g, 0, "Sisay's Ring");
        }
        let t = hand(&mut g, 0, "Tezzeret, Artifice Master");
        cast_with(&mut g, t, first);
        let n = hand_len(&g, 0);
        act(&mut g, Action::Loyalty(t, 1));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), n + drawn, "{rings} other artifacts");
    }
    let mut g = game2();
    let ring = g.add_card(0, cid("Sisay's Ring"), Zone::Library);
    let t = hand(&mut g, 0, "Tezzeret, Artifice Master");
    cast_with(&mut g, t, first);
    g.objects[t.0 as usize].loyalty = 9;
    act(&mut g, Action::Loyalty(t, 2));
    settle(&mut g);
    advance(&mut g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::Priority(_))
    });
    run(&mut g, want(vec![Action::Pick(ring)]));
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

#[test]
fn calciform_pools_stores_and_releases_white_or_blue() {
    let mut g = game2();
    let l = put(&mut g, 0, "Calciform Pools");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    let d = g.def_of(l);
    assert_eq!(d.activated.len(), 11);
    assert_eq!(d.activated[3].remove_kind_counters, 3);
    assert!(d.activated[1]
        .ability
        .effects
        .iter()
        .all(|e| *e == bolt_core::Effect::AddManaEither(bolt_core::Color::White, bolt_core::Color::Blue)));
}

#[test]
fn greta_makes_food_and_eats_it() {
    let mut g = game2();
    let greta = hand(&mut g, 0, "Greta, Sweettooth Scourge");
    cast_with(&mut g, greta, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = activation(&g, greta, 0);
    act(&mut g, a);
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(tokens(&g, 0, "Food").is_empty());
    let f = hand(&mut g, 0, "Vinereap Mentor");
    cast_with(&mut g, f, first);
    let n = hand_len(&g, 0);
    let a = activation(&g, greta, 1);
    act(&mut g, a);
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (n + 1, 39));
}

#[test]
fn deadeye_harpooner_destroys_a_tapped_creature_with_revolt() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let h = hand(&mut g, 0, "Deadeye Harpooner");
    cast_with(&mut g, h, first);
    assert_eq!(zone(&g, theirs), Zone::Battlefield, "no revolt");
    let neo = put(&mut g, 0, "Insolent Neonate");
    let a = activation(&g, neo, 0);
    act(&mut g, a);
    settle(&mut g);
    let h = hand(&mut g, 0, "Deadeye Harpooner");
    cast_with(&mut g, h, want(vec![at(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
}

#[test]
fn genesis_pays_from_the_graveyard_to_return_a_creature_card() {
    let mut g = game2();
    graveyard(&mut g, 0, "Genesis");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!((g.turn, g.active), (5, 0));
    run(&mut g, want(vec![at(bears), Action::Yes]));
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn mortuary_puts_your_dead_creatures_on_top_of_your_library() {
    let mut g = game2();
    put(&mut g, 0, "Mortuary");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(bears)]));
    assert_eq!(g.players[0].library.last(), Some(&bears));
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "only yours");
}

#[test]
fn glimpse_the_core_fetches_a_tapped_forest_or_returns_a_cave() {
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Glimpse the Core");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, want(vec![Action::Pick(forest)]));
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert!(g.obj(forest).tapped);
    let mut g = game2();
    let cave = graveyard(&mut g, 0, "Sunken Citadel");
    graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Glimpse the Core");
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), vec![cave], "a Cave card");
    run(&mut g, first);
    assert_eq!(zone(&g, cave), Zone::Battlefield);
    assert!(g.obj(cave).tapped);
}

#[test]
fn tough_cookie_makes_food_animates_artifacts_and_is_eaten() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tough Cookie");
    cast_with(&mut g, c, first);
    let food = tokens(&g, 0, "Food")[0];
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(
        object_targets(&g),
        vec![food],
        "a noncreature artifact you control"
    );
    run(&mut g, first);
    assert!(g.types_of(food).creature);
    assert_eq!(pt(&g, food), (4, 4));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(food).creature);
    let old = put(&mut g, 0, "Tough Cookie");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(old, 1));
    settle(&mut g);
    assert_eq!((zone(&g, old), life(&g)[0]), (Zone::Graveyard, 43));
}

#[test]
fn in_the_trenches_anthems_and_exiles_once() {
    let mut g = game2();
    let t = put(&mut g, 0, "In the Trenches");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Llanowar Elves");
    assert_eq!(pt(&g, bears), (3, 3));
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, want(vec![at(a)]));
    assert_eq!(zone(&g, a), Zone::Exile);
    assert!(!can(&g, Action::Activate(t, 0)), "only once");
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn ratchet_bomb_destroys_nonland_permanents_with_its_counter_count() {
    let mut g = game2();
    let b = put(&mut g, 0, "Ratchet Bomb");
    for _ in 0..2 {
        act(&mut g, Action::Activate(b, 0));
        settle(&mut g);
        g.objects[b.0 as usize].tapped = false;
    }
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let ring = put(&mut g, 1, "Sisay's Ring");
    act(&mut g, Action::Activate(b, 1));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(
        (zone(&g, bears), zone(&g, elves), zone(&g, ring)),
        (Zone::Graveyard, Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn explore_the_underdark_fetches_two_tapped_lands_and_takes_the_initiative() {
    let mut g = game2();
    let f1 = g.add_card(0, cid("Forest"), Zone::Library);
    let f2 = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Explore the Underdark");
    cast_with(&mut g, c, want(vec![Action::Pick(f1), Action::Pick(f2)]));
    assert_eq!(
        (zone(&g, f1), zone(&g, f2)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(g.obj(f1).tapped && g.obj(f2).tapped);
}

#[test]
fn tolarian_kraken_pays_to_tap_or_untap_when_you_draw() {
    let mut g = game2();
    put(&mut g, 0, "Tolarian Kraken");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let peek = hand(&mut g, 0, "Peek");
    cast_with(
        &mut g,
        peek,
        want(vec![Action::Target(Target::Player(1)), Action::Yes, at(bears)]),
    );
    assert!(g.obj(bears).tapped);
}

#[test]
fn terror_of_towashi_pays_to_reanimate_a_phyrexian() {
    let mut g = game2();
    let t = put(&mut g, 0, "Terror of Towashi");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[t], 1, want(vec![Action::Yes, at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(g.has_subtype(bears, "Phyrexian") && g.has_subtype(bears, "Bear"));
}

#[test]
fn unseal_the_necropolis_mills_every_player_and_returns_up_to_two_creature_cards() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Llanowar Elves");
    let c = graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Shock");
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let u = hand(&mut g, 0, "Unseal the Necropolis");
    cast_with(&mut g, u, want(vec![Action::Pick(a), Action::Pick(c)]));
    for p in 0..4 {
        assert_eq!(g.players[p].library.len(), libs[p] - 3, "seat {p} milled");
    }
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, c)),
        (Zone::Hand, Zone::Graveyard, Zone::Hand)
    );
}
