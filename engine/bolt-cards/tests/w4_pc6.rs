//! Cards push 4, lane PC6. Scripts in src/scripts/w4_pc6.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

#[test]
fn every_lane_w4_pc6_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC6_SCRIPTED {
        supported(name);
    }
    // Parked (claims released).
    // Ride the Avalanche: [needs:other][needs:count] "The next spell you cast this turn can be cast as though it had flash" (only a whole-turn flash effect exists), and a delayed "When you next cast a spell this turn" trigger with a target and that spell's mana value
    // Shielding Plax: [needs:other] "can't be the target of spells or abilities your opponents control" by the Aura controller's opponents: hexproof goes by the creature's controller, wrong on an opponent's creature
    // Vanish into Memory: [needs:count][needs:other] draw cards equal to the exiled creature's power, return it at your next upkeep, and "If you do, discard cards equal to that creature's toughness"
    // Wulfgar of Icewind Dale: [needs:other] engine lane double: "If a creature you control attacking causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time"
    // Bold Plagiarist: [needs:counters] trigger "Whenever an opponent puts one or more counters on a creature they control", with "the same number and kind of counters" put on the source
    // Crafty Cutpurse: [needs:other] engine lane replace: "each token that would be created under an opponent's control this turn is created under your control instead"
    // Druidic Satchel: [needs:branch][needs:token=saproling_1_1_green] reveal the top card and do one of three things by its type (creature: token; land: onto the battlefield; else gain 2 life)
    // Fiery Encore: [needs:branch] "When you discard a nonland card this way": T8Effect::ReflexiveWithDiscardedManaValue also triggers for a land; it needs a nonland check
    // Jaya Ballard: [needs:other][needs:zone-cast] "Spend this mana only to cast instant or sorcery spells" for {R}{R}{R}, and an emblem "You may cast instant and sorcery spells from your graveyard" that exiles them after
    // Paradise Plume: [needs:keyword-trigger] "Whenever a player casts a spell of the chosen color": no cast trigger reads the source's chosen color, or any player's
    // Reef Worm: [needs:token=3/3 blue Fish with "When this token dies, create a 6/6 blue Whale creature token with 'When this token dies, create a 9/9 blue Kraken creature token.'"] and a grown token's ability can't make another token
    // Sapseep Forest: [needs:branch] "Activate only if you control two or more green permanents": a Condition counting your permanents of a color
    // Scholarship Sponsor: [needs:count][needs:choice] each player with fewer lands than the most searches for up to the difference in basic lands, tapped
    // Sproutback Trudge: [needs:zone-cast] lanes D (life gained discount) and E (cast it now) have the rest; still missing: an end step trigger that works while this card is in your graveyard ("At the beginning of your end step, if you gained life this turn")
    // Ethereal Valkyrie: [needs:zone-cast] "exile a card from your hand face down. It becomes foretold. Its foretell cost is its mana cost reduced by {2}": an effect that foretells a chosen card
    // Lys Alana Scarblade: [needs:cost] engine lane actcost: "Discard an Elf card" in an activation cost (lppb_discard_land_or_subtype also takes lands)
    // Masked Admirers: [needs:keyword-trigger] "Whenever you cast a creature spell" from your graveyard: graveyard_triggers has no cast trigger
    // Poison the Cup: [needs:branch] "If this spell was foretold": a Condition for the resolving spell
    // Roots of Wisdom: [needs:branch][needs:choice] return "a land card or Elf card" (untargeted) from your graveyard after milling, and "If you can't, draw a card"
    // Tales of the Ancestors: [needs:count] "Each player with fewer cards in hand than the player with the most cards in hand draws cards equal to the difference": no count is the greatest hand less this player's
    // Hour of Revelation: [needs:cost] "costs {3} less to cast if there are ten or more nonland permanents on the battlefield": a Reduction (or lane D W3cDCond) counting every player's
    // Living Twister: [needs:choice] "Return a tapped land you control to its owner's hand": ReturnLandYouControl offers untapped lands too
    // Murasa Rootgrazer: [needs:choice] "You may put a basic land card from your hand onto the battlefield" untapped: MayPutLandFromHand takes any land, BasicLandFromHandTapped enters tapped
    // Oona's Blackguard: [needs:multiplayer] engine lane batch: LpQYourCreatureWithPlusCounterDealsCombatDamageToPlayer doesn't record the damaged player, so "that player discards a card" is wrong at 3+ seats
    // Rise from the Grave: [needs:other] engine lane type: "That creature is a black Zombie in addition to its other colors and types" on a reanimated creature
    // Soaring Thought-Thief: [needs:branch] a StaticCondition "As long as an opponent has eight or more cards in their graveyard" (only the Reduction exists)
    // Stinkdrinker Bandit: [needs:keyword-trigger] "Whenever a Rogue you control attacks and isn't blocked": AttacksAndIsntBlocked is the source's own only
    // Whispersteel Dagger: [needs:zone-cast] "you may cast a creature spell from that player's graveyard this turn", with mana of any color: a one-spell permission for the damaged player's graveyard
    // Akim, the Soaring Wind: [needs:count] "Whenever you create one or more tokens for the first time each turn": the once-each-turn trigger also fires when tokens were created before Akim entered
    // Blood Curdle: [needs:counters] "Put a menace counter on a creature you control": an untargeted choice of the creature for a keyword counter (lane H's PutOnChosen puts +1/+1 counters only)
    // Boneyard Lurker: [needs:mutate] taken by engine lane mutate
    // Cairn Wanderer: [needs:branch] keywords from creature cards in all graveyards, with landwalk and protection of the kinds found
    // Chandra, Flamecaller: [needs:token=3/1 red Elemental with haste][needs:other] "Exile them at the beginning of the next end step" for plain created tokens (lane A has discard your hand, then draw that many plus one)
    // Ethereal Forager: [needs:choice] delve exile picks, and "an instant or sorcery card exiled with this creature": cards exiled by delve aren't linked
    // Haldan, Avid Arcanist: [needs:zone-cast][needs:counters] play lands and cast noncreature spells "from among cards you exiled that have fetch counters on them", with mana of any color
    // Insatiable Hemophage: [needs:mutate] taken by engine lane mutate
    // Lunar Mystic: [needs:keyword-trigger] "Whenever you cast an instant spell": cast triggers cover instants and sorceries together
    // Majestic Myriarch: [needs:branch] "gains flying until end of turn if you control a creature with flying", and so on for each keyword: a condition or count of your creatures with a keyword (lane A has the power and toughness)
    // Mindleecher: [needs:mutate] taken by engine lane mutate
    // Nascent Metamorph: [needs:copy] "target opponent reveals cards from the top of their library until they reveal a creature card. This creature becomes a copy of that card until end of turn"
    // New Perspectives: [needs:cost] "you may pay {0} rather than pay cycling costs" with seven or more cards in hand
    // Nikara, Lair Scavenger: [needs:other] trap: "Whenever another creature you control leaves the battlefield, if it had one or more counters on it" misses creatures that leave at the same time as Nikara (leaves_if_had_counter covers the rest)
    // Pako, Arcane Retriever: [needs:zone-cast][needs:counters] exile the top card of each player's library with a fetch counter on each, and a +1/+1 counter "for each noncreature card exiled this way"
    // Ravenous Gigantotherium: [needs:choice] engine lane targets: "X damage divided as you choose among up to X target creatures, where X is its power" on an enters trigger, then each deals damage to it (devour exists)
    // Savai Thundermane: [needs:keyword-trigger] engine lane c2: "Whenever you cycle a card" (only this card's own cycling, or any discard, triggers here), with a paid reflexive target
    // Selective Adaptation: [needs:choice] among the top seven, choose one card per keyword, then one onto the battlefield, the others to hand, the rest into the graveyard
    // Soulflayer: [needs:choice] delve exile picks, and keywords from the creature cards exiled with its delve
    // Spellpyre Phoenix: [needs:branch] "if you cycled two or more cards this turn", checked at each end step from your graveyard (lane E has the filter for cards with cycling)
    // Strength of the Tajuru: [needs:cost][needs:choice] {X} and multikicker chosen for one cast, and one more target for each kick
    // Temur Charm: [needs:other] engine lane restrict: "Creatures with power 3 or less can't block this turn", checked as blockers are declared (creatures that enter or shrink later too), not fixed on resolution
    // Unexpectedly Absent: [needs:other] engine lane tuck: "into its owner's library just beneath the top X cards of that library"
    // Wort, the Raidmother: [needs:copy][needs:token=1/1 red and green Goblin Warrior] "Each red or green instant or sorcery spell you cast has conspire": conspire is only a printed flag
    // Alms Collector: [needs:other] engine lane replace: "If an opponent would draw two or more cards, instead you and that player each draw a card"
    // Azor's Gateway: [needs:branch] "If cards with five or more different mana values are exiled with Azor's Gateway", then 5 life, untap and transform; its back face adds {T}: X mana, X your life total
    // Dennick, Pious Apprentice: [needs:other] "Cards in graveyards can't be the targets of spells or abilities"; the back face triggers on creature cards put into graveyards, once each turn
    // Dowsing Dagger: [needs:token=0/2 green Plant with defender] the token is the only piece I found missing (Lost Vale's three mana and "you may transform" exist)
    // Elbrus, the Binding Blade: [needs:other] unattach this Equipment, then transform it; and the back face's "Whenever a player loses the game" trigger
    // Fatespinner: [needs:choice][needs:multiplayer] "that player chooses draw step, main phase, or combat phase. The player skips each instance of the chosen step or phase this turn"
    // Frontline Heroism: [needs:copy][needs:keyword-trigger][needs:token=1/1 red Soldier with haste] "Whenever you cast a spell that targets only a single creature you control", and a copy that targets the created token
    // Garruk Relentless: [needs:other] state trigger "When Garruk has two or fewer loyalty counters on him, transform him", and a creature dealing damage equal to its power to its planeswalker source
    // Hungry Lynx: [needs:other][needs:token=1/1 black Rat with deathtouch] "Cats you control have protection from Rats": a protection-from-subtype grant to a group (only Auras grant it)
    // Reinterpret: [needs:zone-cast][needs:count] zonecast2: a free cast from hand capped by the countered spell's mana value counting its chosen X (ManaValueOfSlot leaves X out, and W3cEMv::AtMostNoted has no hand pool): "cast a spell with equal or lesser mana value from your hand without paying its mana cost"
    // Dimension X Pizzasaur: [needs:count] count2: a reflexive "When you do" target limited by "mana value less than or equal to the number of counters among permanents you control"
    // Electric Seaweed: [needs:keyword-trigger] delay: "until end of turn, whenever another creature dies": the delayed CreatureDiesThisTurn counts the source's own death too, and the filtered W3cC one is only watched when a card also has a lane C trigger or effect
    // Foot Chopper: [needs:keyword-trigger] atktrig: EquippedDealsCombatDamageToPlayer doesn't record which creature dealt the damage: "you may sacrifice it. If you do, draw cards equal to its power"
    // Level Up: [needs:keyword-trigger] atktrig: an attack trigger granted to the enchanted creature, controlled by that creature's controller: "Enchanted creature has \"Whenever this creature attacks, double the number of +1/+1 counters on it. Then if it has power 10 or greater, draw a card.\""
    // Mole Module: [needs:zone-cast] group: "mill four cards. You may put a permanent card from among them onto the battlefield": no choice of any permanent card among the cards just milled
    // Raphael, the Muscle: [needs:other] prevent: damage doubling limited to some of your creatures: "Double all damage that creatures you control with counters on them would deal"
    // Splinter, the Mentor: [needs:keyword-trigger] dietrig: "Whenever Splinter or another nontoken creature you control leaves the battlefield": creatures leaving at the same time as Splinter are missed
    // Swift Demise: [needs:count] group: an untargeted group by damage dealt this turn: "destroy each creature you don't control that was dealt damage this turn"
    // Tokka & Rahzar, Unsupervised: [needs:keyword-trigger] dietrig: "Whenever another nontoken creature you control leaves the battlefield": creatures leaving at the same time as the source are missed
    // Flourishing Defenses: [needs:counters] counters2: no trigger for "Whenever a -1/-1 counter is put on a creature" (once for each counter)
    // Grave Venerations: [needs:branch] cond: no intervening condition for a trigger: "if you're the monarch" (W3cBCond::YouAreMonarch is only read on resolution)
    // Hapatra, Vizier of Poisons: [needs:counters] counters2: no trigger for "Whenever you put one or more -1/-1 counters on a creature"
    // Massacre Girl, Known Killer: [needs:other] scope: "Creatures you control have wither", and a death trigger reading last-known toughness: "if its toughness was less than 1"
    // Oft-Nabbed Goat: [needs:cost] actcost2: "Only your opponents may activate this ability", with its activator drawing and gaining control
    // Sinister Gnarlbark: [needs:counters] counters2: a mandatory "blight 1" with the player choosing the creature (only MayBlightThen exists)
    // Titan of Industry: [needs:counters] counters2: "Put a shield counter on a creature you control", chosen without targeting
    // Vernal Sovereign: [needs:token=green and white Elemental with "This token's power and toughness are each equal to the number of creatures you control."] tokens: a token with a characteristic-defining power and toughness
    // Wickersmith's Tools: [needs:counters] counters2: no trigger for "Whenever one or more -1/-1 counters are put on a creature"
    // Centaur Vinecrasher: [needs:keyword-trigger] casttrig: "Whenever a land card is put into a graveyard from anywhere", any player's, working from your graveyard
    // Depthshaker Titan: [needs:other] scope: "any number of target noncreature artifacts you control become 3/3 artifact creatures", and melee granted to each artifact creature you control
    // Evendo Brushrazer: [needs:zone-cast] zonecast2: "During your turn, as long as you've sacrificed a nontoken permanent this turn, you may play cards exiled with this creature"
    // Gavel of the Righteous: [needs:cost][needs:branch] actcost2: "Equip—Pay {3} or remove a counter from this Equipment" (a counter of any kind as a cost: W3cHCost::remove takes nothing off for Kinds::Any), and "four or more counters" of any kind for a static ability
    // Groundskeeper: [needs:other] restrict2: "target basic land card from your graveyard": the graveyard target check doesn't read basic_only
    // Loamcrafter Faun: [needs:count] group: "you may discard one or more land cards. When you do, return up to that many target nonland permanent cards"
    // Szarel, Genesis Shepherd: [needs:keyword-trigger] dietrig: "Whenever you sacrifice another nontoken permanent": permanents sacrificed at the same time as Szarel are missed
    // Avalanche of Sector 7: [needs:keyword-trigger] acttrig: no trigger for "Whenever an opponent activates an ability of an artifact they control"
    // Blitzball Stadium: [needs:counters][needs:keyword-trigger] counters2, atktrig: "When this artifact enters, support X" (an enters trigger's X is 0), and a granted combat damage trigger drawing "a card for each kind of counter on it"
    // Cait Sith, Fortune Teller: [needs:keyword-trigger] count2: "When you exile a card this way, target creature you control gets +X/+0", X the exiled card's mana value
    // Celes, Rune Knight: [needs:keyword-trigger] group: "Whenever one or more other creatures you control enter, if one or more of them entered from a graveyard or was cast from a graveyard" as one batch
    // Coin of Fate: [needs:cost] actcost2: "Exile two creature cards from your graveyard" as a cost, and an opponent then choosing between the exiled cards
    // Conformer Shuriken: [needs:keyword-trigger] atktrig: an attack trigger granted to the equipped creature, and +1/+1 counters "equal to the difference" of two powers
    // Cyan, Vengeful Samurai: [needs:keyword-trigger] dietrig: "Whenever one or more creature cards leave your graveyard" as one batch (CreatureCardLeavesYourGraveyard triggers for each card)
    // Emet-Selch of the Third Seat: [needs:zone-cast] zonecast2: "Spells you cast from your graveyard cost {2} less", and casting a target card from your graveyard on a once-each-turn trigger for "one or more opponents lose life"
    // Endless Detour: [needs:other] tuck: one target that is a "spell, nonland permanent, or card in a graveyard", put by its owner "on their choice of the top or bottom of their library"
    // Espers to Magicite: [needs:copy] copy2: "choose up to one target creature card exiled this way. Create a token that's a copy of that card, except it's an artifact and it loses all other card types"
    // Estinien Varlineau: [needs:count] count2: "the number of your opponents who were dealt combat damage by Estinien Varlineau or a Dragon this turn"
    // Forge of Heroes: [needs:other] restrict2: a target filter for "target commander that entered this turn"
    // Furious Rise: [needs:zone-cast] zonecast2: "You may play that card until you exile another card with this enchantment"
    // Gatta and Luzzu: [needs:other] prevent: "If damage would be dealt to that creature this turn, prevent that damage and put that many +1/+1 counters on it"
    // Gau, Feral Youth: [needs:branch] cond: no condition for "if a card left your graveyard this turn" on a trigger
    // Hildibrand Manderville // Gentleman's Rise: [needs:zone-cast] zonecast2: "When Hildibrand Manderville dies, you may cast it from your graveyard as an Adventure until the end of your next turn"
    // Interceptor, Shadow's Hound: [needs:keyword-trigger] atktrig: "Whenever you attack with one or more legendary creatures" working from your graveyard, returning "tapped and attacking"
    // Kefka, Dancing Mad: [needs:zone-cast] zonecast2: casting any number of the cards exiled this way for free, then "each player who owns a spell you cast this way loses life equal to its mana value"
    // Locke, Treasure Hunter: [needs:zone-cast] zonecast2: "Until end of turn, you may cast a spell from among those cards", one spell from cards milled into every graveyard
    // Mog, Moogle Warrior: [needs:count] group: "each player may discard a card. Each player who discarded a card this way draws a card", then by the types of the cards discarded
    // O'aka, Traveling Merchant: [needs:cost] actcost2: "Remove a counter from a nonland permanent you control" (W3cHCost::from_any_permanent offers lands too)
    // Observed Stasis: [needs:count] count2: "draw a card for each tapped creature its controller controls", the enchanted creature's controller
    // SOLDIER Military Program: [needs:branch] cond: "If you control a commander, you may choose both instead" on a triggered ability (last_mode_needs_commander is read for spells only)
    // Sabin, Master Monk: [needs:zone-cast] zonecast2: "Blitz—{2}{R}{R}, Discard a card", and "You may cast this card from your graveyard using its blitz ability"
    // Sephiroth, Fallen Hero: [needs:other][needs:cost] scope, actcost2: "each modified creature you control has base power and toughness 7/5", and "Sacrifice a modified creature" as a cost from the graveyard
    // Shadow, Mysterious Assassin: [needs:count] count2: "sacrifice another nonland permanent", then "life equal to the mana value of the sacrificed permanent" (MaySacrificeNonland offers the source too and doesn't record the permanent)
    // Shelinda, Yevon Acolyte: [needs:branch] cond: comparing the entering creature's power with the source's: "if its power is less than Shelinda's power. Otherwise, ..."
    // Sin, Unending Cataclysm: [needs:counters] counters2: "As Sin enters, remove all counters from any number of artifacts, creatures, and enchantments", then entering with twice that many
    // Strago and Relm: [needs:zone-cast] zonecast2: "exiles cards from the top of their library until they exile an instant, sorcery, or creature card. You may cast that card", then haste and a sacrifice for a creature spell
}

#[test]
fn soul_of_innistrad_returns_up_to_three_creature_cards() {
    let mut g = game2();
    let soul = put(&mut g, 0, "Soul of Innistrad");
    assert!(g.keywords(soul).has(Keywords::DEATHTOUCH));
    let mine =
        ["Grizzly Bears", "Grizzly Bears", "Serra Angel", "Llanowar Elves"].map(|n| graveyard(&mut g, 0, n));
    let murder = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "Serra Angel");
    assert!(
        !g.legal_actions().contains(&Action::Activate(soul, 1)),
        "the second ability works only from the graveyard"
    );
    act(&mut g, Action::Activate(soul, 0));
    for i in 0..3 {
        let offered = object_targets(&g);
        assert!(
            !offered.contains(&murder) && !offered.contains(&theirs),
            "your creature cards only"
        );
        for (j, c) in mine.iter().enumerate() {
            assert_eq!(
                offered.contains(c),
                j >= i,
                "slot {i}, card {j}: a chosen card isn't offered again"
            );
        }
        act(&mut g, Action::Target(Target::Object(mine[i])));
    }
    settle(&mut g);
    let zones = mine.map(|c| g.obj(c).zone);
    assert_eq!(zones, [Zone::Hand, Zone::Hand, Zone::Hand, Zone::Graveyard]);
    assert_eq!(g.obj(soul).zone, Zone::Battlefield);
}

#[test]
fn soul_of_innistrad_exiles_itself_from_the_graveyard_at_instant_speed() {
    let mut g = game2();
    let soul = graveyard(&mut g, 0, "Soul of Innistrad");
    let [a, b] = ["Grizzly Bears", "Serra Angel"].map(|n| graveyard(&mut g, 0, n));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::Activate(soul, 1)),
        "on an opponent's turn too"
    );
    assert!(
        !legal.contains(&Action::Activate(soul, 0)),
        "the first ability works only on the battlefield"
    );
    act(&mut g, Action::Activate(soul, 1));
    run(&mut g, only(vec![a]));
    let zones = [soul, a, b].map(|c| g.obj(c).zone);
    assert_eq!(
        zones,
        [Zone::Exile, Zone::Hand, Zone::Graveyard],
        "fewer than three is fine"
    );
}

// ---------------------------------------------------------------- round two: helpers

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn counters(g: &mut Game, c: ObjId, n: i32) {
    g.objects[c.0 as usize].counters += n;
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// `answer` when it's legal, else what `f` says.
fn or_else(answer: Action, f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| if can(g, answer) { answer } else { f(g) }
}

/// Seat 0's creatures attack seat `q`; what triggers resolves, answered by `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat with no blocks, to the second main phase, answered by `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

// ---------------------------------------------------------------- the cards that waited for the merge

#[test]
fn treacherous_terrain_counts_each_opponents_own_lands_at_four_seats() {
    let mut g = multi(4);
    for _ in 0..3 {
        put(&mut g, 2, "Forest");
    }
    let c = hand(&mut g, 0, "Treacherous Terrain");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 15, 12, 15]);
}

#[test]
fn treacherous_terrain_landcycles_for_a_basic() {
    let mut g = game2();
    let forest = library(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Treacherous Terrain");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, or_else(Action::Pick(forest), first));
    assert_eq!((zone(&g, c), zone(&g, forest)), (Zone::Graveyard, Zone::Hand));
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn bonders_ornament_draws_one_for_each_player_with_one_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Bonder's Ornament");
    for _ in 0..2 {
        put(&mut g, 2, "Bonder's Ornament");
    }
    let before = hands(&g);
    act(&mut g, Action::Activate(mine, 0));
    settle(&mut g);
    let after = hands(&g);
    let drawn: Vec<usize> = (0..4).map(|p| after[p] - before[p]).collect();
    assert_eq!(drawn, vec![1, 0, 1, 0], "one card, however many Ornaments");
}

#[test]
fn cultivator_of_blades_fabricates_and_may_pump_the_other_attackers() {
    for (answer, plus, servos) in [(Action::Yes, 2, 0), (Action::No, 0, 2)] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Cultivator of Blades");
        cast_with(&mut g, c, or_else(answer, first));
        assert_eq!((g.obj(c).counters, tokens(&g, 0, "Servo").len()), (plus, servos));
    }
    for (answer, x) in [(Action::Yes, 3), (Action::No, 0)] {
        let mut g = multi(4);
        let c = put(&mut g, 0, "Cultivator of Blades");
        counters(&mut g, c, 2);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Serra Angel");
        attack(&mut g, &[c, bear], 2, or_else(answer, first));
        assert_eq!(pt(&g, bear), (2 + x, 2 + x));
        assert_eq!(
            (pt(&g, c), pt(&g, home)),
            ((3, 3), (4, 4)),
            "only other attackers"
        );
        to_main2(&mut g, first);
        assert_eq!(life(&g), vec![40, 40, 40 - 5 - x, 40]);
    }
}

#[test]
fn boneyard_mycodrax_counts_other_creature_cards_and_scavenges() {
    let mut g = game2();
    let m = put(&mut g, 0, "Boneyard Mycodrax");
    for n in ["Grizzly Bears", "Serra Angel", "Murder"] {
        graveyard(&mut g, 0, n);
    }
    graveyard(&mut g, 1, "Grizzly Bears");
    assert_eq!(pt(&g, m), (2, 2));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let dead = graveyard(&mut g, 0, "Boneyard Mycodrax");
    assert_eq!(pt(&g, m), (3, 3), "another Mycodrax is a creature card too");
    act(&mut g, Action::Activate(dead, 0));
    run(&mut g, only(vec![bear]));
    assert_eq!(zone(&g, dead), Zone::Exile);
    assert_eq!(
        g.obj(bear).counters,
        2,
        "the two other creature cards, as it was exiled"
    );
}

#[test]
fn sequence_engine_exiles_a_card_of_mana_value_x_for_a_fractal() {
    let mut g = game2();
    let engine = put(&mut g, 0, "Sequence Engine");
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let x = |x| Action::ActivateX {
        id: engine,
        n: 0,
        victim: None,
        x,
    };
    act(&mut g, x(2));
    run(&mut g, |g| {
        assert_eq!(
            object_targets(g),
            vec![bear],
            "mana value 2 only, in any graveyard"
        );
        Action::Target(obj(bear))
    });
    assert_eq!((zone(&g, bear), zone(&g, angel)), (Zone::Exile, Zone::Graveyard));
    let fractals = tokens(&g, 0, "Fractal");
    assert_eq!(fractals.len(), 1);
    assert_eq!((g.obj(fractals[0]).counters, pt(&g, fractals[0])), (2, (2, 2)));
}

#[test]
fn sequence_engine_with_x_zero_makes_a_token_that_dies() {
    let mut g = game2();
    put(&mut g, 0, "Glorious Anthem");
    let engine = put(&mut g, 0, "Sequence Engine");
    let free = graveyard(&mut g, 0, "Ornithopter");
    act(
        &mut g,
        Action::ActivateX {
            id: engine,
            n: 0,
            victim: None,
            x: 0,
        },
    );
    run(&mut g, only(vec![free]));
    assert_eq!(zone(&g, free), Zone::Exile);
    let fractals = tokens(&g, 0, "Fractal");
    assert_eq!(fractals.len(), 1, "still created; the Anthem keeps it alive");
    assert_eq!((g.obj(fractals[0]).counters, pt(&g, fractals[0])), (0, (1, 1)));
}

#[test]
fn kalemnes_captain_becomes_monstrous_once_and_exiles_artifacts_and_enchantments() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalemne's Captain");
    let gone = [
        put(&mut g, 0, "Sol Ring"),
        put(&mut g, 1, "Glorious Anthem"),
        put(&mut g, 1, "Ornithopter"),
    ];
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!((g.obj(k).counters, pt(&g, k)), (3, (8, 8)));
    assert_eq!(gone.map(|c| zone(&g, c)), [Zone::Exile; 3]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!(
        (g.obj(k).counters, zone(&g, ring)),
        (3, Zone::Battlefield),
        "already monstrous"
    );
}

#[test]
fn decoy_gambit_asks_each_creatures_controller_at_four_seats() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Decoy Gambit");
    let before = g.players[0].hand.len();
    let mut asked = Vec::new();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| match g.pending {
        Pending::Decide(p) => {
            asked.push(p);
            if p == 2 {
                Action::Yes
            } else {
                Action::No
            }
        }
        _ => theirs
            .iter()
            .map(|&x| Action::Target(obj(x)))
            .find(|&a| can(g, a))
            .unwrap_or_else(|| first(g)),
    });
    assert_eq!(asked, vec![1, 2, 3], "each controller chooses, in turn order");
    let zones: Vec<Zone> = theirs.iter().map(|&x| zone(&g, x)).collect();
    assert_eq!(zones, vec![Zone::Hand, Zone::Battlefield, Zone::Hand]);
    assert_eq!(
        g.players[0].hand.len(),
        before - 1 + 1,
        "the spell left, seat 2 let us draw one"
    );
}

#[test]
fn decoy_gambit_may_leave_opponents_out() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Decoy Gambit");
    let before = g.players[0].hand.len();
    cast_with(&mut g, c, only(vec![theirs[1]]));
    let zones: Vec<Zone> = theirs.iter().map(|&x| zone(&g, x)).collect();
    assert_eq!(zones, vec![Zone::Battlefield, Zone::Hand, Zone::Battlefield]);
    assert_eq!(g.players[0].hand.len(), before - 1);
}

// ---------------------------------------------------------------- round two's list

#[test]
fn bebop_finds_rocksteady_for_the_target_player_at_four_seats() {
    let mut g = multi(4);
    let theirs = library(&mut g, 2, "Rocksteady, Mutant Marauder");
    let mine = library(&mut g, 0, "Rocksteady, Mutant Marauder");
    let b = hand(&mut g, 0, "Bebop, Skull & Crossbones");
    act(&mut g, Action::Cast(b));
    run(&mut g, |g| {
        let (target, card) = (Action::Target(Target::Player(2)), Action::Pick(theirs));
        if can(g, target) {
            target
        } else {
            assert_eq!(g.pending, Pending::Decide(2), "the target player searches");
            card
        }
    });
    assert_eq!((zone(&g, theirs), zone(&g, mine)), (Zone::Hand, Zone::Library));
}

#[test]
fn bebop_may_draw_and_lose_life_for_its_counters_at_four_seats() {
    for (answer, x) in [(Action::Yes, 3), (Action::No, 0)] {
        let mut g = multi(4);
        let b = put(&mut g, 0, "Bebop, Skull & Crossbones");
        counters(&mut g, b, 2);
        g.objects[b.0 as usize].stun = 1; // a counter of any kind counts
        let before = g.players[0].hand.len();
        attack(&mut g, &[b], 2, first);
        to_main2(&mut g, or_else(answer, first));
        assert_eq!(g.players[0].hand.len(), before + x);
        assert_eq!(life(&g), vec![40 - x as i32, 40, 36, 40]);
    }
}

#[test]
fn high_score_adds_a_counter_and_draws_with_the_greatest_power() {
    for (foe, drawn) in [("Grizzly Bears", 1), ("Serra Angel", 0)] {
        let mut g = game2();
        put(&mut g, 0, "High Score");
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, foe);
        let feeder = put(&mut g, 0, "Carrion Feeder");
        let food = put(&mut g, 0, "Ornithopter");
        act(&mut g, Action::ActivateWith(feeder, 0, food));
        settle(&mut g);
        assert_eq!(g.obj(feeder).counters, 2, "one plus one");
        assert_eq!(g.power(bear), 2);
        let before = g.players[0].hand.len();
        advance(&mut g, |g| {
            g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
        });
        assert_eq!(g.players[0].hand.len(), before + drawn, "against {foe}");
    }
}

#[test]
fn burning_curiosity_exiles_two_or_three_until_your_next_turn_ends_at_four_seats() {
    for blight in [false, true] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let tops: Vec<ObjId> = (0..4).map(|_| library(&mut g, 0, "Grizzly Bears")).collect();
        let c = hand(&mut g, 0, "Burning Curiosity");
        assert!(
            !can(&g, Action::CastModal(c, 1)),
            "three cards only with the blight"
        );
        act(
            &mut g,
            if blight {
                Action::CastWith(c, mine)
            } else {
                Action::CastModal(c, 0)
            },
        );
        settle(&mut g);
        assert_eq!(g.obj(mine).counters, -i32::from(blight));
        let exiled: Vec<ObjId> = tops
            .iter()
            .copied()
            .filter(|&x| zone(&g, x) == Zone::Exile)
            .collect();
        assert_eq!(exiled.len(), if blight { 3 } else { 2 });
        assert!(can(&g, Action::Cast(exiled[0])));
        turn_of(&mut g, 7, 0);
        assert!(can(&g, Action::Cast(exiled[1])), "through your next turn");
        turn_of(&mut g, 11, 0);
        assert!(!can(&g, Action::Cast(exiled[1])), "and no longer");
    }
}

#[test]
fn carnifex_demon_enters_with_two_and_spreads_them() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Serra Angel");
    let small = put(&mut g, 1, "Llanowar Elves");
    let d = hand(&mut g, 0, "Carnifex Demon");
    cast_with(&mut g, d, first);
    assert_eq!((g.obj(d).counters, pt(&g, d)), (-2, (4, 4)));
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(
        (pt(&g, d), pt(&g, mine), pt(&g, theirs)),
        ((5, 5), (5, 5), (3, 3))
    );
    assert_eq!(zone(&g, small), Zone::Graveyard);
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!((pt(&g, d), pt(&g, theirs)), ((6, 6), (2, 2)));
    assert!(!can(&g, Action::Activate(d, 0)), "no counter left to remove");
}

#[test]
fn eventides_shadow_draws_and_loses_life_for_the_counters_chosen() {
    for want in [0usize, 2, 3] {
        let mut g = game2();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Serra Angel");
        counters(&mut g, mine, 1);
        counters(&mut g, theirs, 2);
        let c = hand(&mut g, 0, "Eventide's Shadow");
        let before = g.players[0].hand.len();
        let mut taken = 0;
        cast_with(&mut g, c, |g| {
            let pick = [theirs, mine].map(Action::Pick).into_iter().find(|&a| can(g, a));
            match pick {
                Some(a) if taken < want => {
                    taken += 1;
                    a
                }
                _ => Action::No,
            }
        });
        assert_eq!(taken, want);
        let left = (g.obj(mine).counters + g.obj(theirs).counters) as usize;
        assert_eq!(left, 3 - want);
        assert_eq!(g.players[0].hand.len(), before - 1 + want);
        assert_eq!(life(&g), vec![40 - want as i32, 40]);
    }
}

#[test]
fn ferrafor_makes_saprolings_for_the_target_players_counters_at_four_seats() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Serra Angel");
    counters(&mut g, theirs, 2);
    g.objects[theirs.0 as usize].stun = 1;
    let other = put(&mut g, 1, "Grizzly Bears");
    counters(&mut g, other, 5);
    let f = hand(&mut g, 0, "Ferrafor, Young Yew");
    cast_with(&mut g, f, pick(vec![Target::Player(2)]));
    assert_eq!(tokens(&g, 0, "Saproling").len(), 3);
}

#[test]
fn ferrafor_doubles_each_kind_of_counter() {
    let mut g = game2();
    let f = put(&mut g, 0, "Ferrafor, Young Yew");
    let bear = put(&mut g, 1, "Grizzly Bears");
    counters(&mut g, bear, 3);
    g.objects[bear.0 as usize].stun = 2;
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, only(vec![bear]));
    assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (6, 4));
}

#[test]
fn shatter_the_sky_draws_for_players_with_a_big_creature_at_four_seats() {
    let mut g = multi(4);
    let all = [
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 2, "Serra Angel"),
        put(&mut g, 2, "Colossal Dreadmaw"),
        put(&mut g, 3, "Serra Angel"),
    ];
    let c = hand(&mut g, 0, "Shatter the Sky");
    let before = hands(&g);
    cast_with(&mut g, c, first);
    let after = hands(&g);
    let change: Vec<i32> = (0..4).map(|p| after[p] as i32 - before[p] as i32).collect();
    assert_eq!(
        change,
        vec![-1, 0, 1, 1],
        "one card with two big creatures, none with a small one"
    );
    assert_eq!(all.map(|x| zone(&g, x)), [Zone::Graveyard; 4]);
}

#[test]
fn wickerbough_elder_trades_its_counter_for_an_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let e = hand(&mut g, 0, "Wickerbough Elder");
    cast_with(&mut g, e, first);
    assert_eq!(pt(&g, e), (3, 3));
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, only(vec![ring]));
    assert_eq!((zone(&g, ring), pt(&g, e)), (Zone::Graveyard, (4, 4)));
    put(&mut g, 1, "Sol Ring");
    assert!(!can(&g, Action::Activate(e, 0)), "no counter left to remove");
}

#[test]
fn edgar_casts_one_artifact_spell_from_the_graveyard_each_turn_tapped() {
    let mut g = game2();
    put(&mut g, 0, "Edgar, Master Machinist");
    let [stone, ring, bear] = ["Mind Stone", "Sol Ring", "Grizzly Bears"].map(|n| graveyard(&mut g, 0, n));
    let way = |g: &Game, c: ObjId| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == c))
    };
    assert!(way(&g, bear).is_none(), "artifact spells only");
    let a = way(&g, stone).expect("Mind Stone from the graveyard");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!((zone(&g, stone), g.obj(stone).tapped), (Zone::Battlefield, true));
    assert!(way(&g, ring).is_none(), "once each turn");
    turn_of(&mut g, 4, 1);
    assert!(way(&g, ring).is_none(), "your turns only");
    turn_of(&mut g, 5, 0);
    assert!(way(&g, ring).is_some());
}

#[test]
fn edgar_attacks_with_the_greatest_mana_value_among_your_artifacts() {
    let mut g = game2();
    let e = put(&mut g, 0, "Edgar, Master Machinist");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Hedron Archive");
    put(&mut g, 1, "Sequence Engine");
    attack(&mut g, &[e], 1, first);
    assert_eq!(pt(&g, e), (6, 4), "2 plus Hedron Archive's 4");
}

#[test]
fn maester_seymour_grows_another_creature_and_becomes_monstrous() {
    let mut g = game2();
    let m = put(&mut g, 0, "Maester Seymour");
    counters(&mut g, m, 1); // power 2
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    counters(&mut g, theirs, 4);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || g.step == Step::Main2
    });
    assert_eq!(object_targets(&g), vec![bear], "another creature you control");
    run(&mut g, only(vec![bear]));
    assert_eq!(g.obj(bear).counters, 2);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).counters, 1 + 3, "its own counter and the bear's two");
    for land in ["Forest", "Plains"] {
        for id in named(&g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).counters, 4, "already monstrous");
}

#[test]
fn stitch_together_reanimates_only_with_threshold() {
    for (others, to) in [(5, Zone::Hand), (6, Zone::Battlefield)] {
        let mut g = game2();
        let angel = graveyard(&mut g, 0, "Serra Angel");
        for _ in 0..others {
            graveyard(&mut g, 0, "Murder");
        }
        let c = hand(&mut g, 0, "Stitch Together");
        cast_with(&mut g, c, only(vec![angel]));
        assert_eq!(zone(&g, angel), to, "{} cards in the graveyard", others + 1);
    }
}
