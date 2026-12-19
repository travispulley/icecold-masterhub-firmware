//! I2C controller registers: TRM section 6.16.6, p. 789.
//!
//! The register map continues past `I2C_TMCTL` with the bus management
//! registers (`I2C_BUSCTL` at 0x50 to `I2C_CLKTOUT` at 0x68). TRM Table
//! 6.16-1 (p. 766) marks them as present only on the M031xG/I and M032xG/I
//! parts, so they are not here.

use crate::{RO, RW};

/// I2C register block, `I2Cn_BA` = 0x4008_0000 + 0x1000 * n.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `I2C_CTL0`: control 0.
    pub ctl0: RW,
    /// 0x04 `I2C_ADDR0`: slave address 0.
    pub addr0: RW,
    /// 0x08 `I2C_DAT`: data.
    pub dat: RW,
    /// 0x0C `I2C_STATUS0`: status 0.
    pub status0: RO,
    /// 0x10 `I2C_CLKDIV`: clock divider.
    pub clkdiv: RW,
    /// 0x14 `I2C_TOCTL`: time-out control.
    pub toctl: RW,
    /// 0x18 `I2C_ADDR1`: slave address 1.
    pub addr1: RW,
    /// 0x1C `I2C_ADDR2`: slave address 2.
    pub addr2: RW,
    /// 0x20 `I2C_ADDR3`: slave address 3.
    pub addr3: RW,
    /// 0x24 `I2C_ADDRMSK0`: slave address mask 0.
    pub addrmsk0: RW,
    /// 0x28 `I2C_ADDRMSK1`: slave address mask 1.
    pub addrmsk1: RW,
    /// 0x2C `I2C_ADDRMSK2`: slave address mask 2.
    pub addrmsk2: RW,
    /// 0x30 `I2C_ADDRMSK3`: slave address mask 3.
    pub addrmsk3: RW,
    _reserved0: [u32; 2],
    /// 0x3C `I2C_WKCTL`: wake-up control.
    pub wkctl: RW,
    /// 0x40 `I2C_WKSTS`: wake-up status.
    pub wksts: RW,
    /// 0x44 `I2C_CTL1`: control 1.
    pub ctl1: RW,
    /// 0x48 `I2C_STATUS1`: status 1.
    pub status1: RW,
    /// 0x4C `I2C_TMCTL`: timing configure control.
    pub tmctl: RW,
}
