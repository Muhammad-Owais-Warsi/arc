pub fn time(ms: f64) -> String {
    match ms {
        ms if ms < 0.05 => "0 ms".into(),
        ms if ms >= 1000. => format!("{:.2} s", ms / 1000.),
        ms if ms >= 10. => format!("{ms:.0} ms"),
        ms => format!("{ms:.1} ms"),
    }
}

pub fn moment(seconds: f64) -> String {
    let text = format!("{seconds:.2}");
    format!("{}s", text.trim_end_matches('0').trim_end_matches('.'))
}

pub fn count(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

pub fn percent(share: f64) -> String {
    match share {
        0. | 100. => format!("{share:.0}%"),
        share => format!("{share:.1}%"),
    }
}

pub fn size(bytes: usize) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = KB * 1024.;
    let bytes = bytes as f64;
    match bytes {
        bytes if bytes >= MB => format!("{:.2} MB", bytes / MB),
        bytes if bytes >= KB => format!("{:.2} KB", bytes / KB),
        bytes => format!("{bytes:.0} B"),
    }
}
