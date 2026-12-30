//! The time of day where this computer stands, for the log. The system knows it; no library is needed.

pub struct Now {
    /// "2026-12-30"
    pub day: String,
    /// "21:59:07"
    pub time: String,
}

pub fn now() -> Now {
    let [year, month, day, hour, minute, second] = parts();
    Now { day: format!("{year:04}-{month:02}-{day:02}"), time: format!("{hour:02}:{minute:02}:{second:02}") }
}

#[cfg(unix)]
fn parts() -> [i32; 6] {
    // SAFETY: both only write into the two values that are given to them, and "tm" may be all zeros
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let t = libc::time(std::ptr::null_mut());
        libc::localtime_r(&t, &mut tm);
        [tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec]
    }
}

#[cfg(windows)]
fn parts() -> [i32; 6] {
    /// SYSTEMTIME: year, month, day of the week, day, hour, minute, second, thousandths.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(to: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SAFETY: it only fills the eight numbers
    unsafe { GetLocalTime(&mut t) };
    [t[0], t[1], t[3], t[4], t[5], t[6]].map(i32::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_time_of_the_system() {
        let n = now();
        assert!(n.day.len() == 10 && n.day.as_str() > "2026-12-01" && n.time.len() == 8, "{} {}", n.day, n.time);
        #[cfg(unix)]
        {
            let said = |f: &str| String::from_utf8(std::process::Command::new("date").arg(f).output().unwrap().stdout).unwrap().trim().to_string();
            // the minute may change between the two
            let (before, n, after) = (said("+%Y-%m-%d %H:%M"), now(), said("+%Y-%m-%d %H:%M"));
            let n = format!("{} {}", n.day, &n.time[..5]);
            assert!(n == before || n == after, "{before} {n} {after}");
        }
    }
}
