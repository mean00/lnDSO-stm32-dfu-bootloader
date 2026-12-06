use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU8, Ordering};

use hal::gpio::{self, PA6, PB0, PB9, PC13, PC14, PC15, Pin, PinMode, Port};
use hal::time::{delay_ms, delay_nops};

use crate::gfx;

const ILI_SWRESET: u8 = 0x01;
const ILI_SLPOUT: u8 = 0x11;
const ILI_INVOFF: u8 = 0x20;
const ILI_DISPOFF: u8 = 0x28;
const ILI_DISPON: u8 = 0x29;
const ILI_CASET: u8 = 0x2A;
const ILI_PASET: u8 = 0x2B;
const ILI_RAMWR: u8 = 0x2C;
const ILI_MADCTL: u8 = 0x36;
const ILI_PIXFMT: u8 = 0x3A;
const ILI_RGB_SIG: u8 = 0xB0;
const FAKE_DELAY: u8 = 0x55;

const COLOR_BLACK: u16 = 0x0000;
const COLOR_WHITE: u16 = 0xFFFF;

static TFT_WIDTH: AtomicU16 = AtomicU16::new(320);
static TFT_HEIGHT: AtomicU16 = AtomicU16::new(240);
static IS_ST7789: AtomicBool = AtomicBool::new(false);
static ANIM_INDEX: AtomicU8 = AtomicU8::new(0);

#[inline(always)]
fn dc_cmd() {
    gpio::digital_write(PC14, false);
}

#[inline(always)]
fn dc_dat() {
    gpio::digital_write(PC14, true);
}

#[inline(always)]
fn cs_active() {
    gpio::digital_write(PC13, false);
}

#[inline(always)]
fn wr_strobe() {
    gpio::digital_write(PC15, false);
    delay_nops(3);
    gpio::digital_write(PC15, true);
    delay_nops(1);
}

#[inline(always)]
fn write_8bit(d: u8) {
    gpio::port_bop(Port::B, 0x00FF_0000 | (d as u32));
    wr_strobe();
}

#[inline(always)]
fn write_cmd(cmd: u8) {
    dc_cmd();
    write_8bit(cmd);
}

fn write_cmd_param(cmd: u8, data: &[u8]) {
    write_cmd(cmd);
    dc_dat();
    for &b in data {
        write_8bit(b);
    }
}

fn send_sequence(mut data: &[u8]) {
    while !data.is_empty() && data[0] != 0 {
        let cmd = data[0];
        let len = data[1] as usize;
        data = &data[2..];
        if cmd == FAKE_DELAY {
            delay_ms(len as u32);
            continue;
        }
        write_cmd_param(cmd, &data[..len]);
        data = &data[len..];
    }
}

fn set_address_window(x1: u16, y1: u16, x2: u16, y2: u16) {
    write_cmd_param(
        ILI_CASET,
        &[(x1 >> 8) as u8, x1 as u8, (x2 >> 8) as u8, x2 as u8],
    );
    write_cmd_param(
        ILI_PASET,
        &[(y1 >> 8) as u8, y1 as u8, (y2 >> 8) as u8, y2 as u8],
    );
    write_cmd(ILI_RAMWR);
}

fn fill_screen(color: u16) {
    let w = TFT_WIDTH.load(Ordering::Relaxed);
    let h = TFT_HEIGHT.load(Ordering::Relaxed);
    set_address_window(0, 0, w - 1, h - 1);
    dc_dat();
    let hi = (color >> 8) as u8;
    let lo = color as u8;
    let total = (w as u32) * (h as u32);
    for _ in 0..total {
        write_8bit(hi);
        write_8bit(lo);
    }
}

#[inline(never)]
fn wait_lcd() {
    delay_nops(100);
}

fn read_8bit() -> u8 {
    wait_lcd();
    gpio::digital_write(PA6, false);
    wait_lcd();
    let v = (gpio::port_istat(Port::B) & 0xFF) as u8;
    gpio::digital_write(PA6, true);
    wait_lcd();
    v
}

fn read_register_32(reg: u8) -> u32 {
    write_cmd(reg);
    dc_dat();
    for pin_num in 0..8 {
        gpio::pin_mode(Pin::new(Port::B, pin_num), PinMode::InputPullUp);
    }
    let mut u = 0u32;
    for _ in 0..4 {
        u = (u << 8) | (read_8bit() as u32);
    }
    for pin_num in 0..8 {
        gpio::pin_mode(Pin::new(Port::B, pin_num), PinMode::Output);
    }
    u
}

fn rotate_display(rotation: u8) {
    const MY: u8 = 0x80;
    const MX: u8 = 0x40;
    const MV: u8 = 0x20;
    let mad_9341 = [MY, MX | MY | MV, MX, MV];
    let mad_7789 = [MX | MY, MY | MV, 0, MX | MV];

    let idx = (rotation & 3) as usize;
    if (rotation & 1) != 0 {
        TFT_WIDTH.store(320, Ordering::Relaxed);
        TFT_HEIGHT.store(240, Ordering::Relaxed);
    } else {
        TFT_WIDTH.store(240, Ordering::Relaxed);
        TFT_HEIGHT.store(320, Ordering::Relaxed);
    }
    let val = if IS_ST7789.load(Ordering::Relaxed) {
        mad_7789[idx]
    } else {
        mad_9341[idx]
    };
    write_cmd_param(ILI_MADCTL, &[val]);
}

fn set_pin_default(pin: Pin) {
    gpio::digital_write(pin, true);
    gpio::pin_mode(pin, PinMode::Output);
}

#[inline(always)]
fn flush_mono_byte(b: u8, fg: u16, bg: u16) {
    let fg_hi = (fg >> 8) as u8;
    let fg_lo = fg as u8;
    let bg_hi = (bg >> 8) as u8;
    let bg_lo = bg as u8;
    for bit in 0..8 {
        if (b & (1u8 << (7 - bit))) != 0 {
            write_8bit(fg_hi);
            write_8bit(fg_lo);
        } else {
            write_8bit(bg_hi);
            write_8bit(bg_lo);
        }
    }
}

pub(crate) struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    cur: u8,
    bits_left: u8,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            cur: 0,
            bits_left: 0,
        }
    }

    #[inline(always)]
    fn read_bits(&mut self, mut n: u8) -> Option<u16> {
        let mut out = 0u16;
        while n > 0 {
            if self.bits_left == 0 {
                if self.pos >= self.data.len() {
                    return None;
                }
                self.cur = self.data[self.pos];
                self.pos += 1;
                self.bits_left = 8;
            }
            let take = n.min(self.bits_left);
            let shift = self.bits_left - take;
            let mask = (1u16 << take) - 1;
            out = (out << take) | (((self.cur as u16) >> shift) & mask);
            self.bits_left -= take;
            n -= take;
        }
        Some(out)
    }
}

pub(crate) fn decode_heatshrink_8_4(compressed: &[u8], total_bytes: usize, mut emit: impl FnMut(u8)) {
    const WIN_MASK: u16 = 0x1FF;
    let mut reader = BitReader::new(compressed);
    let mut window = [0u8; 512];
    let mut head = 0u16;
    let mut written = 0usize;

    while written < total_bytes {
        let tag = match reader.read_bits(1) {
            Some(t) => t,
            None => break,
        };
        if tag == 1 {
            let b = match reader.read_bits(8) {
                Some(v) => v as u8,
                None => break,
            };
            window[(head & WIN_MASK) as usize] = b;
            head = head.wrapping_add(1) & WIN_MASK;
            emit(b);
            written += 1;
        } else {
            let dist = match reader.read_bits(9) {
                Some(v) => v.wrapping_add(1),
                None => break,
            };
            let len = match reader.read_bits(8) {
                Some(v) => (v as usize) + 1,
                None => break,
            };
            for _ in 0..len {
                if written >= total_bytes {
                    break;
                }
                let idx = head.wrapping_sub(dist) & WIN_MASK;
                let b = window[idx as usize];
                window[(head & WIN_MASK) as usize] = b;
                head = head.wrapping_add(1) & WIN_MASK;
                emit(b);
                written += 1;
            }
        }
    }
}

fn draw_compressed_bitmap(
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    compressed: &[u8],
    fg: u16,
    bg: u16,
) {
    set_address_window(x, y, x + w - 1, y + h - 1);
    dc_dat();

    let total_bytes = ((w as usize) * (h as usize)) / 8;
    decode_heatshrink_8_4(compressed, total_bytes, |b| flush_mono_byte(b, fg, bg));
    dc_cmd();
}

pub fn init() {
    for pin_num in 0..8 {
        set_pin_default(Pin::new(Port::B, pin_num));
    }
    let _ = PB0;
    set_pin_default(PB9);
    set_pin_default(PA6);
    set_pin_default(PC13);
    set_pin_default(PC14);
    set_pin_default(PC15);

    delay_ms(20);
    gpio::digital_write(PB9, false);
    delay_ms(50);
    gpio::digital_write(PB9, true);

    cs_active();

    let reset_off = [
        ILI_SWRESET,
        0,
        FAKE_DELAY,
        150,
        ILI_DISPOFF,
        0,
        ILI_PIXFMT,
        1,
        0x55,
        0,
    ];
    let wake_on = [
        ILI_SLPOUT,
        0,
        FAKE_DELAY,
        150,
        ILI_DISPON,
        0,
        ILI_INVOFF,
        0,
        ILI_MADCTL,
        1,
        0x48,
        ILI_RGB_SIG,
        1,
        0x40,
        0,
    ];
    send_sequence(&reset_off);
    send_sequence(&wake_on);

    let _ = read_register_32(0xD3);
    let reg04 = read_register_32(0x04) & 0xFFFF;
    if reg04 == 0x8552 {
        IS_ST7789.store(true, Ordering::Relaxed);
    }

    rotate_display(0);
    fill_screen(COLOR_BLACK);

    let w = TFT_WIDTH.load(Ordering::Relaxed);
    let logo_x = (w.saturating_sub(gfx::DFU_USB_WIDTH)) / 2;
    draw_compressed_bitmap(
        logo_x,
        60,
        gfx::DFU_USB_WIDTH,
        gfx::DFU_USB_HEIGHT,
        gfx::DFU_USB,
        COLOR_WHITE,
        COLOR_BLACK,
    );
    ANIM_INDEX.store(0, Ordering::Relaxed);
}

pub fn next_anim_frame() {
    let mut idx = ANIM_INDEX.load(Ordering::Relaxed) as usize;
    if idx >= gfx::ANIM_FRAMES.len() {
        idx = 0;
    }
    let frame = gfx::ANIM_FRAMES[idx];
    let w = TFT_WIDTH.load(Ordering::Relaxed);
    let anim_x = (w.saturating_sub(gfx::ANIM_1_WIDTH)) / 2;
    draw_compressed_bitmap(
        anim_x,
        140,
        gfx::ANIM_1_WIDTH,
        gfx::ANIM_1_HEIGHT,
        frame,
        COLOR_WHITE,
        COLOR_BLACK,
    );
    let next = idx + 1;
    ANIM_INDEX.store(if next >= gfx::ANIM_FRAMES.len() { 0 } else { next as u8 }, Ordering::Relaxed);
}
