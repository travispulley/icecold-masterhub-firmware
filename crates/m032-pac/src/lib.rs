//! Register definitions for the Nuvoton M032LE3AE (unofficial).
//!
//! Written by hand from Nuvoton's *M031/M032 Series Technical Reference
//! Manual*, Rev 2.03 (Apr. 20, 2026), called "the TRM" below. Each register
//! block cites the TRM section and page of its register map. Why the crate is
//! hand-written rather than generated is recorded in `docs/hardware/m032.md`.
//!
//! The crate gives register-level access only: each register is one 32-bit
//! word, read with [`RW::read`] and written whole with the `unsafe`
//! [`RW::write`]. Bit fields are not described here; the TRM's register
//! descriptions are the reference. Each peripheral follows the svd2rust
//! layout: a zero-sized handle with `PTR: *const RegisterBlock`, a `steal`
//! constructor, and `Deref` to its register block.
//!
//! Only the peripherals the first firmware needs are here: SYS, CLK, GPIO
//! ports A to F, PDMA, FMC, WDT, TIMER0, I2C0, USBD and USCI0.

#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

use core::cell::UnsafeCell;
use core::marker::PhantomData;
use core::ops::Deref;

pub mod clk;
pub mod fmc;
pub mod gpio;
pub mod i2c;
pub mod pdma;
pub mod sys;
pub mod timer;
pub mod usbd;
pub mod usci;
pub mod wdt;

/// A register the TRM marks R/W.
#[repr(transparent)]
pub struct RW(UnsafeCell<u32>);

impl RW {
    /// Reads the register.
    #[inline(always)]
    pub fn read(&self) -> u32 {
        // SAFETY: `self` points into a register block at the address the TRM
        // gives; a volatile word read of it is what the hardware expects.
        unsafe { self.0.get().read_volatile() }
    }

    /// Writes the whole register.
    ///
    /// # Safety
    ///
    /// The value goes to the hardware as it is. The caller must write only
    /// values the TRM allows for this register, and must have unlocked it
    /// first if the TRM marks its bits "Write Protect".
    #[inline(always)]
    pub unsafe fn write(&self, value: u32) {
        // SAFETY: as for `read`; the value itself is the caller's duty.
        unsafe { self.0.get().write_volatile(value) }
    }

    /// Reads the register, passes the value to `f` and writes back the
    /// result.
    ///
    /// # Safety
    ///
    /// As for [`RW::write`]. The read and the write are separate bus
    /// accesses; nothing stops an interrupt or the hardware changing the
    /// register between them.
    #[inline(always)]
    pub unsafe fn modify(&self, f: impl FnOnce(u32) -> u32) {
        let value = f(self.read());
        // SAFETY: the caller upholds `write`'s contract.
        unsafe { self.write(value) }
    }
}

/// A register the TRM marks R (read only).
#[repr(transparent)]
pub struct RO(UnsafeCell<u32>);

impl RO {
    /// Reads the register.
    #[inline(always)]
    pub fn read(&self) -> u32 {
        // SAFETY: as for `RW::read`.
        unsafe { self.0.get().read_volatile() }
    }
}

/// A register the TRM marks W (write only).
#[repr(transparent)]
pub struct WO(UnsafeCell<u32>);

impl WO {
    /// Writes the whole register.
    ///
    /// # Safety
    ///
    /// As for [`RW::write`].
    #[inline(always)]
    pub unsafe fn write(&self, value: u32) {
        // SAFETY: as for `RW::write`.
        unsafe { self.0.get().write_volatile(value) }
    }
}

macro_rules! peripheral {
    ($(#[$doc:meta])* $name:ident: $module:ident @ $address:literal) => {
        $(#[$doc])*
        pub struct $name {
            _marker: PhantomData<*const ()>,
        }

        // SAFETY: the handle carries no data; owning it is permission to use
        // the registers, and that permission may move between contexts.
        unsafe impl Send for $name {}

        impl $name {
            /// Address of the register block.
            pub const PTR: *const $module::RegisterBlock = $address as *const _;

            /// Makes a handle to this peripheral.
            ///
            /// # Safety
            ///
            /// Nothing tracks how many handles exist. The caller must make
            /// sure no two parts of the program use the peripheral in
            /// conflicting ways.
            #[inline(always)]
            pub unsafe fn steal() -> Self {
                Self {
                    _marker: PhantomData,
                }
            }
        }

        impl Deref for $name {
            type Target = $module::RegisterBlock;

            #[inline(always)]
            fn deref(&self) -> &Self::Target {
                // SAFETY: `PTR` is the TRM's address for this block, which
                // is always mapped and never moves.
                unsafe { &*Self::PTR }
            }
        }
    };
}

// Addresses: TRM Table 6.3-7, section 6.3.5, pp. 232-233, unless noted.

peripheral! {
    /// System manager: reset, multi-function pins, register lock (TRM 6.3).
    SYS: sys @ 0x4000_0000
}
peripheral! {
    /// Clock controller (TRM 6.2).
    CLK: clk @ 0x4000_0200
}
peripheral! {
    /// GPIO port A (TRM 6.5.7, p. 376).
    PA: gpio @ 0x4000_4000
}
peripheral! {
    /// GPIO port B (TRM 6.5.7, p. 376).
    PB: gpio @ 0x4000_4040
}
peripheral! {
    /// GPIO port C (TRM 6.5.7, p. 376).
    PC: gpio @ 0x4000_4080
}
peripheral! {
    /// GPIO port D (TRM 6.5.7, p. 377). The 48-pin M032LE3AE has no port D
    /// pins (TRM Table 4.1-29); the registers still exist.
    PD: gpio @ 0x4000_40C0
}
peripheral! {
    /// GPIO port E (TRM 6.5.7, p. 377). The 48-pin M032LE3AE has no port E
    /// pins (TRM Table 4.1-29); the registers still exist.
    PE: gpio @ 0x4000_4100
}
peripheral! {
    /// GPIO port F (TRM 6.5.7, p. 377).
    PF: gpio @ 0x4000_4140
}
peripheral! {
    /// Peripheral DMA controller (TRM 6.6).
    PDMA: pdma @ 0x4000_8000
}
peripheral! {
    /// Flash memory controller (TRM 6.4).
    FMC: fmc @ 0x4000_C000
}
peripheral! {
    /// Watchdog timer (TRM 6.8).
    WDT: wdt @ 0x4004_0000
}
peripheral! {
    /// Timer 0 (TRM 6.7). Timer 1 shares its 4 KB window at offset 0x20.
    TIMER0: timer @ 0x4005_0000
}
peripheral! {
    /// I2C controller 0 (TRM 6.16).
    I2C0: i2c @ 0x4008_0000
}
peripheral! {
    /// USB 2.0 full-speed device controller (TRM 6.22).
    USBD: usbd @ 0x400C_0000
}
peripheral! {
    /// Universal serial control interface 0, in UART, SPI or I2C mode
    /// (TRM 6.17 to 6.20).
    USCI0: usci @ 0x400D_0000
}
