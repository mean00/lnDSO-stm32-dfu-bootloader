use core::cell::UnsafeCell;

use hal::cpuid::{self, Vendor};
use hal::gpio::{self, PA0, PA8, PA12, PB13, PC13, PinMode};
use hal::rcu::{self, Peripheral};
use hal::regs::addr;
use hal::time::{delay_ms, systick_init, ticks};
use hal::{FLASH_APP_SIZE_KB, FLASH_BOOTLDR_SIZE_KB, SYSTICK_CLOCK_HZ, full_system_reset};

use crate::flash;
use crate::lcd;
use crate::usb::{self, DFU_TRANSFER_SIZE, RequestResult, SetupData};

const CMD_SETADDR: u8 = 0x21;
const CMD_ERASE: u8 = 0x41;

const DFU_DETACH: u8 = 0;
const DFU_DNLOAD: u8 = 1;
const DFU_UPLOAD: u8 = 2;
const DFU_GETSTATUS: u8 = 3;
const DFU_CLRSTATUS: u8 = 4;
const DFU_GETSTATE: u8 = 5;
const DFU_ABORT: u8 = 6;

const DFU_STATUS_OK: u8 = 0;
const DFU_STATUS_ERR_UNKNOWN: u8 = 14;

#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
enum DfuState {
    Idle = 2,
    DnloadSync = 3,
    Dnbusy = 4,
    DnloadIdle = 5,
    ManifestSync = 6,
    Manifest = 7,
    UploadIdle = 9,
    Error = 10,
}

struct LocalCell<T>(UnsafeCell<T>);
unsafe impl<T> Sync for LocalCell<T> {}
impl<T> LocalCell<T> {
    const fn new(v: T) -> Self {
        Self(UnsafeCell::new(v))
    }
    #[allow(clippy::mut_from_ref)]
    #[inline(always)]
    unsafe fn get_mut(&self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}

static PROG_BUF: LocalCell<[u8; DFU_TRANSFER_SIZE]> = LocalCell::new([0; DFU_TRANSFER_SIZE]);

static SERIAL: LocalCell<[u8; 24]> = LocalCell::new([0; 24]);

struct DfuContext {
    state: DfuState,
    is_gd32: bool,
    prog_len: usize,
    prog_addr: u32,
    prog_blocknum: u16,
}

static DFU: LocalCell<DfuContext> = LocalCell::new(DfuContext {
    state: DfuState::Idle,
    is_gd32: false,
    prog_len: 0,
    prog_addr: 0,
    prog_blocknum: 0,
});

fn effective_flash_kb() -> u32 {
    FLASH_BOOTLDR_SIZE_KB + FLASH_APP_SIZE_KB
}

fn prepare_serial_no() {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let serial = unsafe { SERIAL.get_mut() };
    let uid = cpuid::unique_id();
    for (i, &b) in b"LNDSO_".iter().enumerate() {
        serial[i] = b;
    }
    for i in 0..9 {
        let b = uid[i];
        serial[6 + i * 2] = HEX[((b >> 4) & 0xF) as usize];
        serial[6 + i * 2 + 1] = HEX[(b & 0xF) as usize];
    }
}

pub fn usb_string_bytes(index: u8) -> Option<&'static [u8]> {
    let ctx = unsafe { DFU.get_mut() };
    let serial = unsafe { SERIAL.get_mut() };
    match index {
        1 => Some(b"davidgf.net (libopencm3 based)"),
        2 => Some(b"lnDSO_0.1"),
        3 => Some(serial),
        4 => Some(if ctx.is_gd32 {
            b"@Internal Flash /0x08000000/4*002Ka,60*002Kg"
        } else {
            b"@Internal Flash /0x08000000/8*001Ka,120*001Kg"
        }),
        5 => Some(b"Bootloader "),
        _ => None,
    }
}

fn getstatus_complete(_req: &SetupData) {
    let ctx = unsafe { DFU.get_mut() };
    let prog_buf = unsafe { PROG_BUF.get_mut() };
    let start_addr = addr::FLASH_BASE + FLASH_BOOTLDR_SIZE_KB * 1024;
    let end_addr = addr::FLASH_BASE + effective_flash_kb() * 1024;

    if ctx.state != DfuState::Dnbusy {
        return;
    }

    flash::unlock();
    if ctx.prog_blocknum == 0 {
        match prog_buf[0] {
            CMD_ERASE => {
                let baseaddr =
                    u32::from_le_bytes([prog_buf[1], prog_buf[2], prog_buf[3], prog_buf[4]]);
                let page_sz = flash::page_size_bytes();
                if baseaddr >= start_addr
                    && baseaddr + page_sz <= end_addr
                    && !flash::page_is_erased(baseaddr)
                {
                    flash::erase_page(baseaddr);
                }
            }
            CMD_SETADDR => {
                ctx.prog_addr =
                    u32::from_le_bytes([prog_buf[1], prog_buf[2], prog_buf[3], prog_buf[4]]);
            }
            _ => {}
        }
    } else {
        let baseaddr = ctx
            .prog_addr
            .wrapping_add(((ctx.prog_blocknum as u32) - 2) * (DFU_TRANSFER_SIZE as u32));
        if baseaddr >= start_addr && baseaddr + (ctx.prog_len as u32) <= end_addr {
            let page_sz = flash::page_size_bytes();
            let mut page = baseaddr;
            while page < baseaddr + (ctx.prog_len as u32) {
                if !flash::page_is_erased(page) {
                    flash::erase_page(page);
                }
                page += page_sz;
            }
            flash::program_buffer(baseaddr, &prog_buf[..ctx.prog_len], ctx.is_gd32);
        }
    }
    flash::lock();
    ctx.state = DfuState::DnloadIdle;
}

pub fn handle_control_request(
    req: &SetupData,
    ctrl_buf: &mut [u8; DFU_TRANSFER_SIZE],
    len: &mut u16,
    complete: &mut Option<fn(&SetupData)>,
) -> RequestResult {
    let ctx = unsafe { DFU.get_mut() };
    let prog_buf = unsafe { PROG_BUF.get_mut() };
    match req.b_request {
        DFU_DNLOAD => {
            if *len == 0 {
                ctx.state = DfuState::ManifestSync;
            } else {
                ctx.prog_blocknum = req.w_value;
                let copy_len = (*len as usize).min(prog_buf.len());
                ctx.prog_len = copy_len;
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        ctrl_buf.as_ptr(),
                        prog_buf.as_mut_ptr(),
                        copy_len,
                    );
                }
                ctx.state = DfuState::DnloadSync;
            }
            RequestResult::Handled
        }
        DFU_CLRSTATUS => {
            if ctx.state == DfuState::Error {
                ctx.state = DfuState::Idle;
            }
            RequestResult::Handled
        }
        DFU_ABORT => {
            ctx.state = DfuState::Idle;
            RequestResult::Handled
        }
        DFU_DETACH => {
            ctx.state = DfuState::Manifest;
            RequestResult::Handled
        }
        DFU_UPLOAD => {
            ctx.state = DfuState::UploadIdle;
            if req.w_value == 0 {
                ctrl_buf[0] = 0x00;
                ctrl_buf[1] = CMD_SETADDR;
                ctrl_buf[2] = CMD_ERASE;
                *len = 3;
            } else {
                #[cfg(not(feature = "dfu_upload"))]
                {
                    ctx.state = DfuState::Error;
                    *len = 0;
                }
                #[cfg(feature = "dfu_upload")]
                {
                    let baseaddr = ctx
                        .prog_addr
                        .wrapping_add(((req.w_value as u32) - 2) * (DFU_TRANSFER_SIZE as u32));
                    let start_addr = addr::FLASH_BASE + FLASH_BOOTLDR_SIZE_KB * 1024;
                    let end_addr = addr::FLASH_BASE + effective_flash_kb() * 1024;
                    if baseaddr >= start_addr && baseaddr + (DFU_TRANSFER_SIZE as u32) <= end_addr {
                        let src = unsafe {
                            core::slice::from_raw_parts(baseaddr as *const u8, DFU_TRANSFER_SIZE)
                        };
                        ctrl_buf[..DFU_TRANSFER_SIZE].copy_from_slice(src);
                        *len = DFU_TRANSFER_SIZE as u16;
                    } else {
                        ctx.state = DfuState::Error;
                        *len = 0;
                    }
                }
            }
            RequestResult::Handled
        }
        DFU_GETSTATUS => {
            let mut poll_timeout: u32 = 0;
            let status = match ctx.state {
                DfuState::DnloadSync => {
                    ctx.state = DfuState::Dnbusy;
                    poll_timeout = 100;
                    DFU_STATUS_OK
                }
                DfuState::ManifestSync => {
                    ctx.state = DfuState::Manifest;
                    DFU_STATUS_OK
                }
                DfuState::Error => DFU_STATUS_ERR_UNKNOWN,
                _ => DFU_STATUS_OK,
            };
            ctrl_buf[0] = status;
            ctrl_buf[1] = (poll_timeout & 0xFF) as u8;
            ctrl_buf[2] = ((poll_timeout >> 8) & 0xFF) as u8;
            ctrl_buf[3] = ((poll_timeout >> 16) & 0xFF) as u8;
            ctrl_buf[4] = ctx.state as u8;
            ctrl_buf[5] = 0;
            *len = 6;
            *complete = Some(getstatus_complete);
            RequestResult::Handled
        }
        DFU_GETSTATE => {
            ctrl_buf[0] = ctx.state as u8;
            *len = 1;
            RequestResult::Handled
        }
        _ => RequestResult::NextCallback,
    }
}

fn setup_for_usb() {
    let ctx = unsafe { DFU.get_mut() };
    if cpuid::vendor() == Vendor::Gd {
        ctx.is_gd32 = true;
    }

    #[cfg(feature = "crystalless")]
    rcu::clock_setup_hsi_48mhz();
    #[cfg(not(feature = "crystalless"))]
    rcu::clock_setup_hse_72mhz();

    rcu::enable(Peripheral::GpioA);
    rcu::enable(Peripheral::GpioB);
    rcu::enable(Peripheral::GpioC);
    rcu::enable(Peripheral::Afio);
    gpio::disable_jtag_keep_swd();

    systick_init(SYSTICK_CLOCK_HZ);
    usb::disable_usb_before_init();
}

pub fn run_dfu() -> ! {
    gpio::pin_mode(PA12, PinMode::Output);
    gpio::digital_write(PA12, false);
    delay_ms(300);
    gpio::digital_write(PA12, true);
    gpio::pin_mode(PA12, PinMode::InputFloating);

    prepare_serial_no();
    lcd::init();
    usb::usb_init();

    #[cfg(feature = "crystalless")]
    gpio::pin_mode(PA0, PinMode::Output);
    let _ = (PA0, PC13);
    gpio::pin_mode(PA8, PinMode::Output);
    gpio::pin_mode(PB13, PinMode::Output);

    let mut led = false;
    let mut next_tick = ticks().wrapping_add(100);
    let mut next_anim_tick = ticks().wrapping_add(50);

    loop {
        usb::poll();
        let ctx = unsafe { DFU.get_mut() };
        if ctx.state == DfuState::Manifest && usb::control_idle() {
            delay_ms(10);
            full_system_reset();
        }
        let now = ticks();
        if (now.wrapping_sub(next_anim_tick) as i32) >= 0 && usb::control_idle() {
            next_anim_tick = next_anim_tick.wrapping_add(50);
            lcd::next_anim_frame();
        }
        if (now.wrapping_sub(next_tick) as i32) > 0 {
            next_tick = next_tick.wrapping_add(100);
            #[cfg(feature = "crystalless")]
            gpio::digital_write(PA0, led);
            gpio::digital_write(PA8, led);
            gpio::digital_write(PB13, led);
            led = !led;
        }
    }
}

pub fn entry() -> ! {
    setup_for_usb();
    run_dfu()
}
