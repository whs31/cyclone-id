/// Errors from reading or parsing a chip ID.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  #[error("not a Cyclone V SoC (no cyclone5 entry in the device tree)")]
  NotCycloneV,
  #[error("FPGA is not configured: {0}")]
  FpgaNotConfigured(String),
  #[error("no ALTCHIP_ID wrapper at the address (version register reads {0:#x})")]
  WrapperNotFound(u32),
  #[error("ALTCHIP_ID did not become ready")]
  NotReady,
  #[error("ALTCHIP_ID reads are inconsistent or zero")]
  Unstable,
  #[error("invalid physical address {0:#x}")]
  InvalidAddress(u64),
  #[error("invalid chip ID text")]
  InvalidChipId,
  #[error("{context}: {source}")]
  Io {
    context: String,
    #[source]
    source: std::io::Error,
  },
}

pub type Result<T> = std::result::Result<T, Error>;
