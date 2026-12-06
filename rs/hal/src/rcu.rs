use crate::regs::{fmc, rcu};

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum Peripheral {
    Afio,
    GpioA,
    GpioB,
    GpioC,
    Usb,
    Crc,
}

const APB2_AFEN: u32 = 1 << 0;
const APB2_PAEN: u32 = 1 << 2;
const APB2_PBEN: u32 = 1 << 3;
const APB2_PCEN: u32 = 1 << 4;
const APB1_USBEN: u32 = 1 << 23;
const AHB_CRCEN: u32 = 1 << 6;

const RSTCLK_RMVF: u32 = 1 << 24;

const CTL_HXTALEN: u32 = 1 << 16;
const CTL_HXTASTB: u32 = 1 << 17;
const CTL_PLLEN: u32 = 1 << 24;
const CTL_PLLSTB: u32 = 1 << 25;

const CFG0_SW_MASK: u32 = 3;
const CFG0_SW_PLL: u32 = 2;
const CFG0_PRESCALER_MASK: u32 = 0xFF00_000F;
const CFG0_HPRE_NODIV: u32 = 0 << 4;
const CFG0_PPRE1_DIV2: u32 = 4 << 8;
const CFG0_PPRE2_NODIV: u32 = 0 << 11;
const CFG0_ADCPRE_DIV8: u32 = 3 << 14;
const CFG0_PLLSRC_HSI_DIV2: u32 = 0 << 16;
const CFG0_PLLSRC_HSE: u32 = 1 << 16;
const CFG0_PLLXTPRE_HSE: u32 = 0 << 17;
const CFG0_PLLMUL_9: u32 = 7 << 18;

const FLASH_WS_MASK: u32 = 7;
const FLASH_WS_2: u32 = 2;

const ADDCTL_IRC48M_EN: u32 = 1 << 16;
const ADDCTL_IRC48M_STB: u32 = 1 << 17;
const ADDCTL_IRC48M_SEL: u32 = 1 << 0;

pub fn enable(periph: Peripheral) {
    let r = rcu();
    match periph {
        Peripheral::Afio => r.apb2en.set_bits(APB2_AFEN),
        Peripheral::GpioA => r.apb2en.set_bits(APB2_PAEN),
        Peripheral::GpioB => r.apb2en.set_bits(APB2_PBEN),
        Peripheral::GpioC => r.apb2en.set_bits(APB2_PCEN),
        Peripheral::Usb => r.apb1en.set_bits(APB1_USBEN),
        Peripheral::Crc => r.ahben.set_bits(AHB_CRCEN),
    }
}

pub fn reset(periph: Peripheral) {
    let r = rcu();
    match periph {
        Peripheral::Usb => {
            r.apb1rst.set_bits(APB1_USBEN);
            r.apb1rst.clear_bits(APB1_USBEN);
        }
        Peripheral::Afio => {
            r.apb2rst.set_bits(APB2_AFEN);
            r.apb2rst.clear_bits(APB2_AFEN);
        }
        Peripheral::GpioA => {
            r.apb2rst.set_bits(APB2_PAEN);
            r.apb2rst.clear_bits(APB2_PAEN);
        }
        Peripheral::GpioB => {
            r.apb2rst.set_bits(APB2_PBEN);
            r.apb2rst.clear_bits(APB2_PBEN);
        }
        Peripheral::GpioC => {
            r.apb2rst.set_bits(APB2_PCEN);
            r.apb2rst.clear_bits(APB2_PCEN);
        }
        Peripheral::Crc => {}
    }
}

pub fn clear_reset_flags() {
    rcu().rstclk.set_bits(RSTCLK_RMVF);
}

pub fn clock_setup_hse_72mhz() {
    let r = rcu();
    r.ctl.set_bits(CTL_HXTALEN);
    while (r.ctl.read() & CTL_HXTASTB) == 0 {}

    r.cfg0.modify(|v| {
        (v & CFG0_PRESCALER_MASK)
            | CFG0_HPRE_NODIV
            | CFG0_PPRE1_DIV2
            | CFG0_PPRE2_NODIV
            | CFG0_ADCPRE_DIV8
            | CFG0_PLLMUL_9
            | CFG0_PLLSRC_HSE
            | CFG0_PLLXTPRE_HSE
    });

    fmc().ws.modify(|v| (v & !FLASH_WS_MASK) | FLASH_WS_2);

    r.ctl.set_bits(CTL_PLLEN);
    while (r.ctl.read() & CTL_PLLSTB) == 0 {
        unsafe { core::arch::asm!("nop") };
    }

    r.cfg0.modify(|v| (v & !CFG0_SW_MASK) | CFG0_SW_PLL);
}

pub fn clock_setup_hsi_48mhz() {
    let r = rcu();
    r.cfg0.modify(|v| {
        (v & CFG0_PRESCALER_MASK)
            | CFG0_HPRE_NODIV
            | CFG0_PPRE1_DIV2
            | CFG0_PPRE2_NODIV
            | CFG0_ADCPRE_DIV8
            | CFG0_PLLMUL_9
            | CFG0_PLLSRC_HSI_DIV2
            | CFG0_PLLXTPRE_HSE
    });

    fmc().ws.modify(|v| (v & !FLASH_WS_MASK) | FLASH_WS_2);

    r.ctl.set_bits(CTL_PLLEN);
    while (r.ctl.read() & CTL_PLLSTB) == 0 {
        unsafe { core::arch::asm!("nop") };
    }

    r.cfg0.modify(|v| (v & !CFG0_SW_MASK) | CFG0_SW_PLL);

    r.addctl.set_bits(ADDCTL_IRC48M_EN);
    while (r.addctl.read() & ADDCTL_IRC48M_STB) == 0 {}
    r.addctl.set_bits(ADDCTL_IRC48M_SEL);
}
