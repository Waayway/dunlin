/// Bytes as something a human reads, for the Storage section (F-16) — one scale shared
/// by the desktop and the phone so neither can drift onto a different one.
pub fn human_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = MB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= GB {
        format!("{:.1} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{:.0} MB", bytes / MB)
    } else if bytes > 0.0 {
        format!("{:.0} kB", (bytes / 1024.0).max(1.0))
    } else {
        "empty".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_shown_at_a_sensible_scale() {
        assert_eq!(human_bytes(0), "empty");
        assert_eq!(human_bytes(512), "1 kB");
        assert_eq!(human_bytes(200 * 1024), "200 kB");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(human_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
