//! Dates as the data folder's files hold them.

use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// A moment, with the time zone it was noted in. Compared by moment alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(#[serde(with = "time::serde::rfc3339")] OffsetDateTime);

impl Timestamp {
    pub fn now() -> Self {
        let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        Self::to_ticks(now)
    }

    /// Windows and .NET count time in steps of 100 ns, so a finer moment would no longer match once saved.
    fn to_ticks(moment: OffsetDateTime) -> Self {
        let nanosecond = moment.nanosecond() / 100 * 100;
        Self(moment.replace_nanosecond(nanosecond).unwrap_or(moment))
    }
}

impl From<SystemTime> for Timestamp {
    fn from(moment: SystemTime) -> Self {
        Self::to_ticks(moment.into())
    }
}

/// What .NET gives a date missing from a file: the first moment of year 1.
impl Default for Timestamp {
    fn default() -> Self {
        Self(time::macros::datetime!(0001-01-01 00:00 UTC))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_written_by_the_winui_app_are_read_and_kept() {
        for text in [
            r#""2026-10-18T09:00:00+02:00""#,
            r#""2026-10-18T09:00:00.1234567+02:00""#,
            r#""2026-10-18T07:00:00.5Z""#,
        ] {
            let timestamp: Timestamp = serde_json::from_str(text).unwrap();
            assert_eq!(serde_json::to_string(&timestamp).unwrap(), text);
        }
    }

    #[test]
    fn saved_moments_match_when_read_back() {
        let default = serde_json::to_string(&Timestamp::default()).unwrap();
        assert_eq!(default, r#""0001-01-01T00:00:00Z""#);
        for timestamp in [Timestamp::now(), SystemTime::now().into()] {
            let text = serde_json::to_string(&timestamp).unwrap();
            assert_eq!(serde_json::from_str::<Timestamp>(&text).unwrap(), timestamp);
        }
    }
}
