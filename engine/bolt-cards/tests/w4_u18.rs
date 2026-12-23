//! Cards push 4, lane U18. Scripts in src/scripts/w4_u18.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn behold_the_beyond_discards_the_hand_then_finds_any_three() {
    let mut g = game2();
    let wanted = [
        top(&mut g, 0, "Serra Angel"),
        top(&mut g, 0, "Murder"),
        top(&mut g, 0, "Island"),
    ];
    let left_behind = top(&mut g, 0, "Mind Stone");
    let old = [hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Sol Ring")];
    let spell = hand(&mut g, 0, "Behold the Beyond");
    let (library, their_hand) = (g.players[0].library.len(), g.players[1].hand.len());
    let mut picks = 0;
    act(&mut g, Action::Cast(spell));
    run(&mut g, |g| {
        // The whole hand is discarded before anything is found.
        for c in old {
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
        assert_eq!(g.players[0].hand.len(), picks);
        let a = Action::Pick(wanted[picks]);
        assert!(g.legal_actions().contains(&a), "any card can be found");
        picks += 1;
        a
    });
    assert_eq!(picks, 3, "three cards, no more");
    let mut now = g.players[0].hand.clone();
    let mut want = wanted.to_vec();
    now.sort_by_key(|c| c.0);
    want.sort_by_key(|c| c.0);
    assert_eq!(now, want, "the hand is just the three found cards");
    assert_eq!(g.obj(left_behind).zone, Zone::Library);
    assert_eq!(g.players[0].library.len(), library - 3);
    assert_eq!(g.obj(spell).zone, Zone::Graveyard);
    assert_eq!(g.players[1].hand.len(), their_hand, "only your hand");
}

#[test]
fn every_lane_w4_u18_card_is_supported() {
    for name in bolt_cards::scripts::W4_U18_SCRIPTED {
        supported(name);
    }
    // Bloodthirsty Adversary: already scripted on core-c
    // Coastline Marauders: already scripted on core-f
    // Knowledge Pool: already scripted on core-e
    // Overseer of Vault 76: already scripted on core-h
    // Tajic, Blade of the Legion: already scripted on core-f
    // Stella Lee, Wild Card: already scripted on core-e
    // Phantom Steed: already scripted on core-c
    // The Master of Keys: already scripted on core-e
    // Mine Collapse: already scripted on core-d
    // Clockwork Dragon: already scripted on core-h
    // Revivify: already scripted on core-g
    // Manifold Insights: already scripted on p3
    // Parked, in list order. "Ready once merged" means nothing else is missing.
    // Strong, the Brutish Thespian: [needs:other] no replacement for "You gain life rather than lose life from radiation" (the rad trigger always loses life).
    // Riders of Gavony: [needs:other] no static "Human creatures you control have protection from creatures of the chosen type" (protection from the source's chosen creature type, given to a subtype).
    // Loamcrafter Faun: [needs:count][needs:choice] no "discard one or more land cards. When you do, return up to that many target nonland permanent cards": a discard of any number of lands that feeds the number of targets of a reflexive trigger.
    // Era of Innovation: [needs:keyword-trigger] no single trigger for "an artifact or Artificer you control enters". Two triggers make an artifact Artificer trigger twice, and a `triggering` filter on one of them loses the trigger if the Artificer leaves first. The energy cost exists.
    // Blazing Archon: [needs:other] no plain "Creatures can't attack you" (you only, not your planeswalkers): the engine has the flying-only one and the attack taxes.
    // Ebony Fly: [needs:random] no "Roll a d6. Until end of turn, you may have this become an X/X Insect artifact creature with flying, where X is the result".
    // Baral and Kari Zev: [needs:zone-cast][needs:branch][needs:token=First Mate Ragavan, legendary 2/1 red Monkey Pirate] no first-instant-or-sorcery-each-turn trigger offering a free "spell with lesser mana value that shares a card type with it" from hand, with "If you don't, create ...".
    // Unsettled Mariner: [needs:keyword-trigger] no "you or a permanent you control becomes the target of a spell or ability an opponent controls" (only creatures and creature spells), and no "counter that spell or ability unless its controller pays {1}" for the triggering item.
    // Divergent Transformations: [needs:cost] no undaunted ({1} less for each opponent), and no "for each of those creatures, its controller reveals until a creature card, puts it onto the battlefield, then shuffles".
    // Lord Windgrace: [needs:branch][needs:token=cat_warrior_2_2_green_forestwalk] no "Discard a card, then draw a card. If a land card is discarded this way, draw an additional card".
    // Leitmotif Composer: [needs:other] no "Creatures named Leitmotif Composer can't be blocked this turn" (a this-turn evasion for every creature with a name).
    // Centaur Vinecrasher: [needs:count][needs:keyword-trigger] no "enters with +1/+1 counters equal to the land cards in all graveyards", and no trigger from the graveyard for "a land card is put into a graveyard from anywhere".
    // Plasma Caster: [needs:random] no target filter "creature that's blocking equipped creature", and no coin flip that exiles the target on a win and deals 1 damage to it on a loss.
    // Otrimi, the Ever-Playful: [needs:other] no mutate, and no graveyard filter for "creature card with mutate".
    // Cramped Vents // Access Maze: [needs:count][needs:zone-cast] no "You gain life equal to the excess damage dealt this way"; Access Maze has no "Once during each of your turns, you may cast a spell from your hand by paying life equal to its mana value".
    // Thirst for Meaning: [needs:branch] "discard two cards unless you discard an enchantment card": the engine has only the creature-card version (`DiscardTwoUnlessCreature`).
    // Kunoros, Hound of Athreos: [needs:other] no graveyard-only lock "Creature cards in graveyards can't enter the battlefield. Players can't cast spells from graveyards": Grafdigger's Cage also stops libraries, Soulless Jailer stops other cards.
    // Bomat Courier: [needs:other] no attack trigger exiling the top card face down with the source, no "Discard your hand" cost, and no "Put all cards exiled with this creature into their owners' hands".
    // Myriad Construct: [needs:count][needs:token=1/1 colorless Construct artifact creature] no "If this creature was kicked, it enters with a +1/+1 counter for each nonbasic land your opponents control", and no "sacrifice it and create a number of tokens equal to its power".
    // Tiana, Ship's Caretaker: [needs:keyword-trigger] no "Whenever an Aura or Equipment you control is put into a graveyard from the battlefield" that remembers the card for "you may return that card to its owner's hand at the beginning of the next end step".
    // Arcade Gannon: [needs:zone-cast] no "Once during each of your turns, you may cast an artifact or Human spell from your graveyard with mana value at most the number of quest counters".
    // Dire Tactics: [needs:count] no "you lose life equal to that creature's toughness" for a target already exiled (last known toughness). The "If you don't control a Human" check exists.
    // Poppet Stitcher // Poppet Factory: [needs:count][needs:other] no condition "you control three or more creature tokens"; no static "Creature tokens you control lose all abilities and have base power and toughness 3/3".
    // Yennett, Cryptic Sovereign: [needs:zone-cast][needs:branch] no "reveal the top card. You may cast it without paying its mana cost if its mana value is odd. If you don't cast it, draw a card".
    // Dead Man's Chest: [needs:zone-cast][needs:count] no "exile cards equal to its power from the top of its owner's library. You may cast spells from among those cards for as long as they remain exiled" with mana of any type.
    // Sidequest: Play Blitzball // World Champion, Celestial Weapon: [needs:count] no end-of-combat condition "if a player was dealt 6 or more combat damage this turn", and no "transform this, then attach it to a creature you control" (your choice, not a target). On this list twice.
    // Stumpsquall Hydra: [needs:counters] no "distribute X +1/+1 counters among it and any number of commanders" (untargeted, any player's commanders, split chosen by you).
    // Thornbow Archer: [needs:branch] no per-opponent test for "each opponent who doesn't control an Elf loses 1 life".
    // Read the Runes: [needs:choice] no "For each card drawn this way, discard a card unless you sacrifice a permanent" (a choice repeated for each card actually drawn).
    // Sanctuary Blade: [needs:other] no "As this Equipment becomes attached to a creature, choose a color", and no protection from the last chosen color on an Equipment.
    // Shadow Kin: [needs:copy] no "each player mills three cards. You may exile a creature card from among the cards milled this way. If you do, this creature becomes a copy of that card, except it has this ability".
    // Trench Behemoth: [needs:other] no attack requirement for one creature: "target creature an opponent controls attacks during its controller's next combat phase if able".
    // Untaidake, the Cloud Keeper: [needs:other] no restricted mana "{T}, Pay 2 life: Add {C}{C}. Spend this mana only to cast legendary spells" (`LpPbManaUse` has no legendary-spells use).
    // Skull Storm: [needs:branch][needs:copy] no "Each opponent who can't loses half their life" (engine lane p3 has it), and no "copy it for each time you've cast your commander from the command zone this game".
    // Sigarda's Vanguard: [needs:choice] no "choose any number of creatures with different powers" (untargeted, and each pick must have a new power).
    // The Rani: [needs:token=Mark of the Rani, red Aura enchantment, enchant creature, enchanted creature gets +2/+2 and is goaded][needs:keyword-trigger] no "Whenever a goaded creature deals combat damage to one of your opponents".
    // Exterminator Magmarch: [needs:copy][needs:multiplayer] no "Whenever you cast an instant or sorcery spell that targets only a single nonland permanent an opponent controls ... choose [another opponent's permanent that spell could target]. The copy targets the chosen permanent".
    // Showstopping Surprise: [needs:other] no "Turn it face up if it's face down" for a target, and no "deals damage equal to its power to each other creature" without also hitting each opponent.
    // Swooping Pteranodon: [needs:keyword-trigger][needs:other] no trigger for "this creature or another Dinosaur you control with flying enters", and no delayed "At the beginning of the next end step, target land deals 3 damage to that creature".
    // Izzet Chemister: [needs:zone-cast] no "Cast any number of cards exiled with this creature without paying their mana costs" (a free-cast window over the source's exiled cards after it's sacrificed).
    // The First Doctor: [needs:keyword-trigger] no "Whenever you cast a spell with cascade", and no "search your library and/or graveyard for a card named TARDIS" to hand.
    // Pollenbright Wings: [needs:token=saproling_1_1_green] ready once merged.
    // Butch DeLoria, Tunnel Snake: [needs:count] no "+1/+1 until end of turn for each other Rogue and/or Snake you control" (a count over two types that counts a Rogue Snake once). The menace counter and "becomes a Rogue" exist.
    // Grip of Phyresis: [needs:other] no "attach that Equipment to it" for a targeted Equipment and the token just created (`AttachToCreated` attaches only the source).
    // Lu Xun, Scholar General: [needs:other] no horsemanship keyword.
    // Wingspan Mentor: [needs:counters] no "Put a +1/+1 counter on each creature you control with flying". The flying counter exists.
    // Valki, God of Lies: [needs:other][needs:copy] no "For each opponent, exile a creature card they revealed this way until Valki leaves the battlefield", no "{X}: Valki becomes a copy of" a card exiled with it, and Tibalt's emblem and -8 are missing.
    // Scattering Stroke: [needs:random] no clash with an opponent, and so no "If you win, at the beginning of your next main phase, you may add {C}".
    // Rod of Absorption: [needs:zone-cast][needs:other] no "exile it instead of putting it into a graveyard as it resolves" for each player's instants and sorceries, and no free casts from the source's exiled cards "with total mana value X or less".
    // Nezumi Graverobber // Nighteyes the Desecrator: [needs:other] no flip cards, and no "If no cards are in that graveyard".
    // Skaab Ruinator: [needs:cost] no additional cost "exile three creature cards from your graveyard" (each named by the player), also when cast from the graveyard.
    // From the Rubble: [needs:counters] no "return target creature card ... to the battlefield with a finality counter on it" for a target slot. The chosen-type filter exists.
    // Gift of Perfection: [needs:other] no assimilate, and no "Each opponent reveals cards until they reveal a creature card" with your pick of one among them.
    // Chrome Courier: [needs:branch] "reveal the top two cards, one to hand and one to the graveyard" exists; no "If you put an artifact card into your hand this way, you gain 3 life" after it.
    // Mysterious Stranger: [needs:random][needs:zone-cast] no "for each graveyard with an instant or sorcery card in it, exile target ... card from that graveyard", then a copy of one at random to cast free.
    // Arlinn, the Pack's Hope: [needs:other][needs:multiplayer] no daybound and nightbound, and no "Until your next turn, you may cast creature spells as though they had flash, and each creature you control enters with an additional +1/+1 counter".
    // Liberated Livestock: [needs:choice][needs:token=2/4 white Ox] no "For each of those tokens, you may put an Aura card from your hand and/or graveyard onto the battlefield attached to it".
    // Duskmantle Seer: [needs:multiplayer] no "each player reveals the top card of their library, loses life equal to that card's mana value, then puts it into their hand" (the engine's version is yours only).
    // Provoke the Trolls: [needs:branch] no "If a creature is dealt damage this way, it gets +5/+0" (the pump must not happen if the damage was prevented).
}
