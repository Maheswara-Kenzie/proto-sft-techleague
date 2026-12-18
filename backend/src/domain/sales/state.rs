//! State machine murni untuk status pesanan dan pembayaran.

pub const ORDER_STATUSES: [&str; 6] = [
    "pending",
    "waiting_qc",
    "processing",
    "shipped",
    "completed",
    "cancelled",
];
pub const PAYMENT_STATUSES: [&str; 3] = ["unpaid", "paid", "refunded"];

pub fn is_valid_order_status(value: &str) -> bool {
    ORDER_STATUSES.contains(&value)
}

pub fn is_valid_payment_status(value: &str) -> bool {
    PAYMENT_STATUSES.contains(&value)
}

pub fn allowed_status_transition(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("pending", "waiting_qc")
            | ("pending", "cancelled")
            | ("waiting_qc", "processing")
            | ("waiting_qc", "cancelled")
            | ("processing", "shipped")
            | ("processing", "cancelled")
            | ("shipped", "completed")
    )
}

pub fn allowed_payment_transition(from: &str, to: &str) -> bool {
    matches!((from, to), ("unpaid", "paid") | ("paid", "refunded"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_status_transitions_are_allowed() {
        let valid = [
            ("pending", "waiting_qc"),
            ("pending", "cancelled"),
            ("waiting_qc", "processing"),
            ("waiting_qc", "cancelled"),
            ("processing", "shipped"),
            ("processing", "cancelled"),
            ("shipped", "completed"),
        ];
        for (from, to) in valid {
            assert!(allowed_status_transition(from, to), "{from}->{to}");
        }
    }

    #[test]
    fn all_invalid_status_transitions_are_rejected() {
        for from in ORDER_STATUSES {
            for to in ORDER_STATUSES {
                let expected = matches!(
                    (from, to),
                    ("pending", "waiting_qc")
                        | ("pending", "cancelled")
                        | ("waiting_qc", "processing")
                        | ("waiting_qc", "cancelled")
                        | ("processing", "shipped")
                        | ("processing", "cancelled")
                        | ("shipped", "completed")
                );
                assert_eq!(
                    allowed_status_transition(from, to),
                    expected,
                    "{from}->{to}"
                );
            }
        }
    }

    #[test]
    fn payment_transitions_are_restricted() {
        assert!(allowed_payment_transition("unpaid", "paid"));
        assert!(allowed_payment_transition("paid", "refunded"));
        assert!(!allowed_payment_transition("refunded", "paid"));
        assert!(!allowed_payment_transition("unpaid", "refunded"));
        assert!(!allowed_payment_transition("paid", "paid"));
        assert!(!allowed_payment_transition("unpaid", "unpaid"));
    }

    #[test]
    fn validates_status_values() {
        assert!(is_valid_order_status("processing"));
        assert!(!is_valid_order_status("unknown"));
        assert!(is_valid_payment_status("refunded"));
        assert!(!is_valid_payment_status("partial"));
    }
}
