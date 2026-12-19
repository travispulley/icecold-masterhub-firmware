//! System manager registers: TRM section 6.3.12, pp. 243-244.

use crate::{RO, RW};

/// SYS register block, `SYS_BA` = 0x4000_0000.
#[repr(C)]
pub struct RegisterBlock {
    /// 0x000 `SYS_PDID`: part device identification number.
    pub pdid: RO,
    /// 0x004 `SYS_RSTSTS`: system reset status.
    pub rststs: RW,
    /// 0x008 `SYS_IPRST0`: peripheral reset control 0.
    pub iprst0: RW,
    /// 0x00C `SYS_IPRST1`: peripheral reset control 1.
    pub iprst1: RW,
    /// 0x010 `SYS_IPRST2`: peripheral reset control 2.
    pub iprst2: RW,
    _reserved0: [u32; 1],
    /// 0x018 `SYS_BODCTL`: brown-out detector control.
    pub bodctl: RW,
    _reserved1: [u32; 2],
    /// 0x024 `SYS_PORCTL`: power-on reset controller.
    pub porctl: RW,
    _reserved2: [u32; 2],
    /// 0x030 `SYS_GPA_MFPL`: GPIOA low byte multiple function control.
    pub gpa_mfpl: RW,
    /// 0x034 `SYS_GPA_MFPH`: GPIOA high byte multiple function control.
    pub gpa_mfph: RW,
    /// 0x038 `SYS_GPB_MFPL`: GPIOB low byte multiple function control.
    pub gpb_mfpl: RW,
    /// 0x03C `SYS_GPB_MFPH`: GPIOB high byte multiple function control.
    pub gpb_mfph: RW,
    /// 0x040 `SYS_GPC_MFPL`: GPIOC low byte multiple function control.
    pub gpc_mfpl: RW,
    /// 0x044 `SYS_GPC_MFPH`: GPIOC high byte multiple function control.
    pub gpc_mfph: RW,
    /// 0x048 `SYS_GPD_MFPL`: GPIOD low byte multiple function control.
    pub gpd_mfpl: RW,
    /// 0x04C `SYS_GPD_MFPH`: GPIOD high byte multiple function control.
    pub gpd_mfph: RW,
    /// 0x050 `SYS_GPE_MFPL`: GPIOE low byte multiple function control.
    pub gpe_mfpl: RW,
    /// 0x054 `SYS_GPE_MFPH`: GPIOE high byte multiple function control.
    pub gpe_mfph: RW,
    /// 0x058 `SYS_GPF_MFPL`: GPIOF low byte multiple function control.
    /// PF.0 and PF.1 carry the debug pins; reset value 0x0000_00EE.
    pub gpf_mfpl: RW,
    /// 0x05C `SYS_GPF_MFPH`: GPIOF high byte multiple function control.
    pub gpf_mfph: RW,
    /// 0x060 `SYS_GPG_MFPL`: GPIOG low byte multiple function control.
    pub gpg_mfpl: RW,
    /// 0x064 `SYS_GPG_MFPH`: GPIOG high byte multiple function control.
    pub gpg_mfph: RW,
    /// 0x068 `SYS_GPH_MFPL`: GPIOH low byte multiple function control.
    pub gph_mfpl: RW,
    /// 0x06C `SYS_GPH_MFPH`: GPIOH high byte multiple function control.
    pub gph_mfph: RW,
    _reserved3: [u32; 20],
    /// 0x0C0 `SYS_MODCTL`: modulation control.
    pub modctl: RW,
    _reserved4: [u32; 3],
    /// 0x0D0 `SYS_SRAM_BISTCTL`: system SRAM BIST test control.
    pub sram_bistctl: RW,
    /// 0x0D4 `SYS_SRAM_BISTSTS`: system SRAM BIST test status.
    pub sram_biststs: RO,
    _reserved5: [u32; 1],
    /// 0x0DC `SYS_SRAM_INTCTL`: system SRAM interrupt enable control.
    pub sram_intctl: RW,
    /// 0x0E0 `SYS_SRAM_STATUS`: system SRAM parity error status.
    pub sram_status: RW,
    /// 0x0E4 `SYS_SRAM_ERRADDR`: system SRAM parity check error address.
    pub sram_erraddr: RO,
    _reserved6: [u32; 2],
    /// 0x0F0 `SYS_HIRCTRIMCTL`: HIRC trim control.
    pub hirctrimctl: RW,
    /// 0x0F4 `SYS_HIRCTRIMIEN`: HIRC trim interrupt enable.
    pub hirctrimien: RW,
    /// 0x0F8 `SYS_HIRCTRIMSTS`: HIRC trim interrupt status.
    pub hirctrimsts: RW,
    _reserved7: [u32; 1],
    /// 0x100 `SYS_REGLCTL`: register lock control. Writing 0x59, 0x16, 0x88
    /// in turn unlocks the "Write Protect" bits (TRM 6.3.10, p. 237).
    pub reglctl: RW,
    _reserved8: [u32; 58],
    /// 0x1EC `SYS_PORDISAN`: analog POR disable control.
    pub pordisan: RW,
}
