use crate::images;

pub use images::dfu_usb::{DFU_USB, DFU_USB_HEIGHT, DFU_USB_WIDTH};
pub use images::frame_1::{FRAME_1_HEIGHT as ANIM_1_HEIGHT, FRAME_1_WIDTH as ANIM_1_WIDTH};

pub static ANIM_FRAMES: &[&[u8]] = &[
    images::frame_0::FRAME_0,
    images::frame_3::FRAME_3,
    images::frame_6::FRAME_6,
    images::frame_9::FRAME_9,
    images::frame_12::FRAME_12,
    images::frame_15::FRAME_15,
    images::frame_18::FRAME_18,
    images::frame_21::FRAME_21,
];
