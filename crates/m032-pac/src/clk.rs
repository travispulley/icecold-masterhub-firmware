//! Clock controller registers: TRM section 6.2.8, p. 189.

use crate::{RO, RW};

/// CLK register block, `CLK_BA` = 0x4000_0200.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `CLK_PWRCTL`: system power-down control.
    pub pwrctl: RW,
    /// 0x04 `CLK_AHBCLK`: AHB devices clock enable control.
    pub ahbclk: RW,
    /// 0x08 `CLK_APBCLK0`: APB devices clock enable control 0.
    pub apbclk0: RW,
    /// 0x0C `CLK_APBCLK1`: APB devices clock enable control 1.
    pub apbclk1: RW,
    /// 0x10 `CLK_CLKSEL0`: clock source select control 0.
    pub clksel0: RW,
    /// 0x14 `CLK_CLKSEL1`: clock source select control 1.
    pub clksel1: RW,
    /// 0x18 `CLK_CLKSEL2`: clock source select control 2.
    pub clksel2: RW,
    /// 0x1C `CLK_CLKSEL3`: clock source select control 3.
    pub clksel3: RW,
    /// 0x20 `CLK_CLKDIV0`: clock divider number 0.
    pub clkdiv0: RW,
    _reserved0: [u32; 3],
    /// 0x30 `CLK_CLKDIV4`: clock divider number 4.
    pub clkdiv4: RW,
    /// 0x34 `CLK_PCLKDIV`: APB clock divider.
    pub pclkdiv: RW,
    _reserved1: [u32; 2],
    /// 0x40 `CLK_PLLCTL`: PLL control.
    pub pllctl: RW,
    _reserved2: [u32; 3],
    /// 0x50 `CLK_STATUS`: clock status monitor.
    pub status: RO,
    _reserved3: [u32; 3],
    /// 0x60 `CLK_CLKOCTL`: clock output control.
    pub clkoctl: RW,
    _reserved4: [u32; 3],
    /// 0x70 `CLK_CLKDCTL`: clock fail detector control.
    pub clkdctl: RW,
    /// 0x74 `CLK_CLKDSTS`: clock fail detector status.
    pub clkdsts: RW,
    /// 0x78 `CLK_CDUPB`: clock frequency range detector upper boundary.
    pub cdupb: RW,
    /// 0x7C `CLK_CDLOWB`: clock frequency range detector lower boundary.
    pub cdlowb: RW,
    /// 0x80 `CLK_LDOCTL`: LDO control.
    pub ldoctl: RW,
    _reserved5: [u32; 12],
    /// 0xB4 `CLK_HXTFSEL`: HXT filter select control.
    pub hxtfsel: RW,
}
