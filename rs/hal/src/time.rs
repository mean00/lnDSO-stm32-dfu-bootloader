use core::sync::atomic::{AtomicU32, Ordering};

use crate::regs::systick;

const SYSTICK_TICK_RATE_HZ: u32 = 1000;
const SYSTICK_CTRL_ENABLE: u32 = 1 << 0;
const SYSTICK_CTRL_INT: u32 = 1 << 1;
const SYSTICK_CTRL_CLK: u32 = 1 << 2;

static SYS_TICK: AtomicU32 = AtomicU32::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn tick() {
    let cur = SYS_TICK.load(Ordering::Relaxed);
    SYS_TICK.store(cur.wrapping_add(1), Ordering::Relaxed);
}

pub fn systick_init(cpu_hz: u32) {
    let st = systick();
    SYS_TICK.store(0, Ordering::Relaxed);
    st.ctrl.write(0);
    st.val.write(0);
    st.load.write((cpu_hz / SYSTICK_TICK_RATE_HZ) - 1);
    st.ctrl
        .write(SYSTICK_CTRL_CLK | SYSTICK_CTRL_INT | SYSTICK_CTRL_ENABLE);
}

#[inline(always)]
pub fn ticks() -> u32 {
    SYS_TICK.load(Ordering::Relaxed)
}

pub fn delay_ms(ms: u32) {
    let tgt = ticks().wrapping_add(ms);
    while (ticks().wrapping_sub(tgt) as i32) <= 0 {
        unsafe { core::arch::asm!("nop") };
    }
}

#[inline(always)]
pub fn delay_nops(count: u32) {
    for _ in 0..count {
        unsafe { core::arch::asm!("nop") };
    }
}
