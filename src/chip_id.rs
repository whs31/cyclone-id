use core::{fmt, str::FromStr};

use crate::{Error, Result};

/// A Cyclone V die's 64-bit chip ID.
///
/// Displays as 16 lowercase hex digits for `gkt device-id --source`.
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

#[cfg(test)]
mod tests {
  use std::string::ToString;

  use super::*;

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
