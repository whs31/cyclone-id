//! Reads the Cyclone V chip ID through the QuaSAR FPGA image's `ALTCHIP_ID` wrapper.
//!
//! Use `read()` with the `std` feature to read the ID in-process. Disable default features
//! to parse and format chip IDs in a `no_std` environment.
//!
//! ```
//! let chip_id = "0123456789abcdef".parse::<cyclone_id::ChipId>()?;
//! assert_eq!(chip_id.value(), 0x0123_4567_89ab_cdef);
//! # Ok::<(), cyclone_id::Error>(())
//! ```

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(all(test, not(feature = "std")))]
extern crate std;

mod chip_id;
#[cfg(feature = "std")]
mod devmem;
mod error;
#[cfg(feature = "std")]
mod reader;

#[cfg(feature = "std")]
pub use self::reader::{DE10_CHIP_ID_ADDRESS, Reader, WRAPPER_VERSION, read};
pub use self::{
  chip_id::ChipId,
  error::{Error, Result},
};
