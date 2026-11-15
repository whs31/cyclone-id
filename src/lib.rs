//! Reads the factory-unique 64-bit chip ID of the DE10-Nano's Cyclone V FPGA.
//!
//! The Cyclone V has no HPS register holding the ID: the QuaSAR FPGA image exposes the
//! `ALTCHIP_ID` primitive through a read-only Avalon wrapper (`fpga/DE10/ip/chip_id`) on the
//! lightweight HPS-to-FPGA bridge, at [`DE10_CHIP_ID_ADDRESS`]:
//!
//! | Word | Contents |
//! |-----:|----------|
//! | 0 | bit 0: `data_valid` |
//! | 1 | chip ID bits 31..0 |
//! | 2 | chip ID bits 63..32 |
//! | 3 | wrapper version, `1` |
//!
//! The ID belongs to the silicon, so it does not follow a copied SD card to another board. Read it
//! in-process: a helper binary or file could be swapped for one that prints a copied ID.
//!
//! ```no_run
//! let chip_id = cyclone_id::read()?;
//! println!("{chip_id}"); // 16 lowercase hex digits
//! # Ok::<(), cyclone_id::Error>(())
//! ```

mod devmem;

use std::{
  fmt, fs,
  path::{Path, PathBuf},
  str::FromStr,
  thread,
  time::{Duration, Instant},
};

use self::devmem::{DevMem, Registers};

/// Physical address of the `ALTCHIP_ID` wrapper in the QuaSAR DE10 FPGA image
/// (lightweight bridge `0xff200000` + `0x0500`).
pub const DE10_CHIP_ID_ADDRESS: u64 = 0xff20_0500;

/// The wrapper version this crate understands (word 3).
pub const WRAPPER_VERSION: u32 = 1;

/// How long `data_valid` may take after the FPGA leaves reset.
const READY_TIMEOUT: Duration = Duration::from_millis(20);

const VALID_WORD: usize = 0;
const LOW_WORD: usize = 1;
const HIGH_WORD: usize = 2;
const VERSION_WORD: usize = 3;
const WORDS: usize = 4;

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

/// A Cyclone V die's 64-bit chip ID.
///
/// Displays as 16 lowercase hex digits, the text `cyclone-id` prints and the `--source` of
/// `gkt device-id` (or of `gkt_reader::derive_device_id`) for the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChipId(u64);

impl ChipId {
  pub const fn new(value: u64) -> Self {
    Self(value)
  }

  pub const fn value(self) -> u64 {
    self.0
  }
}

impl fmt::Display for ChipId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{:016x}", self.0)
  }
}

impl FromStr for ChipId {
  type Err = Error;

  fn from_str(text: &str) -> Result<Self> {
    if text.len() != 16 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
      return Err(Error::InvalidChipId);
    }
    u64::from_str_radix(text, 16)
      .map(Self)
      .map_err(|_| Error::InvalidChipId)
  }
}

/// Reads the chip ID of this DE10-Nano at [`DE10_CHIP_ID_ADDRESS`]. Needs read access to
/// `/dev/mem` (root).
pub fn read() -> Result<ChipId> {
  Reader::new().read()
}

/// Reads the chip ID with a non-default address or system root.
#[derive(Debug, Clone)]
pub struct Reader {
  root: PathBuf,
  address: u64,
}

impl Default for Reader {
  fn default() -> Self {
    Self::new()
  }
}

impl Reader {
  pub fn new() -> Self {
    Self {
      root: PathBuf::from("/"),
      address: DE10_CHIP_ID_ADDRESS,
    }
  }

  /// The physical address of the wrapper, for FPGA images that place it elsewhere.
  pub fn address(self, address: u64) -> Self {
    Self { address, ..self }
  }

  /// Where `/proc`, `/sys` and `/dev/mem` are looked up (for tests and chroots).
  pub fn root(self, root: impl Into<PathBuf>) -> Self {
    Self {
      root: root.into(),
      ..self
    }
  }

  /// Checks that this is a Cyclone V with a configured FPGA and an enabled lightweight bridge
  /// (reading the bridge otherwise faults or hangs the bus), then reads the wrapper.
  pub fn read(&self) -> Result<ChipId> {
    self.check_platform()?;
    self.check_fpga()?;
    let registers = DevMem::map(&self.path("dev/mem"), self.address, WORDS)?;
    read_registers(&registers)
  }

  fn path(&self, relative: &str) -> PathBuf {
    self.root.join(relative)
  }

  fn check_platform(&self) -> Result<()> {
    let compatible =
      fs::read(self.path("proc/device-tree/compatible")).map_err(|_| Error::NotCycloneV)?;
    compatible
      .split(|&byte| byte == 0)
      .any(|entry| entry.windows(8).any(|window| window == b"cyclone5"))
      .then_some(())
      .ok_or(Error::NotCycloneV)
  }

  /// FPGA manager and bridge state, where the kernel exposes them. Kernels without the FPGA
  /// manager class leave configuration to U-Boot, which quasarctl relies on as well.
  fn check_fpga(&self) -> Result<()> {
    for manager in entries(&self.path("sys/class/fpga_manager")) {
      if let Some(state) = read_trimmed(&manager.join("state"))
        && state != "operating"
      {
        return Err(Error::FpgaNotConfigured(format!(
          "FPGA manager state is {state:?}"
        )));
      }
    }
    for bridge in entries(&self.path("sys/class/fpga_bridge")) {
      let is_lightweight =
        read_trimmed(&bridge.join("name")).is_some_and(|name| name.contains("lwhps2fpga"));
      if is_lightweight && read_trimmed(&bridge.join("state")).as_deref() == Some("disabled") {
        return Err(Error::FpgaNotConfigured(
          "the lightweight HPS-to-FPGA bridge is disabled".into(),
        ));
      }
    }
    Ok(())
  }
}

/// Checks the wrapper version, waits for `data_valid`, and reads the ID twice: a stable non-zero
/// value is the only acceptable one.
fn read_registers(registers: &impl Registers) -> Result<ChipId> {
  let version = registers.read(VERSION_WORD);
  if version != WRAPPER_VERSION {
    return Err(Error::WrapperNotFound(version));
  }
  let deadline = Instant::now() + READY_TIMEOUT;
  while registers.read(VALID_WORD) & 1 == 0 {
    if Instant::now() >= deadline {
      return Err(Error::NotReady);
    }
    thread::sleep(Duration::from_micros(200));
  }
  let read = || u64::from(registers.read(LOW_WORD)) | (u64::from(registers.read(HIGH_WORD)) << 32);
  let first = read();
  if first == 0 || first != read() {
    return Err(Error::Unstable);
  }
  Ok(ChipId(first))
}

fn entries(directory: &Path) -> impl Iterator<Item = PathBuf> {
  fs::read_dir(directory)
    .into_iter()
    .flatten()
    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
}

fn read_trimmed(path: &Path) -> Option<String> {
  fs::read_to_string(path)
    .ok()
    .map(|text| text.trim().to_owned())
}

#[cfg(test)]
mod tests {
  use std::{cell::Cell, fs::File, io::Write, os::unix::fs::FileExt};

  use super::*;

  const DE10_COMPATIBLE: &[u8] = b"terasic,de10-nano\0altr,socfpga-cyclone5\0altr,socfpga\0";

  /// A system root with a sparse fake `/dev/mem` holding the wrapper's registers.
  fn root(words: [u32; WORDS], compatible: &[u8]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("proc/device-tree")).unwrap();
    fs::write(root.path().join("proc/device-tree/compatible"), compatible).unwrap();
    fs::create_dir_all(root.path().join("dev")).unwrap();
    let mem = File::create(root.path().join("dev/mem")).unwrap();
    mem.set_len(DE10_CHIP_ID_ADDRESS + 0x1000).unwrap();
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    mem.write_all_at(&bytes, DE10_CHIP_ID_ADDRESS).unwrap();
    root
  }

  fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    File::create(path)
      .unwrap()
      .write_all(text.as_bytes())
      .unwrap();
  }

  #[test]
  fn reads_the_chip_id_through_a_mapping() {
    let root = root([1, 0x89ab_cdef, 0x0123_4567, 1], DE10_COMPATIBLE);
    write(
      root.path(),
      "sys/class/fpga_manager/fpga0/state",
      "operating\n",
    );
    write(
      root.path(),
      "sys/class/fpga_bridge/br0/name",
      "lwhps2fpga\n",
    );
    write(root.path(), "sys/class/fpga_bridge/br0/state", "enabled\n");
    let chip_id = Reader::new().root(root.path()).read().unwrap();
    assert_eq!(chip_id, ChipId::new(0x0123_4567_89ab_cdef));
    assert_eq!(chip_id.to_string(), "0123456789abcdef");
  }

  #[test]
  fn refuses_other_platforms_and_unconfigured_fpgas() {
    let words = [1, 0x89ab_cdef, 0x0123_4567, 1];
    let other = root(words, b"nvidia,p3768-0000+p3767-0005\0nvidia,tegra234\0");
    assert!(matches!(
      Reader::new().root(other.path()).read(),
      Err(Error::NotCycloneV)
    ));

    let unconfigured = root(words, DE10_COMPATIBLE);
    write(
      unconfigured.path(),
      "sys/class/fpga_manager/fpga0/state",
      "power off\n",
    );
    assert!(matches!(
      Reader::new().root(unconfigured.path()).read(),
      Err(Error::FpgaNotConfigured(_))
    ));

    let bridge_off = root(words, DE10_COMPATIBLE);
    write(
      bridge_off.path(),
      "sys/class/fpga_bridge/br0/name",
      "lwhps2fpga\n",
    );
    write(
      bridge_off.path(),
      "sys/class/fpga_bridge/br0/state",
      "disabled\n",
    );
    assert!(matches!(
      Reader::new().root(bridge_off.path()).read(),
      Err(Error::FpgaNotConfigured(_))
    ));
  }

  #[test]
  fn requires_the_wrapper_and_a_stable_value() {
    let no_wrapper = root([0, 0, 0, 0], DE10_COMPATIBLE);
    assert!(matches!(
      Reader::new().root(no_wrapper.path()).read(),
      Err(Error::WrapperNotFound(0))
    ));
    let zero = root([1, 0, 0, 1], DE10_COMPATIBLE);
    assert!(matches!(
      Reader::new().root(zero.path()).read(),
      Err(Error::Unstable)
    ));
    assert!(matches!(
      Reader::new()
        .root(zero.path())
        .address(DE10_CHIP_ID_ADDRESS + 2)
        .read(),
      Err(Error::InvalidAddress(_))
    ));
  }

  /// Registers whose `data_valid` rises after a number of polls, and whose ID changes between
  /// reads when `drift` is set.
  struct Fake {
    polls_until_valid: Cell<u32>,
    drift: bool,
    reads: Cell<u32>,
  }

  impl Registers for Fake {
    fn read(&self, word: usize) -> u32 {
      match word {
        VALID_WORD => {
          let remaining = self.polls_until_valid.get();
          self.polls_until_valid.set(remaining.saturating_sub(1));
          u32::from(remaining == 0)
        }
        LOW_WORD => {
          self.reads.set(self.reads.get() + 1);
          if self.drift { self.reads.get() } else { 0x1234 }
        }
        HIGH_WORD => 0,
        _ => WRAPPER_VERSION,
      }
    }
  }

  #[test]
  fn waits_for_data_valid() {
    let late = Fake {
      polls_until_valid: Cell::new(5),
      drift: false,
      reads: Cell::new(0),
    };
    assert_eq!(read_registers(&late).unwrap(), ChipId::new(0x1234));
    let never = Fake {
      polls_until_valid: Cell::new(u32::MAX),
      drift: false,
      reads: Cell::new(0),
    };
    assert!(matches!(read_registers(&never), Err(Error::NotReady)));
    let drifting = Fake {
      polls_until_valid: Cell::new(0),
      drift: true,
      reads: Cell::new(0),
    };
    assert!(matches!(read_registers(&drifting), Err(Error::Unstable)));
  }

  #[test]
  fn chip_id_text_round_trips() {
    assert_eq!(
      "0123456789ABCDEF".parse::<ChipId>().unwrap(),
      ChipId::new(0x0123_4567_89ab_cdef)
    );
    assert_eq!(ChipId::new(0x1f).to_string(), "000000000000001f");
    for text in [
      "",
      "0123456789abcde",
      "0123456789abcdef0",
      "+123456789abcdef",
      "0123456789abcdeg",
    ] {
      assert!(text.parse::<ChipId>().is_err(), "{text}");
    }
  }
}
