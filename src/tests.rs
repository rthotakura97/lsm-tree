use crate::LSMTreeKVStore;
use std::fs;

/*
Tests written by AI to validate properties and behavior of LSM tree
*/

#[test]
fn test_basic_set_and_get() {
    let test_dir = "test_data/basic";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    store.set("key1", "value1").unwrap();
    assert_eq!(store.get("key1").unwrap(), Some("value1".to_string()));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_get_nonexistent_key() {
    let test_dir = "test_data/nonexistent";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let store = LSMTreeKVStore::new(test_dir).unwrap();
    assert_eq!(store.get("nonexistent").unwrap(), None);

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_update_key() {
    let test_dir = "test_data/update";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    store.set("key1", "value1").unwrap();
    store.set("key1", "value2").unwrap();
    assert_eq!(store.get("key1").unwrap(), Some("value2".to_string()));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_multiple_keys() {
    let test_dir = "test_data/multiple";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    store.set("key1", "value1").unwrap();
    store.set("key2", "value2").unwrap();
    store.set("key3", "value3").unwrap();

    assert_eq!(store.get("key1").unwrap(), Some("value1".to_string()));
    assert_eq!(store.get("key2").unwrap(), Some("value2".to_string()));
    assert_eq!(store.get("key3").unwrap(), Some("value3".to_string()));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_flush_to_sstable() {
    let test_dir = "test_data/flush";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    // Add 10 keys to trigger flush
    for i in 0..10 {
        store.set(&format!("key{}", i), &format!("value{}", i)).unwrap();
    }

    // Should have flushed to SSTable
    assert_eq!(store.sstables.len(), 1);

    // Memtable should be empty after flush
    assert_eq!(store.memtable.len(), 0);

    // Can still read flushed keys from SSTable
    assert_eq!(store.get("key0").unwrap(), Some("value0".to_string()));
    assert_eq!(store.get("key5").unwrap(), Some("value5".to_string()));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_sstable_sorted_order() {
    let test_dir = "test_data/sorted";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    // Insert in random order
    let keys = vec!["zebra", "apple", "mango", "banana", "xray",
                    "charlie", "delta", "alpha", "kilo", "echo"];

    for key in &keys {
        store.set(key, &format!("value_{}", key)).unwrap();
    }

    // Should have flushed to SSTable
    assert_eq!(store.sstables.len(), 1);

    // Read SSTable and verify sorted order
    let sstable_path = &store.sstables[0];
    let content = fs::read_to_string(sstable_path).unwrap();
    let lines: Vec<&str> = content.lines().collect();

    // Verify sorted
    let mut sorted_keys = keys.clone();
    sorted_keys.sort();

    for (i, expected_key) in sorted_keys.iter().enumerate() {
        assert!(lines[i].starts_with(&format!("{},", expected_key)));
    }

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_compaction_merges_sstables() {
    let test_dir = "test_data/compaction";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    // Add 30 keys to trigger 3 flushes and compaction
    for i in 0..30 {
        store.set(&format!("key{:02}", i), &format!("value{}", i)).unwrap();
    }

    // Should have compacted to 1 SSTable
    assert_eq!(store.sstables.len(), 1);

    // All keys should be readable
    for i in 0..30 {
        assert_eq!(
            store.get(&format!("key{:02}", i)).unwrap(),
            Some(format!("value{}", i))
        );
    }

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_compaction_preserves_sorted_order() {
    let test_dir = "test_data/compaction_sorted";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    // Insert random keys to trigger compaction
    let keys = vec![
        "zebra", "apple", "xray", "mango", "banana",
        "charlie", "delta", "alpha", "kilo", "echo",
        "uniform", "tango", "sierra", "romeo", "quebec",
        "papa", "oscar", "november", "mike", "lima",
        "hotel", "golf", "foxtrot", "bravo", "yankee",
        "whiskey", "victor", "india", "juliet", "delta2",
    ];

    for key in &keys {
        store.set(key, &format!("value_{}", key)).unwrap();
    }

    // Should have compacted
    assert_eq!(store.sstables.len(), 1);

    // Read SSTable and verify sorted order
    let sstable_path = &store.sstables[0];
    let content = fs::read_to_string(sstable_path).unwrap();
    let lines: Vec<&str> = content.lines().collect();

    // Verify sorted
    let mut sorted_keys = keys.clone();
    sorted_keys.sort();

    for (i, expected_key) in sorted_keys.iter().enumerate() {
        assert!(lines[i].starts_with(&format!("{},", expected_key)));
    }

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_update_after_flush() {
    let test_dir = "test_data/update_after_flush";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    // Add 10 keys to trigger flush
    for i in 0..10 {
        store.set(&format!("key{}", i), &format!("value{}", i)).unwrap();
    }

    // Update a key that was flushed
    store.set("key5", "updated_value").unwrap();

    // Should read updated value from memtable
    assert_eq!(store.get("key5").unwrap(), Some("updated_value".to_string()));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_compaction_deduplicates_keys() {
    let test_dir = "test_data/dedup";
    let _ = fs::remove_dir_all(test_dir);
    fs::create_dir_all(test_dir).unwrap();

    let mut store = LSMTreeKVStore::new(test_dir).unwrap();

    // Add keys with updates to trigger multiple flushes
    for batch in 0..3 {
        for i in 0..10 {
            let value = format!("value{}_batch{}", i, batch);
            store.set(&format!("key{}", i), &value).unwrap();
        }
    }

    // Should have compacted
    assert_eq!(store.sstables.len(), 1);

    // Should have latest values (from batch 2)
    for i in 0..10 {
        assert_eq!(
            store.get(&format!("key{}", i)).unwrap(),
            Some(format!("value{}_batch2", i))
        );
    }

    // Verify SSTable has exactly 10 entries (deduplicated)
    let sstable_path = &store.sstables[0];
    let content = fs::read_to_string(sstable_path).unwrap();
    let line_count = content.lines().count();
    assert_eq!(line_count, 10);

    let _ = fs::remove_dir_all(test_dir);
}
