use core::sync::atomic::{AtomicU16, AtomicU8, Ordering};

use crate::regs::{addr, scb};

#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum Vendor {
    Unknown = 0,
    Stm = 1,
    Gd = 2,
}

static FLASH_SIZE_KB: AtomicU16 = AtomicU16::new(0);
static VENDOR: AtomicU8 = AtomicU8::new(Vendor::Unknown as u8);

pub fn identify() {
    if FLASH_SIZE_KB.load(Ordering::Relaxed) != 0 {
        return;
    }
    let _cpuid = scb().cpuid.read();
    let density = unsafe { core::ptr::read_volatile(addr::DENSITY_BASE as *const u32) };
    let ram_size = density >> 16;
    let flash_kb = (density & 0xFFFF) as u16;
    FLASH_SIZE_KB.store(flash_kb, Ordering::Relaxed);
    let vendor = if ram_size != 0xFFFF {
        Vendor::Gd
    } else {
        Vendor::Stm
    };
    VENDOR.store(vendor as u8, Ordering::Relaxed);
}

pub fn vendor() -> Vendor {
    match VENDOR.load(Ordering::Relaxed) {
        1 => Vendor::Stm,
        2 => Vendor::Gd,
        _ => Vendor::Unknown,
    }
}

pub fn flash_size_kb() -> u16 {
    FLASH_SIZE_KB.load(Ordering::Relaxed)
}

pub fn unique_id() -> [u8; 12] {
    let mut uid = [0u8; 12];
    for (i, byte) in uid.iter_mut().enumerate() {
        *byte = unsafe { core::ptr::read_volatile((addr::UID_BASE as *const u8).add(i)) };
    }
    uid
}
