use core::cell::UnsafeCell;

use hal::rcu::{self, Peripheral};
use hal::regs::{addr, usb};
use hal::time::delay_nops;

use crate::dfu;

pub const DFU_TRANSFER_SIZE: usize = 4096;
pub const BL_VENDOR_ID: u16 = 0x1D50;
pub const BL_PRODUCT_ID: u16 = 0x6060;

const USB_LANGID_ENGLISH_US: u16 = 0x0409;
const USBD_PM_TOP: u16 = 0x40;

const USB_CNTR_FRES: u32 = 1 << 0;
const USB_CNTR_PWDN: u32 = 1 << 1;
const USB_CNTR_RESETM: u32 = 1 << 10;
const USB_CNTR_SUSPM: u32 = 1 << 11;
const USB_CNTR_WKUPM: u32 = 1 << 12;
const USB_CNTR_CTRM: u32 = 1 << 15;
const USB_CNTR_SOFM: u32 = 1 << 9;

const USB_ISTR_EP_ID: u32 = 0x000F;
const USB_ISTR_DIR: u32 = 0x0010;
const USB_ISTR_SOF: u32 = 0x0200;
const USB_ISTR_RESET: u32 = 0x0400;
const USB_ISTR_SUSP: u32 = 0x0800;
const USB_ISTR_WKUP: u32 = 0x1000;
const USB_ISTR_CTR: u32 = 0x8000;

const USB_DADDR_EF: u32 = 1 << 7;
const USB_DADDR_ADDR: u32 = 0x007F;

const USB_EP_RX_CTR: u32 = 0x8000;
const USB_EP_RX_DTOG: u32 = 0x4000;
const USB_EP_RX_STAT: u32 = 0x3000;
const USB_EP_SETUP: u32 = 0x0800;
const USB_EP_TYPE: u32 = 0x0600;
const USB_EP_KIND: u32 = 0x0100;
const USB_EP_TX_CTR: u32 = 0x0080;
const USB_EP_TX_DTOG: u32 = 0x0040;
const USB_EP_TX_STAT: u32 = 0x0030;
const USB_EP_ADDR: u32 = 0x000F;

const USB_EP_NTOGGLE_MSK: u32 =
    USB_EP_RX_CTR | USB_EP_SETUP | USB_EP_TYPE | USB_EP_KIND | USB_EP_TX_CTR | USB_EP_ADDR;
const USB_EP_RX_STAT_TOG_MSK: u32 = USB_EP_RX_STAT | USB_EP_NTOGGLE_MSK;
const USB_EP_TX_STAT_TOG_MSK: u32 = USB_EP_TX_STAT | USB_EP_NTOGGLE_MSK;

const USB_EP_RX_STAT_DISABLED: u32 = 0x0000;
const USB_EP_RX_STAT_STALL: u32 = 0x1000;
const USB_EP_RX_STAT_NAK: u32 = 0x2000;
const USB_EP_RX_STAT_VALID: u32 = 0x3000;

const USB_EP_TX_STAT_DISABLED: u32 = 0x0000;
const USB_EP_TX_STAT_STALL: u32 = 0x0010;
const USB_EP_TX_STAT_NAK: u32 = 0x0020;
const USB_EP_TX_STAT_VALID: u32 = 0x0030;

const USB_EP_TYPE_CONTROL: u32 = 0x0200;

const USB_REQ_TYPE_TYPE: u8 = 0x60;
const USB_REQ_TYPE_STANDARD: u8 = 0x00;
const USB_REQ_TYPE_CLASS: u8 = 0x20;
const USB_REQ_TYPE_RECIPIENT: u8 = 0x1F;
const USB_REQ_TYPE_DEVICE: u8 = 0x00;
const USB_REQ_TYPE_INTERFACE: u8 = 0x01;
const USB_REQ_TYPE_ENDPOINT: u8 = 0x02;

const USB_REQ_GET_STATUS: u8 = 0;
const USB_REQ_CLEAR_FEATURE: u8 = 1;
const USB_REQ_SET_FEATURE: u8 = 3;
const USB_REQ_SET_ADDRESS: u8 = 5;
const USB_REQ_GET_DESCRIPTOR: u8 = 6;
const USB_REQ_GET_CONFIGURATION: u8 = 8;
const USB_REQ_SET_CONFIGURATION: u8 = 9;
const USB_REQ_GET_INTERFACE: u8 = 10;
const USB_REQ_SET_INTERFACE: u8 = 11;

const USB_DT_DEVICE: u8 = 1;
const USB_DT_CONFIGURATION: u8 = 2;
const USB_DT_STRING: u8 = 3;
const USB_FEAT_ENDPOINT_HALT: u16 = 0;

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum RequestResult {
    NotSupp = 0,
    Handled = 1,
    NextCallback = 2,
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum ControlFsm {
    Idle,
    DataIn,
    LastDataIn,
    StatusIn,
    DataOut,
    LastDataOut,
    StatusOut,
}

#[repr(C, packed)]
#[derive(Copy, Clone, Default)]
pub struct SetupData {
    pub bm_request_type: u8,
    pub b_request: u8,
    pub w_value: u16,
    pub w_index: u16,
    pub w_length: u16,
}

#[repr(C, packed)]
struct DeviceDescriptor {
    b_length: u8,
    b_descriptor_type: u8,
    bcd_usb: u16,
    b_device_class: u8,
    b_device_sub_class: u8,
    b_device_protocol: u8,
    b_max_packet_size0: u8,
    id_vendor: u16,
    id_product: u16,
    bcd_device: u16,
    i_manufacturer: u8,
    i_product: u8,
    i_serial_number: u8,
    b_num_configurations: u8,
}

#[repr(C, packed)]
struct ConfigDescriptor {
    b_length: u8,
    b_descriptor_type: u8,
    w_total_length: u16,
    b_num_interfaces: u8,
    b_configuration_value: u8,
    i_configuration: u8,
    bm_attributes: u8,
    b_max_power: u8,
}

#[repr(C, packed)]
struct InterfaceDescriptor {
    b_length: u8,
    b_descriptor_type: u8,
    b_interface_number: u8,
    b_alternate_setting: u8,
    b_num_endpoints: u8,
    b_interface_class: u8,
    b_interface_sub_class: u8,
    b_interface_protocol: u8,
    i_interface: u8,
}

#[repr(C, packed)]
struct DfuDescriptor {
    b_length: u8,
    b_descriptor_type: u8,
    bm_attributes: u8,
    w_detach_timeout: u16,
    w_transfer_size: u16,
    bcd_dfu_version: u16,
}

#[repr(C, packed)]
struct FullConfigDescriptor {
    config: ConfigDescriptor,
    iface: InterfaceDescriptor,
    dfu: DfuDescriptor,
}

static DEV_DESC: DeviceDescriptor = DeviceDescriptor {
    b_length: core::mem::size_of::<DeviceDescriptor>() as u8,
    b_descriptor_type: USB_DT_DEVICE,
    bcd_usb: 0x0200,
    b_device_class: 0,
    b_device_sub_class: 0,
    b_device_protocol: 0,
    b_max_packet_size0: 64,
    id_vendor: BL_VENDOR_ID,
    id_product: BL_PRODUCT_ID,
    bcd_device: 0x0200,
    i_manufacturer: 1,
    i_product: 2,
    i_serial_number: 3,
    b_num_configurations: 1,
};

#[cfg(feature = "dfu_upload")]
const DFU_ATTRS: u8 = 0x01 | 0x02 | 0x08;
#[cfg(not(feature = "dfu_upload"))]
const DFU_ATTRS: u8 = 0x01 | 0x08;

static CONFIG_DESC: FullConfigDescriptor = FullConfigDescriptor {
    config: ConfigDescriptor {
        b_length: 9,
        b_descriptor_type: USB_DT_CONFIGURATION,
        w_total_length: core::mem::size_of::<FullConfigDescriptor>() as u16,
        b_num_interfaces: 1,
        b_configuration_value: 1,
        i_configuration: 5,
        bm_attributes: 0xC0,
        b_max_power: 0x32,
    },
    iface: InterfaceDescriptor {
        b_length: 9,
        b_descriptor_type: 4,
        b_interface_number: 0,
        b_alternate_setting: 0,
        b_num_endpoints: 0,
        b_interface_class: 0xFE,
        b_interface_sub_class: 1,
        b_interface_protocol: 2,
        i_interface: 4,
    },
    dfu: DfuDescriptor {
        b_length: core::mem::size_of::<DfuDescriptor>() as u8,
        b_descriptor_type: 0x21,
        bm_attributes: DFU_ATTRS,
        w_detach_timeout: 255,
        w_transfer_size: DFU_TRANSFER_SIZE as u16,
        bcd_dfu_version: 0x011A,
    },
};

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

static CTRL_BUF: LocalCell<[u8; DFU_TRANSFER_SIZE]> = LocalCell::new([0; DFU_TRANSFER_SIZE]);

struct UsbState {
    fsm: ControlFsm,
    req: SetupData,
    data_size: u16,
    data_off: u16,
    needs_zlp: bool,
    pm_top: u16,
    force_nak: [bool; 8],
    complete_cb: Option<fn(&SetupData)>,
}

static USB: LocalCell<UsbState> = LocalCell::new(UsbState {
    fsm: ControlFsm::Idle,
    req: SetupData {
        bm_request_type: 0,
        b_request: 0,
        w_value: 0,
        w_index: 0,
        w_length: 0,
    },
    data_size: 0,
    data_off: 0,
    needs_zlp: false,
    pm_top: USBD_PM_TOP,
    force_nak: [false; 8],
    complete_cb: None,
});

#[inline(always)]
fn pma_ptr(byte_offset: u16) -> *mut u32 {
    (addr::USB_PMA_BASE + (byte_offset as u32) * 2) as *mut u32
}

#[inline(always)]
fn btable_offset() -> u16 {
    usb().btable.read() as u16
}

#[inline(always)]
fn ep_tx_addr(ep: u8) -> u16 {
    unsafe { core::ptr::read_volatile(pma_ptr(btable_offset() + (ep as u16) * 8)) as u16 }
}

#[inline(always)]
fn set_ep_tx_addr(ep: u8, val: u16) {
    unsafe { core::ptr::write_volatile(pma_ptr(btable_offset() + (ep as u16) * 8), val as u32) };
}

#[inline(always)]
fn set_ep_tx_count(ep: u8, val: u16) {
    unsafe {
        core::ptr::write_volatile(
            pma_ptr(btable_offset() + (ep as u16) * 8 + 2),
            val as u32,
        )
    };
}

#[inline(always)]
fn ep_rx_addr(ep: u8) -> u16 {
    unsafe { core::ptr::read_volatile(pma_ptr(btable_offset() + (ep as u16) * 8 + 4)) as u16 }
}

#[inline(always)]
fn set_ep_rx_addr(ep: u8, val: u16) {
    unsafe {
        core::ptr::write_volatile(
            pma_ptr(btable_offset() + (ep as u16) * 8 + 4),
            val as u32,
        )
    };
}

#[inline(always)]
fn ep_rx_count(ep: u8) -> u16 {
    unsafe { core::ptr::read_volatile(pma_ptr(btable_offset() + (ep as u16) * 8 + 6)) as u16 }
}

#[inline(always)]
fn set_ep_rx_count(ep: u8, val: u16) {
    unsafe {
        core::ptr::write_volatile(
            pma_ptr(btable_offset() + (ep as u16) * 8 + 6),
            val as u32,
        )
    };
}

#[inline(always)]
fn ep_set_rx_stat(ep: u8, stat: u32) {
    let reg = &usb().ep[ep as usize];
    let cur = reg.read() & USB_EP_RX_STAT_TOG_MSK;
    reg.write((cur ^ stat) | USB_EP_RX_CTR | USB_EP_TX_CTR);
}

#[inline(always)]
fn ep_set_tx_stat(ep: u8, stat: u32) {
    let reg = &usb().ep[ep as usize];
    let cur = reg.read() & USB_EP_TX_STAT_TOG_MSK;
    reg.write((cur ^ stat) | USB_EP_RX_CTR | USB_EP_TX_CTR);
}

#[inline(always)]
fn ep_clr_rx_ctr(ep: u8) {
    let reg = &usb().ep[ep as usize];
    let v = (reg.read() & USB_EP_NTOGGLE_MSK & !USB_EP_RX_CTR) | USB_EP_TX_CTR;
    reg.write(v);
}

#[inline(always)]
fn ep_clr_tx_ctr(ep: u8) {
    let reg = &usb().ep[ep as usize];
    let v = (reg.read() & USB_EP_NTOGGLE_MSK & !USB_EP_TX_CTR) | USB_EP_RX_CTR;
    reg.write(v);
}

#[inline(always)]
fn ep_clr_tx_dtog(ep: u8) {
    let reg = &usb().ep[ep as usize];
    let v = reg.read() & (USB_EP_NTOGGLE_MSK | USB_EP_TX_DTOG);
    reg.write(v);
}

#[inline(always)]
fn ep_clr_rx_dtog(ep: u8) {
    let reg = &usb().ep[ep as usize];
    let v = reg.read() & (USB_EP_NTOGGLE_MSK | USB_EP_RX_DTOG);
    reg.write(v);
}

fn copy_to_pma(pma_byte_addr: u16, src: &[u8]) {
    let dst = pma_ptr(pma_byte_addr);
    let pairs = src.len().div_ceil(2);
    for i in 0..pairs {
        let b0 = src[i * 2] as u16;
        let b1 = if i * 2 + 1 < src.len() {
            src[i * 2 + 1] as u16
        } else {
            0
        };
        unsafe { core::ptr::write_volatile(dst.add(i), (b0 | (b1 << 8)) as u32) };
    }
}

fn copy_from_pma(dst: &mut [u8], pma_byte_addr: u16) {
    let src = pma_ptr(pma_byte_addr);
    let pairs = dst.len() / 2;
    for i in 0..pairs {
        let word = unsafe { core::ptr::read_volatile(src.add(i)) as u16 };
        dst[i * 2] = word as u8;
        dst[i * 2 + 1] = (word >> 8) as u8;
    }
    if (dst.len() & 1) != 0 {
        let word = unsafe { core::ptr::read_volatile(src.add(pairs)) as u16 };
        dst[pairs * 2] = word as u8;
    }
}

fn ep_write_packet(ep: u8, data: &[u8]) -> usize {
    let ep = ep & 0x7F;
    if (usb().ep[ep as usize].read() & USB_EP_TX_STAT) == USB_EP_TX_STAT_VALID {
        return 0;
    }
    copy_to_pma(ep_tx_addr(ep), data);
    set_ep_tx_count(ep, data.len() as u16);
    ep_set_tx_stat(ep, USB_EP_TX_STAT_VALID);
    data.len()
}

fn ep_read_packet(ep: u8, dst: &mut [u8]) -> usize {
    if (usb().ep[ep as usize].read() & USB_EP_RX_STAT) == USB_EP_RX_STAT_VALID {
        return 0;
    }
    let rx_len = (ep_rx_count(ep) & 0x3FF) as usize;
    let len = rx_len.min(dst.len());
    copy_from_pma(&mut dst[..len], ep_rx_addr(ep));
    ep_clr_rx_ctr(ep);

    let st = unsafe { USB.get_mut() };
    if !st.force_nak[ep as usize] {
        ep_set_rx_stat(ep, USB_EP_RX_STAT_VALID);
    }
    len
}

fn ep_nak_set(ep: u8, nak: bool) {
    if (ep & 0x80) != 0 {
        return;
    }
    let st = unsafe { USB.get_mut() };
    st.force_nak[ep as usize] = nak;
    ep_set_rx_stat(
        ep,
        if nak {
            USB_EP_RX_STAT_NAK
        } else {
            USB_EP_RX_STAT_VALID
        },
    );
}

fn ep_stall_set(addr: u8, stall: bool) {
    let ep = addr & 0x7F;
    if ep == 0 {
        ep_set_tx_stat(
            0,
            if stall {
                USB_EP_TX_STAT_STALL
            } else {
                USB_EP_TX_STAT_NAK
            },
        );
    }
    if (addr & 0x80) != 0 {
        ep_set_tx_stat(
            ep,
            if stall {
                USB_EP_TX_STAT_STALL
            } else {
                USB_EP_TX_STAT_NAK
            },
        );
        if !stall {
            ep_clr_tx_dtog(ep);
        }
    } else {
        if !stall {
            ep_clr_rx_dtog(ep);
        }
        ep_set_rx_stat(
            ep,
            if stall {
                USB_EP_RX_STAT_STALL
            } else {
                USB_EP_RX_STAT_VALID
            },
        );
    }
}

fn ep_stall_get(addr: u8) -> bool {
    let ep = (addr & 0x7F) as usize;
    if (addr & 0x80) != 0 {
        (usb().ep[ep].read() & USB_EP_TX_STAT) == USB_EP_TX_STAT_STALL
    } else {
        (usb().ep[ep].read() & USB_EP_RX_STAT) == USB_EP_RX_STAT_STALL
    }
}

fn stall_transaction() {
    ep_stall_set(0, true);
    unsafe { USB.get_mut() }.fsm = ControlFsm::Idle;
}

fn control_send_chunk() {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    let max_pkt = DEV_DESC.b_max_packet_size0 as u16;
    if max_pkt < st.data_size {
        let start = st.data_off as usize;
        let end = start + max_pkt as usize;
        ep_write_packet(0, &buf[start..end]);
        st.fsm = ControlFsm::DataIn;
        st.data_off += max_pkt;
        st.data_size -= max_pkt;
    } else {
        let start = st.data_off as usize;
        let end = start + st.data_size as usize;
        ep_write_packet(0, &buf[start..end]);
        st.fsm = if st.needs_zlp {
            ControlFsm::DataIn
        } else {
            ControlFsm::LastDataIn
        };
        st.needs_zlp = false;
        st.data_size = 0;
    }
}

fn control_recv_chunk() -> bool {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    let rem = st.req.w_length.saturating_sub(st.data_size);
    let pkt_size = (DEV_DESC.b_max_packet_size0 as u16).min(rem) as usize;
    let start = st.data_size as usize;
    let got = ep_read_packet(0, &mut buf[start..start + pkt_size]);
    if got != pkt_size {
        stall_transaction();
        return false;
    }
    st.data_size += pkt_size as u16;
    true
}

fn standard_get_descriptor() -> RequestResult {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    let descr_idx = (st.req.w_value & 0xFF) as u8;
    let descr_type = (st.req.w_value >> 8) as u8;

    match descr_type {
        USB_DT_DEVICE => {
            let len = core::mem::size_of::<DeviceDescriptor>();
            unsafe {
                core::ptr::copy_nonoverlapping(
                    (&DEV_DESC as *const DeviceDescriptor) as *const u8,
                    buf.as_mut_ptr(),
                    len,
                );
            }
            st.data_size = len as u16;
            RequestResult::Handled
        }
        USB_DT_CONFIGURATION => {
            let len = core::mem::size_of::<FullConfigDescriptor>();
            unsafe {
                core::ptr::copy_nonoverlapping(
                    (&CONFIG_DESC as *const FullConfigDescriptor) as *const u8,
                    buf.as_mut_ptr(),
                    len,
                );
            }
            st.data_size = len as u16;
            RequestResult::Handled
        }
        USB_DT_STRING => {
            buf[1] = USB_DT_STRING;
            if descr_idx == 0 {
                buf[0] = 4;
                buf[2] = (USB_LANGID_ENGLISH_US & 0xFF) as u8;
                buf[3] = (USB_LANGID_ENGLISH_US >> 8) as u8;
                st.data_size = 4;
                RequestResult::Handled
            } else {
                let bytes = match dfu::usb_string_bytes(descr_idx) {
                    Some(s) => s,
                    None => return RequestResult::NotSupp,
                };
                if st.req.w_index != USB_LANGID_ENGLISH_US {
                    return RequestResult::NotSupp;
                }
                let total = 2 + bytes.len() * 2;
                buf[0] = total as u8;
                for (i, &b) in bytes.iter().enumerate() {
                    buf[2 + i * 2] = b;
                    buf[2 + i * 2 + 1] = 0;
                }
                st.data_size = total as u16;
                RequestResult::Handled
            }
        }
        _ => RequestResult::NotSupp,
    }
}

fn standard_request_device() -> RequestResult {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    match st.req.b_request {
        USB_REQ_SET_ADDRESS => {
            if st.req.bm_request_type != 0 || st.req.w_value >= 128 {
                return RequestResult::NotSupp;
            }
            RequestResult::Handled
        }
        USB_REQ_SET_CONFIGURATION => {
            if st.req.w_value == CONFIG_DESC.config.b_configuration_value as u16 {
                for ep in 1..8u8 {
                    ep_set_tx_stat(ep, USB_EP_TX_STAT_DISABLED);
                    ep_set_rx_stat(ep, USB_EP_RX_STAT_DISABLED);
                }
                st.pm_top = USBD_PM_TOP + 2 * (DEV_DESC.b_max_packet_size0 as u16);
                RequestResult::Handled
            } else {
                RequestResult::NotSupp
            }
        }
        USB_REQ_GET_CONFIGURATION => {
            buf[0] = 1;
            st.data_size = 1;
            RequestResult::Handled
        }
        USB_REQ_GET_DESCRIPTOR => standard_get_descriptor(),
        USB_REQ_GET_STATUS => {
            buf[0] = 0;
            buf[1] = 0;
            st.data_size = 2;
            RequestResult::Handled
        }
        _ => RequestResult::NotSupp,
    }
}

fn standard_request_interface() -> RequestResult {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    match st.req.b_request {
        USB_REQ_GET_INTERFACE => {
            buf[0] = 1;
            st.data_size = 1;
            RequestResult::Handled
        }
        USB_REQ_SET_INTERFACE => {
            st.data_size = 0;
            RequestResult::Handled
        }
        USB_REQ_GET_STATUS => {
            buf[0] = 0;
            buf[1] = 0;
            st.data_size = 2;
            RequestResult::NotSupp
        }
        _ => RequestResult::NotSupp,
    }
}

fn standard_request_endpoint() -> RequestResult {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    match st.req.b_request {
        USB_REQ_CLEAR_FEATURE | USB_REQ_SET_FEATURE => {
            if st.req.w_value == USB_FEAT_ENDPOINT_HALT {
                ep_stall_set(
                    st.req.w_index as u8,
                    st.req.b_request == USB_REQ_SET_FEATURE,
                );
                RequestResult::Handled
            } else {
                RequestResult::NotSupp
            }
        }
        USB_REQ_GET_STATUS => {
            buf[0] = u8::from(ep_stall_get(st.req.w_index as u8));
            buf[1] = 0;
            st.data_size = 2;
            RequestResult::Handled
        }
        _ => RequestResult::NotSupp,
    }
}

fn standard_request() -> RequestResult {
    let st = unsafe { USB.get_mut() };
    if (st.req.bm_request_type & USB_REQ_TYPE_TYPE) != USB_REQ_TYPE_STANDARD {
        return RequestResult::NotSupp;
    }
    match st.req.bm_request_type & USB_REQ_TYPE_RECIPIENT {
        USB_REQ_TYPE_DEVICE => standard_request_device(),
        USB_REQ_TYPE_INTERFACE => standard_request_interface(),
        USB_REQ_TYPE_ENDPOINT => standard_request_endpoint(),
        _ => RequestResult::NotSupp,
    }
}

fn control_request_dispatch() -> RequestResult {
    let st = unsafe { USB.get_mut() };
    let buf = unsafe { CTRL_BUF.get_mut() };
    let mask = USB_REQ_TYPE_TYPE | USB_REQ_TYPE_RECIPIENT;
    let target = USB_REQ_TYPE_CLASS | USB_REQ_TYPE_INTERFACE;
    if (st.req.bm_request_type & mask) == target {
        st.data_size = st.req.w_length;
        let res = dfu::handle_control_request(
            &st.req,
            buf,
            &mut st.data_size,
            &mut st.complete_cb,
        );
        if res != RequestResult::NextCallback {
            return res;
        }
    }
    standard_request()
}

fn needs_zlp(len: u16, w_length: u16, ep_size: u16) -> bool {
    len < w_length && len != 0 && len.is_multiple_of(ep_size)
}

fn control_setup_read() {
    let st = unsafe { USB.get_mut() };
    let max_out = st.req.w_length;
    st.data_off = 0;
    if control_request_dispatch() != RequestResult::NotSupp {
        if st.data_size > max_out {
            st.data_size = max_out;
        }
        if max_out != 0 {
            st.needs_zlp = needs_zlp(st.data_size, max_out, DEV_DESC.b_max_packet_size0 as u16);
            control_send_chunk();
        } else {
            ep_write_packet(0, &[]);
            st.fsm = ControlFsm::StatusIn;
        }
    } else {
        stall_transaction();
    }
}

fn control_setup_write() {
    let st = unsafe { USB.get_mut() };
    if (st.req.w_length as usize) > DFU_TRANSFER_SIZE {
        stall_transaction();
        return;
    }
    st.data_size = 0;
    st.fsm = if st.req.w_length > DEV_DESC.b_max_packet_size0 as u16 {
        ControlFsm::DataOut
    } else {
        ControlFsm::LastDataOut
    };
    ep_nak_set(0, false);
}

fn control_setup() {
    let st = unsafe { USB.get_mut() };
    st.complete_cb = None;
    ep_nak_set(0, true);

    let req_bytes = unsafe {
        core::slice::from_raw_parts_mut(
            (&mut st.req as *mut SetupData) as *mut u8,
            core::mem::size_of::<SetupData>(),
        )
    };
    if ep_read_packet(0, req_bytes) != core::mem::size_of::<SetupData>() {
        stall_transaction();
        return;
    }

    if st.req.w_length == 0 || (st.req.bm_request_type & 0x80) != 0 {
        control_setup_read();
    } else {
        control_setup_write();
    }
}

fn control_out() {
    let st = unsafe { USB.get_mut() };
    match st.fsm {
        ControlFsm::DataOut => {
            if !control_recv_chunk() {
                return;
            }
            if st.req.w_length.saturating_sub(st.data_size) <= DEV_DESC.b_max_packet_size0 as u16 {
                st.fsm = ControlFsm::LastDataOut;
            }
        }
        ControlFsm::LastDataOut => {
            if !control_recv_chunk() {
                return;
            }
            if control_request_dispatch() != RequestResult::NotSupp {
                ep_write_packet(0, &[]);
                st.fsm = ControlFsm::StatusIn;
            } else {
                stall_transaction();
            }
        }
        ControlFsm::StatusOut => {
            ep_read_packet(0, &mut []);
            st.fsm = ControlFsm::Idle;
            if let Some(cb) = st.complete_cb.take() {
                cb(&st.req);
            }
        }
        _ => stall_transaction(),
    }
}

fn control_in() {
    let st = unsafe { USB.get_mut() };
    match st.fsm {
        ControlFsm::DataIn => control_send_chunk(),
        ControlFsm::LastDataIn => {
            st.fsm = ControlFsm::StatusOut;
            ep_nak_set(0, false);
        }
        ControlFsm::StatusIn => {
            if let Some(cb) = st.complete_cb.take() {
                cb(&st.req);
            }
            if st.req.bm_request_type == 0 && st.req.b_request == USB_REQ_SET_ADDRESS {
                usb()
                    .daddr
                    .write(((st.req.w_value as u32) & USB_DADDR_ADDR) | USB_DADDR_EF);
            }
            st.fsm = ControlFsm::Idle;
        }
        _ => stall_transaction(),
    }
}

fn set_ep_rx_bufsize(ep: u8, mut size: u16) {
    if size > 62 {
        if (size & 0x1F) != 0 {
            size -= 32;
        }
        set_ep_rx_count(ep, (size << 5) | 0x8000);
    } else {
        if (size & 1) != 0 {
            size += 1;
        }
        set_ep_rx_count(ep, size << 10);
    }
}

fn ep0_setup(max_size: u16) {
    let reg = &usb().ep[0];
    reg.write(reg.read() & USB_EP_NTOGGLE_MSK & !USB_EP_ADDR);
    reg.write((reg.read() & USB_EP_NTOGGLE_MSK & !USB_EP_TYPE) | USB_EP_TYPE_CONTROL);

    let st = unsafe { USB.get_mut() };
    set_ep_tx_addr(0, st.pm_top);
    ep_clr_tx_dtog(0);
    ep_set_tx_stat(0, USB_EP_TX_STAT_NAK);
    st.pm_top += max_size;

    set_ep_rx_addr(0, st.pm_top);
    set_ep_rx_bufsize(0, max_size);
    ep_clr_rx_dtog(0);
    ep_set_rx_stat(0, USB_EP_RX_STAT_VALID);
    st.pm_top += max_size;
}

pub fn disable_usb_before_init() {
    rcu::enable(Peripheral::Usb);
    usb().cntr.write(USB_CNTR_PWDN);
}

#[inline(never)]
fn wait_usb() {
    delay_nops(10000);
}

pub fn usb_init() {
    rcu::enable(Peripheral::Usb);
    wait_usb();
    rcu::reset(Peripheral::Usb);
    wait_usb();

    let u = usb();
    u.cntr.clear_bits(USB_CNTR_PWDN);
    wait_usb();
    u.cntr.clear_bits(USB_CNTR_FRES);
    wait_usb();

    u.cntr.write(0);
    wait_usb();
    u.btable.write(0);
    u.istr.write(0);
    u.cntr
        .write(USB_CNTR_RESETM | USB_CNTR_CTRM | USB_CNTR_SUSPM | USB_CNTR_WKUPM);
}

pub fn control_idle() -> bool {
    unsafe { USB.get_mut() }.fsm == ControlFsm::Idle
}

pub fn poll() {
    let u = usb();
    let istr = u.istr.read();

    if (istr & USB_ISTR_RESET) != 0 {
        u.istr.write(!USB_ISTR_RESET);
        let st = unsafe { USB.get_mut() };
        st.pm_top = USBD_PM_TOP;
        st.fsm = ControlFsm::Idle;
        st.force_nak[0] = false;
        st.complete_cb = None;

        ep0_setup(DEV_DESC.b_max_packet_size0 as u16);
        u.daddr.write(USB_DADDR_EF);
        return;
    }

    if (istr & USB_ISTR_CTR) != 0 {
        let ep = (istr & USB_ISTR_EP_ID) as u8;
        if (istr & USB_ISTR_DIR) != 0 {
            if (u.ep[ep as usize].read() & USB_EP_SETUP) != 0 {
                control_setup();
            } else {
                control_out();
            }
        } else {
            ep_clr_tx_ctr(ep);
            control_in();
        }
    }

    if (istr & USB_ISTR_SUSP) != 0 {
        u.istr.write(!USB_ISTR_SUSP);
    }
    if (istr & USB_ISTR_WKUP) != 0 {
        u.istr.write(!USB_ISTR_WKUP);
    }
    if (istr & USB_ISTR_SOF) != 0 {
        u.istr.write(!USB_ISTR_SOF);
    }
    u.cntr.clear_bits(USB_CNTR_SOFM);
}
