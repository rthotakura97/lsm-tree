use std::collections::BTreeMap;
use std::fs::{OpenOptions};
use std::io::{self, BufRead, BufReader, Write};

/*
TODOs:
// TODO: add some basic behavior validation
// TODO: add benchmarks
// TODO: support deletion of keys
// TODO: implement WAL for crash recovery
// TODO: implement compaction and merging of SSTables
*/

struct KVStore {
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
    memtable: BTreeMap<String, String>,
    // List of SSTable files in order from newest to oldest
    // Format: sstable_<sequence_number>.db
    sstables: Vec<String>,
    // Next sequence number for SSTable naming
    next_sequence: u64,
}

impl KVStore {
    fn new(path: &str) -> io::Result<Self> {
        // TODO: Scan directory for existing SSTables and rebuild metadata
        Ok(KVStore {
            path: path.to_string(),
            memtable: BTreeMap::new(),
            sstables: Vec::new(),
            next_sequence: 0,
        })
    }

    fn set(&mut self, key: &str, value: &str) -> io::Result<()> {
        // Write to memtable
        self.memtable.insert(key.to_string(), value.to_string());

        // Flush to SSTable if memtable reaches threshold
        //
        // TODO: make this async/background to not block writes, forgoing bc im being lazy
        // at the moment. Once we "close" a memtable we should immediately start writing to a new
        // one while flushing the old one in a separate thread.
        if self.memtable.len() >= 10 {
            self.flush()?;
        }

        Ok(())
    }

    fn get(&self, key: &str) -> io::Result<Option<String>> {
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

        Ok(())
    }
}

fn main() -> io::Result<()> {
    let mut store = KVStore::new("data")?;

    println!("=== Testing flush functionality ===");
    println!("Adding 15 keys to trigger flush at 10...\n");

    // Add keys to trigger flush
    for i in 0..15 {
        let key = format!("key{:02}", i);
        let value = format!("value{}", i);
        println!("Setting {}={}", key, value);
        store.set(&key, &value)?;
    }

    println!("\n=== Checking SSTable files ===");
    println!("Number of SSTables: {}", store.sstables.len());
    for (i, sstable) in store.sstables.iter().enumerate() {
        println!("  SSTable {}: {}", i, sstable);
    }

    println!("\n=== Testing reads ===");
    // Test reading from memtable (keys 10-14)
    println!("Reading key10 (in memtable): {:?}", store.get("key10")?);
    println!("Reading key14 (in memtable): {:?}", store.get("key14")?);

    // Test reading from SSTable (keys 0-9)
    println!("Reading key00 (in SSTable): {:?}", store.get("key00")?);
    println!("Reading key05 (in SSTable): {:?}", store.get("key05")?);
    println!("Reading key09 (in SSTable): {:?}", store.get("key09")?);

    // Test nonexistent key
    println!("Reading nonexistent (should be None): {:?}", store.get("nonexistent")?);

    println!("\n=== Testing updates ===");
    store.set("key00", "updated_value")?;
    println!("Updated key00, reading: {:?}", store.get("key00")?);

    Ok(())
}
