// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// The positions a cycle list states, as the loader steps it (OV `KeyOverrideCycleParam::next` and `as_float`): an
/// entry runs to the next comma, leading spaces skipped, a comma ending the text adding none; each is the number its
/// text begins with, and none where it begins with no number, a position that leaves the variable as it is.
pub fn cycle(value: &str) -> Vec<Option<f64>> {
    entries(value).into_iter().map(leading_number).collect()
}

/// The entries a cycle's setting states, one a position, as the loader cuts them: to the next comma, leading and
/// trailing spaces off, a comma ending the text adding none.
pub fn entries(value: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = value;
    while !rest.is_empty() {
        let entry = rest.trim_start_matches(' ');
        let (one, after) = entry.split_once(',').unwrap_or((entry, ""));
        out.push(one.trim_end_matches(' '));
        rest = after;
    }
    out
}

/// What a list of a cycle holds at `position` of the press: past its end, its last entry, which the loader stores again
/// at every later position (OV `KeyOverrideCycleParam::next` leaves the entry it stopped on); none for an empty list.
pub fn entry_at<T: Clone>(list: &[T], position: usize) -> Option<T> {
    list.get(position).or(list.last()).cloned()
}

fn leading_number(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(end);
    end += whole;
    let mut fraction = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        end += 1 + fraction;
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let power = digits(end + 1 + sign);
        if power > 0 {
            end += 1 + sign + power;
        }
    }
    text[..end].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{cycle, entries, entry_at};

    #[test]
    fn a_list_is_stepped_as_the_loader_steps_it() {
        assert_eq!(cycle("0,1,"), [Some(0.0), Some(1.0)]);
        assert_eq!(cycle("0,,2"), [Some(0.0), None, Some(2.0)]);
        assert_eq!(cycle("0, "), [Some(0.0), None]);
        assert_eq!(cycle(" 0.5 ,1 ; seen,2e1"), [Some(0.5), Some(1.0), Some(20.0)]);
        assert_eq!(cycle("$six1"), [None]);
        assert_eq!(cycle("-1,+.5,7x"), [Some(-1.0), Some(0.5), Some(7.0)]);
        assert!(cycle("").is_empty());
        assert_eq!(entries(" $a == 1 ,  $b == 2,"), ["$a == 1", "$b == 2"]);
    }

    #[test]
    fn a_short_list_holds_its_last_entry_past_its_end() {
        assert_eq!([0, 1, 2].map(|at| entry_at(&[5, 7], at)), [Some(5), Some(7), Some(7)]);
        assert_eq!(entry_at::<i32>(&[], 0), None);
    }
}
