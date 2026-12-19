//! Watchdog timer registers: TRM section 6.8.6, p. 454.

use crate::{RW, WO};

/// WDT register block, `WDT_BA` = 0x4004_0000.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `WDT_CTL`: control. Reset value 0x0000_0800; most bits are
    /// write protected.
    pub ctl: RW,
    /// 0x04 `WDT_ALTCTL`: alternative control (reset delay selection).
    pub altctl: RW,
    /// 0x08 `WDT_RSTCNT`: reset counter. Writing 0x0000_5AA5 clears the
    /// watchdog counter (TRM 6.8.7, p. 458).
    pub rstcnt: WO,
}
