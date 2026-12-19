//! GPIO port registers: TRM section 6.5.7, pp. 376-378.
//!
//! Each port has the same nine registers at `GPIO_BA` + 0x40 * port. The
//! debounce control (`GPIO_DBCTL`, 0x4000_4440) and the per-pin data
//! registers (`Px.n_PDIO`, from 0x4000_4800) are not included.

use crate::{RO, RW};

/// One GPIO port.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `Px_MODE`: I/O mode control. Reset value depends on CIOINI
    /// (CONFIG0\[10\]).
    pub mode: RW,
    /// 0x04 `Px_DINOFF`: digital input path disable control.
    pub dinoff: RW,
    /// 0x08 `Px_DOUT`: data output value.
    pub dout: RW,
    /// 0x0C `Px_DATMSK`: data output write mask.
    pub datmsk: RW,
    /// 0x10 `Px_PIN`: pin value.
    pub pin: RO,
    /// 0x14 `Px_DBEN`: de-bounce enable control.
    pub dben: RW,
    /// 0x18 `Px_INTTYPE`: interrupt trigger type control.
    pub inttype: RW,
    /// 0x1C `Px_INTEN`: interrupt enable control.
    pub inten: RW,
    /// 0x20 `Px_INTSRC`: interrupt source flag.
    pub intsrc: RW,
}
