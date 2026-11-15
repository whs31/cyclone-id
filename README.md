# cyclone-id

Reads the factory-unique 64-bit chip ID of the DE10-Nano's Cyclone V FPGA.

The Cyclone V HPS has no register holding a unique ID. The QuaSAR FPGA image
(`fpga/DE10/ip/chip_id`) exposes the `ALTCHIP_ID` primitive through a read-only
Avalon wrapper on the lightweight HPS-to-FPGA bridge at `0xff200500`:

| Word | Contents |
|-----:|----------|
| 0 | bit 0: `data_valid` |
| 1 | chip ID bits 31..0 |
| 2 | chip ID bits 63..32 |
| 3 | wrapper version, `1` |

The ID belongs to the silicon: a file system copied to another DE10 reads that
board's ID, not the original one. It is the hardware identity that QuaSAR
licenses bind the DE10 to.

## Library

```toml
cyclone_id = { version = "0.1", registry = "whs31" }
```

```rust
let chip_id = cyclone_id::read()?; // needs root for /dev/mem
let source = chip_id.to_string();  // 16 lowercase hex digits
```

Services must read the ID in-process with this crate. Calling the
`cyclone-id` binary, or reading its output from a file, lets anyone with root
replace it with one that prints a copied ID.

Before touching the bridge, the reader checks that the device tree names a
Cyclone V, that the FPGA manager (where the kernel has one) reports
`operating`, and that the lightweight bridge is not disabled; reading an
unconfigured bridge faults or hangs the bus. It then requires wrapper version
1, waits up to 20 ms for `data_valid`, and accepts only a stable, non-zero ID.

## CLI

The `cyclone-id` Debian package (armhf) installs `/usr/sbin/cyclone-id` for
provisioning and diagnostics:

```sh
sudo cyclone-id                 # 0123456789abcdef
sudo cyclone-id --address 0xff200500
```

Its output is the `--source` of gatekeep's device-ID derivation:

```sh
gkt device-id --application-id APP-UUID --source "$(ssh root@de10 cyclone-id)"
```

## Publishing

CI (shared `devops/ci` templates) checks formatting, Clippy and tests on the
host, cross-builds for armv7 and packages `cyclone-id_<version>_armhf.deb`. A
tag equal to the crate version (`0.1.0`) publishes the .deb to the `whs31`
Debian repository and the `cyclone_id` crate to the `whs31` Cargo registry.
