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

//! KorekuDB Core
//!
//! An independent database engine written in Rust.
//!
//! KorekuDB Core provides the storage foundation used by embedded applications
//! and future standalone database services. The core is synchronous and
//! independent of networking runtimes.
//!
//! # Current status (M1)
//!
//! Implemented: versioned database header with CRC-32 validation, fixed-size
//! page abstraction, and synchronous single-file page operations
//! ([`StorageFile`]). See `docs/storage-format.md`.
//!
//! Not implemented yet: WAL, transactions, buffer pool, catalog, types,
//! indexes, SQL, server, security, backup, replication.

pub mod error;
pub mod storage;

pub use error::{Error, Result};
pub use storage::{
    DATABASE_MAGIC, DatabaseHeader, FORMAT_VERSION_MAJOR, FORMAT_VERSION_MINOR, HEADER_SIZE,
    HeaderError, PAGE_SIZE, Page, SUPPORTED_FEATURE_FLAGS, StorageFile,
};

/// KorekuDB Core package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
