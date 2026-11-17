use std::{
  fs::OpenOptions,
  os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
  path::Path,
  ptr::NonNull,
};

use crate::{Error, Result};

/// 32-bit register reads, by word index from the mapped address.
pub(crate) trait Registers {
  fn read(&self, word: usize) -> u32;
}

/// A read-only mapping of physical memory through `/dev/mem`.
pub(crate) struct DevMem {
  ptr: NonNull<u8>,
  mapped_len: usize,
  data_offset: usize,
  words: usize,
}

impl DevMem {
  /// Maps `words` 32-bit registers starting at the 4-byte aligned `address`.
  pub(crate) fn map(device: &Path, address: u64, words: usize) -> Result<Self> {
    if !address.is_multiple_of(4) || words == 0 {
      return Err(Error::InvalidAddress(address));
    }
    let file = OpenOptions::new()
      .read(true)
      .custom_flags(libc::O_SYNC)
      .open(device)
      .map_err(|source| Error::Io {
        context: format!("cannot open {}", device.display()),
        source,
      })?;

    // SAFETY: sysconf has no preconditions.
    let page_size = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) })
      .ok()
      .filter(|size| size.is_power_of_two())
      .ok_or(Error::InvalidAddress(address))?;
    let page_mask = page_size as u64 - 1;
    let aligned = address & !page_mask;
    let data_offset = (address & page_mask) as usize;
    let mapped_len = (data_offset + words * 4).div_ceil(page_size) * page_size;
    let offset = libc::off64_t::try_from(aligned).map_err(|_| Error::InvalidAddress(address))?;

    // SAFETY: a fresh read-only shared mapping of an open file descriptor; the result is checked
    // and the mapping is owned (and unmapped) by the returned value.
    let raw = unsafe {
      libc::mmap64(
        std::ptr::null_mut(),
        mapped_len,
        libc::PROT_READ,
        libc::MAP_SHARED,
        file.as_raw_fd(),
        offset,
      )
    };
    if raw == libc::MAP_FAILED {
      return Err(Error::Io {
        context: format!("cannot map {address:#x} from {}", device.display()),
        source: std::io::Error::last_os_error(),
      });
    }
    let ptr = NonNull::new(raw.cast::<u8>()).ok_or(Error::InvalidAddress(address))?;
    Ok(Self {
      ptr,
      mapped_len,
      data_offset,
      words,
    })
  }
}

impl Registers for DevMem {
  fn read(&self, word: usize) -> u32 {
    assert!(word < self.words, "register {word} is outside the mapping");
    // SAFETY: the word lies inside the mapping (checked above), is 4-byte aligned (the address
    // and page offsets are), and device registers must be read with volatile loads.
    unsafe {
      self
        .ptr
        .as_ptr()
        .add(self.data_offset + word * 4)
        .cast::<u32>()
        .read_volatile()
    }
  }
}

impl Drop for DevMem {
  fn drop(&mut self) {
    // SAFETY: unmaps exactly the region `map` created; nothing borrows it past `self`.
    unsafe {
      libc::munmap(self.ptr.as_ptr().cast(), self.mapped_len);
    }
  }
}
