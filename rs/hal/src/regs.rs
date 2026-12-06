use core::cell::UnsafeCell;
use core::ops::{BitAnd, BitOr, Not};

/// Volatile MMIO register wrapper.
#[repr(transparent)]
pub struct Reg<T> {
    val: UnsafeCell<T>,
}

impl<T: Copy> Reg<T> {
    #[inline(always)]
    pub fn read(&self) -> T {
        unsafe { core::ptr::read_volatile(self.val.get()) }
    }

    #[inline(always)]
    pub fn write(&self, value: T) {
        unsafe { core::ptr::write_volatile(self.val.get(), value) }
    }

    #[inline(always)]
    pub fn modify(&self, f: impl FnOnce(T) -> T) {
        let cur = self.read();
        self.write(f(cur));
    }
}

impl<T> Reg<T>
where
    T: Copy + BitOr<Output = T> + BitAnd<Output = T> + Not<Output = T>,
{
    #[inline(always)]
    pub fn set_bits(&self, bits: T) {
        self.modify(|v| v | bits);
    }

    #[inline(always)]
    pub fn clear_bits(&self, bits: T) {
        self.modify(|v| v & !bits);
    }
}

/// Base peripheral addresses for STM32F103 / GD32F103.
pub mod addr {
    pub const FLASH_BASE: u32 = 0x0800_0000;
    pub const SRAM_BASE: u32 = 0x2000_0000;
    pub const UID_BASE: u32 = 0x1FFF_F7E8;
    pub const DENSITY_BASE: u32 = 0x1FFF_F7E0;

    pub const USB_BASE: u32 = 0x4000_5C00;
    pub const USB_PMA_BASE: u32 = 0x4000_6000;

    pub const AFIO_BASE: u32 = 0x4001_0000;
    pub const GPIOA_BASE: u32 = 0x4001_0800;
    pub const GPIO_STRIDE: u32 = 0x0400;

    pub const RCU_BASE: u32 = 0x4002_1000;
    pub const FMC_BASE: u32 = 0x4002_2000;
    pub const CRC_BASE: u32 = 0x4002_3000;

    pub const SYSTICK_BASE: u32 = 0xE000_E010;
    pub const SCB_BASE: u32 = 0xE000_ED00;
}

#[repr(C)]
pub struct RcuRegs {
    pub ctl: Reg<u32>,     // 0x00
    pub cfg0: Reg<u32>,    // 0x04
    pub int: Reg<u32>,     // 0x08
    pub apb2rst: Reg<u32>, // 0x0C
    pub apb1rst: Reg<u32>, // 0x10
    pub ahben: Reg<u32>,   // 0x14
    pub apb2en: Reg<u32>,  // 0x18
    pub apb1en: Reg<u32>,  // 0x1C
    pub bdctl: Reg<u32>,   // 0x20
    pub rstclk: Reg<u32>,  // 0x24
    pub ahbrst: Reg<u32>,  // 0x28
    pub cfg1: Reg<u32>,    // 0x2C
    pub dsv: Reg<u32>,     // 0x30
    _pad: [u32; 35],       // 0x34..0xC0
    pub addctl: Reg<u32>,  // 0xC0 (GD32 IRC48M)
}

#[repr(C)]
pub struct GpioRegs {
    pub ctl0: Reg<u32>,  // 0x00 CRL
    pub ctl1: Reg<u32>,  // 0x04 CRH
    pub istat: Reg<u32>, // 0x08 IDR
    pub octl: Reg<u32>,  // 0x0C ODR
    pub bop: Reg<u32>,   // 0x10 BSRR
    pub bc: Reg<u32>,    // 0x14 BRR
    pub lock: Reg<u32>,  // 0x18 LCKR
}

#[repr(C)]
pub struct AfioRegs {
    pub ec: Reg<u32>,          // 0x00
    pub pcf0: Reg<u32>,        // 0x04 MAPR
    pub extiss: [Reg<u32>; 4], // 0x08..0x18
    _reserved: u32,            // 0x18
    pub pcf1: Reg<u32>,        // 0x1C
}

#[repr(C)]
pub struct FmcRegs {
    pub ws: Reg<u32>,     // 0x00 ACR
    pub key: Reg<u32>,    // 0x04 KEYR
    pub optkey: Reg<u32>, // 0x08 OPTKEYR
    pub stat: Reg<u32>,   // 0x0C SR
    pub ctl: Reg<u32>,    // 0x10 CR
    pub addr: Reg<u32>,   // 0x14 AR
    pub obstat: Reg<u32>, // 0x18 OBR
    pub wp: Reg<u32>,     // 0x1C WRPR
}

#[repr(C)]
pub struct CrcRegs {
    pub data: Reg<u32>,  // 0x00
    pub idata: Reg<u32>, // 0x04
    pub ctl: Reg<u32>,   // 0x08
}

#[repr(C)]
pub struct ScbRegs {
    pub cpuid: Reg<u32>, // 0x00
    pub icsr: Reg<u32>,  // 0x04
    pub vtor: Reg<u32>,  // 0x08
    pub aircr: Reg<u32>, // 0x0C
}

#[repr(C)]
pub struct SysTickRegs {
    pub ctrl: Reg<u32>,  // 0x00
    pub load: Reg<u32>,  // 0x04
    pub val: Reg<u32>,   // 0x08
    pub calib: Reg<u32>, // 0x0C
}

#[repr(C)]
pub struct UsbRegs {
    pub ep: [Reg<u32>; 8], // 0x00..0x20
    _pad: [u32; 8],        // 0x20..0x40
    pub cntr: Reg<u32>,    // 0x40
    pub istr: Reg<u32>,    // 0x44
    pub fnr: Reg<u32>,     // 0x48
    pub daddr: Reg<u32>,   // 0x4C
    pub btable: Reg<u32>,  // 0x50
}

#[inline(always)]
pub fn rcu() -> &'static RcuRegs {
    unsafe { &*(addr::RCU_BASE as *const RcuRegs) }
}

#[inline(always)]
pub fn gpio(port_index: usize) -> &'static GpioRegs {
    let base = addr::GPIOA_BASE + (port_index as u32) * addr::GPIO_STRIDE;
    unsafe { &*(base as *const GpioRegs) }
}

#[inline(always)]
pub fn afio() -> &'static AfioRegs {
    unsafe { &*(addr::AFIO_BASE as *const AfioRegs) }
}

#[inline(always)]
pub fn fmc() -> &'static FmcRegs {
    unsafe { &*(addr::FMC_BASE as *const FmcRegs) }
}

#[inline(always)]
pub fn crc() -> &'static CrcRegs {
    unsafe { &*(addr::CRC_BASE as *const CrcRegs) }
}

#[inline(always)]
pub fn scb() -> &'static ScbRegs {
    unsafe { &*(addr::SCB_BASE as *const ScbRegs) }
}

#[inline(always)]
pub fn systick() -> &'static SysTickRegs {
    unsafe { &*(addr::SYSTICK_BASE as *const SysTickRegs) }
}

#[inline(always)]
pub fn usb() -> &'static UsbRegs {
    unsafe { &*(addr::USB_BASE as *const UsbRegs) }
}
