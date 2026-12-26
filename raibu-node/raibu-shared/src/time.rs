use std::{
    cmp::{max, min, Ordering},
    fmt,
    ops::{Add, Deref, DerefMut, Div, Mul, Sub},
    time::Instant,
};

/// Represents a duration of time since an arbitrary epoch on a clock rate of 1000hz
/// (i.e. milliseconds).
///
/// The epoch is irrelevant, these timestamps are only useful relative to other
/// timestamps. The timestamps can also not be assumed to "start" at `0`. They may
/// have any arbitrary offset, and therefore are only comparable within a context
/// they are synchronized, such as between tracks on a given live stream.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Timestamp(pub u32);

impl Deref for Timestamp {
    type Target = u32;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Timestamp {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Timestamp {
    const MAX_ADJACENT_VALUE: u32 = 2_147_483_647; // 2u32.pow(31) - 1

    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn to_clock_rate(&self, clock_rate_hertz: u32) -> u32 {
        ((u64::from(self.0) * u64::from(clock_rate_hertz)) / 1000) as u32
    }

    fn compare(value1: u32, value2: u32) -> Ordering {
        let max_val = max(value1, value2);
        let min_val = min(value1, value2);

        let difference = max_val - min_val;
        if difference <= Self::MAX_ADJACENT_VALUE {
            value1.cmp(&value2)
        } else {
            value2.cmp(&value1)
        }
    }

    #[must_use]
    pub fn since(epoch: Instant) -> Self {
        let milliseconds = epoch.elapsed().as_millis();

        // This will truncate `milliseconds`, which is equivalent to wrapping `milliseconds`.
        #[allow(clippy::cast_possible_truncation)]
        Self(milliseconds as u32)
    }

    // TODO: Document how this doesn't take into account wrapping.
    #[must_use]
    pub fn into_seconds(self) -> f64 {
        f64::from(self.0) / 1000.0
    }
}

impl Add for Timestamp {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.wrapping_add(other.0))
    }
}

impl Add<u32> for Timestamp {
    type Output = Self;

    fn add(self, other: u32) -> Self {
        Self(self.0.wrapping_add(other))
    }
}

impl Sub for Timestamp {
    type Output = u32;

    fn sub(self, other: Self) -> Self::Output {
        self.0.wrapping_sub(other.0)
    }
}

impl Sub<u32> for Timestamp {
    type Output = Self;

    fn sub(self, other: u32) -> Self {
        Self(self.0.wrapping_sub(other))
    }
}

impl Mul for Timestamp {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self(self.0.wrapping_mul(other.0))
    }
}

impl Mul<u32> for Timestamp {
    type Output = Self;

    fn mul(self, other: u32) -> Self {
        Self(self.0.wrapping_mul(other))
    }
}

impl Div for Timestamp {
    type Output = Self;

    fn div(self, other: Self) -> Self {
        Self(self.0.wrapping_div(other.0))
    }
}

impl Div<u32> for Timestamp {
    type Output = Self;

    fn div(self, other: u32) -> Self {
        Self(self.0.wrapping_div(other))
    }
}

impl Ord for Timestamp {
    fn cmp(&self, other: &Self) -> Ordering {
        Self::compare(self.0, other.0)
    }
}

impl PartialOrd for Timestamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}s", self.into_seconds())
    }
}
