//! Numbers as a Vietnamese says them. The model was not taught to read digits surely.

const ONES: [&str; 10] = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín"];

/// A word as it is spoken: "1932," -> "một nghìn chín trăm ba mươi hai,".
pub fn spoken(word: &str) -> String {
    let Some(from) = word.find(|c: char| c.is_ascii_digit()) else { return word.into() };
    let to = word.rfind(|c: char| c.is_ascii_digit()).map_or(word.len(), |i| i + 1);
    let (before, number, after) = (&word[..from], &word[from..to], &word[to..]);
    // "2-3", "10:30", "A4": only what is one number is read as one
    let Some(said) = number_in_words(number) else { return word.into() };
    let before = if before.is_empty() || before.ends_with(['"', '(', '\'']) { before.to_string() } else { format!("{before} ") };
    let (unit, rest) = [("%", " phần trăm"), ("đ", " đồng"), ("k", " nghìn"), ("km", " ki lô mét"), ("kg", " ki lô gam"), ("m", " mét"), ("h", " giờ")]
        .iter()
        .filter_map(|(sign, words)| after.strip_prefix(sign).filter(|r| !r.starts_with(char::is_alphabetic)).map(|r| (*words, r)))
        .next()
        .unwrap_or(("", after));
    format!("{before}{said}{unit}{rest}")
}

/// "1.500.000" and "3,5" are written the Vietnamese way: a point for thousands, a comma for parts.
fn number_in_words(n: &str) -> Option<String> {
    let (whole, part) = n.split_once(',').map_or((n, None), |(a, b)| (a, Some(b)));
    let groups: Vec<&str> = whole.split('.').collect();
    let plain = groups.iter().chain(&part).all(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit()));
    if !plain || groups.len() > 1 && groups[1..].iter().any(|g| g.len() != 3) {
        return None;
    }
    let digits = groups.concat();
    let said = match digits.parse::<u64>() {
        // a telephone number is read digit by digit
        Ok(v) if v < 1_000_000_000_000 && (digits.len() == 1 || !digits.starts_with('0')) => whole_number(v),
        _ => digits.bytes().map(|d| ONES[(d - b'0') as usize]).collect::<Vec<_>>().join(" "),
    };
    Some(match part {
        Some(p) => format!("{said} phẩy {}", p.bytes().map(|d| ONES[(d - b'0') as usize]).collect::<Vec<_>>().join(" ")),
        None => said,
    })
}

fn whole_number(n: u64) -> String {
    if n == 0 {
        return ONES[0].into();
    }
    let mut out: Vec<String> = vec![];
    for (size, name) in [(1_000_000_000, "tỷ"), (1_000_000, "triệu"), (1000, "nghìn"), (1, "")] {
        let part = n / size % 1000;
        if part > 0 {
            out.push(hundreds(part, !out.is_empty()));
            if !name.is_empty() {
                out.push(name.into());
            }
        }
    }
    out.join(" ")
}

/// 1 to 999. "after": something larger was said before, so the empty hundreds are said too.
fn hundreds(n: u64, after: bool) -> String {
    let (h, t, o) = ((n / 100) as usize, (n / 10 % 10) as usize, (n % 10) as usize);
    let mut out = vec![];
    if h > 0 || after {
        out.extend([ONES[h], "trăm"]);
    }
    match t {
        0 if o > 0 && !out.is_empty() => out.push("linh"),
        0 => {}
        1 => out.push("mười"),
        _ => out.extend([ONES[t], "mươi"]),
    }
    match (t, o) {
        (_, 0) => {}
        (2.., 1) => out.push("mốt"),
        (1.., 5) => out.push("lăm"),
        _ => out.push(ONES[o]),
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_said_as_people_say_them() {
        for (n, said) in [
            ("1", "một"),
            ("15,", "mười lăm,"),
            ("21", "hai mươi mốt"),
            ("105!", "một trăm linh năm!"),
            ("1932", "một nghìn chín trăm ba mươi hai"),
            ("1.000.000đ", "một triệu đồng"),
            ("2005", "hai nghìn không trăm linh năm"),
            ("3,5%", "ba phẩy năm phần trăm"),
            ("500k.", "năm trăm nghìn."),
            ("0", "không"),
            ("0912", "không chín một hai"),
            ("nhà", "nhà"),
            ("10:30", "10:30"),
        ] {
            assert_eq!(spoken(n), said, "{n}");
        }
    }
}
