use std::collections::HashMap;
use std::path::Path;

use super::arc_sidebar::bounded_read;

const MAXIMUM_FILE_BYTES: u64 = 64 << 20;
const MAXIMUM_TOTAL_BYTES: usize = 256 << 20;
const MAXIMUM_FILES: usize = 4_096;
const MAXIMUM_BLOCK_BYTES: usize = 32 << 20;
const MAXIMUM_INFLATED_BYTES: usize = 1 << 30;
const FOOTER_BYTES: usize = 48;
const TABLE_MAGIC: [u8; 8] = [0x57, 0xFB, 0x80, 0x8B, 0x24, 0x75, 0x47, 0xDB];
const LOG_BLOCK_BYTES: usize = 32 << 10;
const LOG_HEADER_BYTES: usize = 7;
const BATCH_HEADER_BYTES: usize = 12;
const VALUE: u8 = 1;
const DELETION: u8 = 0;

pub(crate) struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    pub fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    pub fn varint(&mut self) -> Option<u64> {
        let mut out = 0_u64;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            out |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Some(out);
            }
        }
        None
    }

    pub fn size(&mut self) -> Option<usize> {
        usize::try_from(self.varint()?).ok()
    }

    pub fn sized(&mut self) -> Option<&'a [u8]> {
        let size = self.size()?;
        self.take(size)
    }
}

fn little_endian(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .rev()
        .fold(0, |out, byte| (out << 8) | u64::from(*byte))
}

fn unsnappy(data: &[u8]) -> Option<Vec<u8>> {
    let mut input = Reader(data);
    let size = input.size().filter(|size| *size <= MAXIMUM_BLOCK_BYTES)?;
    let mut out = Vec::with_capacity(size);
    while !input.0.is_empty() {
        let tag = input.byte()?;
        let long = usize::from(tag >> 2);
        let (length, offset) = match tag & 3 {
            0 => {
                let length = match long {
                    60..=63 => little_endian(input.take(long - 59)?) as usize,
                    short => short,
                } + 1;
                if out.len() + length > size {
                    return None;
                }
                out.extend_from_slice(input.take(length)?);
                continue;
            }
            1 => (
                (long & 7) + 4,
                (usize::from(tag >> 5) << 8) | usize::from(input.byte()?),
            ),
            2 => (long + 1, little_endian(input.take(2)?) as usize),
            _ => (long + 1, little_endian(input.take(4)?) as usize),
        };
        let from = out.len().checked_sub(offset).filter(|_| offset > 0)?;
        if out.len() + length > size {
            return None;
        }
        for at in from..from + length {
            out.push(out[at]);
        }
    }
    (out.len() == size).then_some(out)
}

fn block(file: &[u8], handle: &mut Reader<'_>) -> Option<Vec<u8>> {
    let start = handle.size()?;
    let end = start.checked_add(handle.size()?)?;
    let raw = file.get(start..end)?;
    match file.get(end)? {
        0 => Some(raw.to_vec()),
        1 => unsnappy(raw),
        _ => None,
    }
}

fn block_entries(block: &[u8], each: &mut dyn FnMut(&[u8], &[u8])) -> Option<()> {
    let (_, count) = block.split_last_chunk::<4>()?;
    let trailer = usize::try_from(u32::from_le_bytes(*count))
        .ok()?
        .checked_mul(4)?
        .checked_add(4)?;
    let mut rest = Reader(block.get(..block.len().checked_sub(trailer)?)?);
    let mut key = Vec::new();
    while !rest.0.is_empty() {
        let shared = rest.size().filter(|shared| *shared <= key.len())?;
        let unshared = rest.size()?;
        let value = rest.size()?;
        key.truncate(shared);
        key.extend_from_slice(rest.take(unshared)?);
        each(&key, rest.take(value)?);
    }
    Some(())
}

struct Latest<'a> {
    wanted: &'a [u8],
    found: HashMap<Vec<u8>, (u64, Option<Vec<u8>>)>,
    inflated: usize,
}

impl Latest<'_> {
    fn see(&mut self, key: &[u8], sequence: u64, value: Option<&[u8]>) {
        if !key.starts_with(self.wanted) {
            return;
        }
        let newer = self
            .found
            .get(key)
            .is_none_or(|(known, _)| *known <= sequence);
        if newer {
            self.found
                .insert(key.to_vec(), (sequence, value.map(<[u8]>::to_vec)));
        }
    }

    fn table(&mut self, file: &[u8]) -> Option<()> {
        let footer = file.get(file.len().checked_sub(FOOTER_BYTES)?..)?;
        if !footer.ends_with(&TABLE_MAGIC) {
            return None;
        }
        let mut handles = Reader(footer);
        handles.varint()?;
        handles.varint()?;
        let index = block(file, &mut handles)?;
        block_entries(&index, &mut |_, handle| {
            if self.inflated > MAXIMUM_INFLATED_BYTES {
                return;
            }
            let Some(data) = block(file, &mut Reader(handle)) else {
                return;
            };
            self.inflated += data.len();
            let _ = block_entries(&data, &mut |key, value| {
                let Some((user, tag)) = key.split_last_chunk::<8>() else {
                    return;
                };
                let tag = u64::from_le_bytes(*tag);
                let live = tag & 0xFF == u64::from(VALUE);
                self.see(user, tag >> 8, live.then_some(value));
            });
        })
    }

    fn batch(&mut self, record: &[u8]) -> Option<()> {
        let mut rest = Reader(record);
        let header = rest.take(BATCH_HEADER_BYTES)?;
        let mut sequence = little_endian(&header[..8]);
        while !rest.0.is_empty() {
            let kind = rest.byte()?;
            let key = rest.sized()?;
            let value = match kind {
                VALUE => Some(rest.sized()?),
                DELETION => None,
                _ => return None,
            };
            self.see(key, sequence, value);
            sequence = sequence.checked_add(1)?;
        }
        Some(())
    }

    fn log(&mut self, file: &[u8]) {
        let mut record = Vec::new();
        for chunk in file.chunks(LOG_BLOCK_BYTES) {
            let mut rest = Reader(chunk);
            while let Some(header) = rest.take(LOG_HEADER_BYTES) {
                let Some(data) = rest.take(little_endian(&header[4..6]) as usize) else {
                    break;
                };
                match header[6] {
                    1 => {
                        let _ = self.batch(data);
                    }
                    2 => record = data.to_vec(),
                    3 => record.extend_from_slice(data),
                    4 => {
                        record.extend_from_slice(data);
                        let _ = self.batch(&record);
                        record.clear();
                    }
                    _ => break,
                }
            }
        }
    }
}

pub(crate) fn values_under(folder: &Path, prefix: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let Ok(listing) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut latest = Latest {
        wanted: prefix,
        found: HashMap::new(),
        inflated: 0,
    };
    let mut total = 0;
    for path in listing.flatten().map(|e| e.path()).take(MAXIMUM_FILES) {
        let table = match path.extension().and_then(|e| e.to_str()) {
            Some("ldb" | "sst") => true,
            Some("log") => false,
            _ => continue,
        };
        let Some(file) = bounded_read(&path, folder, MAXIMUM_FILE_BYTES) else {
            continue;
        };
        total += file.len();
        if total > MAXIMUM_TOTAL_BYTES {
            break;
        }
        if table {
            let _ = latest.table(&file);
        } else {
            latest.log(&file);
        }
    }
    let mut out: Vec<(Vec<u8>, Vec<u8>)> = latest
        .found
        .into_iter()
        .filter_map(|(key, (_, value))| Some((key, value?)))
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arc_boosts::samples::{sized, varint};

    type LogEntry<'a> = (&'a [u8], Option<&'a [u8]>);
    type TableEntry<'a> = (&'a [u8], u64, Option<&'a [u8]>);

    fn log_file(sequence: u64, entries: &[LogEntry<'_>]) -> Vec<u8> {
        let mut batch = sequence.to_le_bytes().to_vec();
        batch.extend((entries.len() as u32).to_le_bytes());
        for (key, value) in entries {
            batch.push(if value.is_some() { VALUE } else { DELETION });
            batch.extend(sized(key));
            if let Some(value) = value {
                batch.extend(sized(value));
            }
        }
        let mut out: Vec<u8> = Vec::new();
        let mut rest = batch.as_slice();
        let mut first = true;
        while first || !rest.is_empty() {
            let mut room = LOG_BLOCK_BYTES - out.len() % LOG_BLOCK_BYTES;
            if room < LOG_HEADER_BYTES {
                out.extend(vec![0; room]);
                room = LOG_BLOCK_BYTES;
            }
            let (now, later) = rest.split_at(rest.len().min(room - LOG_HEADER_BYTES));
            let kind = match (first, later.is_empty()) {
                (true, true) => 1,
                (true, false) => 2,
                (false, false) => 3,
                (false, true) => 4,
            };
            out.extend([0; 4]);
            out.extend((now.len() as u16).to_le_bytes());
            out.push(kind);
            out.extend(now);
            rest = later;
            first = false;
        }
        out
    }

    fn block_of(entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut last: Vec<u8> = Vec::new();
        for (key, value) in entries {
            let shared = last.iter().zip(key).take_while(|(a, b)| a == b).count();
            out.extend(varint(shared));
            out.extend(varint(key.len() - shared));
            out.extend(varint(value.len()));
            out.extend(&key[shared..]);
            out.extend(value);
            last.clone_from(key);
        }
        out.extend(0_u32.to_le_bytes());
        out.extend(1_u32.to_le_bytes());
        out
    }

    fn snappy_of(data: &[u8]) -> Vec<u8> {
        let mut out = varint(data.len());
        for part in data.chunks(60) {
            out.push(((part.len() - 1) as u8) << 2);
            out.extend(part);
        }
        out
    }

    fn table_file(entries: &[TableEntry<'_>]) -> Vec<u8> {
        let rows: Vec<(Vec<u8>, Vec<u8>)> = entries
            .iter()
            .map(|(key, sequence, value)| {
                let tag = (sequence << 8) | u64::from(value.is_some());
                (
                    [*key, &tag.to_le_bytes()].concat(),
                    value.unwrap_or_default().to_vec(),
                )
            })
            .collect();
        let mut out = snappy_of(&block_of(&rows));
        let data = [varint(0), varint(out.len())].concat();
        out.push(1);
        out.extend([0; 4]);
        let index_at = out.len();
        let index = block_of(&[(b"z".to_vec(), data)]);
        out.extend(&index);
        out.push(0);
        out.extend([0; 4]);
        let mut footer = [varint(0), varint(0), varint(index_at), varint(index.len())].concat();
        footer.resize(FOOTER_BYTES - TABLE_MAGIC.len(), 0);
        out.extend(footer);
        out.extend(TABLE_MAGIC);
        out
    }

    #[test]
    fn the_newest_value_wins_across_tables_and_logs_and_deleted_keys_are_gone() {
        let folder = tempfile::tempdir().unwrap();
        let long = vec![7_u8; 3 * LOG_BLOCK_BYTES];
        std::fs::write(
            folder.path().join("000004.ldb"),
            table_file(&[
                (b"a/1", 3, Some(b"old")),
                (b"a/2", 4, Some(b"kept")),
                (b"a/3", 5, Some(b"gone")),
                (b"b/1", 6, Some(b"other")),
            ]),
        )
        .unwrap();
        std::fs::write(
            folder.path().join("000007.log"),
            log_file(
                20,
                &[
                    (b"a/1", Some(b"new")),
                    (b"a/3", None),
                    (b"a/4", Some(long.as_slice())),
                ],
            ),
        )
        .unwrap();
        std::fs::write(folder.path().join("000008.ldb"), b"not a table").unwrap();
        assert_eq!(
            values_under(folder.path(), b"a/"),
            vec![
                (b"a/1".to_vec(), b"new".to_vec()),
                (b"a/2".to_vec(), b"kept".to_vec()),
                (b"a/4".to_vec(), long),
            ]
        );
    }

    #[test]
    fn snappy_copies_may_overlap_and_broken_data_is_refused() {
        assert_eq!(
            unsnappy(&[9, 0, b'a', 0b0001_0001, 1]).unwrap(),
            b"aaaaaaaaa"
        );
        assert_eq!(unsnappy(&[3, 0, b'a', 0b0000_0001, 9]), None);
        assert_eq!(unsnappy(&[0xFF, 0xFF, 0xFF, 0xFF, 0x7F]), None);
        assert_eq!(unsnappy(&[5, 0, b'a']), None);
    }

    #[test]
    fn cut_off_files_never_panic() {
        let whole = [
            table_file(&[(b"a/1", 3, Some(b"value"))]),
            log_file(1, &[(b"a/1", Some(b"value"))]),
        ];
        for file in whole {
            for end in 0..file.len() {
                let mut latest = Latest {
                    wanted: b"a/",
                    found: HashMap::new(),
                    inflated: 0,
                };
                let _ = latest.table(&file[..end]);
                let _ = latest.table(&file[end..]);
                latest.log(&file[..end]);
                latest.log(&file[end..]);
            }
        }
        assert!(values_under(Path::new("/nowhere/at/all"), b"").is_empty());
    }
}
