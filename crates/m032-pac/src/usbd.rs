//! USB device controller registers: TRM section 6.22.6, pp. 956-957.

use crate::{RO, RW};

/// Offset from `USBD_BA` of the 512-byte endpoint buffer SRAM (TRM p. 957).
/// It is left out of [`RegisterBlock`]; its layout is set by the
/// `USBD_BUFSEGx` registers (TRM section 6.22.5.7).
pub const SRAM_OFFSET: usize = 0x100;
/// Length in bytes of the endpoint buffer SRAM.
pub const SRAM_LEN: usize = 512;

/// Registers of one endpoint, at `USBD_BA` + 0x500 + 0x10 * n.
#[repr(C)]
pub struct Ep {
    /// +0x0 `USBD_BUFSEGx`: endpoint buffer segmentation.
    pub bufseg: RW,
    /// +0x4 `USBD_MXPLDx`: endpoint maximal payload.
    pub mxpld: RW,
    /// +0x8 `USBD_CFGx`: endpoint configuration.
    pub cfg: RW,
    /// +0xC `USBD_CFGPx`: set stall and clear in/out ready control.
    pub cfgp: RW,
}

/// USBD register block, `USBD_BA` = 0x400C_0000.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x000 `USBD_INTEN`: interrupt enable.
    pub inten: RW,
    /// 0x004 `USBD_INTSTS`: interrupt event status.
    pub intsts: RW,
    /// 0x008 `USBD_FADDR`: function address.
    pub faddr: RW,
    /// 0x00C `USBD_EPSTS`: endpoint status.
    pub epsts: RO,
    /// 0x010 `USBD_ATTR`: bus status and attribution.
    pub attr: RW,
    /// 0x014 `USBD_VBUSDET`: VBUS detection.
    pub vbusdet: RO,
    /// 0x018 `USBD_STBUFSEG`: SETUP token buffer segmentation.
    pub stbufseg: RW,
    _reserved0: [u32; 1],
    /// 0x020 `USBD_EPSTS0`: endpoint status 0.
    pub epsts0: RO,
    _reserved1: [u32; 25],
    /// 0x088 `USBD_LPMATTR`: LPM attribution.
    pub lpmattr: RO,
    /// 0x08C `USBD_FN`: frame number.
    pub fn_: RO,
    /// 0x090 `USBD_SE0`: drive SE0 control.
    pub se0: RW,
    _reserved2: [u32; 27],
    _sram: [u32; SRAM_LEN / 4],
    _reserved3: [u32; 128],
    /// 0x500 to 0x57C: endpoints 0 to 7.
    pub ep: [Ep; 8],
}
