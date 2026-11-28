//! How much an agent may do without asking: the autonomy level a person
//! grants (spec section 227, decision 0505).

use crate::vocabulary::vocabulary;

vocabulary! {
    /// The five autonomy levels of spec section 227, in the order its table
    /// lists them. The order of the table is not the order of strictness:
    /// [`AutonomyLevel::rank`] gives that.
    pub enum AutonomyLevel: "autonomy level" {
        /// No write at all, even with approval.
        ReadOnly => "read-only",
        /// Every write and every publish waits for a person. The default.
        Ask => "ask",
        /// A reversible write without a hazard runs without approval; an
        /// irreversible write, a write with a hazard, and a publish ask.
        Trusted => "trusted",
        /// Writes and publishes run without approval.
        Full => "full",
        /// Everything is planned and previewed; nothing that writes is sent.
        DryRun => "dry-run",
    }
}

impl AutonomyLevel {
    /// How far the level lets an agent go without a person, from the
    /// strictest: `read-only` 0, `dry-run` 1, `ask` 2, `trusted` 3, `full`
    /// 4. `dry-run` is below `ask` because it never sends a write, where
    /// `ask` sends one once a person approves it.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::ReadOnly => 0,
            Self::DryRun => 1,
            Self::Ask => 2,
            Self::Trusted => 3,
            Self::Full => 4,
        }
    }

    /// The stricter of the two levels.
    #[must_use]
    pub const fn lower(self, other: Self) -> Self {
        if other.rank() < self.rank() {
            other
        } else {
            self
        }
    }

    /// Whether the level lets a write run without a person at all:
    /// `trusted` and `full`. Every grant of an elevated level expires
    /// (decision 0505, point 5).
    #[must_use]
    pub const fn is_elevated(self) -> bool {
        self.rank() > Self::Ask.rank()
    }
}

impl Default for AutonomyLevel {
    /// `ask`: with no grant, every write and every publish waits for a person.
    fn default() -> Self {
        Self::Ask
    }
}

#[cfg(test)]
mod tests {
    use super::AutonomyLevel;

    #[test]
    fn the_levels_go_from_read_only_to_full_and_ask_is_the_default() {
        let mut levels = AutonomyLevel::ALL.to_vec();
        levels.sort_by_key(|level| level.rank());
        assert_eq!(
            levels,
            [
                AutonomyLevel::ReadOnly,
                AutonomyLevel::DryRun,
                AutonomyLevel::Ask,
                AutonomyLevel::Trusted,
                AutonomyLevel::Full,
            ]
        );
        assert_eq!(AutonomyLevel::default(), AutonomyLevel::Ask);
        assert_eq!(
            AutonomyLevel::Full.lower(AutonomyLevel::Ask),
            AutonomyLevel::Ask
        );
        assert_eq!(
            AutonomyLevel::DryRun.lower(AutonomyLevel::ReadOnly),
            AutonomyLevel::ReadOnly
        );
        let elevated: Vec<_> = AutonomyLevel::ALL
            .iter()
            .filter(|level| level.is_elevated())
            .collect();
        assert_eq!(elevated, [&AutonomyLevel::Trusted, &AutonomyLevel::Full]);
    }
}
