//! The canonical archive container.
//!
//! `docs/format.md`, *Canonical serialisation, and where zip fights it*, lists
//! every zip default a writer has to pin, because every one of them is
//! non-canonical out of the box:
//!
//! - entry order fixed, sorted by path;
//! - modification times fixed to 1980-01-01 00:00:00, the earliest a zip date
//!   field expresses, so there is no question of it having come from a clock;
//! - no directory entries;
//! - compression fixed per entry kind — Deflate for JSON, Stored for PNG, which
//!   keeps a payload extractable in one step and is what `TOOL-3` rests on;
//! - no extra fields, and external attributes pinned to `0644`, which carries
//!   no umask;
//! - names UTF-8, with no platform path separators.
//!
//! This is a second implementation of those rules, beside the one in
//! `crates/rigel-fixtures`. That duplication is the point: both are written
//! from the specification rather than from `rigel-format`, and two independent
//! writers agreeing is evidence the specification says what it means.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;

/// One entry of the archive.
pub struct Entry {
    pub name: String,
    pub data: Vec<u8>,
}

impl Entry {
    pub fn new(name: impl Into<String>, data: Vec<u8>) -> Self {
        Entry {
            name: name.into(),
            data,
        }
    }
}

fn fixed_time() -> zip::DateTime {
    zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).expect("1980-01-01 is a valid zip date")
}

/// A PNG is already deflated inside its own container, so storing it keeps the
/// payload extractable with no second pass.
fn method_for(name: &str) -> zip::CompressionMethod {
    if name.ends_with(".png") {
        zip::CompressionMethod::Stored
    } else {
        zip::CompressionMethod::Deflated
    }
}

/// Write entries into a canonical archive.
///
/// Sorting happens here rather than at the call site, so a caller cannot
/// accidentally make the bytes depend on the order it listed its entries in.
pub fn write(mut entries: Vec<Entry>) -> Vec<u8> {
    entries.sort_by(|a, b| a.name.cmp(&b.name));

    let mut buffer = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        for entry in &entries {
            assert!(
                !entry.name.contains('\\'),
                "entry names carry no platform path separator: {}",
                entry.name
            );
            assert!(
                !entry.name.ends_with('/'),
                "the canonical writer emits no directory entry: {}",
                entry.name
            );
            let options = SimpleFileOptions::default()
                .compression_method(method_for(&entry.name))
                .last_modified_time(fixed_time())
                .large_file(false)
                .unix_permissions(0o644);
            writer
                .start_file(entry.name.clone(), options)
                .expect("archive entry starts");
            writer.write_all(&entry.data).expect("archive entry writes");
        }
        writer.finish().expect("archive finishes");
    }
    buffer.into_inner()
}
