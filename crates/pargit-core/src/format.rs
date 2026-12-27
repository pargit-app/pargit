//! Text that views show for commit fields.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use pargit_git::CommitId;

/// Hex digits of a commit hash shown in lists.
pub const SHORT_HASH_LEN: usize = 8;

/// A commit's date in the system's time zone, as `9 Dec 2026 13:13`.
pub fn commit_date(seconds: Option<i64>) -> String {
    commit_date_in(seconds, &TimeZone::system())
}

/// [`commit_date`] in `zone`; empty when the commit has no date or a date out of range.
pub fn commit_date_in(seconds: Option<i64>, zone: &TimeZone) -> String {
    seconds
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .map(|timestamp| {
            timestamp
                .to_zoned_datetime(zone.clone())
                .strftime("%-d %b %Y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn short_hash(id: CommitId) -> String {
    id.short(SHORT_HASH_LEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_day_month_year_and_time() {
        assert_eq!(
            commit_date_in(Some(1_796_821_980), &TimeZone::UTC),
            "9 Dec 2026 13:13"
        );
        assert_eq!(
            commit_date_in(Some(1_796_821_980), &TimeZone::fixed(jiff::tz::offset(2))),
            "9 Dec 2026 15:13"
        );
    }

    #[test]
    fn a_missing_or_impossible_date_is_empty() {
        assert_eq!(commit_date_in(None, &TimeZone::UTC), "");
        assert_eq!(commit_date_in(Some(i64::MAX), &TimeZone::UTC), "");
    }

    #[test]
    fn short_hashes_have_eight_digits() {
        let id = CommitId::from_hex("0d62921bf03f8e0fcd3a1c4a0f1c2b8de3f1a2b3").unwrap();
        assert_eq!(short_hash(id), "0d62921b");
    }
}
