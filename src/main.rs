mod compaction;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};

/*
Basically working LSM-tree impl. Woohoo!
See the TODOs below to see what isn't implemented.
*/

/*
TODOs:
// TODO: implement WAL for crash recovery
// TODO: remove flush and compaction from write path to not block writes
// TODO: add benchmarks
// TODO: support deletion of keys
*/

pub struct LSMTreeKVStore {
    // Base directory for storing SSTables
    path: String,
    // Sorted in-memory write buffer
    // BTreeMap keeps keys sorted, which allows us to write them to disk in sorted order when flushing
    //
    // Amortized this should be O(log n) for inserts and lookups, this is worse than if we use a simple
    // HashMap which would have faster lookups, but we need sorted order for flushing to disk efficiently
    // Depends where we want the overhead: on writes (BTreeMap is log(n)) or on flush (HashMap is nlog(n) to sort on flush)
    //
    // It is possible to lose the data in this buffer if the process crashes, and we will likely need a WAL to
    // ensure durability, but ignoring that for now.
    // TODO: implement WAL for crash recovery
    pub memtable: BTreeMap<String, String>,
    // List of SSTable files in order from newest to oldest
    // Format: sstable_<sequence_number>.db
    pub sstables: Vec<String>,
    // Next sequence number for SSTable naming
    next_sequence: u64,
}

impl LSMTreeKVStore {
    pub fn new(path: &str) -> io::Result<Self> {
        // TODO: Scan directory for existing SSTables and rebuild metadata
        Ok(LSMTreeKVStore {
            path: path.to_string(),
            memtable: BTreeMap::new(),
            sstables: Vec::new(),
            next_sequence: 0,
        })
    }

    pub fn set(&mut self, key: &str, value: &str) -> io::Result<()> {
        // Write to memtable
        self.memtable.insert(key.to_string(), value.to_string());

        // Potential optimization: we can return result back to caller here before
        // flushing and compacting to reduce write latency.

        // Flush to SSTable if memtable reaches threshold (and compact if needed)
        if self.memtable.len() >= 10 {
            self.flush()?;
        }

        Ok(())
    }

    pub fn get(&self, key: &str) -> io::Result<Option<String>> {
        // First check memtable
        if let Some(value) = self.memtable.get(key) {
            return Ok(Some(value.clone()));
        }

        // Then check SSTables from newest to oldest. This part can be slow. There are ways to optimize
        // this like using Bloom filters or maintaining in-memory indexes for SS tables to do range queries.
        // TODO: optimize this
        for sstable_path in &self.sstables {
            if let Some(value) = self.read_from_sstable(sstable_path, key)? {
                return Ok(Some(value));
            }
        }

        Ok(None)
    }

    fn read_from_sstable(&self, sstable_path: &str, key: &str) -> io::Result<Option<String>> {
        let file = OpenOptions::new().read(true).open(sstable_path)?;
        let reader = BufReader::new(file);

        // Linear scan through SSTable
        // TODO: Use binary search or index for faster lookups since we have sorted keys in each
        // SS table
        for line in reader.lines() {
            let line = line?;
            if let Some((k, v)) = line.split_once(',') {
                if k == key {
                    return Ok(Some(v.to_string()));
                }
            }
        }

        Ok(None)
    }

    // TODO: make this async/background to not block writes, forgoing bc im being lazy
    // at the moment. Once we "close" a memtable we should immediately start writing to a new
    // one while flushing the old one in a separate thread.
    //
    // TODO: make compaction a separate background thread as well, and shouldn't be on the
    // write path nor necesarrily tied to flushing SSTable to disk.
    fn flush(&mut self) -> io::Result<()> {
        if self.memtable.is_empty() {
            return Ok(());
        }

        // Create SSTable filename with sequence number
        let sstable_path = format!("{}/sstable_{:08}.db", self.path, self.next_sequence);

        // Write memtable to SSTable in sorted order (BTreeMap iterates in sorted order)
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&sstable_path)?;

        for (key, value) in &self.memtable {
            writeln!(file, "{},{}", key, value)?;
        }

        // Add to front of sstables list (newest first)
        self.sstables.insert(0, sstable_path);
        self.next_sequence += 1;

        // Clear memtable
        self.memtable.clear();

        // Trigger compaction and merging if we have too many SSTables. Here I chose to cap SSTables at 3, which
        // is fine for this impl, but in practice bounding SSTables with some static limit is probably dangerous
        // from a performance perspective because then you are forced to sacrifice some overhead/contention to force
        // this static limit. A better approach would be to have a more dynamic compaction algorithm, though with that
        // the risk will be an ever-increasing SSTable count taking more space on the disk.
        // 
        // TODO: run compaction in background thread to not block writes
        if self.sstables.len() >= 3 {
            self.compact()?;
        }

        Ok(())
    }

    // FWIW: The code in this method and [compaction.rs] is completely AI generated. I did not feel like implementing
    // streaming merge sort across files on the disk.
    fn compact(&mut self) -> io::Result<()> {
        if self.sstables.len() < 2 {
            return Ok(());
        }

        // Create compacted SSTable filename
        let compacted_path = format!("{}/sstable_{:08}.db", self.path, self.next_sequence);

        // Perform streaming compaction
        compaction::compact_sstables(&self.sstables, &compacted_path)?;

        // Delete old SSTables
        for sstable_path in &self.sstables {
            std::fs::remove_file(sstable_path)?;
        }

        // Replace sstables list with just the compacted one
        self.sstables.clear();
        self.sstables.push(compacted_path);
        self.next_sequence += 1;

        println!("  [COMPACTION] Now have {} SSTable(s)", self.sstables.len());

        Ok(())
    }
}

fn main() -> io::Result<()> {
    LSMTreeKVStore::new("data")?;

    Ok(())
}
