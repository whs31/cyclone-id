//! `cyclone-id`: prints this DE10-Nano's Cyclone V chip ID, for provisioning and diagnostics.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: cyclone-id [--address PHYS_ADDR]

Prints the factory-unique 64-bit chip ID of this DE10-Nano's Cyclone V FPGA as 16 hex
digits, read from the ALTCHIP_ID wrapper of the QuaSAR FPGA image (default address
0xff200500). Needs root for /dev/mem.

The output is the --source of `gkt device-id` for licenses bound to this board.";

fn parse_address(text: &str) -> Option<u64> {
  match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
    Some(hex) => u64::from_str_radix(hex, 16).ok(),
    None => text.parse().ok(),
  }
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let mut reader = cyclone_id::Reader::new();
  match args
    .iter()
    .map(String::as_str)
    .collect::<Vec<_>>()
    .as_slice()
  {
    [] => {}
    ["-h" | "--help"] => {
      println!("{USAGE}");
      return ExitCode::SUCCESS;
    }
    ["-V" | "--version"] => {
      println!("cyclone-id {}", env!("CARGO_PKG_VERSION"));
      return ExitCode::SUCCESS;
    }
    ["--address", address] => match parse_address(address) {
      Some(address) => reader = reader.address(address),
      None => {
        eprintln!("cyclone-id: invalid address: {address}");
        return ExitCode::from(2);
      }
    },
    _ => {
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    }
  }

  match reader.read() {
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
