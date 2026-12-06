use hal::cpuid::{self, Vendor};
use hal::regs::fmc;

const FLASH_CR_PG: u32 = 1 << 0;
const FLASH_CR_PER: u32 = 1 << 1;
const FLASH_CR_STRT: u32 = 1 << 6;
const FLASH_CR_LOCK: u32 = 1 << 7;
const FLASH_SR_BSY: u32 = 1 << 0;

const FLASH_KEY1: u32 = 0x4567_0123;
const FLASH_KEY2: u32 = 0xCDEF_89AB;

pub fn page_size_bytes() -> u32 {
    match cpuid::vendor() {
        Vendor::Gd => 2048,
        _ => 1024,
    }
}

pub fn unlock() {
    let f = fmc();
    f.key.write(FLASH_KEY1);
    f.key.write(FLASH_KEY2);
}

pub fn lock() {
    fmc().ctl.set_bits(FLASH_CR_LOCK);
}

#[inline(always)]
fn wait_last_operation() {
    let f = fmc();
    while (f.stat.read() & FLASH_SR_BSY) != 0 {}
}

pub fn page_is_erased(addr: u32) -> bool {
    let words = (page_size_bytes() as usize) / 4;
    let ptr = addr as *const u32;
    for i in 0..words {
        let val = unsafe { core::ptr::read_volatile(ptr.add(i)) };
        if val != 0xFFFF_FFFF {
            return false;
        }
    }
    true
}

pub fn erase_page(page_address: u32) {
    let f = fmc();
    wait_last_operation();
    f.ctl.set_bits(FLASH_CR_PER);
    f.addr.write(page_address);
    f.ctl.set_bits(FLASH_CR_STRT);
    wait_last_operation();
    f.ctl.clear_bits(FLASH_CR_PER);
}

fn program_buffer_16(address: u32, data: &[u8]) {
    let f = fmc();
    wait_last_operation();
    f.ctl.set_bits(FLASH_CR_PG);
    let dst = address as *mut u16;
    for (i, chunk) in data.as_chunks::<2>().0.iter().enumerate() {
        let hw = u16::from_le_bytes(*chunk);
        unsafe { core::ptr::write_volatile(dst.add(i), hw) };
        wait_last_operation();
    }
    f.ctl.clear_bits(FLASH_CR_PG);
}

fn program_buffer_32(address: u32, data: &[u8]) {
    let f = fmc();
    wait_last_operation();
    f.ctl.set_bits(FLASH_CR_PG);
    let dst = address as *mut u32;
    for (i, chunk) in data.as_chunks::<4>().0.iter().enumerate() {
        let w = u32::from_le_bytes(*chunk);
        unsafe { core::ptr::write_volatile(dst.add(i), w) };
        wait_last_operation();
    }
    f.ctl.clear_bits(FLASH_CR_PG);
}

pub fn program_buffer(address: u32, data: &[u8], is_gd32: bool) {
    if is_gd32 && (address & 3) == 0 && (data.len() & 3) == 0 {
        program_buffer_32(address, data);
    } else {
        program_buffer_16(address, data);
    }
}
