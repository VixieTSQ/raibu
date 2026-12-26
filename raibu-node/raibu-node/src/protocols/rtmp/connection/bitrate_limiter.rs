use std::sync::{Arc, Mutex};

use async_speed_limit::{clock::StandardClock, Limiter, Resource};

#[derive(Debug)]
pub struct BitrateAllocation {
    bytes_per_second: f64,
    limiter: Arc<Mutex<Limiter>>,
}

#[derive(Debug)]
pub struct BitrateLimiter {
    limiter: Arc<Mutex<Limiter>>,
}

impl BitrateLimiter {
    const DEFAULT_MAX_ACCEPTABLE_BITRATE_IN_BYTES_PER_SECOND: f64 = 5_000.0;

    #[must_use]
    pub fn new() -> Self {
        let limiter = Limiter::new(Self::DEFAULT_MAX_ACCEPTABLE_BITRATE_IN_BYTES_PER_SECOND);

        Self {
            limiter: Arc::new(Mutex::new(limiter)),
        }
    }

    #[must_use]
    pub fn allocate(&self, bytes_per_second: f64) -> BitrateAllocation {
        {
            let lock = match self.limiter.lock() {
                Ok(lock) => lock,
                Err(poison) => panic!("{poison:?}"),
            };
            lock.set_speed_limit(lock.speed_limit() + bytes_per_second);
        }

        BitrateAllocation {
            bytes_per_second,
            limiter: Arc::clone(&self.limiter),
        }
    }

    #[must_use]
    pub fn limit<R>(&self, resource: R) -> Resource<R, StandardClock> {
        let limiter = {
            let lock = match self.limiter.lock() {
                Ok(lock) => lock,
                Err(poison) => panic!("{poison:?}"),
            };

            lock.clone()
        };

        limiter.limit(resource)
    }
}

impl Clone for BitrateLimiter {
    fn clone(&self) -> Self {
        Self {
            limiter: Arc::clone(&self.limiter),
        }
    }
}

impl BitrateAllocation {
    pub fn set(&mut self, new_bytes_per_second: f64) {
        {
            let lock = match self.limiter.lock() {
                Ok(lock) => lock,
                Err(poison) => panic!("{poison:?}"),
            };

            lock.set_speed_limit(float_max(
                (lock.speed_limit() - self.bytes_per_second) + new_bytes_per_second,
                BitrateLimiter::DEFAULT_MAX_ACCEPTABLE_BITRATE_IN_BYTES_PER_SECOND,
            ));
        }

        self.bytes_per_second = new_bytes_per_second;
    }
}

impl Drop for BitrateAllocation {
    fn drop(&mut self) {
        let lock = match self.limiter.lock() {
            Ok(lock) => lock,
            Err(poison) => panic!("{poison:?}"),
        };

        lock.set_speed_limit(float_max(
            lock.speed_limit() - self.bytes_per_second,
            BitrateLimiter::DEFAULT_MAX_ACCEPTABLE_BITRATE_IN_BYTES_PER_SECOND,
        ));
    }
}

fn float_max(v1: f64, v2: f64) -> f64 {
    if v1 < v2 {
        v2
    } else {
        v1
    }
}
