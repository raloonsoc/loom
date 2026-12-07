use std::fmt;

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

const YEARS_PER_DECADE: u16 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Decade {
    first_year: u16,
}

impl Decade {
    #[must_use]
    pub const fn containing(year: u16) -> Self {
        Self {
            first_year: year - year % YEARS_PER_DECADE,
        }
    }

    #[must_use]
    pub const fn years(self) -> YearRange {
        YearRange::new(
            self.first_year,
            self.first_year.saturating_add(YEARS_PER_DECADE - 1),
        )
    }
}

impl fmt::Display for Decade {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}s", self.first_year)
    }
}

#[cfg(test)]
mod tests {
    use super::{Decade, YearRange};

    #[test]
    fn a_decade_spans_its_ten_years() {
        let years = Decade::containing(1974).years();

        assert_eq!((years.from(), years.to()), (1970, 1979));
    }

    #[test]
    fn years_of_the_same_decade_share_it() {
        assert_eq!(Decade::containing(1970), Decade::containing(1979));
        assert_ne!(Decade::containing(1969), Decade::containing(1970));
    }

    #[test]
    fn a_decade_reads_as_its_first_year_in_plural() {
        assert_eq!(Decade::containing(2004).to_string(), "2000s");
    }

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
