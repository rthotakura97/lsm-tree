use std::collections::BinaryHeap;
use std::cmp::Ordering;
use std::fs::{OpenOptions, File};
use std::io::{self, BufRead, BufReader, Lines, Write};

/*
This file is AI generated and implements a streaming merge sort for SSTable compaction.
*/

// Entry for merge heap - represents current position in an SSTable
pub struct MergeEntry {
    pub key: String,
    pub value: String,
    pub sstable_index: usize, // Which SSTable this came from (for ordering newer over older)
}

// Implement ordering for BinaryHeap (min-heap by key, with newer SSTables taking precedence)
impl Ord for MergeEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse key ordering for min-heap behavior
        match other.key.cmp(&self.key) {
            Ordering::Equal => {
                // If keys are equal, prefer entry from newer SSTable (lower index)
                other.sstable_index.cmp(&self.sstable_index)
            }
            ord => ord,
        }
    }
}

impl PartialOrd for MergeEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for MergeEntry {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.sstable_index == other.sstable_index
    }
}

impl Eq for MergeEntry {}

// SSTable reader with buffered iterator
pub struct SSTableReader {
    lines: Lines<BufReader<File>>,
    sstable_index: usize,
}

impl SSTableReader {
    pub fn new(path: &str, sstable_index: usize) -> io::Result<Self> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        Ok(SSTableReader {
            lines: reader.lines(),
            sstable_index,
        })
    }

    pub fn next_entry(&mut self) -> io::Result<Option<MergeEntry>> {
        match self.lines.next() {
            Some(Ok(line)) => {
                if let Some((key, value)) = line.split_once(',') {
                    Ok(Some(MergeEntry {
                        key: key.to_string(),
                        value: value.to_string(),
                        sstable_index: self.sstable_index,
                    }))
                } else {
                    Ok(None)
                }
            }
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }
}

// Streaming compaction using merge sort
pub fn compact_sstables(
    sstable_paths: &[String],
    output_path: &str,
) -> io::Result<()> {
    println!("  [COMPACTION] Starting compaction of {} SSTables", sstable_paths.len());

    // Open all SSTable readers
    let mut readers: Vec<SSTableReader> = Vec::new();
    for (index, path) in sstable_paths.iter().enumerate() {
        readers.push(SSTableReader::new(path, index)?);
    }

    // Initialize heap with first entry from each SSTable
    let mut heap = BinaryHeap::new();
    for reader in readers.iter_mut() {
        if let Some(entry) = reader.next_entry()? {
            heap.push(entry);
        }
    }

    // Open output file
    let mut output = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(output_path)?;

    let mut last_key: Option<String> = None;

    // Merge loop
    while let Some(entry) = heap.pop() {
        // Skip duplicate keys (keep only the first one we see, which is from newest SSTable)
        if let Some(ref prev_key) = last_key {
            if prev_key == &entry.key {
                // Advance the reader that provided this entry
                if let Some(next) = readers[entry.sstable_index].next_entry()? {
                    heap.push(next);
                }
                continue;
            }
        }

        // Write to output
        writeln!(output, "{},{}", entry.key, entry.value)?;
        last_key = Some(entry.key.clone());

        // Advance the reader that provided this entry
        if let Some(next) = readers[entry.sstable_index].next_entry()? {
            heap.push(next);
        }
    }

    println!("  [COMPACTION] Completed. Wrote compacted SSTable to {}", output_path);

    Ok(())
}
