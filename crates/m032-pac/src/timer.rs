//! Timer registers: TRM section 6.7.6, pp. 438-439.
//!
//! One timer's seven registers. Timer 0 is at `TMR01_BA` + 0x00, timer 1 at
//! `TMR01_BA` + 0x20, timers 2 and 3 likewise from `TMR23_BA`.

use crate::{RO, RW};

/// Registers of one timer.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `TIMERx_CTL`: control.
    pub ctl: RW,
    /// 0x04 `TIMERx_CMP`: comparator.
    pub cmp: RW,
    /// 0x08 `TIMERx_INTSTS`: interrupt status.
    pub intsts: RW,
    /// 0x0C `TIMERx_CNT`: data (counter value).
    pub cnt: RO,
    /// 0x10 `TIMERx_CAP`: capture data.
    pub cap: RO,
    /// 0x14 `TIMERx_EXTCTL`: external control.
    pub extctl: RW,
    /// 0x18 `TIMERx_EINTSTS`: external interrupt status.
    pub eintsts: RW,
}
