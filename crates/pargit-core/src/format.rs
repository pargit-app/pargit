//! Text that views show for commit fields and diffs.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use pargit_git::CommitId;

/// Hex digits of a commit hash shown in lists.
pub const SHORT_HASH_LEN: usize = 8;

/// A commit's date in `zone` as `9 Dec 2026 13:13`, or empty when the commit has no date or a date out of range.
/// Views look up [`TimeZone::system`] once and pass it to every row.
pub fn commit_date(seconds: Option<i64>, zone: &TimeZone) -> String {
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

/// A count with its thousands grouped, as `12,098`.
pub fn grouped_count(count: u64) -> String {
    let digits = count.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_group_thousands() {
        assert_eq!(grouped_count(0), "0");
        assert_eq!(grouped_count(999), "999");
        assert_eq!(grouped_count(1_000), "1,000");
        assert_eq!(grouped_count(12_098), "12,098");
        assert_eq!(grouped_count(97_065), "97,065");
        assert_eq!(grouped_count(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn dates_read_day_month_year_and_time() {
        assert_eq!(
            commit_date(Some(1_796_821_980), &TimeZone::UTC),
            "9 Dec 2026 13:13"
        );
        assert_eq!(
            commit_date(Some(1_796_821_980), &TimeZone::fixed(jiff::tz::offset(2))),
            "9 Dec 2026 15:13"
        );
    }

    #[test]
    fn a_missing_or_impossible_date_is_empty() {
        assert_eq!(commit_date(None, &TimeZone::UTC), "");
        assert_eq!(commit_date(Some(i64::MAX), &TimeZone::UTC), "");
    }

    #[test]
    fn short_hashes_have_eight_digits() {
        let id = CommitId::from_hex("0d62921bf03f8e0fcd3a1c4a0f1c2b8de3f1a2b3").unwrap();
        assert_eq!(short_hash(id), "0d62921b");
    }
}
