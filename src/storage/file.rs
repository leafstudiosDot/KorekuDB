// KorekuDB - an independent relational database engine written in Rust.
// Copyright (C) 2027 leafstudiosDot
//
// SPDX-License-Identifier: AGPL-3.0-only
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, version 3 of the License only.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Synchronous single-file storage container for KorekuDB.
//!
//! A [`StorageFile`] is one page-oriented storage file in format version 1.0:
//! a validated [`DatabaseHeader`] followed by zero or more fixed-size
//! [`Page`]s. See `docs/storage-format.md` for the format specification and
//! ADR-0008 for the durability semantics.
//!
//! **Durability note:** without WAL (M2), direct page allocation/writes are
//! not transactional, not atomic across pages, and not crash-recoverable.
//! Callers must call [`StorageFile::sync`] to make prior writes durable; any
//! failure leaves the file as-is (never silently repaired or truncated).

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

use super::header::DatabaseHeader;
use super::page::Page;
use super::{HEADER_SIZE, PAGE_SIZE};

/// Largest offset accepted for seeking, matching the portable signed 64-bit
/// file offset range used by common operating systems.
const MAX_SEEKABLE_OFFSET: u64 = i64::MAX as u64;

/// A synchronous, single-file KorekuDB page container.
///
/// The file is opened read/write and owns one validated header plus a
/// contiguous range of allocated pages numbered `0..page_count()`. Exclusive
/// access by one handle is assumed (see ADR-0008).
#[derive(Debug)]
pub struct StorageFile {
    file: File,
    path: PathBuf,
    header: DatabaseHeader,
    page_count: u64,
}

impl StorageFile {
    /// Creates a new storage file at `path` with the given database identifier.
    ///
    /// Creation uses create-new semantics: if `path` already exists, the
    /// existing file is left untouched and [`Error::FileAlreadyExists`] is
    /// returned. The identifier must not be all zeroes
    /// ([`Error::Header`]`(HeaderError::InvalidDatabaseId)`), which is checked
    /// before the file is created.
    ///
    /// The encoded header is written and synchronized before returning. If a
    /// write or sync fails, the error is returned; a partially created file may
    /// remain on disk for the caller to inspect or remove.
    pub fn create(path: impl AsRef<Path>, database_id: [u8; 16]) -> Result<Self> {
        let path = path.as_ref();
        let header = DatabaseHeader::new(database_id).map_err(Error::Header)?;

        let mut file = match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(file) => file,
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Error::FileAlreadyExists {
                    path: path.to_path_buf(),
                });
            }
            Err(source) => return Err(Error::io("create storage file", path, source)),
        };

        let encoded_header = header.encode();
        file.write_all(&encoded_header)
            .map_err(|source| Error::io("write database header", path, source))?;
        file.sync_all()
            .map_err(|source| Error::io("sync database header", path, source))?;

        Ok(Self {
            file,
            path: path.to_path_buf(),
            header,
            page_count: 0,
        })
    }

    /// Opens and validates an existing storage file.
    ///
    /// The file must be readable and writable and is validated as described in
    /// `docs/storage-format.md` §5: minimum length, header decode/validation,
    /// and data-section length divisibility. Corrupt or mis-sized files are
    /// rejected exactly as found; they are never truncated or repaired.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|source| Error::io("open storage file", path, source))?;

        let file_len = file
            .metadata()
            .map_err(|source| Error::io("read storage file metadata", path, source))?
            .len();

        let default_header_size = to_u64(HEADER_SIZE, "header size conversion")?;
        let default_page_size = to_u64(PAGE_SIZE, "page size conversion")?;
        if file_len < default_header_size {
            return Err(invalid_file_length(
                path,
                file_len,
                default_header_size,
                default_page_size,
            ));
        }

        let mut header_bytes = [0u8; HEADER_SIZE];
        file.read_exact(&mut header_bytes)
            .map_err(|source| Error::io("read database header", path, source))?;
        let header = DatabaseHeader::decode(&header_bytes).map_err(Error::Header)?;

        let header_size = to_u64(header.header_size(), "header size conversion")?;
        let page_size = to_u64(header.page_size(), "page size conversion")?;

        // A valid header always declares non-zero page size; checked_sub/div
        // keep this path free of panicking arithmetic regardless.
        let data_len = file_len
            .checked_sub(header_size)
            .ok_or_else(|| invalid_file_length(path, file_len, header_size, page_size))?;
        if page_size == 0 || data_len % page_size != 0 {
            return Err(invalid_file_length(path, file_len, header_size, page_size));
        }
        let page_count = data_len
            .checked_div(page_size)
            .ok_or_else(|| invalid_file_length(path, file_len, header_size, page_size))?;

        Ok(Self {
            file,
            path: path.to_path_buf(),
            header,
            page_count,
        })
    }

    /// Returns the validated header.
    pub fn header(&self) -> &DatabaseHeader {
        &self.header
    }

    /// Returns the path this file was opened or created at.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the file's data page size in bytes.
    pub fn page_size(&self) -> usize {
        self.header.page_size()
    }

    /// Returns the file's header size in bytes.
    pub fn header_size(&self) -> usize {
        self.header.header_size()
    }

    /// Returns the number of allocated pages (valid page IDs are
    /// `0..page_count()`).
    pub fn page_count(&self) -> u64 {
        self.page_count
    }

    /// Allocates a new zero-filled page by appending it to the file.
    ///
    /// Returns the new page identifier. Allocation writes a full zeroed page
    /// at the end of the file but does not synchronize the file; call
    /// [`StorageFile::sync`] when durability is required.
    pub fn allocate_page(&mut self) -> Result<u64> {
        let page_id = self.page_count;
        let next_page_count = self
            .page_count
            .checked_add(1)
            .ok_or(Error::ArithmeticOverflow {
                context: "page count increment",
            })?;
        let offset = self.page_offset(page_id)?;
        let zeroes = [0u8; PAGE_SIZE];

        let path = &self.path;
        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|source| Error::io("seek while allocating page", path, source))?;
        self.file
            .write_all(&zeroes)
            .map_err(|source| Error::io("allocate zeroed page", path, source))?;

        // Update the in-memory count only after the page was fully written.
        self.page_count = next_page_count;
        Ok(page_id)
    }

    /// Reads an allocated page.
    ///
    /// Returns [`Error::InvalidPageId`] without performing I/O if `page_id` is
    /// greater than or equal to [`StorageFile::page_count`].
    pub fn read_page(&mut self, page_id: u64) -> Result<Page> {
        self.validate_page_id(page_id)?;
        let offset = self.page_offset(page_id)?;
        let mut bytes = [0u8; PAGE_SIZE];

        let path = &self.path;
        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|source| Error::io("seek while reading page", path, source))?;
        self.file
            .read_exact(&mut bytes)
            .map_err(|source| Error::io("read page", path, source))?;

        Page::from_bytes(&bytes)
    }

    /// Overwrites an allocated page with `page`.
    ///
    /// Returns [`Error::InvalidPageId`] without performing I/O if `page_id` is
    /// out of range. The write is not synchronized implicitly.
    pub fn write_page(&mut self, page_id: u64, page: &Page) -> Result<()> {
        self.validate_page_id(page_id)?;
        let offset = self.page_offset(page_id)?;

        let path = &self.path;
        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|source| Error::io("seek while writing page", path, source))?;
        self.file
            .write_all(page.as_bytes())
            .map_err(|source| Error::io("write page", path, source))?;

        Ok(())
    }

    /// Synchronizes all file data and metadata to the storage device.
    ///
    /// Failures are returned to the caller. Only successful completion of this
    /// operation marks prior writes as durably persisted by this API.
    pub fn sync(&self) -> Result<()> {
        self.file
            .sync_all()
            .map_err(|source| Error::io("sync storage file", &self.path, source))
    }

    fn validate_page_id(&self, page_id: u64) -> Result<()> {
        if page_id >= self.page_count {
            return Err(Error::InvalidPageId {
                page_id,
                page_count: self.page_count,
            });
        }
        Ok(())
    }

    /// Computes the file offset of a page with checked arithmetic.
    ///
    /// Bounds against `page_count` are enforced separately by
    /// `validate_page_id`; this function also guards against overflow and
    /// offsets beyond the maximum seekable file position.
    fn page_offset(&self, page_id: u64) -> Result<u64> {
        let header_size = to_u64(self.header_size(), "header size conversion")?;
        let page_size = to_u64(self.page_size(), "page size conversion")?;
        checked_page_offset(page_id, header_size, page_size)
    }
}

fn to_u64(value: usize, context: &'static str) -> Result<u64> {
    u64::try_from(value).map_err(|_| Error::ArithmeticOverflow { context })
}

fn invalid_file_length(path: &Path, actual: u64, header_size: u64, page_size: u64) -> Error {
    Error::InvalidFileLength {
        path: path.to_path_buf(),
        actual,
        header_size,
        page_size,
    }
}

/// Computes `header_size + page_id * page_size` and verifies that the complete
/// page lies within the maximum seekable file offset, using checked arithmetic
/// throughout.
fn checked_page_offset(page_id: u64, header_size: u64, page_size: u64) -> Result<u64> {
    let relative = page_id
        .checked_mul(page_size)
        .ok_or(Error::ArithmeticOverflow {
            context: "page offset multiplication",
        })?;
    let start = header_size
        .checked_add(relative)
        .ok_or(Error::ArithmeticOverflow {
            context: "page offset addition",
        })?;
    let end = start
        .checked_add(page_size)
        .ok_or(Error::ArithmeticOverflow {
            context: "page end offset",
        })?;
    if end > MAX_SEEKABLE_OFFSET {
        return Err(Error::ArithmeticOverflow {
            context: "page offset beyond maximum seekable file offset",
        });
    }

    Ok(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_documented_page_offsets() {
        assert_eq!(checked_page_offset(0, 4096, 4096).ok(), Some(4096));
        assert_eq!(checked_page_offset(1, 4096, 4096).ok(), Some(8192));
        assert_eq!(checked_page_offset(2, 4096, 4096).ok(), Some(12288));
    }

    #[test]
    fn offsets_are_independent_format_properties() {
        // Header size and page size are separate properties: the formula uses
        // both declared values rather than assuming they are equal.
        assert_eq!(checked_page_offset(3, 8192, 4096).ok(), Some(8192 + 12288));
        assert_eq!(checked_page_offset(1, 512, 8192).ok(), Some(8704));
    }

    #[test]
    fn rejects_overflow_in_page_multiplication() {
        assert!(matches!(
            checked_page_offset(u64::MAX, 4096, 4096),
            Err(Error::ArithmeticOverflow {
                context: "page offset multiplication"
            })
        ));
    }

    #[test]
    fn rejects_overflow_in_header_addition() {
        assert!(matches!(
            checked_page_offset(1, u64::MAX, 4096),
            Err(Error::ArithmeticOverflow {
                context: "page offset addition"
            })
        ));
    }

    #[test]
    fn rejects_overflow_in_page_end_offset() {
        // `start` succeeds at u64::MAX, but adding one page overflows.
        assert!(matches!(
            checked_page_offset(0, u64::MAX, 4096),
            Err(Error::ArithmeticOverflow {
                context: "page end offset"
            })
        ));
    }

    #[test]
    fn rejects_page_extending_beyond_seekable_range() {
        // First page whose end offset exceeds i64::MAX.
        let page_size = 4096u64;
        let page_id = (MAX_SEEKABLE_OFFSET / page_size) + 1;

        assert!(matches!(
            checked_page_offset(page_id, 0, page_size),
            Err(Error::ArithmeticOverflow {
                context: "page offset beyond maximum seekable file offset"
            })
        ));
    }
}
