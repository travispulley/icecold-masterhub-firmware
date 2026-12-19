//! USCI registers: TRM sections 6.18.6 (UART mode, p. 834), 6.19.6 (SPI
//! mode, p. 870) and 6.20.6 (I2C mode, p. 913).
//!
//! The three modes share one register window. Their register maps use the
//! same offsets for the same register names and never put two different
//! registers at one offset, so one block holds all of them. Each register's
//! bit fields differ by mode; the TRM section for the mode in use is the
//! reference.

use crate::{RO, RW, WO};

/// USCI register block, `USCIn_BA` = 0x400D_0000 + 0x1000 * n.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x00 `UUART_CTL` / `USPI_CTL` / `UI2C_CTL`: control (selects the
    /// mode).
    pub ctl: RW,
    /// 0x04 `UUART_INTEN` / `USPI_INTEN`: interrupt enable (UART, SPI).
    pub inten: RW,
    /// 0x08 `*_BRGEN`: baud rate generator.
    pub brgen: RW,
    _reserved0: [u32; 1],
    /// 0x10 `*_DATIN0`: input data signal configuration 0 (UART, SPI).
    pub datin0: RW,
    _reserved1: [u32; 3],
    /// 0x20 `*_CTLIN0`: input control signal configuration 0 (UART, SPI).
    pub ctlin0: RW,
    _reserved2: [u32; 1],
    /// 0x28 `*_CLKIN`: input clock signal configuration (UART, SPI).
    pub clkin: RW,
    /// 0x2C `*_LINECTL`: line control.
    pub linectl: RW,
    /// 0x30 `*_TXDAT`: transmit data.
    pub txdat: WO,
    /// 0x34 `*_RXDAT`: receive data.
    pub rxdat: RO,
    /// 0x38 `*_BUFCTL`: transmit/receive buffer control (UART, SPI).
    pub bufctl: RW,
    /// 0x3C `*_BUFSTS`: transmit/receive buffer status (UART, SPI).
    pub bufsts: RO,
    /// 0x40 `*_PDMACTL`: PDMA control (UART, SPI).
    pub pdmactl: RW,
    /// 0x44 `UI2C_DEVADDR0`: device address 0 (I2C).
    pub devaddr0: RW,
    /// 0x48 `UI2C_DEVADDR1`: device address 1 (I2C).
    pub devaddr1: RW,
    /// 0x4C `UI2C_ADDRMSK0`: device address mask 0 (I2C).
    pub addrmsk0: RW,
    /// 0x50 `UI2C_ADDRMSK1`: device address mask 1 (I2C).
    pub addrmsk1: RW,
    /// 0x54 `*_WKCTL`: wake-up control.
    pub wkctl: RW,
    /// 0x58 `*_WKSTS`: wake-up status.
    pub wksts: RW,
    /// 0x5C `*_PROTCTL`: protocol control.
    pub protctl: RW,
    /// 0x60 `*_PROTIEN`: protocol interrupt enable.
    pub protien: RW,
    /// 0x64 `*_PROTSTS`: protocol status.
    pub protsts: RW,
    _reserved3: [u32; 8],
    /// 0x88 `UI2C_ADMAT`: slave match address (I2C).
    pub admat: RW,
    /// 0x8C `UI2C_TMCTL`: timing configure control (I2C).
    pub tmctl: RW,
}
