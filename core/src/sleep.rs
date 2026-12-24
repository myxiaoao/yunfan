//! How long the computer slept.

use std::time::Duration;

/// All its sleep since it started. Unlike the time of day, it does not change with the clock's setting.
pub fn total() -> Duration {
    // The first of these goes on while the computer sleeps.
    read(libc::CLOCK_MONOTONIC_RAW).saturating_sub(read(libc::CLOCK_UPTIME_RAW))
}

fn read(clock: libc::clockid_t) -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: it only writes to `time`.
    unsafe { libc::clock_gettime(clock, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}
