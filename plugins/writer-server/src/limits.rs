//! What a refusal of a service means: wait a little, or give up and say why.
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// Too many questions in this minute, or the service is busy.
    Wait(Duration),
    /// Nothing more today.
    Day,
    Key,
    TooLong,
    Other,
}

/// The longest pause that is worth waiting for.
const LONGEST: f32 = 90.0;

/// "tries": how often it refused already. "after": the header "retry-after".
pub fn refusal(status: u16, after: Option<&str>, body: &str, tries: u32) -> Refusal {
    let low = body.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| low.contains(w));
    match status {
        401 | 403 => Refusal::Key,
        400 if says(&["valid api key", "api key not valid", "api_key_invalid", "api key expired"]) => Refusal::Key,
        413 => Refusal::TooLong,
        429 | 500 | 502 | 503 | 529 => {
            if status == 429 && says(&["per day", "perday", "per-day", "daily", "insufficient_quota"]) {
                return Refusal::Day;
            }
            let asked = after.and_then(|a| a.trim().parse().ok()).or_else(|| seconds_in(&low));
            match asked {
                Some(s) if s > LONGEST => if status == 429 { Refusal::Day } else { Refusal::Other },
                // a little more than asked, or the next question comes too early again
                Some(s) => Refusal::Wait(Duration::from_secs_f32(s.max(0.5) + 0.5)),
                None => Refusal::Wait(Duration::from_secs([4, 12, 30, 45][tries.min(3) as usize])),
            }
        }
        _ => Refusal::Other,
    }
}

/// "retryDelay": "27s" (Google), "try again in 7.66s" or "in 1m2.5s" (Groq)
fn seconds_in(low: &str) -> Option<f32> {
    let at = ["\"retrydelay\":", "try again in "].iter().find_map(|k| low.find(k).map(|i| i + k.len()))?;
    let t: String = low[at..].trim_start_matches([' ', '"']).chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | 'm' | 's' | 'h')).collect();
    if let Some(ms) = t.strip_suffix("ms") {
        return ms.parse::<f32>().ok().map(|x| x / 1000.0);
    }
    let (mut sum, mut n, mut any) = (0.0, String::new(), false);
    for c in t.chars() {
        let each = match c {
            'h' => 3600.0,
            'm' => 60.0,
            's' => 1.0,
            c => {
                n.push(c);
                continue;
            }
        };
        sum += std::mem::take(&mut n).trim_end_matches('.').parse::<f32>().ok()? * each;
        any = true;
    }
    any.then_some(sum)
}

/// The sentence of the service in an error, whatever it is packed in.
pub fn message(body: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    // Google puts the error into a list
    let v = if v.is_array() { &v[0] } else { &v };
    let said = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or(body);
    said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_limit_waits_and_a_long_one_does_not() {
        let wait = |s: f32| Refusal::Wait(Duration::from_secs_f32(s));
        assert_eq!(refusal(429, Some("2"), "", 0), wait(2.5));
        assert_eq!(refusal(429, None, r#"[{"error":{"code":429,"details":[{"retryDelay": "27s"}]}}]"#, 0), wait(27.5));
        assert_eq!(refusal(429, None, "Rate limit reached on tokens per minute (TPM). Please try again in 7.5s.", 0), wait(8.0));
        assert_eq!(refusal(429, None, "please try again in 1m2.5s", 0), wait(63.0));
        assert_eq!(refusal(429, None, "please try again in 500ms", 0), wait(1.0));
        assert_eq!(refusal(429, None, "please try again in 14m", 0), Refusal::Day);
        assert_eq!(refusal(429, Some("5"), "Limit reached on tokens per day (TPD)", 0), Refusal::Day);
        assert_eq!(refusal(429, None, r#"{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}"#, 0), Refusal::Day);
        // nothing said: every time a little longer
        assert!(refusal(503, None, "", 0) < refusal(503, None, "", 2));
        assert_eq!(refusal(503, None, "", 9), wait(45.0));
    }

    #[test]
    fn a_wrong_key_is_recognised() {
        assert_eq!(refusal(400, None, r#"[{"error":{"code":400,"message":"Please pass a valid API key","status":"INVALID_ARGUMENT"}}]"#, 0), Refusal::Key);
        assert_eq!(refusal(401, None, "", 0), Refusal::Key);
        assert_eq!(refusal(400, None, "unknown field", 0), Refusal::Other);
        assert_eq!(message(r#"[{"error":{"code":400,"message":"Please pass a valid API key"}}]"#), "Please pass a valid API key");
        assert_eq!(message(r#"{"error":{"message":"Invalid API Key"}}"#), "Invalid API Key");
        assert_eq!(message("<html>bad\n gateway</html>"), "<html>bad gateway</html>");
    }

    impl PartialOrd for Refusal {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            match (self, o) {
                (Refusal::Wait(a), Refusal::Wait(b)) => a.partial_cmp(b),
                _ => None,
            }
        }
    }
}
