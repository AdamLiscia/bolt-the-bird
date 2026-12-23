//! Cards push 4, lane PC3. Scripts in src/scripts/w4_pc3.rs. Helpers copied from handoff/push4/test_helpers.rs.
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
            // A goaded creature has to attack: then its first legal attack.
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Passes until seat `p` has priority, this turn.
fn priority_to(g: &mut Game, p: usize) {
    let turn = g.turn;
    while g.pending != Pending::Priority(p) {
        assert_eq!(g.turn, turn);
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_lane_w4_pc3_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC3_SCRIPTED {
        supported(name);
    }
    // Ready once an engine lane is merged:
    // Order of Sacred Dusk: [needs:other] ready once merged: lane p2 ("Other Vampires you control have exalted")
    // Dusk Legion Sergeant: [needs:other] ready once merged: lane p2 ("Each nontoken Vampire creature you control gains persist until end of turn")
    // Giant Inheritance: [needs:other] ready once merged: lane p2 (enchanted creature has "Whenever this creature attacks, create a Monster Role token attached to up to one target attacking creature")
    // Parked:
    // Broadside Bombardiers: [needs:other] boast, "Activate only if this creature attacked this turn": no such condition on an activated ability (the cost and the damage are there); Birgi's "can boast twice" would need it too
    // Veiled Ascension: [needs:counters][needs:other] "Face-down creatures you control enter with a flying counter on them" and "put a flying counter on each face-down creature you control": no flying counter for face-down creatures, as they enter or as a group
    // Whispering Snitch: [needs:keyword-trigger] "Whenever you surveil for the first time each turn": the surveil triggers there are fire every time or count scry too
    // Arm-Mounted Anchor: [needs:choice][needs:cost] "discard two cards unless you discard a Pirate card" (only the unless-a-creature version exists), and an equip that "costs {2} less to activate if you have one or fewer cards in hand"
    // Azure Fleet Admiral: [needs:other] "can't be blocked by creatures the monarch controls"
    // Departed Deckhand: [needs:other] "can't be blocked except by Spirits", as a static and until end of turn on another creature
    // Merchant Raiders: [needs:other] "doesn't untap during its controller's untap step for as long as you control this creature" on a target
    // Oathsworn Vampire: [needs:zone-cast] "You may cast this card from your graveyard if you gained life this turn"
    // Redemption Choir: [needs:branch] coven, "if you control three or more creatures with different powers", as a trigger's condition; also returning an Aura card, which would enter attached to nothing
    // Adipose Offspring: [needs:cost][needs:count][needs:token=2/2 W Alien] emerge, and X tokens "where X is the sacrificed creature's toughness"
    // Bigger on the Inside: [needs:zone-cast][needs:other] "Target player adds two mana of any one color. The next spell they cast this turn has cascade", granted to the enchanted permanent
    // Clockwork Droid: [needs:other] "You may exert this creature as it attacks": the effects that exert the source also untap your other creatures or add mana
    // Coward // Killer: [needs:counters][needs:choice] "Time travel"
    // Cybermat: [needs:keyword-trigger][needs:count] skulk, +X/+0 for "the number of attacking artifact creatures", and `When::AttacksAndIsntBlocked` doesn't happen when it attacks a planeswalker
    // Don't Blink: [needs:other] "if one or more creatures would enter from exile or after being cast from exile, their owners shuffle them into their libraries instead"
    // Donna Noble: [needs:keyword-trigger] "Whenever Donna Noble or a creature it's paired with is dealt damage": nothing watches a soulbond partner's damage
    // Exterminate!: [needs:cost] "Replicate—Tap an untapped Dalek you control": replicate is paid with mana only
    // Flatline: [needs:other] "Creatures your opponents control have base power and toughness 0/1 until end of turn", keeping their abilities
    // Frost Fair Lure Fish: [needs:other] "Fish you control ... can't be blocked by Humans"
    // Fugitive of the Judoon: [needs:token=1/1 W Human with ward {2}][needs:token=4/4 W Alien Rhino][needs:choice] "You may exile a Human you control and an artifact you control. If you do, search ..."
    // Heaven Sent: [needs:branch][needs:zone-cast] "if an opponent has 0 or less life, draw seven cards. Otherwise, exile this Saga and you may cast it this turn"
    // Idris, Soul of the TARDIS: [needs:copy] "has all activated and triggered abilities of the exiled card and gets +X/+X, where X is the exiled card's mana value"
    // Impending Flux: [needs:count] "1 plus the number of spells you've cast from anywhere other than your hand this turn"
    // Jo Grant: [needs:other] "Each historic card in your hand has cycling {2}{W}"
    // Judoon Enforcers: [needs:other] "No more than one creature can attack you each combat"
    // Lunar Hatchling: [needs:cost] "Escape—{4}{G}{U}, Exile a land you control, Exile five other cards from your graveyard"
    // Me, the Immortal: [needs:choice][needs:counters][needs:zone-cast] "your choice of a +1/+1, first strike, vigilance, or menace counter", "Counters remain on Me as it moves", and casting it from the graveyard by discarding two cards
    // Ominous Cemetery: [needs:other] "Target creature's owner shuffles it into their library": the only such effect (`ChaosWarp`) also reveals the top card
    // Regenerations Restored: [needs:keyword-trigger][needs:branch] "Whenever one or more time counters are removed from this enchantment", then "if this enchantment has no time counters on it, exile it. When you do, take an extra turn"
    // Renegade Silent: [needs:other] "This creature phases out": phasing out takes only target slots or all your permanents
    // Reverse the Polarity: [needs:other] "Counter all other spells" and "Switch each creature's power and toughness until end of turn"
    // River Song: [needs:other][needs:keyword-trigger] "You draw cards from the bottom of your library", and "Whenever an opponent scries, surveils, or searches their library"
    // Rotating Fireplace: [needs:counters][needs:choice] "Time travel"
    // Ryan Sinclair: [needs:zone-cast] "exile cards ... until you exile a nonland card. You may cast the exiled card without paying its mana cost if it's a spell with mana value less than or equal to Ryan's power"
    // Sally Sparrow: [needs:other] "You may cast creature spells as though they had flash" for you only, and "one or more other creatures you control leave" misses those that leave together with Sally
    // Sibylline Soothsayer: [needs:zone-cast][needs:counters] "Exile that card with three time counters on it. If it doesn't have suspend, it gains suspend"
    // Surge of Brilliance: [needs:count] "Draw a card for each spell you've cast this turn from anywhere other than your hand"
    // TARDIS: [needs:zone-cast] "the next spell you cast this turn has cascade"
    // Tegan Jovanka: [needs:other] "target attacking historic creature": the historic filter is for cards in a graveyard only
    // The Beast, Deathless Prince: [needs:keyword-trigger][needs:counters] "Whenever a creature deals combat damage to its owner", and "enters tapped with six stun counters on it"
    // The Caves of Androzani: [needs:choice][needs:counters] "For each non-Saga permanent, choose a counter on it. You may put an additional counter of that kind on that permanent"
    // The Cyber-Controller: [needs:other] "Put all creature cards milled this way onto the battlefield face down under your control. They're 2/2 Cyberman artifact creatures"
    // The Master, Formed Anew: [needs:copy][needs:counters] "enter as a copy of a creature card in exile with a takeover counter on it"
    // The Master, Mesmerist: [needs:keyword-trigger] "gains skulk until end of turn", and "Whenever a creature with skulk deals combat damage to one of your opponents"
    // The Moment: [needs:other][needs:count] "It phases out until The Moment leaves the battlefield", and destroying by "mana value less than or equal to the number of time counters"
    // The Parting of the Ways: [needs:zone-cast][needs:counters][needs:choice] time counters equal to its mana value on each exiled card, which "gains suspend", and "Time travel"
    // The Sea Devils: [needs:token=2/2 G Alien Salamander with islandwalk][needs:keyword-trigger] "Until end of turn, whenever a Salamander deals combat damage to a player, it deals that much damage to target creature that player controls"
    // The Valeyard: [needs:choice] "they face that choice an additional time"
    // The War Doctor: [needs:keyword-trigger] "Whenever one or more other permanents phase out and whenever one or more other cards are put into exile from anywhere"
    // The Wedding of River Song: [needs:zone-cast][needs:counters][needs:choice] exiling a card from hand with time counters, "gain suspend", and "Time travel"
    // Time Reaper: [needs:other] "put target face-up card they own in exile on the bottom of their library": no target in exile
    // Twice Upon a Time // Unlikely Meeting: [needs:zone-cast] "Cast this spell only if you control two or more Doctors", on the sorcery half only
    // Glen Elendra Liege: [needs:other] "Other blue creatures you control get +1/+1": `Scope::LpPaYourCreaturesOfColor` includes the source
    // Knickknack Ouphe: [needs:count] "reveal the top X cards of your library": an enters trigger's X is always 0
    // Quickling: [needs:choice] "sacrifice it unless you return another creature you control to its owner's hand": only the land version exists
    // Tegwyll's Scouring: [needs:cost] "as though it had flash by tapping three untapped creatures you control with flying in addition to paying its other costs"
    // Round 3, parked:
    // Summon: Good King Mog XII: [needs:delay] "Whenever you cast a noncreature spell this turn, create a token that's a copy of a non-Saga token you control": no such trigger for the rest of the turn
    // Summoning Materia: [needs:zonecast2] "As long as this Equipment is attached to a creature, you may cast creature spells from the top of your library": the permission has no condition; also equipped creature has "{T}: Add {G}"
    // The Warring Triad: [needs:cond][needs:actcost2] "As long as there are fewer than eight cards in your graveyard, The Warring Triad isn't a creature"; and "{T}, Mill a card: Target player adds one mana of any color"
    // Ultimate Magic: Holy: [needs:foretell] "Foretell {2}{W}": held until the face-down exile leak is fixed
    // Ultimate Magic: Meteor: [needs:foretell] "Foretell {5}{R}": held until the face-down exile leak is fixed; also "for each opponent, choose an artifact or land that player controls"
    // Yuna's Whistle: [needs:reveal] "Reveal cards from the top of your library until you reveal a creature card. Put that card into your hand", then "When you reveal a creature card this way, put X +1/+1 counters on target creature", X its mana value
    // Yuna, Grand Summoner: [needs:zonecast2][needs:dietrig] "When you next cast a creature spell this turn, that creature enters with two additional +1/+1 counters"; and "Whenever another permanent you control is put into a graveyard from the battlefield, if it had one or more counters on it" (lane H's trigger is for leaving, wherever it goes)
    // Zack Fair: [needs:counters2] "Put Zack Fair's counters on that creature and attach an Equipment that was attached to Zack Fair to that creature", after it was sacrificed as the cost
    // Assault Formation: [needs:scope][needs:restrict2] "Each creature you control assigns combat damage equal to its toughness"; and "Target creature with defender can attack this turn as though it didn't have defender"
    // Baldin, Century Herdmaster: [needs:scope] "During your turn, each creature assigns combat damage equal to its toughness rather than its power"
    // Baral and Kari Zev: [needs:zonecast2] "you may cast a spell with lesser mana value that shares a card type with it from your hand without paying its mana cost. If you don't, create First Mate Ragavan"
    // Compulsive Research: [needs:group] "that player discards two cards unless they discard a land card": only you, with a creature card, exists
    // Crawling Sensation: [needs:cond] "Whenever one or more land cards are put into your graveyard from anywhere for the first time each turn": the trigger there isn't told whether it's the first time (a land card put there before this entered counts)
    // Expel the Interlopers: [needs:count2] "Choose a number between 0 and 10" as it resolves (lane G destroys by power X, but nothing asks for the X)
    // Gix, Yawgmoth Praetor: [needs:actcost2] "{4}{B}{B}{B}, Discard X cards"
    // Infantry Shield: [needs:atktrig] "Equipped creature has menace and mobilize X, where X is its power": `When::EquippedAttacks` belongs to the Equipment's controller, not the creature's
    // Ironwill Forger: [needs:atktrig] "target nonlegendary creature you control gains myriad until end of turn"
    // Kotis, Sibsig Champion: [needs:cond] "Whenever one or more creatures you control enter, if one or more of them entered from a graveyard or was cast from a graveyard" (the casting half is there: `W3cEWay` with `exile: 3`, once each of your turns)
    // Leyline Tyrant: [needs:mana] "You don't lose unspent red mana as steps and phases end" and "you may pay any amount of {R}. When you do, it deals that much damage to any target"
    // Tree of Redemption: [needs:exchange] "Exchange your life total with this creature's toughness": `ExchangeLifeWithSourceToughness` takes only a targeted player
    // Welcome the Dead: [needs:count2] "the number of cards that were put into your graveyard from your hand or library this turn"
    // Wingmantle Chaplain: [needs:cond] "Whenever another creature you control with defender enters": no enters trigger by keyword (the enters half is there)
    // Commence the Endgame: [needs:amass] "amass Zombies X, where X is the number of cards in your hand": the engine picks which Army
    // Duplicant: [needs:copy2] "this creature has the power, toughness, and creature types of the last creature card exiled with it. It's still a Shapeshifter"
    // Eternal Skylord: [needs:amass] "amass Zombies 2": the engine picks which Army
    // Lost Monarch of Ifnir: [needs:atktrig][needs:cond] "Afflict 3", "Other Zombies you control have afflict 3"; and "if a player was dealt combat damage by a Zombie this turn"
    // On Wings of Gold: [needs:scope][needs:tokens] "Creatures you control that are Zombies and/or tokens get +1/+1 and have flying"; token: 1/1 white Zombie
    // Territorial Aetherkite: [needs:acttrig] "you may pay one or more {E}. When you do, this creature deals that much damage to each other creature": the reflexive triggers don't carry the energy paid
    // Vizier of Many Faces: [needs:copy2] "Embalm {3}{U}{U}": a token copy of `W3cObjs::Source` copies it as it last was on the battlefield, so a Vizier that had entered as a copy would come back as that creature, not as a Vizier
    // Wizened Mentor: [needs:acttrig][needs:tokens] "Whenever an opponent activates an ability of a permanent that isn't a mana ability": only creatures and lands are watched; token: 1/1 white Zombie
    // Zombie Master: [needs:scope] "Other Zombie creatures have swampwalk. Other Zombies have \"{B}: Regenerate this permanent.\"", anyone's Zombies: `Scope::LpJSubtypeCreatures` includes the source, and no static grants an activated ability to them
    // Fall from Favor: [needs:cond] "Enchanted creature doesn't untap during its controller's untap step unless that player is the monarch"
    // Goddric, Cloaked Reveler: [needs:cond][needs:scope] "As long as two or more nonland permanents entered ... Goddric is a Dragon with base power and toughness 4/4, flying, and \"{R}: Dragons you control get +1/+0 until end of turn.\""
    // Hit the Mother Lode: [needs:count2] "If the discovered card's mana value is less than 10, create a number of tapped Treasure tokens equal to the difference"
    // Padeem, Consul of Innovation: [needs:cond] "if you control the artifact with the greatest mana value or tied for the greatest mana value"
    // Razorlash Transmogrant: [needs:reduce] "This ability costs {4} less to activate if an opponent controls four or more nonbasic lands"
    // Skyline Despot: [needs:cond] "At the beginning of your upkeep, if you're the monarch": lane B's test is only for the resolution, not as it triggers
    // Surrak, the Hunt Caller: [needs:cond] "if creatures you control have total power 8 or greater"
    // The Elder Dragon War: [needs:readahead] "Read ahead"
    // Witch's Clinic: [needs:targets] "Target commander gains lifelink": no filter for a commander alone
    // Wojek Investigator: [needs:count2] "investigate once for each opponent who has more cards in hand than you"
    // Aminatou's Augury: [needs:zonecast2] "for each nonland card type, you may cast a spell of that type from among the exiled cards"
    // Ancient Cellarspawn: [needs:cond] "Whenever you cast a spell, if the amount of mana spent to cast it was less than its mana value"
    // Arvinox, the Mind Flail: [needs:cond][needs:zonecast2] "Arvinox isn't a creature unless you control three or more permanents you don't own"; and "exile the bottom card of each opponent's library face down"
    // Barbflare Gremlin: [needs:cond] "Whenever a player taps a land for mana, if this creature is tapped, that player adds one mana of any type that land produced. Then that land deals 1 damage to that player"
    // Convert to Slime: [needs:cond][needs:targets] "if there are four or more card types among cards in your graveyard", asked as it resolves; and three target slots whose filters overlap
    // Cramped Vents // Access Maze: [needs:count2][needs:zonecast2] "You gain life equal to the excess damage dealt this way"; and "Once during each of your turns, you may cast a spell from your hand by paying life equal to its mana value"
    // Curator Beastie: [needs:counters2] "Colorless creatures you control enter with two additional +1/+1 counters on them"; and "manifest dread" on its own
    // Demolisher Spawn: [needs:cond] "Whenever this creature attacks, if there are four or more card types among cards in your graveyard": delirium is only a static's condition
    // Demonic Covenant: [needs:atktrig][needs:cond] "Whenever one or more Demons you control attack a player"; and "If two cards that share all their card types were milled this way"
}

/// Seat 0 plays Llanowar Reborn from hand.
fn play_reborn(g: &mut Game) -> ObjId {
    let land = hand(g, 0, "Llanowar Reborn");
    act(g, Action::PlayLand(land));
    settle(g);
    assert!(g.obj(land).tapped, "enters tapped");
    assert_eq!(g.obj(land).counters, 1, "graft 1");
    land
}

#[test]
fn llanowar_reborn_grafts_its_one_counter_onto_a_creature_that_enters() {
    let mut g = game2();
    let land = play_reborn(&mut g);
    // "You may": declined, the counter stays.
    let a = hand(&mut g, 0, "Grizzly Bears");
    let mut asked = 0;
    cast_with(&mut g, a, |g| {
        asked += 1;
        no_or_first(g)
    });
    assert_eq!((asked, g.obj(land).counters, pt(&g, a)), (1, 1, (2, 2)));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!((g.obj(land).counters, pt(&g, b), pt(&g, a)), (0, (3, 3), (2, 2)));
    // No counter left: nothing is asked.
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, |g| panic!("asked {:?}", g.decision));
    assert_eq!(pt(&g, c), (2, 2));
}

#[test]
fn llanowar_reborn_sees_seat_twos_creature_on_that_seats_turn() {
    let mut g = game_n(4);
    let land = play_reborn(&mut g);
    turn_of(&mut g, 5, 2);
    let b = hand(&mut g, 2, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(
        (g.obj(land).counters, pt(&g, b)),
        (0, (3, 3)),
        "whenever a creature enters"
    );
}

#[test]
fn llanowar_reborn_makes_green_once_untapped() {
    let mut g = game_with(2, 0);
    let land = play_reborn(&mut g);
    let elves = hand(&mut g, 0, "Llanowar Elves");
    assert!(
        !g.legal_actions().contains(&Action::Cast(elves)),
        "it entered tapped"
    );
    turn_of(&mut g, 5, 0);
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, no_or_first);
    assert_eq!(g.obj(elves).zone, Zone::Battlefield);
    assert!(g.obj(land).tapped, "tapped for {{G}}");
}

/// Casts a Shock at seat `target`'s face, and says how many decisions seat 0 was asked for; the
/// look takes `want`.
fn shock(g: &mut Game, target: usize, want: Option<ObjId>) -> usize {
    let c = hand(g, 0, "Shock");
    let before = g.players[target].life;
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Player(target)));
    let mut asked = 0;
    run(g, |g| {
        asked += 1;
        let l = g.legal_actions();
        assert!(!l.contains(&Action::No), "one must be taken");
        assert_eq!(l.len(), 2, "the top two");
        Action::Pick(want.expect("no look expected"))
    });
    assert_eq!(g.players[target].life, before - 2);
    asked
}

#[test]
fn nymris_looks_with_the_first_spell_of_each_opponents_turn_only() {
    let mut g = game_n(4);
    let n = put(&mut g, 0, "Nymris, Oona's Trickster");
    assert!(g.keywords(n).has(Keywords::FLASH) && g.keywords(n).has(Keywords::FLYING));
    assert_eq!(shock(&mut g, 2, None), 0, "your own turn");
    // Seat 2's turn, then seat 3's: once in each.
    for (turn, seat) in [(5, 2), (6, 3)] {
        turn_of(&mut g, turn, seat);
        priority_to(&mut g, 0);
        let deep = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let top = g.add_card(0, cid("Serra Angel"), Zone::Library);
        let l = lib(&g, 0);
        assert_eq!(shock(&mut g, seat, Some(deep)), 1);
        assert_eq!((g.obj(deep).zone, g.obj(top).zone), (Zone::Hand, Zone::Graveyard));
        assert_eq!(lib(&g, 0), l - 2);
        priority_to(&mut g, 0);
        assert_eq!(shock(&mut g, seat, None), 0, "the second spell this turn");
        assert_eq!(lib(&g, 0), l - 2);
    }
}

#[test]
fn nymris_cast_with_flash_is_itself_the_first_spell() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    let l = lib(&g, 0);
    let n = hand(&mut g, 0, "Nymris, Oona's Trickster");
    cast_with(&mut g, n, |g| panic!("asked {:?}", g.decision));
    assert_eq!(g.obj(n).zone, Zone::Battlefield);
    priority_to(&mut g, 0);
    assert_eq!(shock(&mut g, 1, None), 0, "the second spell this turn");
    assert_eq!(lib(&g, 0), l);
}

/// Opening hands go to the bottom of the library: each test deals its own.
fn bare(mut g: Game) -> Game {
    for p in 0..g.n_players() {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Declares these attacks (attacker, seat attacked); attack triggers are left on the stack.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    g.multi_combat = g.n_players() > 2;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let l = g.legal_actions();
        let to = [Action::AttackPlayer(a, q), Action::Attack(a)];
        let to = to.into_iter().find(|x| l.contains(x));
        act(g, to.unwrap_or_else(|| panic!("{l:?}")));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// On to the second main phase with no blocks, answering targets and decisions with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Lane E's way to cast `c` offered now (granted escape or flashback, jump-start), if any.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Yes to a "you may", and the first of `want` offered as a target.
fn yes_and_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut target = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            target(g)
        }
    }
}

#[test]
fn bellowing_aegisaur_grows_your_other_creatures_when_damaged() {
    let mut g = game2();
    let dino = put(&mut g, 0, "Bellowing Aegisaur");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shock");
    cast_with(&mut g, c, pick(vec![obj(dino)]));
    assert_eq!((pt(&g, bears), pt(&g, elves)), ((3, 3), (2, 2)));
    assert_eq!((pt(&g, dino), g.obj(dino).damage), ((3, 5), 2), "not itself");
    assert_eq!(pt(&g, theirs), (2, 2), "you control");
    // The damage that kills it counts too.
    let c = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, c, pick(vec![obj(dino)]));
    assert_eq!(g.obj(dino).zone, Zone::Graveyard);
    assert_eq!((pt(&g, bears), pt(&g, elves)), ((4, 4), (3, 3)));
}

#[test]
fn coralhelm_commander_levels_up_and_loses_its_levels_when_bounced() {
    let mut g = game2();
    let c = put(&mut g, 0, "Coralhelm Commander");
    let other = put(&mut g, 0, "Maritime Guard");
    let flies = |g: &Game| g.keywords(c).has(Keywords::FLYING);
    // (its P/T, flying, the other Merfolk's P/T) at each level.
    let at = [
        ((2, 2), false, (1, 3)),
        ((3, 3), true, (1, 3)),
        ((3, 3), true, (1, 3)),
        ((4, 4), true, (2, 4)),
    ];
    assert_eq!((pt(&g, c), flies(&g)), ((2, 2), false));
    for (level, want) in at.into_iter().enumerate() {
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!((pt(&g, c), flies(&g), pt(&g, other)), want, "level {}", level + 1);
    }
    assert_eq!(tapped_lands(&g, 0), 4);
    let u = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, u, pick(vec![obj(c)]));
    assert_eq!((g.obj(c).zone, pt(&g, other)), (Zone::Hand, (1, 3)));
    turn_of(&mut g, 5, 0);
    cast_with(&mut g, c, first);
    assert_eq!(
        (pt(&g, c), flies(&g)),
        ((2, 2), false),
        "a new object, no level counters"
    );
}

#[test]
fn deathgorge_scavenger_gains_life_or_grows_by_the_card_exiled() {
    let mut g = game2();
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Deathgorge Scavenger");
    let mut no = g.clone();
    cast_with(&mut no, c, no_or_first);
    assert_eq!(
        (no.obj(bears).zone, no.obj(bolt).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!((no.players[0].life, pt(&no, c)), (40, (3, 2)));
    cast_with(&mut g, c, yes_and_pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!((g.players[0].life, pt(&g, c)), (42, (3, 2)));
    turn_of(&mut g, 5, 0);
    declare(&mut g, &[(c, 1)]);
    run(&mut g, yes_and_pick(vec![obj(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!((g.players[0].life, pt(&g, c)), (42, (4, 3)));
    turn_of(&mut g, 6, 1);
    assert_eq!(pt(&g, c), (3, 2), "until end of turn");
}

#[test]
fn ramirez_exiles_one_card_of_each_player_the_pirates_hit() {
    let mut g = bare(game_n(4));
    let ram = hand(&mut g, 0, "Ramirez DePietro, Pillager");
    cast_with(&mut g, ram, first);
    assert_eq!(life(&g), vec![38, 40, 40, 40]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    turn_of(&mut g, 7, 0);
    let a = put(&mut g, 0, "Swab Goblin");
    let b = put(&mut g, 0, "Swab Goblin");
    let under = library(&mut g, 2, "Serra Angel");
    let elves = library(&mut g, 2, "Llanowar Elves");
    let bears = library(&mut g, 3, "Grizzly Bears");
    let safe = library(&mut g, 1, "Grizzly Bears");
    // Two Pirates hit seat 2, one seat 3.
    declare(&mut g, &[(ram, 2), (a, 2), (b, 3)]);
    to_main2(&mut g, first);
    let zones = |g: &Game| [elves, bears, under, safe].map(|c| g.obj(c).zone);
    assert_eq!(
        zones(&g),
        [Zone::Exile, Zone::Exile, Zone::Library, Zone::Library]
    );
    act(&mut g, Action::Cast(elves));
    settle(&mut g);
    assert_eq!(
        (g.obj(elves).zone, g.obj(elves).controller),
        (Zone::Battlefield, 0)
    );
    // The other one stays castable while it's exiled.
    turn_of(&mut g, 11, 0);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(
        (g.obj(bears).zone, g.obj(bears).controller),
        (Zone::Battlefield, 0)
    );
}

#[test]
fn confession_dial_surveils_and_gives_a_legend_escape_this_turn() {
    let mut g = bare(game2());
    let legend = graveyard(&mut g, 0, "Kalakscion, Hunger Tyrant");
    let theirs = graveyard(&mut g, 1, "Kalakscion, Hunger Tyrant");
    let three = ["Grizzly Bears", "Serra Angel", "Shock"].map(|n| library(&mut g, 0, n));
    let dial = hand(&mut g, 0, "Confession Dial");
    cast_with(&mut g, dial, yes_or_first);
    assert!(
        three.iter().all(|&c| g.obj(c).zone == Zone::Graveyard),
        "surveil 3"
    );
    assert!(way(&g, legend).is_none());
    act(&mut g, Action::Activate(dial, 0));
    run(&mut g, |g| {
        assert_eq!(
            object_targets(g),
            vec![legend],
            "not {theirs:?}, not a nonlegendary card"
        );
        first(g)
    });
    let mut late = g.clone();
    turn_of(&mut late, 5, 0);
    assert!(way(&late, legend).is_none(), "until end of turn");
    let before = tapped_lands(&g, 0);
    use_way(&mut g, legend);
    act(&mut g, Action::Cast(legend));
    settle(&mut g);
    assert_eq!(g.obj(legend).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), before + 3, "its mana cost");
    assert!(three.iter().all(|&c| g.obj(c).zone == Zone::Exile));
}

#[test]
fn duggan_counts_your_hand_investigates_and_punches_once() {
    let mut g = bare(game2());
    let d = hand(&mut g, 0, "Duggan, Private Detective");
    hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, d, first);
    assert_eq!((pt(&g, d), tokens(&g, 0, "Clue").len()), ((1, 1), 1));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, d), (2, 2), "a card drawn");
    let mut hit = g.clone();
    declare(&mut hit, &[(d, 1)]);
    settle(&mut hit);
    assert_eq!(tokens(&hit, 0, "Clue").len(), 2);
    let wall = put(&mut g, 1, "Caelorna, Coral Tyrant");
    act(&mut g, Action::Activate(d, 0));
    assert!(!object_targets(&g).contains(&d), "another");
    run(&mut g, pick(vec![obj(wall)]));
    assert_eq!(g.obj(wall).damage, 4, "twice its power");
    turn_of(&mut g, 7, 0);
    assert!(!g.obj(d).tapped);
    assert!(!g.legal_actions().contains(&Action::Activate(d, 0)), "only once");
}

#[test]
fn start_the_tardis_surveils_draws_and_jump_starts() {
    let mut g = bare(game2());
    let c = hand(&mut g, 0, "Start the TARDIS");
    let drawn = library(&mut g, 0, "Shock");
    let two = ["Serra Angel", "Grizzly Bears"].map(|n| library(&mut g, 0, n));
    cast_with(&mut g, c, yes_or_first);
    assert!(two.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!((g.obj(drawn).zone, g.obj(c).zone), (Zone::Hand, Zone::Graveyard));
    // From the graveyard by discarding a card, then exiled. Both cards kept on top this time.
    let two = ["Serra Angel", "Grizzly Bears"].map(|n| library(&mut g, 0, n));
    use_way(&mut g, c);
    act(&mut g, Action::Cast(c));
    assert_eq!(g.obj(drawn).zone, Zone::Graveyard, "discarded");
    run(&mut g, no_or_first);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    let zones = two.map(|c| g.obj(c).zone);
    assert!(
        zones.contains(&Zone::Hand) && zones.contains(&Zone::Library),
        "{zones:?}"
    );
}

#[test]
fn the_fugitive_doctor_trades_a_clue_for_flashback() {
    let mut g = bare(game2());
    let doc = hand(&mut g, 0, "The Fugitive Doctor");
    let spell = graveyard(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, doc, first);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    turn_of(&mut g, 5, 0);
    declare(&mut g, &[(doc, 1)]);
    // Declined: the Clue stays and nothing gains flashback.
    let mut no = g.clone();
    run(&mut no, no_or_first);
    assert_eq!(tokens(&no, 0, "Clue").len(), 1);
    assert!(way(&no, spell).is_none());
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&bears), "an instant or sorcery card");
        yes_or_first(g)
    });
    assert!(tokens(&g, 0, "Clue").is_empty());
    let mut late = g.clone();
    turn_of(&mut late, 7, 0);
    assert!(way(&late, spell).is_none(), "until end of turn");
    let before = tapped_lands(&g, 0);
    use_way(&mut g, spell);
    act(&mut g, Action::Cast(spell));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 37);
    assert_eq!(
        (tapped_lands(&g, 0), g.obj(spell).zone),
        (before + 4, Zone::Exile)
    );
}

#[test]
fn the_fugitive_doctor_asks_nothing_without_a_clue() {
    let mut g = bare(game2());
    let doc = put(&mut g, 0, "The Fugitive Doctor");
    graveyard(&mut g, 0, "Lightning Bolt");
    declare(&mut g, &[(doc, 1)]);
    run(&mut g, |g| panic!("asked {:?}", g.decision));
}

#[test]
fn alela_makes_rogues_on_opponents_turns_and_goads_for_each_player_hit() {
    let mut g = bare(game_n(4));
    let alela = put(&mut g, 0, "Alela, Cunning Conqueror");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let also = put(&mut g, 2, "Llanowar Elves");
    let shock = |g: &mut Game| {
        let c = hand(g, 0, "Shock");
        cast_with(g, c, pick(vec![Target::Player(1)]));
        tokens(g, 0, "Faerie Rogue").len()
    };
    assert_eq!(shock(&mut g), 0, "your own turn");
    turn_of(&mut g, 5, 2);
    priority_to(&mut g, 0);
    assert_eq!(shock(&mut g), 1);
    priority_to(&mut g, 0);
    assert_eq!(shock(&mut g), 1, "the second spell this turn");
    turn_of(&mut g, 6, 3);
    priority_to(&mut g, 0);
    assert_eq!(shock(&mut g), 2);
    turn_of(&mut g, 7, 0);
    let rogues = tokens(&g, 0, "Faerie Rogue");
    assert_eq!(pt(&g, rogues[0]), (1, 1));
    assert!(g.keywords(rogues[0]).has(Keywords::FLYING));
    // Two Faeries hit seat 2, one seat 3: one trigger for each of those players.
    declare(&mut g, &[(alela, 2), (rogues[0], 2), (rogues[1], 3)]);
    let mut offered = Vec::new();
    to_main2(&mut g, |g| {
        let mut t = object_targets(g);
        if !t.is_empty() {
            t.sort_by_key(|c| c.0);
            offered.push(t);
        }
        first(g)
    });
    offered.sort_by_key(|t| t.len());
    assert_eq!(offered, vec![vec![theirs[2]], vec![theirs[1], also]]);
    assert!(g.is_goaded(theirs[2]) && !g.is_goaded(theirs[0]));
    assert!(g.is_goaded(theirs[1]) != g.is_goaded(also), "one of seat 2's");
    turn_of(&mut g, 10, 3);
    assert!(g.is_goaded(theirs[2]), "until your next turn");
    turn_of(&mut g, 11, 0);
    assert!(!g.is_goaded(theirs[2]));
}

// ---- Round 3 ----

/// Passes to `step` this turn (no attacks or blocks), with everything resolved; `f` answers.
fn to_step(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let (turn, mut guard) = (g.turn, 0);
    while g.step != step || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(
            guard < 500 && g.turn == turn,
            "stuck at {:?} {:?}",
            g.pending,
            g.decision
        );
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes until spells may be cast free, answering anything before that with `f`.
fn to_window(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn offered(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn summoners_sending_makes_a_bigger_spirit_for_a_big_card() {
    // (the card in seat 2's graveyard, its Spirit)
    for (name, size) in [("Grizzly Bears", 1), ("Colossal Dreadmaw", 2)] {
        let mut g = game_n(4);
        put(&mut g, 0, "Summoner's Sending");
        let card = graveyard(&mut g, 2, name);
        let mut no = g.clone();
        to_step(&mut no, Step::End, no_or_first);
        assert_eq!(
            (no.obj(card).zone, tokens(&no, 0, "Spirit").len()),
            (Zone::Graveyard, 0)
        );
        to_step(&mut g, Step::End, yes_or_first);
        assert_eq!(g.obj(card).zone, Zone::Exile);
        let spirits = tokens(&g, 0, "Spirit");
        assert_eq!(spirits.len(), 1);
        assert_eq!(pt(&g, spirits[0]), (size, size), "{name}");
        assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    }
}

#[test]
fn summon_magus_sisters_does_one_of_its_three_things_at_random() {
    let mut g = game_with(4, 10);
    for _ in 0..4 {
        let foe = put(&mut g, 2, "Grizzly Bears");
        let (before, card) = (life(&g), hand(&mut g, 0, "Summon: Magus Sisters"));
        // Target itself where it may be (the first two), else seat 2's creature (the fight).
        let want = [card, foe].map(Target::Object).to_vec();
        cast_with(&mut g, card, pick(want));
        let o = g.obj(card);
        let grew = o.counters == 3 && o.shield_counters == 0;
        let shielded = o.shield_counters == 1 && o.counters == 0;
        let fought = g.obj(foe).zone == Zone::Graveyard;
        assert_eq!([grew, shielded, fought].iter().filter(|&&x| x).count(), 1);
        assert_eq!(life(&g)[0] - before[0], if shielded { 3 } else { 0 });
    }
}

#[test]
fn vincent_hits_the_other_opponents_too_at_seven_power() {
    for (counters, want) in [(0, vec![40, 40, 37, 40]), (4, vec![40, 33, 33, 33])] {
        let mut g = multi(4);
        let v = put(&mut g, 0, "Vincent, Vengeful Atoner");
        g.objects[v.0 as usize].counters = counters;
        declare(&mut g, &[(v, 2)]);
        to_main2(&mut g, first);
        assert_eq!(life(&g), want);
        assert_eq!(g.obj(v).counters, counters + 1);
    }
}

#[test]
fn diviner_of_mist_casts_a_cheap_spell_from_the_graveyard_and_exiles_it() {
    let mut g = game2();
    let d = put(&mut g, 0, "Diviner of Mist");
    let will = graveyard(&mut g, 0, "Will of the Temur");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let n = lib(&g, 0);
    declare(&mut g, &[(d, 1)]);
    to_window(&mut g, first);
    assert_eq!(lib(&g, 0), n - 4);
    assert!(offered(&g, Action::PassPriority), "you may");
    assert!(!offered(&g, Action::CastModal(will, 1)), "mana value 6");
    assert!(!offered(&g, Action::Cast(bears)), "not an instant or sorcery");
    act(&mut g, Action::Cast(bolt)); // just milled
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!((g.players[1].life, g.obj(bolt).zone), (37, Zone::Exile));
    assert_eq!(tapped_lands(&g, 0), 0, "free");
}

#[test]
fn tasigur_returns_the_nonland_card_seat_two_chooses() {
    let mut g = game_n(4);
    let t = put(&mut g, 0, "Tasigur, the Golden Fang");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let divination = graveyard(&mut g, 0, "Divination");
    let forest = graveyard(&mut g, 0, "Forest");
    let n = lib(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    let mut asked = 0;
    run(&mut g, |g| {
        if offered(g, Action::ChoosePlayer(2)) {
            assert_eq!(g.pending, Pending::Decide(0));
            return Action::ChoosePlayer(2);
        }
        asked += 1;
        assert_eq!(g.pending, Pending::Decide(2), "that opponent chooses");
        assert!(!offered(g, Action::Pick(forest)), "nonland");
        Action::Pick(divination)
    });
    assert_eq!((asked, lib(&g, 0)), (1, n - 2));
    let zones = [divination, bolt, forest].map(|c| g.obj(c).zone);
    assert_eq!(zones, [Zone::Hand, Zone::Graveyard, Zone::Graveyard]);
}

#[test]
fn transcendent_dragon_steals_the_spell_it_counters() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let spell = hand(&mut g, 1, "Divination");
    let dragon = hand(&mut g, 0, "Transcendent Dragon");
    act(&mut g, Action::Cast(spell));
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(dragon));
    let hands = [0, 1].map(|p| g.players[p].hand.len());
    to_window(&mut g, pick(vec![Target::Object(spell)]));
    assert_eq!(
        (g.pending, g.obj(spell).zone),
        (Pending::FreeCast(0), Zone::Exile)
    );
    act(&mut g, Action::Cast(spell));
    settle(&mut g);
    assert_eq!([0, 1].map(|p| g.players[p].hand.len()), [hands[0] + 2, hands[1]]);
    assert!(g.players[1].graveyard.contains(&spell), "its owner's graveyard");
}

#[test]
fn velomachus_casts_a_spell_up_to_its_power_from_the_top_seven() {
    let mut g = game2();
    let v = put(&mut g, 0, "Velomachus Lorehold");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let will = library(&mut g, 0, "Will of the Temur");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let n = lib(&g, 0);
    declare(&mut g, &[(v, 1)]);
    to_window(&mut g, first);
    assert!(!offered(&g, Action::CastModal(will, 1)), "mana value 6, power 5");
    assert!(!offered(&g, Action::Cast(bears)));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!((g.players[1].life, g.obj(bolt).zone), (37, Zone::Graveyard));
    assert_eq!(lib(&g, 0), n - 1);
    let bottom = &g.players[0].library[..6];
    assert!(
        bottom.contains(&will) && bottom.contains(&bears),
        "the rest go to the bottom"
    );
}

#[test]
fn will_of_the_sultai_mills_and_grows_and_does_both_with_a_commander() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let forest = graveyard(&mut g, 0, "Forest");
    let theirs = graveyard(&mut g, 2, "Forest");
    let will = hand(&mut g, 0, "Will of the Sultai");
    assert!(!offered(&g, Action::CastModal(will, 2)), "no commander");
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).types.land).count() as i32;
    let n = lands(&g);
    let want = vec![Target::Player(2), Target::Object(bears)];

    let mut one = g.clone();
    act(&mut one, Action::CastModal(will, 1));
    run(&mut one, pick(want.clone()));
    assert_eq!(pt(&one, bears), (2 + n, 2 + n));
    assert!(one.keywords(bears).has(Keywords::TRAMPLE));
    assert_eq!(one.obj(forest).zone, Zone::Graveyard);

    let bello = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(bello));
    settle(&mut g);
    let deck = lib(&g, 2);
    act(&mut g, Action::CastModal(will, 2));
    run(&mut g, pick(want));
    assert_eq!(lib(&g, 2), deck - 3);
    assert_eq!(
        (g.obj(forest).zone, g.obj(forest).tapped),
        (Zone::Battlefield, true)
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "yours only");
    assert_eq!(pt(&g, bears), (3 + n, 3 + n), "the land it returned counts");
}

#[test]
fn will_of_the_temur_makes_a_dragon_of_seat_twos_ring_or_draws() {
    let mut g = bare(game_n(4));
    let ring = put(&mut g, 2, "Sol Ring");
    put(&mut g, 0, "Colossal Dreadmaw");
    let will = hand(&mut g, 0, "Will of the Temur");
    assert!(!offered(&g, Action::CastModal(will, 2)), "no commander");

    let mut one = g.clone();
    act(&mut one, Action::CastModal(will, 0));
    run(&mut one, pick(vec![Target::Object(ring)]));
    let copy = tokens(&one, 0, "Sol Ring");
    assert_eq!(copy.len(), 1);
    let types = one.types_of(copy[0]);
    assert!(types.artifact && types.creature && one.has_subtype(copy[0], "Dragon"));
    assert_eq!(pt(&one, copy[0]), (4, 4));
    assert!(one.keywords(copy[0]).has(Keywords::FLYING));

    act(&mut g, Action::CastModal(will, 1));
    run(&mut g, pick(vec![Target::Player(2)]));
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(hands, vec![0, 0, 6, 0], "Dreadmaw's mana value");
}

#[test]
fn aetherflux_conduit_stores_the_mana_spent_and_pays_fifty() {
    let mut g = game2();
    let c = put(&mut g, 0, "Aetherflux Conduit");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.players[0].energy, 2);
    assert!(!offered(&g, Action::Activate(c, 0)));
    g.players[0].energy = 50;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let ring = hand(&mut g, 0, "Sol Ring");
    let (n, tapped) = (lib(&g, 0), tapped_lands(&g, 0));
    act(&mut g, Action::Activate(c, 0));
    to_window(&mut g, first);
    assert_eq!((g.players[0].energy, lib(&g, 0)), (0, n - 7));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!((g.players[1].life, g.obj(ring).zone), (37, Zone::Battlefield));
    assert_eq!(
        (g.players[0].energy, tapped_lands(&g, 0)),
        (0, tapped),
        "no mana spent"
    );
}

#[test]
fn angel_of_sanctions_holds_a_permanent_and_comes_back_embalmed() {
    let mut g = game2();
    let held = put(&mut g, 1, "Serra Angel");
    let a = hand(&mut g, 0, "Angel of Sanctions");
    cast_with(&mut g, a, yes_and_pick(vec![Target::Object(held)]));
    assert_eq!(g.obj(held).zone, Zone::Exile);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(held).zone, Zone::Battlefield, "until it leaves");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, yes_and_pick(vec![Target::Object(held)]));
    assert_eq!((g.obj(a).zone, g.obj(held).zone), (Zone::Exile, Zone::Exile));
    let copy = tokens(&g, 0, "Angel of Sanctions");
    assert_eq!(copy.len(), 1);
    assert_eq!(pt(&g, copy[0]), (3, 4));
    assert_eq!(g.colors_of(copy[0]), [true, false, false, false, false]);
    assert!(g.has_subtype(copy[0], "Zombie") && g.has_subtype(copy[0], "Angel"));
    assert_eq!(g.def_of(copy[0]).cost.mana_value(), 0, "no mana cost");
}

#[test]
fn dread_summons_counts_the_creature_cards_every_player_mills() {
    let mut g = bare(game_n(4));
    for p in [0, 2, 3] {
        library(&mut g, p, "Grizzly Bears");
    }
    library(&mut g, 3, "Colossal Dreadmaw");
    let old = graveyard(&mut g, 1, "Grizzly Bears");
    let decks: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    let spell = hand(&mut g, 0, "Dread Summons");
    act(&mut g, Action::CastX(spell, 2));
    settle(&mut g);
    for p in 0..4 {
        assert_eq!(lib(&g, p), decks[p] - 2);
    }
    let zombies = tokens(&g, 0, "Zombie");
    assert_eq!(zombies.len(), 4, "{old:?} was there already");
    assert!(zombies.iter().all(|&z| g.obj(z).tapped && pt(&g, z) == (2, 2)));
    assert!((1..4).all(|p| tokens(&g, p, "Zombie").is_empty()));
}

#[test]
fn god_pharaohs_gift_brings_a_card_back_as_a_black_zombie() {
    let mut g = game2();
    put(&mut g, 0, "God-Pharaoh's Gift");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let mut no = g.clone();
    to_step(&mut no, Step::BeginCombat, |_| Action::No);
    assert_eq!(
        (no.obj(angel).zone, tokens(&no, 0, "Serra Angel").len()),
        (Zone::Graveyard, 0)
    );
    to_step(&mut g, Step::BeginCombat, |_| Action::Pick(angel));
    assert_eq!(g.obj(angel).zone, Zone::Exile);
    let copy = tokens(&g, 0, "Serra Angel");
    assert_eq!(copy.len(), 1);
    let z = copy[0];
    assert_eq!(
        (pt(&g, z), g.colors_of(z)),
        ((4, 4), [false, false, true, false, false])
    );
    assert!(g.has_subtype(z, "Zombie") && !g.has_subtype(z, "Angel"));
    assert!(g.keywords(z).has(Keywords::FLYING.with(Keywords::HASTE)));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(z).has(Keywords::HASTE), "until end of turn");
}

#[test]
fn cemetery_recruitment_draws_for_a_zombie_card() {
    for (name, drawn) in [("Grizzly Bears", 0), ("Gravecrawler", 1)] {
        let mut g = game2();
        let card = graveyard(&mut g, 0, name);
        let n = lib(&g, 0);
        let spell = hand(&mut g, 0, "Cemetery Recruitment");
        cast_with(&mut g, spell, pick(vec![Target::Object(card)]));
        assert_eq!((g.obj(card).zone, n - lib(&g, 0)), (Zone::Hand, drawn), "{name}");
    }
}

#[test]
fn protector_of_the_wastes_exiles_from_two_different_players_twice() {
    let mut g = game_n(4);
    let [ring, ingot] = ["Sol Ring", "Darksteel Ingot"].map(|c| put(&mut g, 2, c));
    let [other, last] = ["Sol Ring", "Darksteel Ingot"].map(|c| put(&mut g, 3, c));
    let p = hand(&mut g, 0, "Protector of the Wastes");
    act(&mut g, Action::Cast(p));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Target(Target::Object(ring)));
    let second = object_targets(&g);
    assert!(
        !second.contains(&ingot) && second.contains(&other),
        "a different player"
    );
    act(&mut g, Action::Target(Target::Object(other)));
    settle(&mut g);
    let zones = |g: &Game| [ring, ingot, other, last].map(|x| g.obj(x).zone);
    let (gone, here) = (Zone::Exile, Zone::Battlefield);
    assert_eq!(zones(&g), [gone, here, gone, here]);
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![Target::Object(ingot), Target::Object(last)]));
    assert_eq!((pt(&g, p), zones(&g)), ((8, 8), [gone; 4]));
    // Already monstrous: nothing more.
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(pt(&g, p), (8, 8));
}
