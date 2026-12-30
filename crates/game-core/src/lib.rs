//! Pure FaceOff game rules, shared by the server and the iPhone app.
//!
//! No floating point, clock, I/O or outside randomness: the same inputs must
//! give the same result on every device. `no_std` makes the compiler refuse
//! most of these, and `scripts/check-no-floats.sh` covers floating point.
#![no_std]
#![forbid(unsafe_code)]

/// Game time is counted in ticks, never in seconds.
pub const TICKS_PER_SECOND: u32 = 60;
