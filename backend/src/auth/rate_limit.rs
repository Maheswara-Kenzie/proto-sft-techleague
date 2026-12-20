//! Rate limiter fixed-window in-memory untuk endpoint autentikasi.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MAX_TRACKED_KEYS: usize = 4_096;

struct Bucket {
    started_at: Instant,
    count: usize,
}

pub struct RateLimiter {
    max_attempts: usize,
    window: Duration,
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl RateLimiter {
    pub fn new(max_attempts: usize, window: Duration) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            window,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Catat percobaan untuk `key`. `Err(retry_after)` bila kuota jendela habis.
    pub fn check(&self, key: &str) -> Result<(), Duration> {
        self.check_at(key, Instant::now())
    }

    pub fn check_at(&self, key: &str, now: Instant) -> Result<(), Duration> {
        let mut buckets = match self.buckets.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if buckets.len() >= MAX_TRACKED_KEYS {
            buckets
                .retain(|_, bucket| now.saturating_duration_since(bucket.started_at) < self.window);
        }
        let bucket = buckets.entry(key.to_owned()).or_insert(Bucket {
            started_at: now,
            count: 0,
        });
        if now.saturating_duration_since(bucket.started_at) >= self.window {
            bucket.started_at = now;
            bucket.count = 0;
        }
        if bucket.count >= self.max_attempts {
            let elapsed = now.saturating_duration_since(bucket.started_at);
            return Err(self.window.saturating_sub(elapsed));
        }
        bucket.count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;

    use super::*;

    #[test]
    fn blocks_after_limit_and_resets_after_window() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));
        let start = Instant::now();
        assert!(limiter.check_at("ip:login", start).is_ok());
        assert!(
            limiter
                .check_at("ip:login", start + Duration::from_secs(1))
                .is_ok()
        );
        let retry = limiter
            .check_at("ip:login", start + Duration::from_secs(2))
            .expect_err("percobaan ketiga harus ditolak");
        assert!(retry <= Duration::from_secs(58));
        assert!(limiter.check_at("ip:register", start).is_ok());
        assert!(
            limiter
                .check_at("ip:login", start + Duration::from_secs(60))
                .is_ok()
        );
    }

    #[test]
    fn limiter_is_thread_safe() {
        let limiter = Arc::new(RateLimiter::new(10, Duration::from_secs(60)));
        let mut handles = Vec::new();
        for _ in 0..10 {
            let limiter = Arc::clone(&limiter);
            handles.push(thread::spawn(move || limiter.check("shared").is_ok()));
        }
        let allowed = handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or(false))
            .filter(|ok| *ok)
            .count();
        assert_eq!(allowed, 10);
        assert!(limiter.check("shared").is_err());
    }
}
