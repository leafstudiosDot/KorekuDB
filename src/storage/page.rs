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

//! Fixed-size KorekuDB data page representation.

use crate::error::{Error, Result};

use super::PAGE_SIZE;

/// A fixed-size KorekuDB data page.
///
/// A page is exactly [`PAGE_SIZE`] bytes of opaque data. It is zero-initialized
/// when constructed with [`Page::zeroed`] or [`Default`], can be built from a
/// byte slice with a checked length, and provides safe shared/mutable byte
/// access. The page carries no structural metadata in format version 1.0:
/// record, index and checksum layouts belong to later milestones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    bytes: [u8; PAGE_SIZE],
}

impl Page {
    /// Creates a zero-filled page.
    pub fn zeroed() -> Self {
        Self {
            bytes: [0u8; PAGE_SIZE],
        }
    }

    /// Creates a page from a byte slice of exactly [`PAGE_SIZE`] bytes.
    ///
    /// Returns [`Error::InvalidPageSize`] if the slice has a different length.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let array: [u8; PAGE_SIZE] = bytes.try_into().map_err(|_| Error::InvalidPageSize {
            found: bytes.len(),
            expected: PAGE_SIZE,
        })?;
        Ok(Self { bytes: array })
    }

    /// Returns the page's bytes as a fixed-size array reference.
    pub fn as_bytes(&self) -> &[u8; PAGE_SIZE] {
        &self.bytes
    }

    /// Returns the page's bytes for safe in-place mutation.
    pub fn as_bytes_mut(&mut self) -> &mut [u8; PAGE_SIZE] {
        &mut self.bytes
    }
}

impl Default for Page {
    fn default() -> Self {
        Self::zeroed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mutating_pattern(seed: u8) -> [u8; PAGE_SIZE] {
        let mut bytes = [0u8; PAGE_SIZE];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(31).wrapping_add(seed);
        }
        bytes
    }

    #[test]
    fn zeroed_page_is_all_zeroes() {
        let page = Page::zeroed();

        assert_eq!(page.as_bytes().len(), PAGE_SIZE);
        assert!(page.as_bytes().iter().all(|byte| *byte == 0));
        assert_eq!(page, Page::default());
    }

    #[test]
    fn constructs_page_from_exact_slice() {
        let mut bytes = [0u8; PAGE_SIZE];
        bytes[0] = 0xAA;
        bytes[100] = 0xBB;
        bytes[PAGE_SIZE - 1] = 0xCC;

        let page = Page::from_bytes(&bytes).expect("slice has page length");

        assert_eq!(page.as_bytes(), &bytes);
    }

    #[test]
    fn rejects_slices_of_wrong_length() {
        let short = [0u8; PAGE_SIZE - 1];
        assert!(matches!(
            Page::from_bytes(&short),
            Err(Error::InvalidPageSize {
                found,
                expected: PAGE_SIZE
            }) if found == PAGE_SIZE - 1
        ));

        let long = [0u8; PAGE_SIZE + 1];
        assert!(matches!(
            Page::from_bytes(&long),
            Err(Error::InvalidPageSize {
                found,
                expected: PAGE_SIZE
            }) if found == PAGE_SIZE + 1
        ));
    }

    #[test]
    fn mutable_access_updates_page_contents() {
        let mut page = Page::zeroed();

        page.as_bytes_mut()[0] = 0x12;
        page.as_bytes_mut()[PAGE_SIZE - 1] = 0x34;

        assert_eq!(page.as_bytes()[0], 0x12);
        assert_eq!(page.as_bytes()[PAGE_SIZE - 1], 0x34);
        assert_eq!(page, Page::from_bytes(page.as_bytes()).expect("valid page"));
    }

    #[test]
    fn full_page_round_trips_through_bytes() {
        let bytes = mutating_pattern(7);
        let page = Page::from_bytes(&bytes).expect("valid page length");

        assert_eq!(page.as_bytes(), &bytes);
    }
}
