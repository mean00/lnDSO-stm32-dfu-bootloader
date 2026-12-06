#![no_std]

mod dfu;
mod flash;
mod gfx;
mod images;
mod lcd;
mod usb;

#[cfg(not(test))]
use core::panic::PanicInfo;

unsafe extern "C" {
    static mut __bss_start__: u32;
    static mut __bss_end__: u32;
}

#[unsafe(no_mangle)]
pub extern "C" fn stage2_entry() -> ! {
    unsafe {
        let mut bss = core::ptr::addr_of_mut!(__bss_start__);
        let end = core::ptr::addr_of_mut!(__bss_end__);
        while bss < end {
            core::ptr::write_volatile(bss, 0);
            bss = bss.add(1);
        }
    }
    hal::cpuid::identify();
    dfu::entry()
}

#[unsafe(no_mangle)]
pub extern "C" fn fault() -> ! {
    loop {
        unsafe { core::arch::asm!("nop") };
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        unsafe { core::arch::asm!("nop") };
    }
}

#[cfg(test)]
mod tests {
    use super::{gfx, lcd};

    #[test]
    fn test_heatshrink_decode_all_assets() {
        let logo_bytes = (gfx::DFU_USB_WIDTH as usize * gfx::DFU_USB_HEIGHT as usize) / 8;
        let mut count = 0usize;
        let mut non_zero = 0usize;
        lcd::decode_heatshrink_8_4(gfx::DFU_USB, logo_bytes, |b| {
            count += 1;
            if b != 0 {
                non_zero += 1;
            }
        });
        assert_eq!(count, logo_bytes);
        assert!(non_zero > 0);

        let anim_bytes = (gfx::ANIM_1_WIDTH as usize * gfx::ANIM_1_HEIGHT as usize) / 8;
        for frame in gfx::ANIM_FRAMES {
            let mut fcount = 0usize;
            lcd::decode_heatshrink_8_4(frame, anim_bytes, |_| fcount += 1);
            assert_eq!(fcount, anim_bytes);
        }
    }
}
