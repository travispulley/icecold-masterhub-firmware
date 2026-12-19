//! `mh-backup`: judges a MasterHub flash backup and the OpenOCD command files
//! used to take it, and takes the application image out of the vendor's update
//! file. Nothing here opens a device.
#![forbid(unsafe_code)]

pub mod cfg;
pub mod update_file;
pub mod verify;

pub use cfg::{check_cfg, CfgError};
pub use update_file::{split_update_file, write_new_file, UpdateFile, UpdateFileError};
pub use verify::{verify_m032, Manifest, VerifyArgs, VerifyError};
