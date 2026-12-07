#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct YearRange {
    from: u16,
    to: u16,
}

impl YearRange {
    #[must_use]
    pub const fn new(first: u16, second: u16) -> Self {
        if first <= second {
            Self {
                from: first,
                to: second,
            }
        } else {
            Self {
                from: second,
                to: first,
            }
        }
    }

    #[must_use]
    pub const fn from(self) -> u16 {
        self.from
    }

    #[must_use]
    pub const fn to(self) -> u16 {
        self.to
    }
}

#[cfg(test)]
mod tests {
    use super::YearRange;

    #[test]
    fn keeps_an_ascending_range_unchanged() {
        let range = YearRange::new(1970, 1979);

        assert_eq!((range.from(), range.to()), (1970, 1979));
    }

    #[test]
    fn normalizes_a_reversed_range_to_ascending_order() {
        let range = YearRange::new(1979, 1970);

        assert_eq!((range.from(), range.to()), (1970, 1979));
    }

    #[test]
    fn accepts_a_single_year_range() {
        let range = YearRange::new(1984, 1984);

        assert_eq!((range.from(), range.to()), (1984, 1984));
    }
}
