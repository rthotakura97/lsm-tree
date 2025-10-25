use std::collections::HashMap;
use std::fs::{OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, Write};

struct KVStore {
    // TODO: eventually support compaction and segmentation
    path: String,
    // In-memory index for faster reads, we store the key and offset
    memtable: HashMap<String, usize>
}

impl KVStore {
    fn new(path: &str) -> io::Result<Self> {
        Ok(KVStore {
            path: path.to_string(),
            memtable: Self::build_memtable(path)?,
        })
    }

    fn build_memtable(path: &str) -> io::Result<HashMap<String, usize>> {
        let mut memtable = HashMap::new();

        // If file doesn't exist yet, start with empty memtable
        let file = match OpenOptions::new().read(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(memtable),
            Err(e) => return Err(e), // Fail on any other error
        };

        let mut reader = BufReader::new(file);
        let mut offset = 0usize;
        let mut line = String::new();

        loop {
            line.clear();
            let bytes_read = reader.read_line(&mut line)?;

            if bytes_read == 0 {
                break; // EOF
            }

            if let Some((key, _)) = line.trim_end().split_once(',') {
                memtable.insert(key.to_string(), offset);
            }

            offset += bytes_read;
        }

        Ok(memtable)
    }

    fn set(&mut self, key: &str, value: &str) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;

        // Update memtable with the offset of the new entry
        let offset = file.seek(io::SeekFrom::End(0))? as usize;
        self.memtable.insert(key.to_string(), offset);

        writeln!(file, "{},{}", key, value)?;
        Ok(())
    }

    fn get(&self, key: &str) -> io::Result<Option<String>> {
        let result = None;
        // Read memtable to get the offset of the key if it exists
        if let Some(&offset) = self.memtable.get(key) {
            let mut file = OpenOptions::new().read(true).open(&self.path)?;
            file.seek(io::SeekFrom::Start(offset as u64))?;
            let mut reader = BufReader::new(file);
            let mut line = String::new();
            reader.read_line(&mut line)?;
            if let Some((_, v)) = line.trim_end().split_once(',') {
                return Ok(Some(v.to_string()));
            }
        }

        Ok(result)
    }
}

fn main() -> io::Result<()> {
    let mut store = KVStore::new("data.log")?;

    // Test basic set and get
    println!("Setting name=Alice");
    store.set("name", "Alice")?;
    println!("Getting name: {:?}", store.get("name")?);

    // Test multiple keys
    println!("\nSetting age=30, city=NYC");
    store.set("age", "30")?;
    store.set("city", "NYC")?;
    println!("Getting age: {:?}", store.get("age")?);
    println!("Getting city: {:?}", store.get("city")?);

    // Test updating a key
    println!("\nUpdating name=Bob");
    store.set("name", "Bob")?;
    println!("Getting name (should be Bob): {:?}", store.get("name")?);

    // Test nonexistent key
    println!("\nGetting nonexistent key: {:?}", store.get("nonexistent")?);

    Ok(())
}

// TODO: add some basic behavior validation
// TODO: add benchmarks
