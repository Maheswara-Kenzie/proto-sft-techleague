//! Transisi status inspeksi QC yang deterministik dan dapat diuji tanpa database.

pub const INSPECTION_STATUSES: [&str; 4] = ["pending", "in_progress", "passed", "failed"];

fn is_valid_status(status: &str) -> bool {
    INSPECTION_STATUSES.contains(&status)
}

/// Hitung status dari jumlah total check, check terisi, dan check gagal.
pub fn derive_inspection_status(total: i64, filled: i64, failed: i64) -> &'static str {
    if total > 0 && filled == total {
        if failed > 0 {
            "failed"
        } else {
            "passed"
        }
    } else if filled > 0 {
        "in_progress"
    } else {
        "pending"
    }
}

pub fn can_update_inspection(status: &str) -> bool {
    is_valid_status(status) && !matches!(status, "passed" | "failed")
}

pub fn can_reinspect(status: &str) -> bool {
    status == "failed"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_all_inspection_status_combinations() {
        assert_eq!(derive_inspection_status(0, 0, 0), "pending");
        assert_eq!(derive_inspection_status(3, 0, 0), "pending");
        assert_eq!(derive_inspection_status(3, 1, 0), "in_progress");
        assert_eq!(derive_inspection_status(3, 2, 1), "in_progress");
        assert_eq!(derive_inspection_status(3, 3, 0), "passed");
        assert_eq!(derive_inspection_status(3, 3, 1), "failed");
        assert_eq!(derive_inspection_status(1, 1, 1), "failed");
    }

    #[test]
    fn status_update_and_reinspect_rules() {
        assert!(can_update_inspection("pending"));
        assert!(can_update_inspection("in_progress"));
        assert!(!can_update_inspection("passed"));
        assert!(!can_update_inspection("failed"));
        assert!(!can_update_inspection("tidak-dikenal"));

        assert!(can_reinspect("failed"));
        assert!(!can_reinspect("pending"));
        assert!(!can_reinspect("in_progress"));
        assert!(!can_reinspect("passed"));
    }
}
