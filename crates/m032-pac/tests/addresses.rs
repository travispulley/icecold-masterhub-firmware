//! Peripheral base addresses and register offsets, each copied from Nuvoton's
//! M031/M032 Series Technical Reference Manual, Rev 2.03 (TRM). A failure here
//! means the crate disagrees with the manual.

use core::mem::{offset_of, size_of};

use m032_pac::{clk, fmc, gpio, i2c, pdma, sys, timer, usbd, usci, wdt};

#[test]
fn peripheral_addresses() {
    assert_eq!(m032_pac::WDT::PTR as usize, 0x4004_0000);
    assert_eq!(m032_pac::USBD::PTR as usize, 0x400C_0000);
    assert_eq!(m032_pac::USCI0::PTR as usize, 0x400D_0000);

    // TRM Table 6.3-7, section 6.3.5, pp. 232-233.
    assert_eq!(m032_pac::SYS::PTR as usize, 0x4000_0000);
    assert_eq!(m032_pac::CLK::PTR as usize, 0x4000_0200);
    assert_eq!(m032_pac::PDMA::PTR as usize, 0x4000_8000);
    assert_eq!(m032_pac::FMC::PTR as usize, 0x4000_C000);
    assert_eq!(m032_pac::TIMER0::PTR as usize, 0x4005_0000);
    assert_eq!(m032_pac::I2C0::PTR as usize, 0x4008_0000);

    // GPIO ports: TRM section 6.5.7, pp. 376-377 (GPIO_BA + 0x40 per port).
    assert_eq!(m032_pac::PA::PTR as usize, 0x4000_4000);
    assert_eq!(m032_pac::PB::PTR as usize, 0x4000_4040);
    assert_eq!(m032_pac::PC::PTR as usize, 0x4000_4080);
    assert_eq!(m032_pac::PD::PTR as usize, 0x4000_40C0);
    assert_eq!(m032_pac::PE::PTR as usize, 0x4000_4100);
    assert_eq!(m032_pac::PF::PTR as usize, 0x4000_4140);
}

/// The register after every reserved gap, and the last register of each
/// block, at the offset the TRM's register map gives. Registers between gaps
/// are consecutive words, so these pin every offset in the block.
#[test]
fn register_offsets() {
    // SYS: section 6.3.12, pp. 243-244.
    assert_eq!(offset_of!(sys::RegisterBlock, iprst2), 0x10);
    assert_eq!(offset_of!(sys::RegisterBlock, bodctl), 0x18);
    assert_eq!(offset_of!(sys::RegisterBlock, porctl), 0x24);
    assert_eq!(offset_of!(sys::RegisterBlock, gpa_mfpl), 0x30);
    assert_eq!(offset_of!(sys::RegisterBlock, gpf_mfpl), 0x58);
    assert_eq!(offset_of!(sys::RegisterBlock, gph_mfph), 0x6C);
    assert_eq!(offset_of!(sys::RegisterBlock, modctl), 0xC0);
    assert_eq!(offset_of!(sys::RegisterBlock, sram_bistctl), 0xD0);
    assert_eq!(offset_of!(sys::RegisterBlock, sram_intctl), 0xDC);
    assert_eq!(offset_of!(sys::RegisterBlock, sram_erraddr), 0xE4);
    assert_eq!(offset_of!(sys::RegisterBlock, hirctrimctl), 0xF0);
    assert_eq!(offset_of!(sys::RegisterBlock, reglctl), 0x100);
    assert_eq!(offset_of!(sys::RegisterBlock, pordisan), 0x1EC);

    // CLK: section 6.2.8, p. 189.
    assert_eq!(offset_of!(clk::RegisterBlock, clkdiv0), 0x20);
    assert_eq!(offset_of!(clk::RegisterBlock, clkdiv4), 0x30);
    assert_eq!(offset_of!(clk::RegisterBlock, pllctl), 0x40);
    assert_eq!(offset_of!(clk::RegisterBlock, status), 0x50);
    assert_eq!(offset_of!(clk::RegisterBlock, clkoctl), 0x60);
    assert_eq!(offset_of!(clk::RegisterBlock, clkdctl), 0x70);
    assert_eq!(offset_of!(clk::RegisterBlock, ldoctl), 0x80);
    assert_eq!(offset_of!(clk::RegisterBlock, hxtfsel), 0xB4);

    // GPIO port: section 6.5.7, p. 376.
    assert_eq!(offset_of!(gpio::RegisterBlock, pin), 0x10);
    assert_eq!(offset_of!(gpio::RegisterBlock, intsrc), 0x20);
    assert!(size_of::<gpio::RegisterBlock>() <= 0x40);

    // PDMA: section 6.6.6, p. 399.
    assert_eq!(size_of::<pdma::Dsct>(), 0x10);
    assert_eq!(offset_of!(pdma::Dsct, next), 0x0C);
    assert_eq!(offset_of!(pdma::RegisterBlock, dsct) + 8 * 0x10, 0x80);
    assert_eq!(offset_of!(pdma::RegisterBlock, curscat), 0x100);
    assert_eq!(offset_of!(pdma::RegisterBlock, chctl), 0x400);
    assert_eq!(offset_of!(pdma::RegisterBlock, toc0_1), 0x440);
    assert_eq!(offset_of!(pdma::RegisterBlock, chrst), 0x460);
    assert_eq!(offset_of!(pdma::RegisterBlock, reqsel0_3), 0x480);
    assert_eq!(offset_of!(pdma::RegisterBlock, reqsel8), 0x488);

    // FMC: section 6.4.5, p. 352. FMC_MPDAT0-3, FMC_MPADDR and FMC_MPSTS
    // are absent on the M032xB/C/D/E parts (Table 6.4-1, p. 321), so the
    // block ends at FMC_ISPSTS.
    assert_eq!(offset_of!(fmc::RegisterBlock, ftctl), 0x18);
    assert_eq!(offset_of!(fmc::RegisterBlock, ispsts), 0x40);
    assert_eq!(size_of::<fmc::RegisterBlock>(), 0x44);

    // WDT: section 6.8.6, p. 454.
    assert_eq!(offset_of!(wdt::RegisterBlock, altctl), 0x04);
    assert_eq!(offset_of!(wdt::RegisterBlock, rstcnt), 0x08);

    // TIMER0: section 6.7.6, p. 438.
    assert_eq!(offset_of!(timer::RegisterBlock, cnt), 0x0C);
    assert_eq!(offset_of!(timer::RegisterBlock, eintsts), 0x18);

    // I2C: section 6.16.6, p. 789. The bus management registers from 0x50
    // are absent on the M032xB/C/D/E parts (Table 6.16-1, p. 766), so the
    // block ends at I2C_TMCTL.
    assert_eq!(offset_of!(i2c::RegisterBlock, addrmsk3), 0x30);
    assert_eq!(offset_of!(i2c::RegisterBlock, wkctl), 0x3C);
    assert_eq!(offset_of!(i2c::RegisterBlock, tmctl), 0x4C);
    assert_eq!(size_of::<i2c::RegisterBlock>(), 0x50);

    // USBD: section 6.22.6, pp. 956-957.
    assert_eq!(offset_of!(usbd::RegisterBlock, stbufseg), 0x18);
    assert_eq!(offset_of!(usbd::RegisterBlock, epsts0), 0x20);
    assert_eq!(offset_of!(usbd::RegisterBlock, lpmattr), 0x88);
    assert_eq!(offset_of!(usbd::RegisterBlock, se0), 0x90);
    assert_eq!(usbd::SRAM_OFFSET, 0x100);
    assert_eq!(usbd::SRAM_LEN, 512);
    assert_eq!(offset_of!(usbd::RegisterBlock, ep), 0x500);
    assert_eq!(size_of::<usbd::Ep>(), 0x10);
    assert_eq!(offset_of!(usbd::Ep, cfgp), 0x0C);
    assert_eq!(offset_of!(usbd::RegisterBlock, ep) + 7 * 0x10 + 0x0C, 0x57C);
    assert_eq!(size_of::<usbd::RegisterBlock>(), 0x580);

    // USCI, the union of the UART, SPI and I2C views: sections 6.18.6,
    // 6.19.6 and 6.20.6, pp. 834, 870 and 913.
    assert_eq!(offset_of!(usci::RegisterBlock, brgen), 0x08);
    assert_eq!(offset_of!(usci::RegisterBlock, datin0), 0x10);
    assert_eq!(offset_of!(usci::RegisterBlock, ctlin0), 0x20);
    assert_eq!(offset_of!(usci::RegisterBlock, clkin), 0x28);
    assert_eq!(offset_of!(usci::RegisterBlock, pdmactl), 0x40);
    assert_eq!(offset_of!(usci::RegisterBlock, devaddr0), 0x44);
    assert_eq!(offset_of!(usci::RegisterBlock, protsts), 0x64);
    assert_eq!(offset_of!(usci::RegisterBlock, admat), 0x88);
    assert_eq!(offset_of!(usci::RegisterBlock, tmctl), 0x8C);
}
