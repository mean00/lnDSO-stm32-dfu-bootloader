use crate::images;

pub use images::dfu_usb::{DFU_USB, DFU_USB_HEIGHT, DFU_USB_WIDTH};
pub use images::frame_1::{FRAME_1_HEIGHT as ANIM_1_HEIGHT, FRAME_1_WIDTH as ANIM_1_WIDTH};

pub static ANIM_FRAMES: &[&[u8]] = &[
    images::frame_1::FRAME_1,
    images::frame_3::FRAME_3,
    images::frame_5::FRAME_5,
    images::frame_7::FRAME_7,
    images::frame_9::FRAME_9,
    images::frame_11::FRAME_11,
    images::frame_13::FRAME_13,
    images::frame_15::FRAME_15,
    images::frame_17::FRAME_17,
    images::frame_19::FRAME_19,
    images::frame_21::FRAME_21,
    images::frame_23::FRAME_23,
];
