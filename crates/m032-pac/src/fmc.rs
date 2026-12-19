//! Flash memory controller registers: TRM section 6.4.5, p. 352.
//!
//! The register map also lists `FMC_MPDAT0` to `FMC_MPDAT3` (0x80 to 0x8C),
//! `FMC_MPSTS` (0xC0) and `FMC_MPADDR` (0xC4). TRM Table 6.4-1 (p. 321) marks
//! them as present only on the M031xG/I and M032xG/I parts, so they are not
//! here. The flash regions, configuration words and ISP commands these
//! registers drive are described in `docs/hardware/m032.md`.

use crate::{RO, RW};

/// FMC register block, `FMC_BA` = 0x4000_C000.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `FMC_ISPCTL`: ISP control. Its bits are write protected.
    pub ispctl: RW,
    /// 0x04 `FMC_ISPADDR`: ISP address.
    pub ispaddr: RW,
    /// 0x08 `FMC_ISPDAT`: ISP data.
    pub ispdat: RW,
    /// 0x0C `FMC_ISPCMD`: ISP command.
    pub ispcmd: RW,
    /// 0x10 `FMC_ISPTRG`: ISP trigger control (write protected).
    pub isptrg: RW,
    /// 0x14 `FMC_DFBA`: data flash base address, loaded from CONFIG1.
    pub dfba: RO,
    /// 0x18 `FMC_FTCTL`: flash access time control.
    pub ftctl: RW,
    _reserved0: [u32; 9],
    /// 0x40 `FMC_ISPSTS`: ISP status, including the boot selection CBS
    /// (bits 2:1) and the vector page mapping VECMAP (bits 29:9).
    pub ispsts: RW,
}
