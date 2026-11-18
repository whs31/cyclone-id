//! `cyclone-id`: prints this DE10-Nano's Cyclone V chip ID, for provisioning and diagnostics.

use std::{num::ParseIntError, process::ExitCode};

use clap::Parser;
use cyclone_id::{DE10_CHIP_ID_ADDRESS, Reader};

/// Prints this DE10-Nano's 64-bit Cyclone V chip ID as 16 hex digits.
///
/// Reads the QuaSAR FPGA image's ALTCHIP_ID wrapper through /dev/mem (requires root).
/// Use the output with `gkt device-id --source` for licenses bound to this board.
#[derive(Parser)]
#[command(name = "cyclone-id", version)]
struct Args {
  /// Physical address in decimal or 0x-prefixed hex [default: 0xff200500].
  #[arg(long, value_name = "PHYS_ADDR", value_parser = parse_address)]
  address: Option<u64>,
}

fn parse_address(text: &str) -> Result<u64, ParseIntError> {
  match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
    Some(hex) => u64::from_str_radix(hex, 16),
    None => text.parse(),
  }
}

fn main() -> ExitCode {
  let address = Args::parse().address.unwrap_or(DE10_CHIP_ID_ADDRESS);
  match Reader::new().address(address).read() {
    Ok(chip_id) => {
      println!("{chip_id}");
      ExitCode::SUCCESS
    }
    Err(error) => {
      eprintln!("cyclone-id: {error}");
      ExitCode::FAILURE
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn accepts_decimal_and_hex_addresses() {
    for address in ["256", "0x100", "0X100"] {
      let args = Args::try_parse_from(["cyclone-id", "--address", address]).unwrap();
      assert_eq!(args.address, Some(256));
    }
    assert!(Args::try_parse_from(["cyclone-id", "--address", "0xxyz"]).is_err());
  }
}
