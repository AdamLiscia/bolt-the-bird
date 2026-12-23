//! Mana costs and paying them from lands (CR 106, 202, 601.2g-h).

use crate::Color;

/// A mana cost: generic mana plus colored pips. Hybrid and X costs come in later milestones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ManaCost {
    pub generic: u8,
    /// Colored pips, indexed in WUBRG order.
    pub colored: [u8; 5],
    /// Hybrid pips such as {B/G}, by color pair (see [`pair_index`]).
    pub hybrid: [u8; 10],
    /// How many {X} symbols (CR 107.3).
    pub x: u8,
    /// Monocolored hybrid, e.g. {2/G}: pay one mana of the color or two generic (CR 107.4e).
    pub twobrid: [u8; 5],
    /// {C}: one colorless mana, which only colorless mana pays (CR 107.4c).
    pub colorless: u8,
}

/// The ten two-color pairs, in a fixed order.
pub const PAIRS: [(usize, usize); 10] = [
    (0, 1),
    (0, 2),
    (0, 3),
    (0, 4),
    (1, 2),
    (1, 3),
    (1, 4),
    (2, 3),
    (2, 4),
    (3, 4),
];

/// Index of a color pair in [`PAIRS`].
pub fn pair_index(a: usize, b: usize) -> usize {
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    PAIRS
        .iter()
        .position(|&p| p == (lo, hi))
        .expect("two different colors")
}

impl ManaCost {
    /// Parses Scryfall notation such as `{2}{W}{W}`. Returns `None` for symbols not supported yet.
    pub fn parse(s: &str) -> Option<ManaCost> {
        let mut cost = ManaCost::default();
        let mut rest = s.trim();
        while !rest.is_empty() {
            let end = rest.find('}')?;
            let sym = rest.strip_prefix('{')?.get(..end - 1)?;
            rest = &rest[end + 1..];
            if let Ok(n) = sym.parse::<u8>() {
                cost.generic += n;
            } else if sym == "X" {
                cost.x += 1;
            } else if sym == "C" {
                cost.colorless += 1;
            } else if let Some(c) = sym.strip_prefix("2/") {
                let c = Color::from_symbol(c.chars().next()?)? as usize;
                cost.twobrid[c] += 1;
            } else if let Some((a, b)) = sym.split_once('/') {
                let ca = Color::from_symbol(a.chars().next()?)? as usize;
                let cb = Color::from_symbol(b.chars().next()?)? as usize;
                if a.len() != 1 || b.len() != 1 || ca == cb {
                    return None;
                }
                cost.hybrid[pair_index(ca, cb)] += 1;
            } else {
                let mut chars = sym.chars();
                let c = Color::from_symbol(chars.next()?)?;
                if chars.next().is_some() {
                    return None;
                }
                cost.colored[c as usize] += 1;
            }
        }
        Some(cost)
    }

    /// Mana value (CR 202.3). {X} counts as 0 here; on the stack it counts as the chosen X.
    pub fn mana_value(&self) -> u32 {
        self.generic as u32
            + self.colored.iter().map(|&n| n as u32).sum::<u32>()
            + self.hybrid.iter().map(|&n| n as u32).sum::<u32>()
            + 2 * self.twobrid.iter().map(|&n| n as u32).sum::<u32>()
            + self.colorless as u32
    }

    /// The ways to pay the {2/C} symbols: each one as its color or as {2}, most colored first (fewest
    /// sources tapped). One entry, the cost itself, when it has none.
    pub fn twobrid_options(&self) -> Vec<ManaCost> {
        let pips: Vec<usize> = (0..5)
            .flat_map(|c| std::iter::repeat_n(c, self.twobrid[c] as usize))
            .collect();
        let mut out: Vec<(u32, ManaCost)> = Vec::new();
        for mask in 0u32..(1 << pips.len()) {
            let mut c = *self;
            c.twobrid = [0; 5];
            for (k, &color) in pips.iter().enumerate() {
                if mask & (1 << k) == 0 {
                    c.colored[color] += 1;
                } else {
                    c.generic += 2;
                }
            }
            out.push((mask.count_ones(), c));
        }
        out.sort_by_key(|o| o.0);
        out.dedup_by_key(|o| o.1);
        out.into_iter().map(|o| o.1).collect()
    }

    /// The cost with X fixed: each {X} becomes `x` generic mana.
    pub fn with_x(&self, x: u8) -> ManaCost {
        let mut c = *self;
        c.generic = c.generic.saturating_add(x.saturating_mul(c.x));
        c.x = 0;
        c
    }
}

/// What a mana source can produce: a set of colors, plus colorless.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ManaSource {
    pub colors: [bool; 5],
    pub colorless: bool,
}

impl ManaSource {
    pub fn of(colors: &[Color]) -> Self {
        let mut s = ManaSource::default();
        for &c in colors {
            s.colors[c as usize] = true;
        }
        s
    }

    fn breadth(&self) -> usize {
        self.colors.iter().filter(|&&b| b).count() + self.colorless as usize
    }
}

/// Chooses which sources to tap to pay `cost`, or `None` if it can't be paid.
///
/// The engine pays automatically (see docs/engine/QUESTIONS.md). Colored pips are matched first by
/// backtracking, trying the narrowest sources first so flexible lands stay untapped; generic mana
/// then takes the narrowest sources left. Returns indices into `sources`.
pub fn pay(cost: &ManaCost, sources: &[ManaSource]) -> Option<Vec<usize>> {
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by_key(|&i| (sources[i].breadth(), i));
    cost.twobrid_options()
        .iter()
        .find_map(|c| pay_in_order(c, sources, &order, &order))
}

/// Like [`pay`], for a player choosing well (the smart auto-payer):
/// - the first `floating` sources are mana already in the pool, spent before anything is tapped;
/// - `keep[i]` is how much the player wants source `i` kept untapped (how much the rest of their hand
///   needs its colors).
///
/// Colored pips still take the narrowest sources first, and the least-needed among equals. Generic
/// mana then takes the least-needed sources, so an Island stays up for the blue card still in hand.
pub fn pay_ranked(
    cost: &ManaCost,
    sources: &[ManaSource],
    floating: usize,
    keep: &[u32],
) -> Option<Vec<usize>> {
    let tapped = |i: usize| i >= floating;
    let mut pips: Vec<usize> = (0..sources.len()).collect();
    pips.sort_by_key(|&i| (tapped(i), sources[i].breadth(), keep[i], i));
    let mut generic: Vec<usize> = (0..sources.len()).collect();
    generic.sort_by_key(|&i| (tapped(i), keep[i], sources[i].breadth(), i));
    cost.twobrid_options()
        .iter()
        .find_map(|c| pay_in_order(c, sources, &pips, &generic))
}

fn pay_in_order(
    cost: &ManaCost,
    sources: &[ManaSource],
    order: &[usize],
    generic_order: &[usize],
) -> Option<Vec<usize>> {
    // Each pip is the set of colors that can pay it: one color, or two for hybrid; index 5 is
    // colorless ({C}).
    let mut pips: Vec<[bool; 6]> = Vec::new();
    for c in 0..5 {
        let mut mask = [false; 6];
        mask[c] = true;
        pips.extend(std::iter::repeat_n(mask, cost.colored[c] as usize));
    }
    let mut colorless = [false; 6];
    colorless[5] = true;
    pips.extend(std::iter::repeat_n(colorless, cost.colorless as usize));
    for (i, &(a, b)) in PAIRS.iter().enumerate() {
        let mut mask = [false; 6];
        mask[a] = true;
        mask[b] = true;
        pips.extend(std::iter::repeat_n(mask, cost.hybrid[i] as usize));
    }
    let mut used = vec![false; sources.len()];
    let mut chosen = Vec::new();
    if !match_pips(&pips, sources, order, &mut used, &mut chosen) {
        return None;
    }
    let mut generic = cost.generic as usize;
    for &i in generic_order {
        if generic == 0 {
            break;
        }
        if !used[i] {
            used[i] = true;
            chosen.push(i);
            generic -= 1;
        }
    }
    (generic == 0).then_some(chosen)
}

fn match_pips(
    pips: &[[bool; 6]],
    sources: &[ManaSource],
    order: &[usize],
    used: &mut [bool],
    chosen: &mut Vec<usize>,
) -> bool {
    let Some((&mask, rest)) = pips.split_first() else {
        return true;
    };
    for &i in order {
        if !used[i] && ((0..5).any(|c| mask[c] && sources[i].colors[c]) || mask[5] && sources[i].colorless) {
            used[i] = true;
            chosen.push(i);
            if match_pips(rest, sources, order, used, chosen) {
                return true;
            }
            chosen.pop();
            used[i] = false;
        }
    }
    false
}

/// The colors (WUBRG bits) of mana spent when `units`, exactly the mana that paid, paid for
/// `cost` (CR 601.2h): converge (an ability word, CR 207.2c: "the number of colors of mana spent").
///
/// The payment fixed which sources paid, not which color a flexible one made: a basic land or a
/// pip of one color settles its unit's color, but Command Tower paying a generic or hybrid pip, or
/// a hybrid pip that two units could each pay, leaves the color to the player as the mana is
/// made (CR 106.1, 601.2g). This is the most colors those same units can make while still
/// paying the cost; mana that is only colorless adds none.
pub fn spent_colors(cost: &ManaCost, units: &[ManaSource]) -> u8 {
    let any: u8 = units
        .iter()
        .flat_map(|u| (0..5).filter(move |&c| u.colors[c]))
        .fold(0, |m, c| m | 1 << c);
    let mut masks: Vec<u8> = (0u8..32).filter(|m| m & !any == 0).collect();
    masks.sort_by_key(|m| std::cmp::Reverse(m.count_ones()));
    for want in masks {
        if cost
            .twobrid_options()
            .iter()
            .any(|c| witnesses_fit(c, units, want, 0))
        {
            return want;
        }
    }
    0
}

/// Whether `units` could have paid `cost` making every color in `want` and none of the others in
/// `among` (WUBRG bits; colors outside `among` don't matter).
pub fn could_spend_only(cost: &ManaCost, units: &[ManaSource], among: u8, want: u8) -> bool {
    let banned = among & !want;
    let mut left = units.to_vec();
    for u in &mut left {
        let before = u.breadth();
        for c in (0..5).filter(|c| banned >> c & 1 == 1) {
            u.colors[c] = false;
        }
        if before > 0 && u.breadth() == 0 {
            return false; // it makes nothing else
        }
    }
    cost.twobrid_options()
        .iter()
        .any(|c| witnesses_fit(c, &left, want, 0))
}

/// Whether `units` pay `cost` with each color in `want` (from color `from` on) made by some unit:
/// one of the cost's own pips of that color, else a generic or hybrid pip paid in that color.
fn witnesses_fit(cost: &ManaCost, units: &[ManaSource], want: u8, from: usize) -> bool {
    let Some(c) = (from..5).find(|&c| want >> c & 1 == 1) else {
        return pay(cost, units).is_some();
    };
    if cost.colored[c] > 0 {
        return witnesses_fit(cost, units, want, c + 1);
    }
    if cost.generic > 0 {
        let mut k = *cost;
        k.generic -= 1;
        k.colored[c] += 1;
        if witnesses_fit(&k, units, want, c + 1) {
            return true;
        }
    }
    for (i, &(a, b)) in PAIRS.iter().enumerate() {
        if cost.hybrid[i] > 0 && (a == c || b == c) {
            let mut k = *cost;
            k.hybrid[i] -= 1;
            k.colored[c] += 1;
            if witnesses_fit(&k, units, want, c + 1) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use Color::*;

    #[test]
    fn parses_costs() {
        let c = ManaCost::parse("{2}{W}{W}").unwrap();
        assert_eq!(c.generic, 2);
        assert_eq!(c.colored, [2, 0, 0, 0, 0]);
        assert_eq!(c.mana_value(), 4);
        assert_eq!(ManaCost::parse("").unwrap().mana_value(), 0);
        assert_eq!(ManaCost::parse("{10}").unwrap().generic, 10);
        let x = ManaCost::parse("{X}{R}").unwrap();
        assert_eq!((x.x, x.mana_value()), (1, 1), "CR 202.3e: X is 0 off the stack");
        assert_eq!(x.with_x(3).mana_value(), 4);
        let h = ManaCost::parse("{B/G}{B/G}").unwrap();
        assert_eq!((h.mana_value(), h.hybrid[pair_index(2, 4)]), (2, 2));
        assert_eq!(ManaCost::parse("{W/W}"), None);
        let c = ManaCost::parse("{9}{C}{C}{C}").unwrap();
        assert_eq!((c.generic, c.colorless, c.mana_value()), (9, 3, 12));
    }

    #[test]
    fn colorless_pips_take_only_colorless_mana() {
        let wastes = ManaSource {
            colorless: true,
            ..ManaSource::default()
        };
        let forest = ManaSource::of(&[Green]);
        let cost = ManaCost::parse("{1}{C}").unwrap();
        assert!(
            pay(&cost, &[forest, forest]).is_none(),
            "{{C}} needs colorless mana"
        );
        let mut got = pay(&cost, &[forest, wastes]).unwrap();
        got.sort();
        assert_eq!(got, vec![0, 1]);
    }

    #[test]
    fn pays_with_basics() {
        let plains = ManaSource::of(&[White]);
        let mountain = ManaSource::of(&[Red]);
        let cost = ManaCost::parse("{1}{W}").unwrap();
        let mut got = pay(&cost, &[mountain, plains]).unwrap();
        got.sort();
        assert_eq!(got, vec![0, 1]);
        assert_eq!(pay(&cost, &[mountain, mountain]), None, "no white source");
        assert_eq!(pay(&cost, &[plains]), None, "not enough mana");
    }

    #[test]
    fn hybrid_pips_take_either_color() {
        let swamp = ManaSource::of(&[Black]);
        let forest = ManaSource::of(&[Green]);
        let mountain = ManaSource::of(&[Red]);
        let cost = ManaCost::parse("{B/G}{B/G}").unwrap();
        assert!(pay(&cost, &[swamp, forest]).is_some());
        assert!(pay(&cost, &[forest, forest]).is_some());
        assert!(pay(&cost, &[mountain, forest]).is_none());
    }

    #[test]
    fn keeps_the_dual_land_for_last() {
        // {W} with a Plains and a W/U dual: tap the Plains, keep the dual open.
        let dual = ManaSource::of(&[White, Blue]);
        let plains = ManaSource::of(&[White]);
        assert_eq!(
            pay(&ManaCost::parse("{W}").unwrap(), &[dual, plains]),
            Some(vec![1])
        );
    }

    #[test]
    fn backtracks_when_the_greedy_choice_fails() {
        // {W}{U} from [W/U dual, Plains]: the dual must pay U.
        let dual = ManaSource::of(&[White, Blue]);
        let plains = ManaSource::of(&[White]);
        let mut got = pay(&ManaCost::parse("{W}{U}").unwrap(), &[dual, plains]).unwrap();
        got.sort();
        assert_eq!(got, vec![0, 1]);
    }

    #[test]
    fn could_spend_only_asks_for_exactly_those_colors() {
        const RG: u8 = 0b11000;
        let (forest, mountain) = (ManaSource::of(&[Green]), ManaSource::of(&[Red]));
        let (dual, plains) = (ManaSource::of(&[Red, Green]), ManaSource::of(&[White]));
        let ways = |units: &[ManaSource]| -> Vec<u8> {
            let cost = ManaCost::parse("{2}{R/G}").unwrap();
            (0..4u8)
                .map(|m| m << 3)
                .filter(|&m| could_spend_only(&cost, units, RG, m))
                .collect()
        };
        assert_eq!(ways(&[mountain, plains, plains]), [0b01000]);
        assert_eq!(ways(&[mountain, forest, plains]), [0b11000]);
        assert_eq!(ways(&[dual, plains, plains]), [0b01000, 0b10000]);
        assert_eq!(ways(&[dual, dual, plains]), [0b01000, 0b10000, 0b11000]);
        assert_eq!(ways(&[dual, forest, plains]), [0b10000, 0b11000]);
    }

    #[test]
    fn spent_colors_counts_what_the_payers_could_make() {
        let plains = ManaSource::of(&[White]);
        let island = ManaSource::of(&[Blue]);
        let swamp = ManaSource::of(&[Black]);
        let forest = ManaSource::of(&[Green]);
        let wastes = ManaSource {
            colorless: true,
            ..ManaSource::default()
        };
        let tower = ManaSource::of(&Color::ALL);
        let cost = |s| ManaCost::parse(s).unwrap();
        // One colored pip from a five-color source, the rest colorless: one color.
        assert_eq!(spent_colors(&cost("{1}{G}"), &[tower, wastes]), 0b10000);
        assert_eq!(
            spent_colors(&cost("{W}{U}{B}"), &[plains, island, swamp]),
            0b00111
        );
        // Command Tower paying generic makes the color the player picks: a new one.
        assert_eq!(spent_colors(&cost("{1}{G}"), &[tower, forest]).count_ones(), 2);
        assert_eq!(spent_colors(&cost("{2}"), &[forest, forest]), 0b10000);
        // Hybrid, paid each way.
        assert_eq!(spent_colors(&cost("{B/G}"), &[swamp]), 0b00100);
        assert_eq!(spent_colors(&cost("{B/G}"), &[forest]), 0b10000);
        // X fixed to 2: {2}{R} from a Mountain, a Plains and an Island.
        let mountain = ManaSource::of(&[Red]);
        let x = cost("{X}{R}").with_x(2);
        assert_eq!(spent_colors(&x, &[mountain, plains, island]), 0b01011);
        assert_eq!(spent_colors(&cost("{C}"), &[wastes]), 0);
    }
}
