# KorekuDB Storage File Format Specification

**Document:** Storage File Format Specification
**Format Version:** 1.0 (major 1, minor 0)
**Status:** Finalized and implemented in M1 (`src/storage/`)
**Byte Order:** Little-endian for all multi-byte numeric fields
**Header Size:** 4096 bytes (separate property)
**Page Size:** 4096 bytes (separate property)
**Related:** ADR-0005, ADR-0006, ADR-0007, ADR-0008, ADR-0025

## 1. Overview and scope

This specification defines the version 1.0 **page-oriented storage file**: a
single file consisting of one fixed-size database header followed by zero or
more fixed-size data pages. `StorageFile` in `src/storage/file.rs` implements
this format.

In the target multi-file database directory architecture (ADR-0004), storage
files hold catalog, table/heap and index data inside a database's directory.
M1 implements only the reusable single-file format and operations described
here; it does not implement the directory manager, WAL segments, record
layouts, index page formats, page checksums, or encryption metadata. WAL
segments (M2) and backup manifests (M10) are separate formats.

The storage format is independent of the database server, operating system, and
language SDKs. All implementations must follow this specification when reading
or writing KorekuDB storage files.

## 2. File layout

```text
KorekuDB Storage File
├── Database Header   (4096 bytes, file offset 0)
├── Page 0            (4096 bytes, file offset 4096)
├── Page 1            (4096 bytes, file offset 8192)
├── Page 2            (4096 bytes, file offset 12288)
└── ...
```

| Component | File offset | Size |
|---|---:|---:|
| Database Header | `0` | `HEADER_SIZE` (4096) bytes |
| Page `p` | `HEADER_SIZE + p * PAGE_SIZE` | `PAGE_SIZE` (4096) bytes |

For format 1.0 with `P = PAGE_COUNT` pages:

```text
FILE_LENGTH = HEADER_SIZE + (P * PAGE_SIZE)
```

`HEADER_SIZE` and `PAGE_SIZE` are separate format properties with separate
header fields even though both are 4096 in version 1.0. Page 0 is the first
page immediately after the header. A file containing only a valid header
(`P = 0`, length 4096) is valid.

The page count is **derived** from the validated file length in version 1.0; it
is not stored in the header. Every byte of the file belongs either to the
header or to an allocated page; there is no trailing slack and no sparse
allocation.

## 3. Database header

The header occupies the first 4096 bytes of the file. It identifies the file as
a KorekuDB storage file, declares its format properties, carries the database
identity, and protects itself with a checksum.

### 3.1 Field layout

| Field | Offset | Size | Encoding | Version 1.0 value / rule |
|---|---:|---:|---|---|
| Magic Identifier | 0 | 8 | ASCII bytes | `KOREKUDB` |
| Format Major Version | 8 | 2 | `u16` LE | `1` |
| Format Minor Version | 10 | 2 | `u16` LE | `0` |
| Header Size | 12 | 4 | `u32` LE | `4096` |
| Page Size | 16 | 4 | `u32` LE | `4096` |
| Feature Flags | 20 | 4 | `u32` LE | `0` (no bits defined) |
| Database Identifier | 24 | 16 | raw bytes | not all zero |
| Header Checksum | 40 | 4 | `u32` LE | CRC-32/ISO-HDLC (section 3.8) |
| Reserved | 44 | 4052 | zero-filled | every byte must be `0x00` |

All multi-byte numeric fields are little-endian. Encoding is deterministic:
the same `DatabaseHeader` always produces identical bytes (reserved and unused
bytes zero-filled, checksum computed last).

### 3.2 Magic identifier

The magic is the eight ASCII bytes `KOREKUDB`:

```text
4B 4F 52 45 4B 55 44 42
```

A file whose header does not begin with these bytes is rejected with
`HeaderError::InvalidMagic`.

### 3.3 Format version

Format version 1.0 is represented as major `1`, minor `0`.

Compatibility rules for version 1.0 readers:

- A major version other than `1` is unsupported
  (`HeaderError::UnsupportedMajorVersion`).
- A minor version greater than `0` is unsupported
  (`HeaderError::UnsupportedMinorVersion`). Older minor versions are accepted
  only when the specification guarantees compatibility; none exist below 0.
- A change that breaks interpretation of existing files requires a new major
  version. A backward-compatible addition may use a minor version, but readers
  reject newer minor versions until they implement them.

### 3.4 Header size

Header size is fixed at 4096 bytes in version 1.0 and is recorded in the
header. Readers must reject any other value (`HeaderError::InvalidHeaderSize`).
Readers never guess or probe alternative header sizes.

### 3.5 Page size

Page size is fixed at 4096 bytes in version 1.0 and is recorded separately in
the header. Readers must reject any other value (`HeaderError::InvalidPageSize`).
All pages in a file share the declared page size. Future format versions may
support other page sizes (OQ-04); version 1.0 does not.

### 3.6 Feature flags

Feature flags describe optional storage-format capabilities. Version 1.0
defines no feature bits:

```text
FEATURE_FLAGS = 0x00000000
```

Every bit is currently reserved. Readers must reject a header with any
non-zero feature flag bit (`HeaderError::UnsupportedFeatureFlags`) instead of
silently misinterpreting unknown storage behaviour. Feature bits are assigned
only by a format specification revision.

### 3.7 Database identifier

The database identifier is a 16-byte opaque value at offset 24.

- It must not consist solely of zero bytes (`HeaderError::InvalidDatabaseId`).
- It identifies the database that owns the file and is preserved unchanged when
  a file is opened and when the header is re-encoded.
- The header module validates and serializes it; it does **not** generate it.
  The creation layer supplies it. Generation must use a cryptographically secure
  random source (recommended UUIDv4 / RFC 9562 random 128-bit value); the exact
  mechanism is resolved in M5 (ADR-0006, OQ-01).
- It is not a secret. No password, key, token, or encryption material may ever
  be stored in a header (ADR-0006).

In M1 a storage file is standalone; associating multiple files with a database
and detecting duplicate identifiers inside a data directory is the future
directory/catalog manager's responsibility.

### 3.8 Header checksum

The checksum is **CRC-32/ISO-HDLC** (commonly "IEEE CRC-32", as used by zlib and
Ethernet):

| Parameter | Value |
|---|---|
| Polynomial | `0x04C11DB7` (normal), reflected `0xEDB88320` |
| Initial value | `0xFFFFFFFF` |
| Input reflection | yes (LSB-first, reflected algorithm) |
| Output reflection | yes (inherent in reflected algorithm) |
| Final XOR | `0xFFFFFFFF` |
| Coverage | all 4096 header bytes, offsets `0..=4095` |

Calculation procedure:

1. Construct the 4096-byte header with bytes 40..43 (checksum field) set to
   `0x00`.
2. Compute CRC-32/ISO-HDLC over all 4096 bytes in order from offset 0 to 4095.
3. Store the resulting `u32` at offset 40 in little-endian order
   (`bytes[40]` = least significant byte).

Verification procedure: copy the 4096 header bytes, read the stored checksum at
offset 40, zero bytes 40..43 in the copy, recompute CRC-32 over the copy, and
compare with the stored value.

Known-answer check: `CRC32("123456789") = 0xCBF43926`. The implementation is
dependency-free and covered by unit tests (`storage/header.rs`).

The checksum detects accidental corruption only. It is not cryptographic
integrity, authentication, or tamper protection.

### 3.9 Reserved bytes

Bytes `44..=4095` (4052 bytes) are reserved. In format 1.0 every reserved byte
must be zero. A non-zero byte is rejected with
`HeaderError::NonZeroReservedByte { offset }` reporting its absolute header
offset. Future versions may assign meaning to reserved bytes under the version
rules; no meaning is assigned in 1.0.

## 4. Data pages

### 4.1 Page representation

A page is exactly `PAGE_SIZE` (4096) bytes. `storage::page::Page` is an owned,
zero-initializable `[u8; 4096]` wrapper providing:

- `Page::zeroed()` — newly constructed page filled with zero bytes;
- `Page::from_bytes(&[u8])` — checked construction (wrong length yields
  `Error::InvalidPageSize`);
- `as_bytes()` / `as_bytes_mut()` — safe shared/mutable byte access;
- `Default` (zeroed), `Clone`, `PartialEq`, `Eq`, `Debug`.

Pages have no structural metadata in version 1.0: no page header, page type,
page checksum, LSN, or free-space pointer. Record and index page formats and
page checksums belong to later milestones (OQ-05) and must be introduced with
format versioning. The page abstraction does not depend on networking or async
runtimes.

### 4.2 Page identifiers

Page identifiers are unsigned 64-bit integers (`u64`). Page IDs start at `0`
for the first page after the header. Allocated IDs are contiguous:
`0 .. page_count - 1`.

A page identifier is valid only if `page_id < page_count`. Reading or writing
any other identifier returns `Error::InvalidPageId { page_id, page_count }`
without performing I/O. There is no sparse allocation and no free list in 1.0.

### 4.3 Page offset

```text
offset(page_id) = HEADER_SIZE + (page_id * PAGE_SIZE)
```

For example: page 0 → 4096, page 1 → 8192, page 2 → 12288. Offsets and file
sizes must be computed with checked arithmetic (`u64`). If multiplication,
addition, or the resulting end offset would overflow, or the end offset exceeds
`i64::MAX` (the portable maximum seekable file offset), the operation fails
with `Error::ArithmeticOverflow` instead of wrapping or truncating.

### 4.4 Page allocation

Allocation appends one zero-initialized page at the current end of the file:

1. The new page ID is the current `page_count`.
2. The offset is computed from that ID.
3. 4096 zero bytes are written at that offset.
4. Only after the write succeeds does the in-memory page count increase by one
   and the new ID get returned.

Allocation does not synchronize the file. A newly allocated page therefore
contains all zero bytes; callers may then write meaningful content with
`write_page`. Allocation is not atomic or crash-safe in M1: a failed write can
leave a partially extended page, and reopening detects the resulting invalid
file length. Free-space reuse and WAL-logged allocation are future work
(ADR-0025, OQ-06).

### 4.5 Page read and write semantics

- `read_page(page_id)` validates the ID, seeks to the page offset, and reads
  exactly 4096 bytes into a `Page`. Short reads are reported as I/O errors.
- `write_page(page_id, &page)` validates the ID, seeks to the offset, and
  writes all 4096 bytes. It accepts only a `Page`, so a partial/short logical
  page cannot be passed. Writes do not implicitly sync.
- Neither operation fails silently; all OS errors are mapped to typed errors
  with operation and path context.

## 5. Validation when opening an existing file

`StorageFile::open` requires read and write access and validates in this
order:

1. **Minimum length:** metadata length must be at least `HEADER_SIZE`. Shorter
   files are rejected with `Error::InvalidFileLength`.
2. **Header read:** read exactly the first 4096 bytes, then decode the header.
3. **Header decoding order** (`DatabaseHeader::decode`):
   1. input slice length equals 4096 (`HeaderError::InvalidLength`);
   2. magic identifier (`HeaderError::InvalidMagic`);
   3. stored CRC-32 against the recomputed checksum
      (`HeaderError::ChecksumMismatch`) — checksum is verified *before*
      interpreting semantic fields, so corruption in a version, size, flag,
      identifier, or reserved byte is reported as checksum corruption when the
      checksum was not updated;
   4. format major version (`UnsupportedMajorVersion`);
   5. format minor version (`UnsupportedMinorVersion`);
   6. header size (`InvalidHeaderSize`);
   7. page size (`InvalidPageSize`);
   8. feature flags (`UnsupportedFeatureFlags`);
   9. database identifier non-zero (`InvalidDatabaseId`);
   10. reserved bytes 44..4095 all zero (`NonZeroReservedByte { offset }`).
4. **Data-section length:** with the validated header sizes
   (`header_size = 4096`, `page_size = 4096`), require
   `(file_length - header_size) % page_size == 0` and derive
   `page_count = (file_length - header_size) / page_size`. Any remainder is
   rejected with `Error::InvalidFileLength`.

A malformed file is always rejected. KorekuDB never silently repairs,
truncates, extends, or rewrites a file during open validation.

## 6. File length validation and integrity

For version 1.0 the only valid file lengths are `4096 + P * 4096` for integer
`P >= 0`:

- length `< 4096` → invalid (file shorter than header);
- length `4096 + 1..4095 mod 4096` (incomplete trailing page) → invalid;
- length `4096 + P * 4096` → valid header-only/with `P` pages.

The file is checked only via its header and length at open. Page contents are
not validated in M1 because version 1.0 defines no page checksums or page
structure.

## 7. File operations and failure behaviour

| Operation | Behaviour |
|---|---|
| Create | Requires a path that does not exist. Uses create-new semantics, so an existing file is never overwritten (`Error::FileAlreadyExists`); if the file exists but is inaccessible, the error is reported instead. The database ID must be non-zero (validated before any file is created). Writes the encoded header, then calls `sync_all` before returning. If header write/sync fails the error is returned; the partially created file may remain on disk for the caller to inspect/remove. |
| Open | Opens read+write (a read-only file fails with `Error::PermissionDenied`). Validates as in section 5. |
| Allocate page | Appends one zeroed page; see 4.4. No implicit sync. |
| Read page | Bounded by `page_count`; no I/O for an invalid ID. |
| Write page | Bounded by `page_count`; overwrites an allocated page in place. No implicit sync. |
| Sync | Calls `sync_all` and reports any failure (`Error::Io` / `Error::PermissionDenied`). |
| Accessors | The validated header, header size, page size, page count and path are readable without I/O. |

Error mapping: `io::ErrorKind::PermissionDenied` becomes
`Error::PermissionDenied { operation, path, source }`; `AlreadyExists` during
create-new becomes `Error::FileAlreadyExists { path }`; all other OS errors
become `Error::Io { operation, path, source }`. Storage arithmetic failures
become `Error::ArithmeticOverflow { context }`. No production path in the
storage modules uses `unwrap`, `expect`, or panics.

## 8. Durability and recovery in M1

Version 1.0 with M1 code provides persistent page storage only. It does
**not** provide:

- transactional atomicity or rollback;
- atomic multi-page updates;
- crash recovery;
- write-ahead logging;
- group commit;
- page checksums or page-level integrity validation;
- automatic repair of any inconsistency.

Applications that need durable persistence must call `sync` explicitly and
treat any error as a durability failure. A crash or I/O failure during a write
or allocation can leave a partially written page or an invalid file length;
reopening reports the condition as an error and never repairs it. Page writes
are assumed to be issued through one `StorageFile` handle at a time; a
data-directory-level locking policy is future work (OQ-20).

Planned later capabilities: WAL, commit/rollback, crash recovery, buffer pool,
page checksums, consistency checks (M2–M4, ADR-0025).

## 9. Compatibility and evolution

The storage format is a compatibility contract between KorekuDB releases.

- Version 1.0 files must remain readable by future releases (or be migrated by
  an explicit, documented, tested migration).
- Changes to the on-disk format must be documented here and in an ADR before
  implementation. Unknown major/minor versions and unknown feature flags are
  rejected, never guessed.
- Reserved bytes 44..4095 and feature flag bits are the extension space. M1
  adds no speculative fields (no encryption metadata, replication metadata, or
  placeholder structures).
- Future needs and intended hooks are listed in ADR-0025: page checksums/page
  types (M2–M3), WAL (M2), encryption metadata (M9, OQ-02), backup/PITR (M10),
  replication (M11), file-role metadata (OQ-03).

## 10. Implementation map (M1)

| Item | Location |
|---|---|
| Constants `HEADER_SIZE`, `PAGE_SIZE` | `src/storage/mod.rs` |
| Magic, version constants, offsets | `src/storage/header.rs` |
| `DatabaseHeader`, `HeaderError`, CRC-32 | `src/storage/header.rs` |
| `Page` | `src/storage/page.rs` |
| `StorageFile` | `src/storage/file.rs` |
| `Error`, `Result` | `src/error.rs` |
| Unit tests (header, page) | `#[cfg(test)]` modules in source files |
| Integration tests (file lifecycle) | `tests/storage_tests.rs` |

### Revision note

The initial draft of this document (pre-M1) specified the header layout above
but left the file operations and checksum validation order implicit. M1
finalized: checksum verification before semantic header validation; exact error
mapping; create-new and sync behaviour; derived page count with checked
arithmetic; zero-filled append allocation; explicit validation order; and the
non-transactional failure model. The field layout and version 1.0 bytes are
unchanged from the reviewed draft.
