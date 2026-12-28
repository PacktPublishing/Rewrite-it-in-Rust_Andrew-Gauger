//! V1's names and signatures (`sample.h`), for the C that still calls
//! them. `sample_shock_init` and `EXTI9_5_IRQHandler` are the
//! kernel's: they touch the board.

#[unsafe(no_mangle)]
pub extern "C" fn sample_temp_cc(centi_c: i32) -> i16 {
    super::temp_cc(centi_c)
}

/// # Safety
/// `xyz` points at three `int16_t`, as `sample.h` declares.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sample_accel(xyz: *const i16) {
    let xyz = unsafe { xyz.cast::<[i16; 3]>().read() };
    super::accel(xyz);
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_take_peak() -> u16 {
    super::take_peak()
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_take_shock() -> bool {
    super::take_shock()
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_take_wake() -> bool {
    super::take_wake()
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_peak() -> u16 {
    super::peak()
}
