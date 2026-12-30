//! Swift bindings for `game-core`. No rules live here.

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn ticks_per_second() -> u32 {
    game_core::TICKS_PER_SECOND
}

#[cfg(test)]
mod tests {
    #[test]
    fn exposes_the_tick_rate_from_game_core() {
        assert_eq!(super::ticks_per_second(), 60);
    }
}
