//! Seating: the table's shape and the rules for where roles may sit.
//!
//! Who sits in which seat is decided before the deal and kept outside the log, which refers only
//! to seats ([ADR 0014](../../../../docs/adr/0014-seats-and-retention.md)). So the engine never
//! sees people, and seating can never hint at roles. What the engine does see is the table order
//! of the seats, and seat rules are measured along it.

use serde::{Deserialize, Serialize};

use super::config::{Category, RoleDef, RoleId, Team};

/// The shape of the table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    /// A circle: the last seat sits next to the first.
    #[default]
    Circle,
    /// A row with two ends.
    Row,
}

impl Shape {
    /// How many seats apart positions `i` and `j` are, at a table of `n` seats.
    #[must_use]
    pub fn distance(self, n: usize, i: usize, j: usize) -> usize {
        let straight = i.abs_diff(j);
        match self {
            Self::Row => straight,
            Self::Circle => straight.min(n.saturating_sub(straight)),
        }
    }
}

/// Which seats a seat rule is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Selector {
    /// Seats dealt this role.
    Role(RoleId),
    /// Seats dealt a role on this team.
    Team(Team),
    /// Seats dealt a role in this category.
    Category(Category),
}

impl Selector {
    /// Whether a seat dealt `role` matches.
    #[must_use]
    pub fn matches(&self, role: &RoleDef) -> bool {
        match self {
            Self::Role(id) => &role.id == id,
            Self::Team(team) => &role.team == team,
            Self::Category(category) => &role.category == category,
        }
    }
}

/// Where roles may sit relative to each other. An automated deal re-draws until every rule
/// holds; when the Narrator deals by hand, a broken rule is a warning on their board.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum SeatRule {
    /// No seat matching `a` sits next to a seat matching `b`.
    NeverNextTo {
        /// One side.
        a: Selector,
        /// The other side.
        b: Selector,
    },
    /// Every seat matching `a` has another seat matching `b` within `seats` seats.
    Within {
        /// The seats the rule constrains.
        a: Selector,
        /// What they must be near.
        b: Selector,
        /// How many seats away is near enough.
        seats: u16,
    },
    /// No seat matching this sits at either end of a row.
    NotAtEnd(Selector),
}

impl SeatRule {
    /// The selectors the rule names.
    #[must_use]
    pub fn selectors(&self) -> Vec<&Selector> {
        match self {
            Self::NeverNextTo { a, b } | Self::Within { a, b, .. } => vec![a, b],
            Self::NotAtEnd(a) => vec![a],
        }
    }

    /// Whether the rule holds for roles dealt in table order. A position with no role yet
    /// matches nothing.
    #[must_use]
    pub fn holds(&self, shape: Shape, table: &[Option<&RoleDef>]) -> bool {
        let n = table.len();
        let positions = |selector: &Selector| -> Vec<usize> {
            table
                .iter()
                .enumerate()
                .filter(|(_, role)| role.is_some_and(|r| selector.matches(r)))
                .map(|(i, _)| i)
                .collect()
        };
        match self {
            Self::NeverNextTo { a, b } => {
                let bs = positions(b);
                positions(a)
                    .iter()
                    .all(|i| bs.iter().all(|j| i == j || shape.distance(n, *i, *j) != 1))
            }
            Self::Within { a, b, seats } => {
                let bs = positions(b);
                positions(a).iter().all(|i| {
                    bs.iter()
                        .any(|j| i != j && shape.distance(n, *i, *j) <= usize::from(*seats))
                })
            }
            Self::NotAtEnd(a) => match shape {
                Shape::Circle => true,
                Shape::Row => positions(a)
                    .iter()
                    .all(|i| *i != 0 && *i != n.saturating_sub(1)),
            },
        }
    }
}

#[cfg(test)]
mod tests {

    use hushfire_engine::id::Name;

    use super::*;
    use crate::setup::config::Category;

    fn role(id: &str, team: &str) -> RoleDef {
        RoleDef {
            id: RoleId(Name::new(id).unwrap()),
            team: Team(Name::new(team).unwrap()),
            category: Category(Name::new(team).unwrap()),
            max_copies: 3,
            adjusts: Vec::new(),
        }
    }

    fn sel_team(team: &str) -> Selector {
        Selector::Team(Team(Name::new(team).unwrap()))
    }

    #[test]
    fn distance_wraps_on_a_circle_but_not_in_a_row() {
        assert_eq!(Shape::Circle.distance(6, 0, 5), 1);
        assert_eq!(Shape::Row.distance(6, 0, 5), 5);
        assert_eq!(Shape::Circle.distance(6, 1, 4), 3);
    }

    #[test]
    fn never_next_to_catches_neighbours_across_the_circle_join() {
        let (red, blue) = (role("r", "red"), role("b", "blue"));
        let rule = SeatRule::NeverNextTo {
            a: sel_team("red"),
            b: sel_team("blue"),
        };
        let apart = [Some(&red), Some(&red), Some(&blue), Some(&red)];
        let joined = [Some(&blue), Some(&red), Some(&red), Some(&red)];
        assert!(!rule.holds(Shape::Circle, &apart));
        assert!(!rule.holds(Shape::Circle, &joined));
        let row = [Some(&blue), Some(&red), Some(&red), Some(&red)];
        assert!(!rule.holds(Shape::Row, &row));
        let far = [
            Some(&blue),
            Some(&blue),
            Some(&red),
            Some(&blue),
            Some(&blue),
        ];
        assert!(!rule.holds(Shape::Row, &far));
        let none = [Some(&red), Some(&red), Some(&red)];
        assert!(rule.holds(Shape::Circle, &none));
    }

    #[test]
    fn within_needs_another_matching_seat_close_enough() {
        let (red, blue) = (role("r", "red"), role("b", "blue"));
        let rule = SeatRule::Within {
            a: sel_team("red"),
            b: sel_team("red"),
            seats: 2,
        };
        let close = [
            Some(&red),
            Some(&blue),
            Some(&red),
            Some(&blue),
            Some(&blue),
            Some(&blue),
        ];
        let far = [
            Some(&red),
            Some(&blue),
            Some(&blue),
            Some(&red),
            Some(&blue),
            Some(&blue),
        ];
        assert!(rule.holds(Shape::Circle, &close));
        assert!(!rule.holds(Shape::Circle, &far));
        // A seat is never near enough to itself.
        assert!(!rule.holds(Shape::Circle, &[Some(&red), Some(&blue)]));
    }

    #[test]
    fn not_at_end_applies_to_both_ends_of_a_row_only() {
        let (red, blue) = (role("r", "red"), role("b", "blue"));
        let rule = SeatRule::NotAtEnd(sel_team("red"));
        assert!(rule.holds(Shape::Row, &[Some(&blue), Some(&red), Some(&blue)]));
        assert!(!rule.holds(Shape::Row, &[Some(&blue), Some(&blue), Some(&red)]));
        assert!(!rule.holds(Shape::Row, &[Some(&red), Some(&blue), Some(&blue)]));
        assert!(rule.holds(Shape::Circle, &[Some(&red), Some(&blue)]));
    }

    #[test]
    fn empty_seats_match_nothing() {
        let blue = role("b", "blue");
        let rule = SeatRule::NeverNextTo {
            a: sel_team("red"),
            b: sel_team("blue"),
        };
        assert!(rule.holds(Shape::Circle, &[None, Some(&blue), None]));
    }
}
