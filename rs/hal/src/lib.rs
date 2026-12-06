#![no_std]

pub mod cpuid;
pub mod gpio;
pub mod rcu;
pub mod regs;
pub mod time;

pub const FLASH_BOOTLDR_SIZE_KB: u32 = 8;
pub const FLASH_APP_SIZE_KB: u32 = 120;
pub const APP_ADDRESS: u32 = regs::addr::FLASH_BASE + FLASH_BOOTLDR_SIZE_KB * 1024;

#[cfg(feature = "crystalless")]
pub const SYSTICK_CLOCK_HZ: u32 = 36_000_000;
#[cfg(not(feature = "crystalless"))]
pub const SYSTICK_CLOCK_HZ: u32 = 72_000_000;

pub fn full_system_reset() -> ! {
    const AIRCR_VECTKEY: u32 = 0x05FA_0000;
    const AIRCR_SYSRESETREQ: u32 = 1 << 2;
    regs::scb().aircr.write(AIRCR_VECTKEY | AIRCR_SYSRESETREQ);
    loop {
        unsafe { core::arch::asm!("nop") };
    }
}
