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

//! KorekuDB storage file header: version 1.0.
//!
//! The full binary specification is documented in `docs/storage-format.md`.
//! The header always occupies [`HEADER_SIZE`] bytes and is encoded
//! deterministically using little-endian byte order for multi-byte fields.

use std::error::Error;
use std::fmt;

use super::{HEADER_SIZE, PAGE_SIZE};

/// KorekuDB storage file magic identifier (`KOREKUDB`).
pub const DATABASE_MAGIC: [u8; 8] = *b"KOREKUDB";

/// Supported storage format major version.
pub const FORMAT_VERSION_MAJOR: u16 = 1;

/// Supported storage format minor version.
pub const FORMAT_VERSION_MINOR: u16 = 0;

/// Feature flag bits understood by format version 1.0.
///
/// No optional features are defined, so any non-zero feature flags in a file
/// are rejected.
pub const SUPPORTED_FEATURE_FLAGS: u32 = 0;

// Header field offsets and sizes (format version 1.0).
const MAGIC_OFFSET: usize = 0;
const MAGIC_SIZE: usize = 8;
const MAJOR_VERSION_OFFSET: usize = 8;
const MINOR_VERSION_OFFSET: usize = 10;
const HEADER_SIZE_OFFSET: usize = 12;
const PAGE_SIZE_OFFSET: usize = 16;
const FEATURE_FLAGS_OFFSET: usize = 20;
const DATABASE_ID_OFFSET: usize = 24;
const DATABASE_ID_SIZE: usize = 16;
const CHECKSUM_OFFSET: usize = 40;
const CHECKSUM_SIZE: usize = 4;
const RESERVED_OFFSET: usize = 44;

/// Errors produced when constructing, encoding, or decoding a database header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderError {
    /// The input slice does not have exactly [`HEADER_SIZE`] bytes.
    InvalidLength {
        /// Actual input length in bytes.
        found: usize,
        /// Required header length in bytes.
        expected: usize,
    },
    /// The magic identifier is not `KOREKUDB`.
    InvalidMagic,
    /// The format major version is not supported.
    UnsupportedMajorVersion {
        /// Major version found in the header.
        found: u16,
        /// Major version supported by this implementation.
        supported: u16,
    },
    /// The format minor version is newer than this implementation supports.
    UnsupportedMinorVersion {
        /// Minor version found in the header.
        found: u16,
        /// Minor version supported by this implementation.
        supported: u16,
    },
    /// The declared header size does not match the supported header size.
    InvalidHeaderSize {
        /// Header size declared in the header.
        found: u32,
        /// Header size supported by this implementation.
        expected: u32,
    },
    /// The declared page size is not supported.
    InvalidPageSize {
        /// Page size declared in the header.
        found: u32,
        /// Page size supported by this implementation.
        expected: u32,
    },
    /// One or more unknown feature flag bits are set.
    UnsupportedFeatureFlags(u32),
    /// The database identifier consists solely of zero bytes.
    InvalidDatabaseId,
    /// A reserved header byte is not zero.
    NonZeroReservedByte {
        /// Absolute offset of the first non-zero reserved byte.
        offset: usize,
    },
    /// The stored header checksum does not match the computed checksum.
    ChecksumMismatch {
        /// Checksum stored in the header.
        stored: u32,
        /// Checksum computed from the header contents.
        calculated: u32,
    },
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { found, expected } => write!(
                f,
                "invalid header length: expected {expected} bytes, found {found}"
            ),
            Self::InvalidMagic => write!(f, "invalid KorekuDB magic identifier"),
            Self::UnsupportedMajorVersion { found, supported } => write!(
                f,
                "unsupported format major version: found {found}, supported {supported}"
            ),
            Self::UnsupportedMinorVersion { found, supported } => write!(
                f,
                "unsupported format minor version: found {found}, supported {supported}"
            ),
            Self::InvalidHeaderSize { found, expected } => {
                write!(f, "invalid header size: expected {expected}, found {found}")
            }
            Self::InvalidPageSize { found, expected } => {
                write!(f, "invalid page size: expected {expected}, found {found}")
            }
            Self::UnsupportedFeatureFlags(flags) => {
                write!(f, "unsupported database feature flags: 0x{flags:08X}")
            }
            Self::InvalidDatabaseId => write!(f, "database identifier cannot be all zeroes"),
            Self::NonZeroReservedByte { offset } => {
                write!(f, "reserved header byte at offset {offset} must be zero")
            }
            Self::ChecksumMismatch { stored, calculated } => write!(
                f,
                "header checksum mismatch: stored 0x{stored:08X}, calculated 0x{calculated:08X}"
            ),
        }
    }
}

impl Error for HeaderError {}

/// Metadata stored in a KorekuDB storage file header (format version 1.0).
///
/// A header is created from a caller-supplied 16-byte database identifier.
/// It encodes deterministically to exactly [`HEADER_SIZE`] bytes and is
/// validated when decoded. See `docs/storage-format.md` for the byte layout,
/// checksum definition, and validation order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseHeader {
    database_id: [u8; DATABASE_ID_SIZE],
    feature_flags: u32,
}

impl DatabaseHeader {
    /// Creates a new header for the current format version.
    ///
    /// The database identifier must not be all zeroes; identifier generation
    /// is the caller's responsibility (see ADR-0006).
    pub fn new(database_id: [u8; DATABASE_ID_SIZE]) -> Result<Self, HeaderError> {
        if database_id.iter().all(|byte| *byte == 0) {
            return Err(HeaderError::InvalidDatabaseId);
        }

        Ok(Self {
            database_id,
            feature_flags: SUPPORTED_FEATURE_FLAGS,
        })
    }

    /// Returns the 16-byte database identifier.
    pub fn database_id(&self) -> &[u8; DATABASE_ID_SIZE] {
        &self.database_id
    }

    /// Returns the enabled feature flags (always zero in format 1.0).
    pub fn feature_flags(&self) -> u32 {
        self.feature_flags
    }

    /// Returns the format version as `(major, minor)`.
    pub fn format_version(&self) -> (u16, u16) {
        (FORMAT_VERSION_MAJOR, FORMAT_VERSION_MINOR)
    }

    /// Returns the header size in bytes declared by this format version.
    pub fn header_size(&self) -> usize {
        HEADER_SIZE
    }

    /// Returns the data page size in bytes declared by this header.
    pub fn page_size(&self) -> usize {
        PAGE_SIZE
    }

    /// Serializes the header into its fixed-size binary representation.
    ///
    /// The encoding is deterministic: unused and reserved bytes are zero, and
    /// the CRC-32/ISO-HDLC checksum is computed last over the complete header
    /// with the checksum field zeroed (see `docs/storage-format.md` §3.8).
    pub fn encode(&self) -> [u8; HEADER_SIZE] {
        let mut bytes = [0u8; HEADER_SIZE];

        bytes[MAGIC_OFFSET..MAGIC_OFFSET + MAGIC_SIZE].copy_from_slice(&DATABASE_MAGIC);

        bytes[MAJOR_VERSION_OFFSET..MAJOR_VERSION_OFFSET + 2]
            .copy_from_slice(&FORMAT_VERSION_MAJOR.to_le_bytes());
        bytes[MINOR_VERSION_OFFSET..MINOR_VERSION_OFFSET + 2]
            .copy_from_slice(&FORMAT_VERSION_MINOR.to_le_bytes());

        bytes[HEADER_SIZE_OFFSET..HEADER_SIZE_OFFSET + 4]
            .copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        bytes[PAGE_SIZE_OFFSET..PAGE_SIZE_OFFSET + 4]
            .copy_from_slice(&(PAGE_SIZE as u32).to_le_bytes());

        bytes[FEATURE_FLAGS_OFFSET..FEATURE_FLAGS_OFFSET + 4]
            .copy_from_slice(&self.feature_flags.to_le_bytes());

        bytes[DATABASE_ID_OFFSET..DATABASE_ID_OFFSET + DATABASE_ID_SIZE]
            .copy_from_slice(&self.database_id);

        // Checksum field (bytes 40..44) and reserved bytes (44..4096) are zero.
        let checksum = crc32(&bytes);
        bytes[CHECKSUM_OFFSET..CHECKSUM_OFFSET + CHECKSUM_SIZE]
            .copy_from_slice(&checksum.to_le_bytes());

        bytes
    }

    /// Deserializes and validates a database header.
    ///
    /// Validation order (see `docs/storage-format.md` §5): input length,
    /// magic, checksum, major version, minor version, header size, page size,
    /// feature flags, database identifier, reserved bytes. Verifying the
    /// checksum before interpreting semantic fields ensures that corrupted
    /// headers are reported as checksum mismatches rather than as misleading
    /// version or size errors.
    pub fn decode(input: &[u8]) -> Result<Self, HeaderError> {
        if input.len() != HEADER_SIZE {
            return Err(HeaderError::InvalidLength {
                found: input.len(),
                expected: HEADER_SIZE,
            });
        }

        let mut bytes = [0u8; HEADER_SIZE];
        bytes.copy_from_slice(input);

        if bytes[MAGIC_OFFSET..MAGIC_OFFSET + MAGIC_SIZE] != DATABASE_MAGIC {
            return Err(HeaderError::InvalidMagic);
        }

        // Verify the checksum before interpreting any other field.
        let stored_checksum = u32::from_le_bytes([
            bytes[CHECKSUM_OFFSET],
            bytes[CHECKSUM_OFFSET + 1],
            bytes[CHECKSUM_OFFSET + 2],
            bytes[CHECKSUM_OFFSET + 3],
        ]);
        let calculated_checksum = {
            let mut copy = bytes;
            copy[CHECKSUM_OFFSET..CHECKSUM_OFFSET + CHECKSUM_SIZE].fill(0);
            crc32(&copy)
        };
        if stored_checksum != calculated_checksum {
            return Err(HeaderError::ChecksumMismatch {
                stored: stored_checksum,
                calculated: calculated_checksum,
            });
        }

        let major =
            u16::from_le_bytes([bytes[MAJOR_VERSION_OFFSET], bytes[MAJOR_VERSION_OFFSET + 1]]);
        if major != FORMAT_VERSION_MAJOR {
            return Err(HeaderError::UnsupportedMajorVersion {
                found: major,
                supported: FORMAT_VERSION_MAJOR,
            });
        }

        let minor =
            u16::from_le_bytes([bytes[MINOR_VERSION_OFFSET], bytes[MINOR_VERSION_OFFSET + 1]]);
        if minor > FORMAT_VERSION_MINOR {
            return Err(HeaderError::UnsupportedMinorVersion {
                found: minor,
                supported: FORMAT_VERSION_MINOR,
            });
        }

        let header_size = u32::from_le_bytes([
            bytes[HEADER_SIZE_OFFSET],
            bytes[HEADER_SIZE_OFFSET + 1],
            bytes[HEADER_SIZE_OFFSET + 2],
            bytes[HEADER_SIZE_OFFSET + 3],
        ]);
        if header_size != HEADER_SIZE as u32 {
            return Err(HeaderError::InvalidHeaderSize {
                found: header_size,
                expected: HEADER_SIZE as u32,
            });
        }

        let page_size = u32::from_le_bytes([
            bytes[PAGE_SIZE_OFFSET],
            bytes[PAGE_SIZE_OFFSET + 1],
            bytes[PAGE_SIZE_OFFSET + 2],
            bytes[PAGE_SIZE_OFFSET + 3],
        ]);
        if page_size != PAGE_SIZE as u32 {
            return Err(HeaderError::InvalidPageSize {
                found: page_size,
                expected: PAGE_SIZE as u32,
            });
        }

        let feature_flags = u32::from_le_bytes([
            bytes[FEATURE_FLAGS_OFFSET],
            bytes[FEATURE_FLAGS_OFFSET + 1],
            bytes[FEATURE_FLAGS_OFFSET + 2],
            bytes[FEATURE_FLAGS_OFFSET + 3],
        ]);
        if feature_flags & !SUPPORTED_FEATURE_FLAGS != 0 {
            return Err(HeaderError::UnsupportedFeatureFlags(feature_flags));
        }

        let mut database_id = [0u8; DATABASE_ID_SIZE];
        database_id
            .copy_from_slice(&bytes[DATABASE_ID_OFFSET..DATABASE_ID_OFFSET + DATABASE_ID_SIZE]);
        if database_id.iter().all(|byte| *byte == 0) {
            return Err(HeaderError::InvalidDatabaseId);
        }

        if let Some((index, _)) = bytes[RESERVED_OFFSET..]
            .iter()
            .enumerate()
            .find(|(_, byte)| **byte != 0)
        {
            return Err(HeaderError::NonZeroReservedByte {
                offset: RESERVED_OFFSET + index,
            });
        }

        Ok(Self {
            database_id,
            feature_flags,
        })
    }
}

/// Computes CRC-32/ISO-HDLC (reflected polynomial `0xEDB88320`).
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_database_id() -> [u8; 16] {
        [
            0x4B, 0x4F, 0x52, 0x45, 0x4B, 0x55, 0x44, 0x42, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06,
            0x07, 0x08,
        ]
    }

    /// Recomputes and stores the checksum after a test modifies header fields,
    /// so semantic validation (rather than checksum verification) is exercised.
    fn reseal(bytes: &mut [u8; HEADER_SIZE]) {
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

    #[test]
    fn creates_valid_header() {
        let header = DatabaseHeader::new(test_database_id()).expect("valid database id");

        assert_eq!(header.database_id(), &test_database_id());
        assert_eq!(header.feature_flags(), 0);
        assert_eq!(header.format_version(), (1, 0));
        assert_eq!(header.header_size(), HEADER_SIZE);
        assert_eq!(header.page_size(), PAGE_SIZE);
    }

    #[test]
    fn rejects_zero_database_id() {
        assert_eq!(
            DatabaseHeader::new([0u8; 16]),
            Err(HeaderError::InvalidDatabaseId)
        );
    }

    #[test]
    fn encodes_header_deterministically_with_documented_layout() {
        let header = DatabaseHeader::new(test_database_id()).expect("valid database id");
        let bytes = header.encode();

        assert_eq!(bytes.len(), HEADER_SIZE);
        assert_eq!(bytes, header.encode());
        assert_eq!(&bytes[MAGIC_OFFSET..MAGIC_OFFSET + MAGIC_SIZE], b"KOREKUDB");
        assert_eq!(
            &bytes[MAJOR_VERSION_OFFSET..MAJOR_VERSION_OFFSET + 2],
            &1u16.to_le_bytes()
        );
        assert_eq!(
            &bytes[MINOR_VERSION_OFFSET..MINOR_VERSION_OFFSET + 2],
            &0u16.to_le_bytes()
        );
        assert_eq!(
            &bytes[HEADER_SIZE_OFFSET..HEADER_SIZE_OFFSET + 4],
            &(HEADER_SIZE as u32).to_le_bytes()
        );
        assert_eq!(
            &bytes[PAGE_SIZE_OFFSET..PAGE_SIZE_OFFSET + 4],
            &(PAGE_SIZE as u32).to_le_bytes()
        );
        assert_eq!(
            &bytes[FEATURE_FLAGS_OFFSET..FEATURE_FLAGS_OFFSET + 4],
            &0u32.to_le_bytes()
        );
        assert_eq!(
            &bytes[DATABASE_ID_OFFSET..DATABASE_ID_OFFSET + DATABASE_ID_SIZE],
            &test_database_id()
        );

        let stored_checksum = u32::from_le_bytes([
            bytes[CHECKSUM_OFFSET],
            bytes[CHECKSUM_OFFSET + 1],
            bytes[CHECKSUM_OFFSET + 2],
            bytes[CHECKSUM_OFFSET + 3],
        ]);
        let mut without_checksum = bytes;
        without_checksum[CHECKSUM_OFFSET..CHECKSUM_OFFSET + CHECKSUM_SIZE].fill(0);
        assert_eq!(stored_checksum, crc32(&without_checksum));

        // All reserved bytes are zero.
        assert!(bytes[RESERVED_OFFSET..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn decodes_valid_header() {
        let original = DatabaseHeader::new(test_database_id()).expect("valid database id");
        let encoded = original.encode();
        let decoded = DatabaseHeader::decode(&encoded).expect("round-trip decode");

        assert_eq!(original, decoded);
    }

    #[test]
    fn rejects_invalid_header_length() {
        let short = [0u8; 100];
        assert!(matches!(
            DatabaseHeader::decode(&short),
            Err(HeaderError::InvalidLength {
                found: 100,
                expected: HEADER_SIZE
            })
        ));

        let long = [0u8; HEADER_SIZE + 1];
        assert!(matches!(
            DatabaseHeader::decode(&long),
            Err(HeaderError::InvalidLength {
                found,
                expected: HEADER_SIZE
            }) if found == HEADER_SIZE + 1
        ));
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = valid_header_bytes();
        bytes[0] = 0x00;

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::InvalidMagic)
        );
    }

    #[test]
    fn detects_checksum_corruption() {
        let mut bytes = valid_header_bytes();
        // Corrupt a payload byte without updating the checksum.
        bytes[DATABASE_ID_OFFSET] ^= 0x01;

        let result = DatabaseHeader::decode(&bytes);

        assert!(matches!(result, Err(HeaderError::ChecksumMismatch { .. })));
    }

    #[test]
    fn checksum_is_verified_before_semantic_fields() {
        let mut bytes = valid_header_bytes();
        // Corrupt the major version byte without resealing: this must be
        // reported as checksum corruption, not as an unsupported version.
        bytes[MAJOR_VERSION_OFFSET] ^= 0x01;

        assert!(matches!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn rejects_unsupported_major_version() {
        let mut bytes = valid_header_bytes();
        bytes[MAJOR_VERSION_OFFSET..MAJOR_VERSION_OFFSET + 2].copy_from_slice(&2u16.to_le_bytes());
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::UnsupportedMajorVersion {
                found: 2,
                supported: 1
            })
        );
    }

    #[test]
    fn rejects_unsupported_minor_version() {
        let mut bytes = valid_header_bytes();
        bytes[MINOR_VERSION_OFFSET..MINOR_VERSION_OFFSET + 2].copy_from_slice(&1u16.to_le_bytes());
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::UnsupportedMinorVersion {
                found: 1,
                supported: 0
            })
        );
    }

    #[test]
    fn rejects_invalid_header_size() {
        let mut bytes = valid_header_bytes();
        bytes[HEADER_SIZE_OFFSET..HEADER_SIZE_OFFSET + 4].copy_from_slice(&2048u32.to_le_bytes());
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::InvalidHeaderSize {
                found: 2048,
                expected: HEADER_SIZE as u32
            })
        );
    }

    #[test]
    fn rejects_invalid_page_size() {
        let mut bytes = valid_header_bytes();
        bytes[PAGE_SIZE_OFFSET..PAGE_SIZE_OFFSET + 4].copy_from_slice(&8192u32.to_le_bytes());
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::InvalidPageSize {
                found: 8192,
                expected: PAGE_SIZE as u32
            })
        );
    }

    #[test]
    fn rejects_unknown_feature_flags() {
        let mut bytes = valid_header_bytes();
        bytes[FEATURE_FLAGS_OFFSET..FEATURE_FLAGS_OFFSET + 4].copy_from_slice(&1u32.to_le_bytes());
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::UnsupportedFeatureFlags(1))
        );
    }

    #[test]
    fn rejects_zero_database_identifier_in_encoded_header() {
        let mut bytes = valid_header_bytes();
        bytes[DATABASE_ID_OFFSET..DATABASE_ID_OFFSET + DATABASE_ID_SIZE].fill(0);
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::InvalidDatabaseId)
        );
    }

    #[test]
    fn rejects_nonzero_reserved_bytes() {
        let mut bytes = valid_header_bytes();
        bytes[100] = 0xFF;
        reseal(&mut bytes);

        assert_eq!(
            DatabaseHeader::decode(&bytes),
            Err(HeaderError::NonZeroReservedByte { offset: 100 })
        );

        // The last header byte is reserved as well.
        let mut last = valid_header_bytes();
        last[HEADER_SIZE - 1] = 0x01;
        reseal(&mut last);
        assert_eq!(
            DatabaseHeader::decode(&last),
            Err(HeaderError::NonZeroReservedByte {
                offset: HEADER_SIZE - 1
            })
        );
    }

    #[test]
    fn validates_crc32_implementation() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
