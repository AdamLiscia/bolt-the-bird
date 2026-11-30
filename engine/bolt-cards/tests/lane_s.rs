//! Lane S (2026-11-30): a card put onto the battlefield "under your control" enters under that
//! player's control (CR 110.2a), not its owner's; and creatures entering at the same time see each
//! other enter (CR 603.6a).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool at player 0's first main phase on turn 3, five of each basic
/// for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// Both players have a Dazzling Angel ("whenever another creature you control enters, you gain 1
/// life"); player 1's graveyard has an Elvish Visionary ("when this creature enters, draw a card").
/// Returns the Visionary.
fn angels_and_their_visionary(g: &mut Game) -> ObjId {
    put(g, 0, "Dazzling Angel");
    put(g, 1, "Dazzling Angel");
    g.add_card(1, cid("Elvish Visionary"), Zone::Graveyard)
}

/// After `vis` (player 1's card) came back under player 0's control: only player 0's Angel
/// triggered, and the Visionary's own draw was player 0's.
fn entered_under_player_0(g: &Game, vis: ObjId, hands: [usize; 2]) {
    assert_eq!(g.obj(vis).zone, Zone::Battlefield);
    assert_eq!(g.obj(vis).controller, 0);
    assert_eq!(
        g.players[0].life, 41,
        "your Angel saw it enter under your control"
    );
    assert_eq!(g.players[1].life, 40, "its owner's Angel didn't trigger");
    assert_eq!(
        g.players[0].hand.len(),
        hands[0] + 1,
        "its enters trigger is yours: you drew"
    );
    assert_eq!(g.players[1].hand.len(), hands[1], "its owner didn't draw");
}

#[test]
fn rise_of_the_dark_realms_returns_an_opponents_creature_under_your_control() {
    let mut g = table();
    let vis = angels_and_their_visionary(&mut g);
    let rise = hand(&mut g, 0, "Rise of the Dark Realms");
    let hands = [g.players[0].hand.len() - 1, g.players[1].hand.len()];
    play(&mut g, rise, false, &[], &[]);
    entered_under_player_0(&g, vis, hands);
}

#[test]
fn animate_dead_on_an_opponents_creature_card_enters_under_your_control() {
    let mut g = table();
    let vis = angels_and_their_visionary(&mut g);
    let ad = hand(&mut g, 0, "Animate Dead");
    let hands = [g.players[0].hand.len() - 1, g.players[1].hand.len()];
    play(&mut g, ad, false, &[obj(vis)], &[]);
    assert_eq!(g.obj(ad).zone, Zone::Battlefield);
    entered_under_player_0(&g, vis, hands);
}

/// Casts `spell` (which may ask which creature type) and passes until the stack is empty, picking
/// `pick` for each Twilight Diviner trigger and declining its surveil. Returns the legal actions each
/// Diviner trigger offered.
fn cast_collecting_diviner_offers(
    g: &mut Game,
    spell: ObjId,
    pick: ObjId,
    others: &[ObjId],
) -> Vec<Vec<Action>> {
    act(g, Action::Cast(spell));
    let mut offers = Vec::new();
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        if !matches!(g.pending, Pending::Decide(_)) {
            act(g, Action::PassPriority);
            continue;
        }
        if let Some(bolt_core::Decision::ReanimateAllOfType { options }) = &g.decision {
            let i = options.iter().position(|t| t == "Elf").expect("Elf is offered");
            act(g, Action::Mode(i as u8));
            continue;
        }
        let legal = g.legal_actions();
        if others.iter().any(|&o| legal.contains(&Action::Pick(o))) {
            offers.push(legal);
            act(g, Action::Pick(pick));
        } else {
            act(g, Action::No); // the surveil 2
        }
    }
    offers
}

#[test]
fn bloodline_bidding_returning_twilight_diviner_with_two_others_gives_one_trigger_for_both() {
    // CR 603.6a: the Diviner and the two other Elves enter at the same time and see each other,
    // even the ones moved before it.
    let mut g = table();
    let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
    let mystic = g.add_card(0, cid("Elvish Mystic"), Zone::Graveyard);
    let d = g.add_card(0, cid("Twilight Diviner"), Zone::Graveyard); // moved last
    let bb = hand(&mut g, 0, "Bloodline Bidding");
    let offers = cast_collecting_diviner_offers(&mut g, bb, elves, &[elves, mystic]);
    for c in [elves, mystic, d] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
    assert_eq!(offers.len(), 1, "one trigger");
    let offered = &offers[0];
    assert_eq!(offered.len(), 2, "both others, not the Diviner: {offered:?}");
    assert!(offered.contains(&Action::Pick(elves)) && offered.contains(&Action::Pick(mystic)));
    assert_eq!(tokens(&g, 0, "Llanowar Elves").len(), 1);
}

#[test]
fn living_death_returns_from_exile_so_twilight_diviner_doesnt_trigger() {
    // Living Death exiles the creature cards, then puts the exiled cards onto the battlefield: they
    // enter from exile, not from a graveyard, so the Diviner's "if they entered or were cast from a
    // graveyard" isn't met. All three still enter together (CR 603.6a).
    let mut g = table();
    let lions = g.add_card(0, cid("Savannah Lions"), Zone::Graveyard);
    let d = g.add_card(0, cid("Twilight Diviner"), Zone::Graveyard);
    let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
    let ld = hand(&mut g, 0, "Living Death");
    let offers = cast_collecting_diviner_offers(&mut g, ld, lions, &[lions, elves]);
    for c in [lions, d, elves] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
    assert!(offers.is_empty(), "{offers:?}");
    assert!(tokens(&g, 0, "Savannah Lions").is_empty());
}
