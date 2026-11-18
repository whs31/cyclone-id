/// Errors from reading or parsing a chip ID.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  #[cfg(feature = "std")]
  #[error("not a Cyclone V SoC (no cyclone5 entry in the device tree)")]
  NotCycloneV,

  #[cfg(feature = "std")]
  #[error("FPGA is not configured: {0}")]
  FpgaNotConfigured(String),

  #[cfg(feature = "std")]
  #[error("no ALTCHIP_ID wrapper at the address (version register reads {0:#x})")]
  WrapperNotFound(u32),

  #[cfg(feature = "std")]
  #[error("ALTCHIP_ID did not become ready")]
  NotReady,

  #[cfg(feature = "std")]
  #[error("ALTCHIP_ID reads are inconsistent or zero")]
  Unstable,

  #[cfg(feature = "std")]
  #[error("invalid physical address {0:#x}")]
  InvalidAddress(u64),

  #[error("invalid chip ID text")]
  InvalidChipId,

  #[cfg(feature = "std")]
  #[error("{context}: {source}")]
  Io {
    context: String,
    #[source]
    source: std::io::Error,
  },
}

pub type Result<T> = core::result::Result<T, Error>;
