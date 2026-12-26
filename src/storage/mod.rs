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

//! KorekuDB storage foundation (M1).
//!
//! Provides the versioned storage file header, a fixed-size page abstraction,
//! and synchronous single-file page operations. The binary format is specified
//! in `docs/storage-format.md`.
//!
//! This foundation intentionally contains no WAL, transactions, buffer pool,
//! record formats, or index page formats; those belong to later milestones.

pub mod file;
pub mod header;
pub mod page;

/// Default size of a KorekuDB data page, in bytes (format version 1.0).
pub const PAGE_SIZE: usize = 4096;

/// Size of the database header at the beginning of each storage file, in
/// bytes (format version 1.0).
///
/// This is a format property independent of [`PAGE_SIZE`] even though both
/// are currently 4096 bytes.
pub const HEADER_SIZE: usize = 4096;

pub use file::StorageFile;
pub use header::{
    DATABASE_MAGIC, DatabaseHeader, FORMAT_VERSION_MAJOR, FORMAT_VERSION_MINOR, HeaderError,
    SUPPORTED_FEATURE_FLAGS,
};
pub use page::Page;
