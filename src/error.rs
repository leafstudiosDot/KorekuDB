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

//! Centralized error handling for KorekuDB Core.
//!
//! All fallible storage operations return [`Result`], whose error type is
//! [`Error`]. Errors are structured so callers can distinguish corruption,
//! unsupported format properties, invalid arguments, arithmetic overflow,
//! permission problems, and other I/O failures without inspecting strings
//! (see ADR-0009).
//!
//! `Error` is intentionally not `Clone` or `PartialEq` because it may wrap an
//! [`std::io::Error`].

use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::storage::HeaderError;

/// Convenience result type used throughout KorekuDB Core.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors produced by KorekuDB Core storage operations.
#[derive(Debug)]
pub enum Error {
    /// The database header is invalid, corrupt, or uses an unsupported
    /// version, header size, page size, feature flags, identifier, or reserved
    /// byte layout.
    Header(HeaderError),
    /// A database file's length is smaller than the header or is not exactly
    /// `header_size + page_count * page_size`. The file is never truncated or
    /// repaired automatically.
    InvalidFileLength {
        /// Path of the offending file.
        path: PathBuf,
        /// Actual file length in bytes.
        actual: u64,
        /// Header size declared by the format.
        header_size: u64,
        /// Page size declared by the format.
        page_size: u64,
    },
    /// A page identifier is outside the allocated range `0..page_count`.
    InvalidPageId {
        /// Requested page identifier.
        page_id: u64,
        /// Number of currently allocated pages.
        page_count: u64,
    },
    /// A page byte length does not equal the supported page size.
    InvalidPageSize {
        /// Length that was supplied.
        found: usize,
        /// Required page size in bytes.
        expected: usize,
    },
    /// Invalid configuration supplied to a storage component.
    InvalidConfiguration {
        /// Human-readable reason the configuration was rejected.
        reason: &'static str,
    },
    /// Checked arithmetic overflowed or exceeded the maximum supported file
    /// offset while computing a storage offset or size.
    ArithmeticOverflow {
        /// What was being computed when the overflow occurred.
        context: &'static str,
    },
    /// File creation was requested for a path that already exists. Creation
    /// never overwrites existing files.
    FileAlreadyExists {
        /// Existing path that was not overwritten.
        path: PathBuf,
    },
    /// The operating system denied required filesystem permissions.
    PermissionDenied {
        /// Storage operation that failed.
        operation: &'static str,
        /// Path involved in the failed operation.
        path: PathBuf,
        /// Underlying OS error.
        source: io::Error,
    },
    /// An I/O operation failed.
    Io {
        /// Storage operation that failed.
        operation: &'static str,
        /// Path involved in the failed operation.
        path: PathBuf,
        /// Underlying OS error.
        source: io::Error,
    },
}

impl Error {
    /// Maps a `std::io::Error` into a typed storage error with context.
    ///
    /// Permission denied errors become [`Error::PermissionDenied`]; every
    /// other OS error becomes [`Error::Io`].
    pub(crate) fn io(operation: &'static str, path: &Path, source: io::Error) -> Self {
        let path = path.to_path_buf();

        if source.kind() == io::ErrorKind::PermissionDenied {
            Self::PermissionDenied {
                operation,
                path,
                source,
            }
        } else {
            Self::Io {
                operation,
                path,
                source,
            }
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header(error) => write!(f, "invalid database header: {error}"),
            Self::InvalidFileLength {
                path,
                actual,
                header_size,
                page_size,
            } => {
                if actual < header_size {
                    write!(
                        f,
                        "invalid KorekuDB file `{}`: length {actual} is smaller than the {header_size}-byte header",
                        path.display()
                    )
                } else {
                    write!(
                        f,
                        "invalid KorekuDB file `{}`: length {actual} is not {header_size} + a whole number of {page_size}-byte pages",
                        path.display()
                    )
                }
            }
            Self::InvalidPageId {
                page_id,
                page_count,
            } => write!(
                f,
                "invalid page identifier {page_id}: file has {page_count} allocated page(s)"
            ),
            Self::InvalidPageSize { found, expected } => {
                write!(
                    f,
                    "invalid page size: expected {expected} bytes, found {found}"
                )
            }
            Self::InvalidConfiguration { reason } => {
                write!(f, "invalid storage configuration: {reason}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "arithmetic overflow while computing {context}")
            }
            Self::FileAlreadyExists { path } => write!(
                f,
                "refusing to create `{}`: file already exists",
                path.display()
            ),
            Self::PermissionDenied {
                operation,
                path,
                source,
            } => write!(
                f,
                "permission denied while attempting to {operation} `{}`: {source}",
                path.display()
            ),
            Self::Io {
                operation,
                path,
                source,
            } => write!(
                f,
                "I/O error while attempting to {operation} `{}`: {source}",
                path.display()
            ),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Header(error) => Some(error),
            Self::PermissionDenied { source, .. } | Self::Io { source, .. } => Some(source),
            Self::InvalidFileLength { .. }
            | Self::InvalidPageId { .. }
            | Self::InvalidPageSize { .. }
            | Self::InvalidConfiguration { .. }
            | Self::ArithmeticOverflow { .. }
            | Self::FileAlreadyExists { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_header_errors_with_source() {
        let error = Error::Header(HeaderError::InvalidMagic);

        assert!(error.to_string().contains("invalid database header"));
        assert!(error.source().is_some());
    }

    #[test]
    fn formats_short_file_length_as_smaller_than_header() {
        let error = Error::InvalidFileLength {
            path: PathBuf::from("test.db"),
            actual: 100,
            header_size: 4096,
            page_size: 4096,
        };

        let message = error.to_string();

        assert!(message.contains("smaller than the 4096-byte header"));
        assert!(error.source().is_none());
    }

    #[test]
    fn formats_misaligned_file_length() {
        let error = Error::InvalidFileLength {
            path: PathBuf::from("test.db"),
            actual: 5000,
            header_size: 4096,
            page_size: 4096,
        };

        let message = error.to_string();

        assert!(message.contains("whole number of 4096-byte pages"));
    }

    #[test]
    fn maps_permission_denied_to_dedicated_variant() {
        let source = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        let error = Error::io("open storage file", Path::new("test.db"), source);

        assert!(matches!(error, Error::PermissionDenied { .. }));
        assert!(error.source().is_some());
    }

    #[test]
    fn maps_other_io_errors_to_io_variant() {
        let source = io::Error::new(io::ErrorKind::NotFound, "missing");
        let error = Error::io("open storage file", Path::new("test.db"), source);

        assert!(matches!(error, Error::Io { .. }));
    }
}
