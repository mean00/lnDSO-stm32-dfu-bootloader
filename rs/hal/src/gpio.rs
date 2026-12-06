use crate::regs::{afio, gpio};

#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum Port {
    A = 0,
    B = 1,
    C = 2,
    D = 3,
    E = 4,
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub struct Pin {
    pub port: Port,
    pub num: u8,
}

impl Pin {
    pub const fn new(port: Port, num: u8) -> Self {
        Self { port, num }
    }
}

pub const PA0: Pin = Pin::new(Port::A, 0);
pub const PA6: Pin = Pin::new(Port::A, 6);
pub const PA8: Pin = Pin::new(Port::A, 8);
pub const PA12: Pin = Pin::new(Port::A, 12);

pub const PB0: Pin = Pin::new(Port::B, 0);
pub const PB7: Pin = Pin::new(Port::B, 7);
pub const PB9: Pin = Pin::new(Port::B, 9);
pub const PB13: Pin = Pin::new(Port::B, 13);
pub const PB14: Pin = Pin::new(Port::B, 14);

pub const PC13: Pin = Pin::new(Port::C, 13);
pub const PC14: Pin = Pin::new(Port::C, 14);
pub const PC15: Pin = Pin::new(Port::C, 15);

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum PinMode {
    InputFloating,
    InputPullUp,
    InputPullDown,
    Output,
    OutputOpenDrain,
}

const SPEED_50MHZ: u32 = 3;
const MODE_INPUT: u32 = 0;
const CNF_INPUT_ANALOG: u32 = 0 << 2;
const CNF_INPUT_FLOATING: u32 = 1 << 2;
const CNF_INPUT_PUPD: u32 = 2 << 2;
const CNF_OUTPUT_PP: u32 = 0 << 2;
const CNF_OUTPUT_OD: u32 = 1 << 2;

const AFIO_SWJ_MASK: u32 = 7 << 24;
const AFIO_SWJ_JTAG_OFF_SW_ON: u32 = 2 << 24;
const AFIO_TIM1_REMAP_MASK: u32 = 3 << 8;
const AFIO_TIM1_PARTIAL_REMAP: u32 = 1 << 8;

pub fn pin_mode(pin: Pin, mode: PinMode) {
    let regs = gpio(pin.port as usize);
    let idx = (pin.num & 0xF) as u32;
    let _ = CNF_INPUT_ANALOG;

    let val = match mode {
        PinMode::InputFloating => MODE_INPUT | CNF_INPUT_FLOATING,
        PinMode::InputPullUp => {
            regs.bop.write(1 << idx);
            MODE_INPUT | CNF_INPUT_PUPD
        }
        PinMode::InputPullDown => {
            regs.bop.write(1 << (16 + idx));
            MODE_INPUT | CNF_INPUT_PUPD
        }
        PinMode::Output => SPEED_50MHZ | CNF_OUTPUT_PP,
        PinMode::OutputOpenDrain => SPEED_50MHZ | CNF_OUTPUT_OD,
    };

    let (ctl, shift) = if idx > 7 {
        (&regs.ctl1, (idx - 8) * 4)
    } else {
        (&regs.ctl0, idx * 4)
    };
    ctl.modify(|v| (v & !(0xF << shift)) | (val << shift));
}

#[inline(always)]
pub fn digital_write(pin: Pin, high: bool) {
    let regs = gpio(pin.port as usize);
    let bit = 1u32 << (pin.num & 0xF);
    if high {
        regs.bop.write(bit);
    } else {
        regs.bc.write(bit);
    }
}

#[inline(always)]
pub fn digital_read(pin: Pin) -> bool {
    let regs = gpio(pin.port as usize);
    (regs.istat.read() & (1u32 << (pin.num & 0xF))) != 0
}

#[inline(always)]
pub fn port_bop(port: Port, val: u32) {
    gpio(port as usize).bop.write(val);
}

#[inline(always)]
pub fn port_istat(port: Port) -> u32 {
    gpio(port as usize).istat.read()
}

pub fn disable_jtag_keep_swd() {
    afio()
        .pcf0
        .modify(|v| (v & !AFIO_SWJ_MASK) | AFIO_SWJ_JTAG_OFF_SW_ON);
}

pub fn enable_swd_and_timer1_remap() {
    afio().pcf0.modify(|v| {
        let v = v & !AFIO_SWJ_MASK;
        (v & !AFIO_TIM1_REMAP_MASK) | AFIO_TIM1_PARTIAL_REMAP
    });
}
