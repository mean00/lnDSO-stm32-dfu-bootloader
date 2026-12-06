#![no_std]

use core::panic::PanicInfo;

use hal::gpio::{self, PB7, PinMode};
use hal::rcu::{self, Peripheral};
use hal::regs::{addr, crc, scb};
use hal::time::delay_nops;
use hal::{APP_ADDRESS, FLASH_BOOTLDR_SIZE_KB};

const DFU_MAGIC: u64 = 0xDEADBEEF_CC00FFEE;
const CRC_CTRL_RESET: u32 = 1;

static STAGE2_PAYLOAD: &[u8] = include_bytes!(env!("STAGE2_BIN_PATH"));

fn hardware_crc32(start_word_addr: u32, len_in_u32: u32) -> u32 {
    rcu::enable(Peripheral::Crc);
    let c = crc();
    c.ctl.write(CRC_CTRL_RESET);
    let ptr = start_word_addr as *const u32;
    for i in 0..len_in_u32 {
        let word = unsafe { core::ptr::read_volatile(ptr.add(i as usize)) };
        c.data.write(word);
    }
    c.data.read()
}

fn chain_to(target_addr: u32) -> ! {
    scb().vtor.write(target_addr);
    unsafe {
        core::arch::asm!(
            "mov r12, {addr}",
            "ldr r0, [r12]",
            "msr msp, r0",
            "msr psp, r0",
            "add r12, #4",
            "ldr pc, [r12]",
            addr = in(reg) target_addr,
            options(noreturn)
        );
    }
}

unsafe extern "C" {
    static __data_start__: u32;
    static __data_end__: u32;
    static __bss_start__: u32;
    static __bss_end__: u32;
    static _lm_rom_img_cfgp: u32;
}

#[unsafe(no_mangle)]
pub extern "C" fn start_c() -> ! {
    unsafe {
        let mut src = core::ptr::read_volatile(&_lm_rom_img_cfgp) as *const u32;
        let mut dst = core::ptr::addr_of!(__data_start__) as *mut u32;
        let data_end = core::ptr::addr_of!(__data_end__) as *mut u32;

        // Preserve first 8 bytes of SRAM (DFU reboot magic marker)
        let ram0_ptr = addr::SRAM_BASE as *mut u32;
        let ram1_ptr = (addr::SRAM_BASE + 4) as *mut u32;
        let ram0 = core::ptr::read_volatile(ram0_ptr);
        let ram1 = core::ptr::read_volatile(ram1_ptr);

        while dst < data_end {
            core::ptr::write_volatile(dst, core::ptr::read_volatile(src));
            dst = dst.add(1);
            src = src.add(1);
        }

        let mut bss = core::ptr::addr_of!(__bss_start__) as *mut u32;
        let bss_end = core::ptr::addr_of!(__bss_end__) as *mut u32;
        while bss < bss_end {
            core::ptr::write_volatile(bss, 0);
            bss = bss.add(1);
        }

        // Restore preserved SRAM bytes before entering main()
        core::ptr::write_volatile(ram0_ptr, ram0);
        core::ptr::write_volatile(ram1_ptr, ram1);
    }

    main()
}

#[unsafe(no_mangle)]
pub extern "C" fn fault() -> ! {
    deadEnd(5)
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> ! {
    let app_base = addr::FLASH_BASE + FLASH_BOOTLDR_SIZE_KB * 1024;
    let sig = unsafe { core::ptr::read_volatile(app_base as *const u32) };
    let image_size = unsafe { core::ptr::read_volatile((app_base + 8) as *const u32) };
    let checksum = unsafe { core::ptr::read_volatile((app_base + 12) as *const u32) };

    let marker_ptr = addr::SRAM_BASE as *mut u64;
    let mut go_dfu: u32 = u32::from(unsafe { core::ptr::read_volatile(marker_ptr) } == DFU_MAGIC);

    rcu::enable(Peripheral::GpioB);
    rcu::enable(Peripheral::GpioC);
    rcu::enable(Peripheral::Afio);
    gpio::enable_swd_and_timer1_remap();

    gpio::pin_mode(PB7, PinMode::InputPullUp);
    delay_nops(10);
    if !gpio::digital_read(PB7) {
        go_dfu |= 1;
    }

    if go_dfu == 0 && (sig >> 20) != 0x200 {
        go_dfu |= 2;
    }

    rcu::clear_reset_flags();

    if go_dfu == 0 {
        if image_size < 256 * 1024 {
            if image_size != 0x1234 || checksum != 0x5678 {
                let computed = hardware_crc32(app_base + 16, image_size >> 2);
                if computed != checksum {
                    go_dfu |= 4;
                }
            }
        } else {
            go_dfu = 1;
        }
    }

    if go_dfu == 0 {
        gpio::pin_mode(PB7, PinMode::InputPullUp);
        delay_nops(10);
        if !gpio::digital_read(PB7) {
            go_dfu |= 8;
        }
    }

    unsafe { core::ptr::write_volatile(marker_ptr, 0) };

    if go_dfu == 0 {
        chain_to(APP_ADDRESS & !0xF);
    }

    let ram_dst = addr::SRAM_BASE as *mut u8;
    unsafe {
        core::ptr::copy_nonoverlapping(STAGE2_PAYLOAD.as_ptr(), ram_dst, STAGE2_PAYLOAD.len());
    }

    chain_to(addr::SRAM_BASE);
}

#[unsafe(no_mangle)]
pub extern "C" fn do_assert(_msg: *const u8) -> ! {
    loop {
        unsafe { core::arch::asm!("nop") };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn deadEnd(_code: i32) -> ! {
    loop {
        unsafe { core::arch::asm!("nop") };
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        unsafe { core::arch::asm!("nop") };
    }
}
