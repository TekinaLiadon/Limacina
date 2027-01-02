use std::io::Write;
use std::path::{Path, PathBuf};

pub enum ServersDatContainer {
    Raw,
    Gzip,
    Zlib,
}

pub fn write_servers_dat(dir: &Path, ip: &str, container: ServersDatContainer) {
    let mut nbt = Vec::new();
    nbt.push(0x0A);
    nbt.extend_from_slice(&0u16.to_be_bytes());
    nbt.push(0x09);
    nbt.extend_from_slice(&7u16.to_be_bytes());
    nbt.extend_from_slice(b"servers");
    nbt.push(0x0A);
    nbt.extend_from_slice(&1u32.to_be_bytes());
    nbt.push(0x08);
    nbt.extend_from_slice(&2u16.to_be_bytes());
    nbt.extend_from_slice(b"ip");
    nbt.extend_from_slice(&(ip.len() as u16).to_be_bytes());
    nbt.extend_from_slice(ip.as_bytes());
    nbt.push(0x00);
    nbt.push(0x00);

    let bytes = match container {
        ServersDatContainer::Raw => nbt,
        ServersDatContainer::Gzip => {
            let mut encoder =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(&nbt).expect("gzip сжатие");
            encoder.finish().expect("завершение gzip")
        }
        ServersDatContainer::Zlib => {
            let mut encoder =
                flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(&nbt).expect("zlib сжатие");
            encoder.finish().expect("завершение zlib")
        }
    };
    std::fs::write(dir.join("servers.dat"), bytes).expect("запись servers.dat");
}

pub fn write_test_zip(path: &Path, entries: &[(&str, &[u8])]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("создание родительской директории архива");
    }
    let file = std::fs::File::create(path).expect("создание архива");
    let mut writer = zip::ZipWriter::new(file);
    for (name, data) in entries {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("запись entry");
        writer.write_all(data).expect("запись данных");
    }
    writer.finish().expect("завершение архива");
}

#[cfg(not(target_os = "windows"))]
pub fn write_test_tar_gz(path: &Path, root: &str, entries: &[(&str, &[u8])]) {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use tar::{Builder, Header};

    let entry_name = |name: &str| {
        if root.is_empty() {
            name.to_string()
        } else {
            format!("{root}/{name}")
        }
    };

    let buffer = std::io::Cursor::new(Vec::new());
    let mut builder = Builder::new(buffer);

    let mut dir_header = Header::new_gnu();
    dir_header.set_size(0);
    dir_header.set_entry_type(tar::EntryType::Directory);
    dir_header.set_mode(0o755);
    dir_header.set_cksum();
    builder
        .append_data(&mut dir_header, entry_name("bin"), std::io::empty())
        .expect("добавление директории в tar");

    for (name, data) in entries {
        let mut header = Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, entry_name(name), *data)
            .expect("добавление записи в tar");
    }
    let tar_bytes = builder.into_inner().expect("сборка tar").into_inner();
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&tar_bytes).expect("сжатие tar");
    let bytes = gz.finish().expect("завершение gz");
    std::fs::write(path, bytes).expect("запись архива");
}

pub fn part_files_in(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("part"))
        })
        .collect()
}
