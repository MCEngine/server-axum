//! Archives a test can make wrong in one way, which no zip library does.

/// One entry, stored without compression.
#[derive(Clone, Copy)]
pub struct Entry<'a> {
    pub name: &'a str,
    pub content: &'a [u8],
    /// What the directory claims the size is, when that is not the truth.
    pub declared_size: Option<u32>,
    /// `0o120777` marks a symbolic link.
    pub unix_mode: u32,
}

pub fn entry<'a>(name: &'a str, content: &'a [u8]) -> Entry<'a> {
    Entry { name, content, declared_size: None, unix_mode: 0o100_644 }
}

pub fn zip(entries: &[Entry<'_>]) -> Vec<u8> {
    let (mut files, mut directory) = (Vec::new(), Vec::new());
    let short = |to: &mut Vec<u8>, values: &[u16]| to.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    let long = |to: &mut Vec<u8>, values: &[u32]| to.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    for entry in entries {
        let (offset, size, name) = (files.len() as u32, entry.content.len() as u32, entry.name.as_bytes());
        // The checksum stays 0: the server reads the directory and unpacks nothing.
        long(&mut files, &[0x0403_4b50]);
        short(&mut files, &[20, 0, 0, 0, 0]);
        long(&mut files, &[0, size, size]);
        short(&mut files, &[name.len() as u16, 0]);
        files.extend(name);
        files.extend(entry.content);

        long(&mut directory, &[0x0201_4b50]);
        short(&mut directory, &[20, 20, 0, 0, 0, 0]);
        long(&mut directory, &[0, size, entry.declared_size.unwrap_or(size)]);
        short(&mut directory, &[name.len() as u16, 0, 0, 0, 0]);
        long(&mut directory, &[entry.unix_mode << 16, offset]);
        directory.extend(name);
    }
    let (start, size, count) = (files.len() as u32, directory.len() as u32, entries.len() as u16);
    files.extend(directory);
    long(&mut files, &[0x0605_4b50]);
    short(&mut files, &[0, 0, count, count]);
    long(&mut files, &[size, start]);
    short(&mut files, &[0]);
    files
}

/// A small valid Bukkit plugin.
pub fn bukkit_jar(name: &str, version: &str) -> Vec<u8> {
    let descriptor = format!("name: {name}\nversion: {version}\nmain: com.example.Main\n");
    zip(&[entry("plugin.yml", descriptor.as_bytes()), entry("com/example/Main.class", b"not really bytecode")])
}

/// A small valid Fabric mod.
pub fn fabric_jar() -> Vec<u8> {
    zip(&[entry("fabric.mod.json", br#"{"id":"example","version":"1.0.0"}"#)])
}
