//! How many records a dataset may plausibly hold.

use std::fmt;

/// The fewest and most records a downloaded dataset may hold. A count outside
/// them means a partial or wrong answer, which must not replace a good one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub min: usize,
    pub max: usize,
}

impl Bounds {
    pub const fn new(min: usize, max: usize) -> Bounds {
        Bounds { min, max }
    }

    /// From half to four times the count the dataset normally has.
    pub const fn around(typical: usize) -> Bounds {
        Bounds {
            min: typical / 2,
            max: typical * 4,
        }
    }

    /// Fails when `count` records of `what` is outside the bounds.
    pub fn check(self, what: &'static str, count: usize) -> Result<(), Implausible> {
        if (self.min..=self.max).contains(&count) {
            Ok(())
        } else {
            Err(Implausible {
                what,
                count,
                bounds: self,
            })
        }
    }
}

/// A record count outside its [`Bounds`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Implausible {
    pub what: &'static str,
    pub count: usize,
    pub bounds: Bounds,
}

impl fmt::Display for Implausible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}, expected {} to {}",
            self.count, self.what, self.bounds.min, self.bounds.max
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_outside_the_bounds_is_implausible() {
        let bounds = Bounds::around(100);
        assert!(bounds.check("items", 50).is_ok());
        assert!(bounds.check("items", 400).is_ok());
        assert!(bounds.check("items", 401).is_err());
        let error = bounds.check("items", 49).unwrap_err();
        assert_eq!(error.to_string(), "49 items, expected 50 to 400");
    }
}
