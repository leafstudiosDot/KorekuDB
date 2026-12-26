# KorekuDB Data Type System Specification

**Status:** M0 design (ADR-0010); **not implemented in M1** (planned for M5,
SQL integration M7)
**Related:** PRD-08, PRD-09, ADR-0010, OQ-07, OQ-08, OQ-09, OQ-16

This document defines the architecture of the extensible KorekuDB type system:
type identifiers, SQL names and aliases, canonical serialization, NULL
semantics, validation and overflow rules, and how the same type definitions
apply across SQL, native APIs, storage, WAL, replication, backups, and SDKs.
Values marked "proposed" are engineering recommendations that will be frozen
with the M5 catalog format.

## 1. Principles

1. **NULL is a value state, not a data type.** There is no NULL type ID and no
   sentinel value inside encoded data; NULL state is carried by record/value
   metadata (null bitmap).
2. **Identity columns and sequences are database features, not storage types.**
   `SERIAL`, `BIGSERIAL`, `IDENTITY`, and sequence defaults map to ordinary
   integer types plus catalog/WAL-managed sequence behavior.
3. **Stable, versioned type identifiers.** Every type has an explicit numeric
   ID that is never reused and never depends on Rust enums, names, locales, or
   PostgreSQL OIDs.
4. **Architecture-independent canonical serialization.** Encodings are defined
   byte-by-byte, packed, with explicit endianness. Host `usize`/`isize`,
   `#[repr(C)]` memory images, and padding are never persisted.
5. **Safe arithmetic and validated lengths.** Overflow is detected and reported;
   string/byte length bounds and parameter bounds are validated on input, during
   computation, and on decode.
6. **One type definition everywhere.** SQL, native API, storage rows, WAL
   records, replication changes, backup restores, and SDKs use the same type
   IDs and canonical value encodings. PostgreSQL wire compatibility is a
   translation layer, not a second type system.
7. **Extensible by catalog.** User-defined ENUM, DOMAIN, and COMPOSITE types,
   and later extension-supplied types, receive catalog-assigned IDs and
   descriptors without changing built-in IDs.

## 2. Type identifier strategy

A type identifier is a `u32` allocated from this registry:

| Range | Purpose | Status |
|---|---|---|
| `0x0000_0000` | Invalid / reserved (never a valid type) | Reserved |
| `0x0000_0001..=0x0000_00FF` | Built-in scalar and container types | Defined below (frozen at M5) |
| `0x0000_0100..=0x0000_0FFF` | Reserved for future built-in types | Reserved |
| `0x0000_1000..=0x0000_FFFF` | Reserved built-in extensions (e.g., future network/AI types) | Reserved |
| `0x0001_0000..=0x7FFF_FFFF` | Catalog-assigned user-defined / extension types (ENUM, DOMAIN, COMPOSITE, ...) | Allocated by each database catalog |
| `0x8000_0000..=0xFFFF_FFFF` | Reserved; must never appear in persisted data or valid descriptors | Reserved |

Rules:

- IDs are allocated monotonically and **never reused**, even if a type becomes
  deprecated.
- Built-in IDs are frozen when the M5 catalog format is finalized. Changing a
  built-in ID or its canonical encoding requires a storage format major version
  change and documentation.
- Parameterized types are identified by their type ID plus a type modifier /
  parameter record (for example `VARCHAR(32)`, `DECIMAL(18, 4)`, `VECTOR(768)`,
  `ARRAY<INT32>`). Parameters are stored with the type descriptor in the
  catalog and validated when applied. Two columns with different parameters
  share a type ID but not necessarily the same descriptor.
- Catalog-assigned IDs are local to a database. Logical replication and dumps
  carry type descriptors (names/definitions) so IDs are never assumed portable
  between databases; physical file copies/backups remain within the same
  database identity.
- Decoders reject unknown type IDs with an explicit error; they never guess a
  layout.
- PostgreSQL type OIDs used on the PG wire protocol are maintained in a
  separate compatibility mapping table (M8) and have no role in KorekuDB
  storage or internal type identity.
- Extension type ID governance is OQ-16; extensions may only allocate from the
  catalog-assigned range.

## 3. Built-in types

The table below is the proposed initial registry. "Canonical encoding" is the
serialized value payload; the record layer frames values (section 6). Default
maximum sizes/parameters are proposals to be frozen at M5.

### 3.1 Boolean

| Type | ID | Encoding / semantics |
|---|---:|---|
| `BOOL` (alias `BOOLEAN`) | 1 | 1 byte: `0x00` false, `0x01` true; any other byte is invalid. |

### 3.2 Integers

| Type | PG-style aliases | ID | Encoding |
|---|---|---:|---|
| `INT8` | `TINYINT` (Koreku alias) | 2 | 8-bit two's complement, 1 byte |
| `INT16` | `SMALLINT` | 3 | 16-bit two's complement, 2 bytes LE |
| `INT32` | `INT`, `INTEGER` | 4 | 32-bit two's complement, 4 bytes LE |
| `INT64` | `BIGINT` | 5 | 64-bit two's complement, 8 bytes LE |
| `UINT8` | — | 6 | unsigned 8-bit, 1 byte |
| `UINT16` | — | 7 | unsigned 16-bit, 2 bytes LE |
| `UINT32` | — | 8 | unsigned 32-bit, 4 bytes LE |
| `UINT64` | — | 9 | unsigned 64-bit, 8 bytes LE |

`INT` and `INTEGER` are always aliases for signed 32-bit `INT32` (confirmed
requirement). `INT64` is signed 64-bit. Integer arithmetic is checked; overflow
in casts, arithmetic, aggregation, and decoding raises an error, never wraps
silently (section 7).

### 3.3 Floating point and exact decimal

| Type | Aliases | ID | Encoding / semantics (proposed) |
|---|---|---:|---|
| `FLOAT32` | `REAL`, `FLOAT4` | 10 | IEEE 754 binary32, 4 bytes LE |
| `FLOAT64` | `DOUBLE PRECISION`, `FLOAT8` | 11 | IEEE 754 binary64, 8 bytes LE |
| `DECIMAL` | `NUMERIC` (PG alias, planned) | 12 | Exact decimal: type modifier `(precision, scale)`, precision 1..=1000, scale 0..=precision; variable-length canonical encoding (OQ-07) |

- FLOAT32/FLOAT64 support IEEE special values (±0, ±Infinity, NaN) and preserve
  the encoded bit pattern when stored. NaN canonicalization, NaN ordering in
  SQL, and hashing follow the SQL/executor specification (M7).
- DECIMAL is exact base-10 arithmetic: precision is the maximum total number of
  decimal digits; scale is the number of digits after the decimal point.
  Arithmetic results are rounded to scale per the M5/M7 specification, and
  exceeding precision raises an overflow error. Binary encoding is
  length-prefixed and versioned (OQ-07).
- A bare `DECIMAL` without parameters uses an implementation-defined default
  documented with the SQL dialect; explicit precision/scale is recommended.

### 3.4 Character and binary strings

| Type | Aliases | ID | Encoding / semantics |
|---|---|---:|---|
| `STRING` | `TEXT` | 13 | Variable-length UTF-8 bytes, unbounded; canonical string type |
| `CHAR` | `CHARACTER` | 14 | Fixed-length `CHAR(n)`: exactly `n` characters, blank-padded on storage (`n >= 1`, default `n = 1`); UTF-8 bytes |
| `VARCHAR` | `CHARACTER VARYING` | 15 | Variable-length up to `n` characters (`VARCHAR(n)`), or unbounded when no length is given; UTF-8 bytes |
| `BYTEA` | `BLOB`, `BINARY` (Koreku alias, planned) | 16 | Variable-length opaque byte string, no character-set interpretation |

- Database encoding is UTF-8 initially. Invalid UTF-8 is rejected on input and
  decode. All byte lengths are validated before allocation.
- Lengths for `CHAR(n)`/`VARCHAR(n)` are measured in Unicode scalar values
  (code points), not bytes and not grapheme clusters. `CHAR(n)` insertion pads
  with spaces if shorter and rejects longer values (unless the SQL standard
  truncation rule is explicitly chosen in M7); `VARCHAR(n)` rejects values
  longer than `n` code points. Byte length limits are enforced separately.
- No implicit Unicode normalization or case folding is applied to stored data;
  equality is code-point equality unless a future collation feature is added.
  Default collation is binary/code-point order.
- `STRING` and `TEXT` are the same type ID and storage representation (the
  confirmed requirement names both; `STRING` is canonical).
- `BYTEA` and `BLOB` are the same type ID and storage representation (`BYTEA`
  is canonical).

### 3.5 Boolean-adjacent identifiers

| Type | ID | Encoding / semantics |
|---|---:|---|
| `UUID` | 17 | 16 bytes in RFC 9562 network byte order (big-endian byte sequence as written in canonical `xxxxxxxx-xxxx-...` form). No version-specific validation is imposed on stored values beyond 16-byte length. |

### 3.6 Date, time, and intervals (proposed; OQ-08)

| Type | PG-style aliases | ID | Encoding / semantics |
|---|---|---:|---|
| `DATE` | — | 18 | Signed 32-bit count of days since 2000-01-01 (4 bytes LE) |
| `TIME` | `TIME WITHOUT TIME ZONE` | 19 | Signed 64-bit count of microseconds since midnight (8 bytes LE), range 00:00:00..=24:00:00, no time zone, no leap seconds |
| `TIMESTAMP` | `TIMESTAMP WITHOUT TIME ZONE` | 20 | Signed 64-bit count of microseconds since 2000-01-01 00:00:00 without time zone (8 bytes LE) |
| `TIMESTAMPTZ` | `TIMESTAMP WITH TIME ZONE` | 21 | Signed 64-bit count of microseconds since 2000-01-01 00:00:00 UTC (8 bytes LE); represents an absolute instant |
| `INTERVAL` | — | 22 | Months (`i32` LE), days (`i32` LE), microseconds (`i64` LE) — 16 bytes; months and days are not converted to fixed durations |

- **TIMESTAMP** stores a local date-time with no zone; **TIMESTAMPTZ** stores a
  UTC instant. Text input for TIMESTAMPTZ with an offset/zone is converted to
  UTC; display uses the session time zone. No zone name/offset is stored per
  value.
- Epoch 2000-01-01 matches common SQL tooling expectations and keeps values
  compact. Leap seconds are not represented. Valid ranges and overflow on
  arithmetic are checked (64-bit microseconds span roughly ±292,000 years from
  2000; a narrower SQL range may be specified in M5).
- `TIME WITH TIME ZONE` is not in the initial type list; whether to add
  `TIMETZ` later is OQ-08.
- Interval arithmetic and normalization (e.g., months vs days) follow the
  PostgreSQL-style model; full semantics are specified with M5/M7.

### 3.7 Structured data

| Type | ID | Semantics |
|---|---:|---|
| `JSON` | 23 | Stores validated JSON text as UTF-8, preserving original whitespace, key order, number spelling, and duplicate keys as written. |
| `JSONB` | 24 | Stores parsed JSON in a canonical binary representation: duplicate object keys resolved (proposed: last key wins), object keys sorted for canonical output, numbers preserved exactly as decimal text or a specified numeric form. Exact binary layout is OQ-09. |
| `ARRAY` | 28 | Parameterized by element type: dimensions, lower bounds (default 1), element count limits, and per-element NULL state. Encodes dimension metadata, lower bounds, element descriptors, and elements in order. Multi-dimensional and nested arrays are allowed. |
| `ENUM` | catalog ID | User-defined ordered set of labels defined in the catalog. Values store a reference to a label (catalog-assigned ordinal) with label text available from the type descriptor; type evolution (adding/renaming labels) is transactional DDL in M5/M7. |
| `DOMAIN` | catalog ID | Named type with a base type plus constraints (NOT NULL, CHECK); stored values use the base type's encoding. |
| `COMPOSITE` | catalog ID | Ordered named fields, each with its own type ID, parameters, and NULL state; stored as a length-framed field sequence. |

### 3.8 Network address types (proposed)

| Type | ID | Encoding / semantics |
|---|---:|---|
| `INET` | 25 | Address family (1 byte: 4 or 6), prefix length (1 byte), address (16 bytes; IPv4 uses the IPv4-mapped form or a specified 4-byte-with-zero-padding scheme fixed in M5). Host bits are allowed. |
| `CIDR` | 26 | Same layout as INET, but host bits beyond the prefix must be zero; input with non-zero host bits is rejected or normalized according to the M5 specification. |

### 3.9 AI / vector types (proposed; OQ-09)

| Type | ID | Encoding / semantics |
|---|---:|---|
| `VECTOR` | 27 | Parameterized by element type (initially `FLOAT32` only) and fixed dimension (`dimension >= 1`, proposed maximum 16,000). Encoded as dimension metadata in the type descriptor and `dimension` IEEE 754 binary32 values, 4 bytes LE each. Dimension mismatch errors are checked on insert/cast/index operations. |

Vector indexes and vector distance operators are M6/M14 features built on the
`VECTOR` type.

### 3.10 Reserved names

`NULL` is not a type. `SERIAL`, `SMALLSERIAL`, `BIGSERIAL`, `IDENTITY`, and
sequence names are catalog/syntax features. Internal/unsupported PostgreSQL
pseudo-types (for example `"char"`, `regclass`, `oidvector`, `anyelement`) are
not user storage types; any PG compatibility representations live only in the
compatibility layer.

## 4. SQL name resolution and aliases

- Type names are resolved case-insensitively for unquoted SQL identifiers,
  following the SQL/PG identifier rules defined in `sql-compatibility.md`.
- Aliases map to the canonical type ID at bind time; the canonical identity is
  what is stored and compared in metadata.
- Initially supported alias set (extended with documentation and tests as the
  compatibility matrix grows): `BOOLEAN`→`BOOL`; `SMALLINT`→`INT16`;
  `INT`, `INTEGER`→`INT32`; `BIGINT`→`INT64`; `REAL`, `FLOAT4`→`FLOAT32`;
  `DOUBLE PRECISION`, `FLOAT8`→`FLOAT64`; `TEXT`→`STRING`;
  `CHARACTER VARYING(n)`→`VARCHAR(n)`; `CHARACTER(n)`→`CHAR(n)`;
  `BLOB`→`BYTEA`; `TIMESTAMP WITHOUT TIME ZONE`→`TIMESTAMP`;
  `TIMESTAMP WITH TIME ZONE`→`TIMESTAMPTZ`;
  `TIME WITHOUT TIME ZONE`→`TIME`; `NUMERIC`→`DECIMAL`.
- `SERIAL`/`BIGSERIAL`/`IDENTITY` are translated by DDL into an integer column
  plus a sequence/identity definition; they never get type IDs.

## 5. NULL semantics

- NULL is tracked by a per-value null indicator (record null bitmap; per-element
  bitmap for arrays/composites). A NULL value carries no payload bytes.
- Type IDs describe the declared type of a slot even when the value is NULL.
- SQL three-valued logic applies to comparisons and boolean operators with
  NULL; `IS NULL` / `IS DISTINCT FROM` are the null-safe forms. NOT NULL and
  CHECK constraints are evaluated at insert/update; domain constraints include
  the base type's constraints.
- NULL never appears as a type ID, function name, or serialization tag.

## 6. Canonical serialization architecture

Type serialization is defined independently of Rust/FFI memory layout:

1. **Fixed-width scalars** (integers, floats, temporal values, UUID, BOOL) are
   encoded as defined in section 3. Multi-byte numeric fields are
   little-endian, except UUID which uses its standard RFC 9562 byte order
   (explicitly big-endian byte sequence).
2. **No padding or alignment bytes** are persisted. Values are packed.
3. **Variable-length values** (strings, BYTEA, JSON, JSONB, DECIMAL, arrays,
   composites, vectors optionally) are framed with a `u32` byte-length prefix
   in the canonical value encoding, with a defined maximum length; decoders
   validate that the length matches available input before allocating.
4. **Composite/array values** encode element/field payloads recursively in
   declared order with their own null bitmaps and nested length frames.
5. **Record/row framing** (M5): a row carries a null bitmap over its columns
   followed by non-null column payloads in column order; the exact header is
   specified with the record format in M5. Rows/WAL records/replication
   messages/backup dumps embed canonical value payloads rather than
   architecture-specific structs.
6. **Endianness:** fixed-width numeric payloads are little-endian as defined
   above; protocol framing (native protocol and PG wire) defines its own byte
   order for framing fields and translates payloads only where the protocol
   requires it. PG wire messages use network byte order for protocol integers,
   with values converted at the adapter boundary.
7. **Versioning:** the type registry and value encodings are tied to the
   database catalog/storage format version. Adding new built-in types is a
   backward-compatible catalog/registry addition (documented, with type ID
   allocation); changing an existing encoding requires a major format version
   and a migration plan. Unknown type IDs or unsupported type-descriptor
   features are rejected on decode.
8. **Consistency:** storage, WAL replay, replication apply, backup/restore, the
   native protocol, and SDKs use these definitions. The PG wire adapter maps
   between canonical encodings and PG text/binary formats per the compatibility
   matrix, without altering stored data.

## 7. Overflow, bounds, and validation

- Integer arithmetic (`+`, `-`, `*`, `/`, negation, `abs`, SUM/AVG over
  integers), casts between numeric types, and sequence increments are checked.
  Overflow produces an explicit error (`numeric value out of range` class) and
  never wraps silently.
- FLOAT32/FLOAT64 arithmetic follows IEEE 754; overflow to infinity is detected
  and reported where SQL semantics require an error. Division by zero is an
  error for integers and DECIMAL; float division follows IEEE (infinity/NaN) as
  specified in M7.
- DECIMAL operations check precision and scale; exceeding precision raises an
  overflow error; scale reduction uses documented rounding.
- String/byte values are validated on input, cast, concatenation, decode, and
  index key construction: UTF-8 validity, declared length limits, and byte
  size limits (exact per-value byte limits are specified in M5).
- Temporal values are range-checked; `INTERVAL` and date/time arithmetic detect
  overflow.
- Vector dimensions/element types are validated at bind/insert/decode.
- Type parameters (lengths, precision, scale, dimensions) are validated when
  the type descriptor is created and when a value is encoded/decoded.

## 8. Extensibility

- New built-in types require documentation here, an assigned ID, a canonical
  encoding, and tests; they are introduced with format versioning rules.
- ENUM, DOMAIN, and COMPOSITE are created/dropped through DDL and receive
  catalog-assigned IDs. Dropping a type in use follows dependency rules defined
  in the catalog specification (M5).
- Extension-provided types (M14, ADR-0022) must register through the catalog,
  allocate IDs in the catalog range, provide serialize/deserialize/compare/hash
  operations inside the extension sandbox, and never claim built-in IDs. ID
  governance is OQ-16.

## 9. Open questions and implementation status

| Question | Milestone |
|---|---|
| OQ-07 DECIMAL encoding and limits | M5 |
| OQ-08 temporal ranges, TIMETZ, INTERVAL details | M5 |
| OQ-09 JSONB canonical binary form, VECTOR limits, structured-type catalog representation | M5 |
| OQ-16 registry governance and extension type IDs | M5/M14 |

**Implementation status:** No type registry, value encoding, or SQL type
handling exists in M1. M1's `Page` abstraction is deliberately type-agnostic.
The registry and core encodings are implemented in M5; SQL name resolution,
operators, and casts in M7; PG wire mappings in M8; cross-subsystem consistency
tests are required as each consuming subsystem lands.
