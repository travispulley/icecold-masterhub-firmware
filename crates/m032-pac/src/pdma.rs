//! Peripheral DMA controller registers: TRM section 6.6.6, p. 399.
//!
//! The register map lists nine channels (n = 0 to 8), as does the overview
//! (TRM section 6.6.1, p. 391); the selection guide gives the M032LE3AE five
//! (TRM section 3.2.6, p. 39). The TRM does not say which channels a
//! five-channel part has, so all nine are laid out as the map gives them.

use crate::{RO, RW, WO};

/// Descriptor table registers of one channel, at `PDMA_BA` + 0x10 * n.
#[repr(C)]
pub struct Dsct {
    /// +0x0 `PDMA_DSCTn_CTL`: descriptor table control.
    pub ctl: RW,
    /// +0x4 `PDMA_DSCTn_SA`: source address.
    pub sa: RW,
    /// +0x8 `PDMA_DSCTn_DA`: destination address.
    pub da: RW,
    /// +0xC `PDMA_DSCTn_NEXT`: next scatter-gather descriptor table offset.
    pub next: RW,
}

/// PDMA register block, `PDMA_BA` = 0x4000_8000.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x000 to 0x08C: descriptor tables of channels 0 to 8.
    pub dsct: [Dsct; 9],
    _reserved0: [u32; 28],
    /// 0x100 + 4 * n `PDMA_CURSCATn`: current scatter-gather descriptor
    /// table address of channel n.
    pub curscat: [RO; 9],
    _reserved1: [u32; 183],
    /// 0x400 `PDMA_CHCTL`: channel control.
    pub chctl: RW,
    /// 0x404 `PDMA_PAUSE`: transfer pause control.
    pub pause: WO,
    /// 0x408 `PDMA_SWREQ`: software request.
    pub swreq: WO,
    /// 0x40C `PDMA_TRGSTS`: channel request status.
    pub trgsts: RO,
    /// 0x410 `PDMA_PRISET`: fixed priority setting.
    pub priset: RW,
    /// 0x414 `PDMA_PRICLR`: fixed priority clear.
    pub priclr: WO,
    /// 0x418 `PDMA_INTEN`: interrupt enable.
    pub inten: RW,
    /// 0x41C `PDMA_INTSTS`: interrupt status.
    pub intsts: RW,
    /// 0x420 `PDMA_ABTSTS`: channel read/write target abort flag.
    pub abtsts: RW,
    /// 0x424 `PDMA_TDSTS`: channel transfer done flag.
    pub tdsts: RW,
    /// 0x428 `PDMA_ALIGN`: transfer alignment status.
    pub align: RW,
    /// 0x42C `PDMA_TACTSTS`: transfer active flag.
    pub tactsts: RO,
    /// 0x430 `PDMA_TOUTPSC`: time-out prescaler.
    pub toutpsc: RW,
    /// 0x434 `PDMA_TOUTEN`: time-out enable.
    pub touten: RW,
    /// 0x438 `PDMA_TOUTIEN`: time-out interrupt enable.
    pub toutien: RW,
    /// 0x43C `PDMA_SCATBA`: scatter-gather descriptor table base address.
    pub scatba: RW,
    /// 0x440 `PDMA_TOC0_1`: time-out counter, channels 1 and 0.
    pub toc0_1: RW,
    _reserved2: [u32; 7],
    /// 0x460 `PDMA_CHRST`: channel reset.
    pub chrst: RW,
    _reserved3: [u32; 7],
    /// 0x480 `PDMA_REQSEL0_3`: request source select, channels 0 to 3.
    pub reqsel0_3: RW,
    /// 0x484 `PDMA_REQSEL4_7`: request source select, channels 4 to 7.
    pub reqsel4_7: RW,
    /// 0x488 `PDMA_REQSEL8`: request source select, channel 8.
    pub reqsel8: RW,
}
