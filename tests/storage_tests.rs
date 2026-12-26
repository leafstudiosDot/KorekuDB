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

#![forbid(unsafe_code)]

//! Integration tests for the M1 storage foundation.
//!
//! Every test uses an isolated temporary directory (RAII-cleaned) and covers
//! the file-level requirements of M1 plus header rejection cases written with
//! correctly resealed checksums.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use korekudb_core::{
    DATABASE_MAGIC, DatabaseHeader, Error, FORMAT_VERSION_MAJOR, FORMAT_VERSION_MINOR, HEADER_SIZE,
    HeaderError, PAGE_SIZE, Page, SUPPORTED_FEATURE_FLAGS, StorageFile,
};

// Header offsets used to craft rejected files (see docs/storage-format.md).
const MAJOR_VERSION_OFFSET: usize = 8;
const MINOR_VERSION_OFFSET: usize = 10;
const HEADER_SIZE_OFFSET: usize = 12;
const PAGE_SIZE_OFFSET: usize = 16;
const FEATURE_FLAGS_OFFSET: usize = 20;
const DATABASE_ID_OFFSET: usize = 24;
const CHECKSUM_OFFSET: usize = 40;
const CHECKSUM_SIZE: usize = 4;

static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

/// Isolated temporary directory that is removed when dropped (including on
/// test panic). Directory names combine process id, counter, and timestamp so
/// parallel test processes cannot collide.
struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new() -> Self {
        let counter = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "korekudb-m1-test-{}-{counter}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create isolated test directory");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        // Best-effort cleanup of the isolated temp directory only.
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn test_database_id() -> [u8; 16] {
    [
        0x4B, 0x4F, 0x52, 0x45, 0x4B, 0x55, 0x44, 0x42, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70,
        0x80,
    ]
}

fn other_database_id() -> [u8; 16] {
    [0xA5; 16]
}

fn test_page(seed: u8) -> Page {
    let mut page = Page::zeroed();
    for (index, byte) in page.as_bytes_mut().iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(37).wrapping_add(seed);
    }
    page
}

fn file_len(path: &Path) -> u64 {
    fs::metadata(path).expect("read file metadata").len()
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Recomputes the header checksum after a deliberate field modification so the
/// file is rejected for its semantic content rather than for checksum mismatch.
fn reseal_header(bytes: &mut [u8]) {
    bytes[CHECKSUM_OFFSET..CHECKSUM_OFFSET + CHECKSUM_SIZE].fill(0);
    let checksum = crc32(bytes);
    bytes[CHECKSUM_OFFSET..CHECKSUM_OFFSET + CHECKSUM_SIZE]
        .copy_from_slice(&checksum.to_le_bytes());
}

fn valid_header_bytes() -> [u8; HEADER_SIZE] {
    DatabaseHeader::new(test_database_id())
        .expect("test database id is non-zero")
        .encode()
}

/// Writes a raw file from a modified, correctly resealed header and returns
/// its path.
fn write_raw_header_file(dir: &TestDir, name: &str, modify: impl FnOnce(&mut [u8])) -> PathBuf {
    let path = dir.file(name);
    let mut bytes = valid_header_bytes();
    modify(&mut bytes);
    reseal_header(&mut bytes);
    fs::write(&path, bytes).expect("write raw header test file");
    path
}

fn assert_open_error(path: &Path, predicate: impl FnOnce(&Error) -> bool) -> Error {
    match StorageFile::open(path) {
        Ok(_) => panic!("expected open to reject {}", path.display()),
        Err(error) => {
            assert!(predicate(&error), "unexpected error: {error}");
            error
        }
    }
}

#[test]
fn creates_database_file_with_valid_header() {
    let dir = TestDir::new();
    let path = dir.file("create.db");
    let id = test_database_id();

    let storage = StorageFile::create(&path, id).expect("create storage file");

    assert_eq!(storage.path(), path.as_path());
    assert_eq!(storage.header().database_id(), &id);
    assert_eq!(
        storage.header().format_version(),
        (FORMAT_VERSION_MAJOR, FORMAT_VERSION_MINOR)
    );
    assert_eq!(storage.header().feature_flags(), SUPPORTED_FEATURE_FLAGS);
    assert_eq!(storage.header_size(), HEADER_SIZE);
    assert_eq!(storage.page_size(), PAGE_SIZE);
    assert_eq!(storage.page_count(), 0);

    drop(storage);

    let bytes = fs::read(&path).expect("read created file");
    assert_eq!(bytes.len(), HEADER_SIZE);
    assert_eq!(&bytes[..DATABASE_MAGIC.len()], &DATABASE_MAGIC);
    assert_eq!(file_len(&path), HEADER_SIZE as u64);

    let on_disk = DatabaseHeader::decode(&bytes).expect("decode on-disk header");
    assert_eq!(on_disk.database_id(), &id);
    assert_eq!(
        on_disk.format_version(),
        (FORMAT_VERSION_MAJOR, FORMAT_VERSION_MINOR)
    );
}

#[test]
fn create_rejects_zero_database_id_without_creating_a_file() {
    let dir = TestDir::new();
    let path = dir.file("zero-id.db");

    let result = StorageFile::create(&path, [0u8; 16]);

    assert!(matches!(
        result,
        Err(Error::Header(HeaderError::InvalidDatabaseId))
    ));
    assert!(!path.exists());
}

#[test]
fn create_refuses_to_overwrite_existing_files() {
    let dir = TestDir::new();

    // An unrelated existing file must be left byte-for-byte intact.
    let user_file = dir.file("existing.txt");
    let sentinel = b"user data that must not be overwritten";
    fs::write(&user_file, sentinel).expect("write sentinel file");
    let result = StorageFile::create(&user_file, test_database_id());
    match result {
        Err(Error::FileAlreadyExists { path }) => assert_eq!(path, user_file),
        other => panic!("expected FileAlreadyExists, got {other:?}"),
    }
    assert_eq!(fs::read(&user_file).expect("read sentinel"), sentinel);

    // An existing KorekuDB file must also not be replaced, even with another ID.
    let db_file = dir.file("existing.db");
    let original = StorageFile::create(&db_file, test_database_id()).expect("create database");
    drop(original);
    let original_bytes = fs::read(&db_file).expect("read original database");

    let result = StorageFile::create(&db_file, other_database_id());
    match result {
        Err(Error::FileAlreadyExists { path }) => assert_eq!(path, db_file),
        other => panic!("expected FileAlreadyExists, got {other:?}"),
    }
    assert_eq!(
        fs::read(&db_file).expect("read database after refusal"),
        original_bytes
    );
}

#[test]
fn reopens_created_database_and_preserves_header() {
    let dir = TestDir::new();
    let path = dir.file("reopen.db");
    let id = test_database_id();

    let created_header = {
        let storage = StorageFile::create(&path, id).expect("create database");
        storage.header().clone()
    };

    let reopened = StorageFile::open(&path).expect("reopen database");

    assert_eq!(reopened.header(), &created_header);
    assert_eq!(reopened.header().database_id(), &id);
    assert_eq!(reopened.page_count(), 0);
    assert_eq!(reopened.path(), path.as_path());
    assert_eq!(file_len(&path), HEADER_SIZE as u64);
}

#[test]
fn open_rejects_short_and_non_koreku_files_without_modifying_them() {
    let dir = TestDir::new();

    // Shorter than the header: rejected before header decoding.
    let short = dir.file("short.bin");
    fs::write(&short, b"not a database").expect("write short file");
    assert_open_error(&short, |error| {
        matches!(
            error,
            Error::InvalidFileLength {
                actual: 14,
                header_size,
                page_size,
                ..
            } if *header_size == HEADER_SIZE as u64 && *page_size == PAGE_SIZE as u64
        )
    });
    assert_eq!(
        fs::read(&short).expect("read short file"),
        b"not a database"
    );

    // Empty file.
    let empty = dir.file("empty.bin");
    fs::write(&empty, b"").expect("write empty file");
    assert_open_error(&empty, |error| {
        matches!(error, Error::InvalidFileLength { actual: 0, .. })
    });
    assert_eq!(file_len(&empty), 0);

    // Header-sized garbage with an invalid magic identifier.
    let garbage = dir.file("garbage.bin");
    fs::write(&garbage, vec![0xABu8; HEADER_SIZE]).expect("write garbage file");
    assert_open_error(&garbage, |error| {
        matches!(error, Error::Header(HeaderError::InvalidMagic))
    });
    assert_eq!(file_len(&garbage), HEADER_SIZE as u64);

    // A valid header with one corrupted payload byte must be reported as a
    // checksum mismatch and left unmodified.
    let corrupted = dir.file("corrupted.db");
    let mut bytes = valid_header_bytes();
    bytes[DATABASE_ID_OFFSET] ^= 0x01;
    fs::write(&corrupted, bytes).expect("write checksum-corrupted file");
    assert_open_error(&corrupted, |error| {
        matches!(error, Error::Header(HeaderError::ChecksumMismatch { .. }))
    });
    assert_eq!(
        fs::read(&corrupted).expect("read checksum-corrupted file"),
        bytes
    );
}

#[test]
fn open_rejects_unsupported_or_invalid_header_fields() {
    let dir = TestDir::new();

    type ErrorPredicate = fn(&Error) -> bool;

    let cases: Vec<(PathBuf, ErrorPredicate)> = vec![
        (
            write_raw_header_file(&dir, "unsupported-major.db", |bytes| {
                bytes[MAJOR_VERSION_OFFSET..MAJOR_VERSION_OFFSET + 2]
                    .copy_from_slice(&2u16.to_le_bytes());
            }),
            |error| {
                matches!(
                    error,
                    Error::Header(HeaderError::UnsupportedMajorVersion {
                        found: 2,
                        supported: 1
                    })
                )
            },
        ),
        (
            write_raw_header_file(&dir, "unsupported-minor.db", |bytes| {
                bytes[MINOR_VERSION_OFFSET..MINOR_VERSION_OFFSET + 2]
                    .copy_from_slice(&1u16.to_le_bytes());
            }),
            |error| {
                matches!(
                    error,
                    Error::Header(HeaderError::UnsupportedMinorVersion {
                        found: 1,
                        supported: 0
                    })
                )
            },
        ),
        (
            write_raw_header_file(&dir, "invalid-header-size.db", |bytes| {
                bytes[HEADER_SIZE_OFFSET..HEADER_SIZE_OFFSET + 4]
                    .copy_from_slice(&2048u32.to_le_bytes());
            }),
            |error| {
                matches!(
                    error,
                    Error::Header(HeaderError::InvalidHeaderSize {
                        found: 2048,
                        expected
                    }) if *expected == HEADER_SIZE as u32
                )
            },
        ),
        (
            write_raw_header_file(&dir, "invalid-page-size.db", |bytes| {
                bytes[PAGE_SIZE_OFFSET..PAGE_SIZE_OFFSET + 4]
                    .copy_from_slice(&8192u32.to_le_bytes());
            }),
            |error| {
                matches!(
                    error,
                    Error::Header(HeaderError::InvalidPageSize {
                        found: 8192,
                        expected
                    }) if *expected == PAGE_SIZE as u32
                )
            },
        ),
        (
            write_raw_header_file(&dir, "unknown-flags.db", |bytes| {
                bytes[FEATURE_FLAGS_OFFSET..FEATURE_FLAGS_OFFSET + 4]
                    .copy_from_slice(&1u32.to_le_bytes());
            }),
            |error| {
                matches!(
                    error,
                    Error::Header(HeaderError::UnsupportedFeatureFlags(1))
                )
            },
        ),
        (
            write_raw_header_file(&dir, "zero-id.db", |bytes| {
                bytes[DATABASE_ID_OFFSET..DATABASE_ID_OFFSET + 16].fill(0);
            }),
            |error| matches!(error, Error::Header(HeaderError::InvalidDatabaseId)),
        ),
        (
            write_raw_header_file(&dir, "reserved.db", |bytes| {
                bytes[100] = 0x7F;
            }),
            |error| {
                matches!(
                    error,
                    Error::Header(HeaderError::NonZeroReservedByte { offset: 100 })
                )
            },
        ),
    ];

    for (path, predicate) in cases {
        let before = fs::read(&path).expect("read crafted file");
        assert_open_error(&path, predicate);
        assert_eq!(
            fs::read(&path).expect("read crafted file after rejection"),
            before,
            "open must not modify rejected file {}",
            path.display()
        );
    }
}

#[test]
fn allocates_zeroed_pages_sequentially() {
    let dir = TestDir::new();
    let path = dir.file("allocate.db");
    let mut storage = StorageFile::create(&path, test_database_id()).expect("create database");

    for expected_id in 0..3u64 {
        let page_id = storage.allocate_page().expect("allocate page");
        assert_eq!(page_id, expected_id);
        assert_eq!(storage.page_count(), expected_id + 1);
        assert_eq!(
            file_len(&path),
            HEADER_SIZE as u64 + (expected_id + 1) * PAGE_SIZE as u64
        );
        let page = storage.read_page(page_id).expect("read allocated page");
        assert_eq!(page, Page::zeroed());
    }

    storage.sync().expect("sync allocated pages");
    drop(storage);

    let mut reopened = StorageFile::open(&path).expect("reopen database");
    assert_eq!(reopened.page_count(), 3);
    assert_eq!(file_len(&path), HEADER_SIZE as u64 + 3 * PAGE_SIZE as u64);
    for page_id in 0..3u64 {
        assert_eq!(
            reopened.read_page(page_id).expect("read persisted page"),
            Page::zeroed()
        );
    }
}

#[test]
fn reads_and_writes_allocated_pages() {
    let dir = TestDir::new();
    let path = dir.file("pages.db");
    let mut storage = StorageFile::create(&path, test_database_id()).expect("create database");
    assert_eq!(storage.allocate_page().expect("allocate page 0"), 0);
    assert_eq!(storage.allocate_page().expect("allocate page 1"), 1);
    assert_eq!(storage.allocate_page().expect("allocate page 2"), 2);

    let mut first = Page::zeroed();
    first.as_bytes_mut()[0] = 0xDE;
    first.as_bytes_mut()[1] = 0xAD;
    first.as_bytes_mut()[PAGE_SIZE / 2] = 0x55;
    first.as_bytes_mut()[PAGE_SIZE - 1] = 0xBE;

    storage.write_page(1, &first).expect("write page 1");

    assert_eq!(storage.read_page(1).expect("read page 1"), first);
    assert_eq!(storage.read_page(0).expect("read page 0"), Page::zeroed());
    assert_eq!(storage.read_page(2).expect("read page 2"), Page::zeroed());

    // Overwriting a page replaces its full contents.
    let replacement = test_page(9);
    storage
        .write_page(1, &replacement)
        .expect("overwrite page 1");
    assert_eq!(storage.read_page(1).expect("read page 1"), replacement);

    let page0 = test_page(1);
    let page2 = test_page(2);
    storage.write_page(0, &page0).expect("write page 0");
    storage.write_page(2, &page2).expect("write page 2");
    assert_eq!(storage.read_page(0).expect("read page 0"), page0);
    assert_eq!(storage.read_page(1).expect("read page 1"), replacement);
    assert_eq!(storage.read_page(2).expect("read page 2"), page2);
}

#[test]
fn rejects_invalid_page_identifiers() {
    let dir = TestDir::new();
    let path = dir.file("bounds.db");
    let mut storage = StorageFile::create(&path, test_database_id()).expect("create database");
    let page = Page::zeroed();

    // No pages allocated yet: even page 0 is invalid.
    match storage.read_page(0) {
        Err(Error::InvalidPageId {
            page_id,
            page_count,
        }) => {
            assert_eq!(page_id, 0);
            assert_eq!(page_count, 0);
        }
        other => panic!("expected InvalidPageId, got {other:?}"),
    }
    match storage.write_page(0, &page) {
        Err(Error::InvalidPageId {
            page_id,
            page_count,
        }) => {
            assert_eq!(page_id, 0);
            assert_eq!(page_count, 0);
        }
        other => panic!("expected InvalidPageId, got {other:?}"),
    }

    assert_eq!(storage.allocate_page().expect("allocate page 0"), 0);
    assert_eq!(storage.allocate_page().expect("allocate page 1"), 1);
    let len_before = file_len(&path);

    for invalid_id in [2u64, 3, u64::MAX] {
        match storage.read_page(invalid_id) {
            Err(Error::InvalidPageId {
                page_id,
                page_count,
            }) => {
                assert_eq!(page_id, invalid_id);
                assert_eq!(page_count, 2);
            }
            other => panic!("expected InvalidPageId, got {other:?}"),
        }
        match storage.write_page(invalid_id, &test_page(5)) {
            Err(Error::InvalidPageId {
                page_id,
                page_count,
            }) => {
                assert_eq!(page_id, invalid_id);
                assert_eq!(page_count, 2);
            }
            other => panic!("expected InvalidPageId, got {other:?}"),
        }
    }

    // Invalid IDs caused no I/O side effects.
    assert_eq!(storage.page_count(), 2);
    assert_eq!(file_len(&path), len_before);
    assert_eq!(storage.read_page(0).expect("read page 0"), Page::zeroed());
    assert_eq!(storage.read_page(1).expect("read page 1"), Page::zeroed());
}

#[test]
fn persists_pages_after_sync_and_reopen() {
    let dir = TestDir::new();
    let path = dir.file("persist.db");
    let id = test_database_id();
    let page0 = test_page(11);
    let page1 = test_page(22);

    {
        let mut storage = StorageFile::create(&path, id).expect("create database");
        assert_eq!(storage.allocate_page().expect("allocate page 0"), 0);
        assert_eq!(storage.allocate_page().expect("allocate page 1"), 1);
        storage.write_page(0, &page0).expect("write page 0");
        storage.write_page(1, &page1).expect("write page 1");
        storage.sync().expect("sync pages");
    }

    let page2 = {
        let mut reopened = StorageFile::open(&path).expect("reopen database");
        assert_eq!(reopened.header().database_id(), &id);
        assert_eq!(reopened.page_count(), 2);
        assert_eq!(reopened.read_page(0).expect("read page 0"), page0);
        assert_eq!(reopened.read_page(1).expect("read page 1"), page1);

        let page2 = test_page(33);
        let id2 = reopened.allocate_page().expect("allocate page 2");
        assert_eq!(id2, 2);
        reopened.write_page(id2, &page2).expect("write page 2");
        reopened.sync().expect("sync reopened database");
        page2
    };

    // Reopen again after the second sync to verify all three pages persist.
    let mut final_open = StorageFile::open(&path).expect("reopen after append");
    assert_eq!(final_open.page_count(), 3);
    assert_eq!(file_len(&path), HEADER_SIZE as u64 + 3 * PAGE_SIZE as u64);
    assert_eq!(final_open.read_page(0).expect("read page 0"), page0);
    assert_eq!(final_open.read_page(1).expect("read page 1"), page1);
    assert_eq!(final_open.read_page(2).expect("read page 2"), page2);
}

#[test]
fn rejects_invalid_file_lengths_without_modifying_files() {
    let dir = TestDir::new();
    let path = dir.file("lengths.db");
    let header_bytes = {
        let mut storage = StorageFile::create(&path, test_database_id()).expect("create database");
        let first = storage.allocate_page().expect("allocate page 0");
        let second = storage.allocate_page().expect("allocate page 1");
        assert_eq!((first, second), (0, 1));
        storage.write_page(0, &test_page(1)).expect("write page 0");
        storage.write_page(1, &test_page(2)).expect("write page 1");
        storage.sync().expect("sync pages");
        fs::read(&path).expect("read header bytes")[..HEADER_SIZE].to_vec()
    };
    let valid_len = HEADER_SIZE as u64 + 2 * PAGE_SIZE as u64;
    assert_eq!(file_len(&path), valid_len);

    // Appending a trailing byte creates an incomplete extra page.
    {
        let mut file = OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("open for append");
        file.write_all(&[0xEE]).expect("append stray byte");
    }
    let appended_len = valid_len + 1;
    assert_open_error(&path, |error| {
        matches!(
            error,
            Error::InvalidFileLength {
                actual,
                header_size,
                page_size,
                ..
            } if *actual == appended_len
                && *header_size == HEADER_SIZE as u64
                && *page_size == PAGE_SIZE as u64
        )
    });
    // Rejected file is left exactly as found: no silent truncation.
    assert_eq!(file_len(&path), appended_len);

    // Truncating by one byte (incomplete last page) is rejected the same way.
    let truncated_len = valid_len - 1;
    OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open for truncation")
        .set_len(truncated_len)
        .expect("truncate by one byte");
    assert_open_error(&path, |error| {
        matches!(
            error,
            Error::InvalidFileLength { actual, .. } if *actual == truncated_len
        )
    });
    assert_eq!(file_len(&path), truncated_len);

    // A valid header followed by a partial page is also rejected, unmodified.
    let partial = dir.file("partial-page.db");
    let mut partial_bytes = header_bytes.clone();
    partial_bytes.extend_from_slice(&[0u8; 100]);
    fs::write(&partial, &partial_bytes).expect("write header plus partial page");
    assert_open_error(&partial, |error| {
        matches!(
            error,
            Error::InvalidFileLength { actual, .. } if *actual == (HEADER_SIZE as u64 + 100)
        )
    });
    assert_eq!(file_len(&partial), HEADER_SIZE as u64 + 100);

    // A file that is only the valid header (zero pages) is accepted.
    let header_only = dir.file("header-only.db");
    fs::write(&header_only, &header_bytes).expect("write header-only file");
    let reopened = StorageFile::open(&header_only).expect("open header-only file");
    assert_eq!(reopened.page_count(), 0);
    assert_eq!(file_len(&header_only), HEADER_SIZE as u64);
}

#[test]
fn open_of_missing_file_reports_io_error_with_context() {
    let dir = TestDir::new();
    let path = dir.file("missing.db");

    match StorageFile::open(&path) {
        Err(Error::Io {
            operation,
            path: error_path,
            source,
        }) => {
            assert_eq!(operation, "open storage file");
            assert_eq!(error_path, path);
            assert_eq!(source.kind(), ErrorKind::NotFound);
        }
        other => panic!("expected Error::Io, got {other:?}"),
    }
    assert!(!path.exists());
}

#[test]
fn create_in_missing_parent_reports_io_error() {
    let dir = TestDir::new();
    let path = dir.path().join("missing-parent").join("nested.db");

    match StorageFile::create(&path, test_database_id()) {
        Err(Error::Io {
            operation,
            path: error_path,
            source,
        }) => {
            assert_eq!(operation, "create storage file");
            assert_eq!(error_path, path);
            assert_eq!(source.kind(), ErrorKind::NotFound);
        }
        other => panic!("expected Error::Io, got {other:?}"),
    }
    assert!(!path.exists());
}
