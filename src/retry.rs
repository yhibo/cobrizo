//! Explicit policy for replaying safe reads.
use crate::{Error, Failure};
use std::{sync::Arc, time::Duration};

/// Bounded exponential backoff for GET only. No automatic retries by default.
#[derive(Clone)]
pub struct ReadRetry {
    /// Additional attempts after the first. Maximum five.
    pub max_retries: u8,
    /// Retry these statuses, limited to 408, 429 and server failures.
    pub retry_on: Vec<u16>,
    /// First delay before backoff. Cannot exceed the cap.
    pub initial_delay: Duration,
    /// Cap per delay, up to a minute. Longer server delays stop the loop.
    pub max_delay: Duration,
    /// Randomize calculated delays. Server-provided delays are never shortened.
    pub jitter: bool,
    /// Synchronous observer receiving the one-based retry number and safe category.
    pub on_retry: Option<Arc<dyn Fn(u8, Failure) + Send + Sync>>,
}
crate::redact!(ReadRetry);
impl Default for ReadRetry {
    fn default() -> Self {
        Self {
            max_retries: 0,
            retry_on: vec![429, 500, 502, 503, 504],
            initial_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
            jitter: false,
            on_retry: None,
        }
    }
}
impl ReadRetry {
    pub(crate) fn validate(&self) -> Result<(), Error> {
        if self.max_retries > 5
            || self.initial_delay > self.max_delay
            || self.max_delay > Duration::from_secs(60)
            || self
                .retry_on
                .iter()
                .any(|n| !matches!(n, 408 | 429 | 500..=599))
        {
            return Err(Error::InvalidInput("invalid read retry policy"));
        }
        Ok(())
    }
    pub(crate) fn delay(&self, attempt: u8, error: &Error) -> Option<Duration> {
        let Error::Request {
            kind,
            status,
            retry_after,
            invalid_retry_after: false,
            ..
        } = error
        else {
            return None;
        };
        if attempt >= self.max_retries
            || !(matches!(kind, Failure::Connection | Failure::Timeout)
                || status.is_some_and(|s| self.retry_on.contains(&s)))
        {
            return None;
        }
        let delay = if let Some(delay) = retry_after {
            if *delay > self.max_delay {
                return None;
            }
            *delay
        } else {
            let cap = (self.initial_delay * (1u32 << attempt)).min(self.max_delay);
            if self.jitter {
                Duration::from_millis(rand::random_range(0..=u64::try_from(cap.as_millis()).ok()?))
            } else {
                cap
            }
        };
        if let Some(observer) = &self.on_retry {
            observer(attempt + 1, *kind);
        }
        Some(delay)
    }
}
