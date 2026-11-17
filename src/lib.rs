//! Reads the Cyclone V chip ID through the QuaSAR FPGA image's `ALTCHIP_ID` wrapper.
//!
//! Read the ID in-process when binding licenses to the board.
//!
//! ```no_run
//! let chip_id = cyclone_id::read()?;
//! println!("{chip_id}"); // 16 lowercase hex digits
//! # Ok::<(), cyclone_id::Error>(())
//! ```

mod chip_id;
mod devmem;
mod error;
mod reader;

pub use self::{
  chip_id::ChipId,
  error::{Error, Result},
  reader::{DE10_CHIP_ID_ADDRESS, Reader, WRAPPER_VERSION, read},
};
