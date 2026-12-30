//! Days written as `2026-12-30`, and what a calendar has to know about them.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];

pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// One day of the calendar in use today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    pub day: u32,
}

impl Day {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Day> {
        let there = (1000..=9999).contains(&year) && (1..=12).contains(&month);
        (there && (1..=days_in(year, month)).contains(&day)).then_some(Day { year, month, day })
    }

    /// `2026-12-30` and nothing else.
    pub fn read(words: &str) -> Option<Day> {
        let b = words.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let number = |from: usize, to: usize| {
            b[from..to].iter().all(u8::is_ascii_digit).then(|| words[from..to].parse::<u32>().ok())?
        };
        Day::new(number(0, 4)? as i32, number(5, 7)?, number(8, 10)?)
    }

    pub fn write(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// As people read it: 30 Dec 2026.
    pub fn short(self) -> String {
        format!("{} {} {}", self.day, &MONTHS[self.month as usize - 1][..3], self.year)
    }

    /// As people write it on a wall: Wed 30 Dec 2026.
    pub fn long(self) -> String {
        format!("{} {}", WEEKDAYS[self.weekday() as usize], self.short())
    }

    /// Days since 1 March of the year 0 (Howard Hinnant's `days_from_civil`).
    pub fn number(self) -> i32 {
        let year = if self.month <= 2 { self.year - 1 } else { self.year };
        let (era, month) = (year.div_euclid(400), (self.month as i32 + 9) % 12);
        let of_era = year.rem_euclid(400);
        let of_year = (153 * month + 2) / 5 + self.day as i32 - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year
    }

    /// The day `by` days later, or earlier. The first and the last there are stay where they are.
    pub fn after(self, by: i32) -> Day {
        // The other way round (his `civil_from_days`).
        let number = self.number().saturating_add(by);
        let (era, of_era) = (number.div_euclid(146_097), number.rem_euclid(146_097));
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let (day, month) = (of_year - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
        Day::new(year + era * 400 + i32::from(month <= 2), month as u32, day as u32).unwrap_or(self)
    }

    /// 0 for Monday.
    pub fn weekday(self) -> u32 {
        // Day 0 was a Wednesday.
        (self.number() + 2).rem_euclid(7) as u32
    }
}

impl Serialize for Day {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.write())
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let words = String::deserialize(d)?;
        Day::read(&words).ok_or_else(|| serde::de::Error::custom("not a day"))
    }
}

pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

/// The month `by` months away.
pub fn month_away(year: i32, month: u32, by: i32) -> (i32, u32) {
    let all = year * 12 + month as i32 - 1 + by;
    (all.div_euclid(12).clamp(1000, 9999), all.rem_euclid(12) as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_read_and_written() {
        let day = Day::read("2026-12-30").unwrap();
        assert_eq!((day.write().as_str(), day.short().as_str()), ("2026-12-30", "30 Dec 2026"));
        assert_eq!(day.long(), "Wed 30 Dec 2026");
        for bad in ["", "2026-13-01", "2026-02-29", "0999-01-01", "2026-1-1", "2026-12-3a", "30/12/2026", "+026-12-30", "2026-12-é"] {
            assert_eq!(Day::read(bad), None, "{bad}");
        }
        assert!(Day::read("2028-02-29").is_some() && Day::read("2100-02-29").is_none());
    }

    #[test]
    fn every_day_follows_the_one_before() {
        let mut day = Day::read("1999-12-30").unwrap();
        for _ in 0..40_000 {
            let next = day.after(1);
            assert_eq!((next.number() - day.number(), next.after(-1)), (1, day));
            assert!(next.day == day.day + 1 || next.day == 1 && day.day == days_in(day.year, day.month));
            day = next;
        }
        let day = Day::read("2026-12-30").unwrap();
        assert_eq!((day.after(3).write().as_str(), day.after(-365).write().as_str()), ("2027-01-02", "2025-12-30"));
        assert_eq!(Day::read("9999-12-31").unwrap().after(1).write(), "9999-12-31");
    }

    #[test]
    fn weekdays_and_months_are_right() {
        let weekday = |w: &str| Day::read(w).unwrap().weekday();
        // A Wednesday, a Saturday, a Friday and a Saturday: Merdeka day in 1957.
        assert_eq!(["2026-12-30", "2000-01-01", "2024-03-01", "1957-08-31"].map(weekday), [2, 5, 4, 5]);
        let numbers = ["2024-02-28", "2024-02-29", "2024-03-01"].map(|w| Day::read(w).unwrap().number());
        assert_eq!((numbers[1] - numbers[0], numbers[2] - numbers[1]), (1, 1));
        assert_eq!((month_away(2026, 12, 1), month_away(2026, 1, -1), month_away(2026, 5, -17)), ((2027, 1), (2025, 12), (2024, 12)));
        assert_eq!(MONTHS.iter().map(|m| m.len()).min(), Some(3));
    }
}
