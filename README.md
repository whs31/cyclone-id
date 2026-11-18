### `cyclone-id`

Reads the DE10-Nano's 64-bit Cyclone V chip ID from the QuaSAR FPGA image's
`ALTCHIP_ID` wrapper at `0xff200500`. Reading `/dev/mem` requires root.

```toml
cyclone_id = { version = "0.2", registry = "whs31" }
```

Services use `cyclone_id::read()` in-process. The ID formats as 16 lowercase
hex digits for `gkt device-id --source`.

The default `cli` feature enables the binary and the `std` feature. For the
Linux library alone, set `default-features = false, features = ["std"]` in your
dependency. With `default-features = false` and no features enabled, `ChipId`
supports construction, parsing, and formatting in `no_std` builds.

The armhf Debian package installs `/usr/sbin/cyclone-id` for provisioning
and diagnostics. Use `sudo cyclone-id` or pass `--address` for another image.

