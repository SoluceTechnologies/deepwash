use serde_json::json;

use super::engine::{Answer, Engine};

const BLOCK: usize = 512;
const EXECUTABLE: u32 = 0o755;
const LOAD_ADDRESS: u64 = 0x40_0000;
const FILE_HEADER_BYTES: u16 = 64;
const PROGRAM_HEADER_BYTES: u16 = 56;
const X86_64: u16 = 62;

const WAIT_FOREVER: &[u8] = &[0xb8, 34, 0, 0, 0, 0x0f, 0x05, 0xeb, 0xf7];
const END_WITH_SUCCESS: &[u8] = &[0xb8, 60, 0, 0, 0, 0x31, 0xff, 0x0f, 0x05];

#[derive(Debug, Clone, Copy)]
pub enum Program {
    WaitsForever,
    EndsAtOnce,
}

impl Program {
    fn assemble(self) -> Vec<u8> {
        let code = match self {
            Self::WaitsForever => WAIT_FOREVER,
            Self::EndsAtOnce => END_WITH_SUCCESS,
        };
        let headers = u64::from(FILE_HEADER_BYTES + PROGRAM_HEADER_BYTES);
        let length = headers + code.len() as u64;
        let mut file = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
        let shorts = |file: &mut Vec<u8>, values: &[u16]| {
            file.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        };
        let words = |file: &mut Vec<u8>, values: &[u32]| {
            file.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        };
        let longs = |file: &mut Vec<u8>, values: &[u64]| {
            file.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        };
        shorts(&mut file, &[2, X86_64]);
        words(&mut file, &[1]);
        longs(
            &mut file,
            &[LOAD_ADDRESS + headers, FILE_HEADER_BYTES.into(), 0],
        );
        words(&mut file, &[0]);
        let sizes = [FILE_HEADER_BYTES, PROGRAM_HEADER_BYTES, 1, 0, 0, 0];
        shorts(&mut file, &sizes);
        words(&mut file, &[1, 5]);
        let addresses = [0, LOAD_ADDRESS, LOAD_ADDRESS, length, length, 4096];
        longs(&mut file, &addresses);
        file.extend(code);
        file
    }
}

pub fn import(
    engine: &Engine,
    name: Option<&str>,
    program: Program,
    content: &str,
) -> Result<String, String> {
    let archive = archive_files(program, content);
    let name = write_name(name);
    let path = format!("/images/create?fromSrc=-{name}");
    find_new_image(engine, || engine.change("POST", &path, &archive))
}

pub fn commit(engine: &Engine, container: &str, name: Option<&str>) -> Result<String, String> {
    let name = write_name(name);
    let path =
        format!("/commit?container={container}&pause=false&comment=made-from-{container}{name}");
    let settings = json!({}).to_string();
    find_new_image(engine, || engine.change("POST", &path, settings.as_bytes()))
}

fn write_name(name: Option<&str>) -> String {
    let parts = name.and_then(|name| name.split_once(':'));
    parts.map_or(String::new(), |(repository, tag)| {
        format!("&repo={repository}&tag={tag}")
    })
}

pub fn find_new_image(
    engine: &Engine,
    create: impl FnOnce() -> Result<Answer, String>,
) -> Result<String, String> {
    let before = engine.list_images(true);
    let answer = create()?;
    let after = engine.list_images(true);
    let new: Vec<&String> = after.difference(&before).collect();
    match new[..] {
        [image] => Ok(image.clone()),
        _ => Err(format!(
            "one new image was expected, not {new:?}: {}",
            answer.text
        )),
    }
}

pub fn archive_files(program: Program, content: &str) -> Vec<u8> {
    archive_entries(&[
        ("program".into(), program.assemble()),
        ("content".into(), content.into()),
    ])
}

pub fn archive_entries(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let files = entries.iter();
    let files = files.map(|(name, content)| archive_file(name, content));
    files.chain([vec![0; 2 * BLOCK]]).flatten().collect()
}

fn archive_file(name: &str, content: &[u8]) -> Vec<u8> {
    let mut header = vec![0; BLOCK];
    let mut write = |offset: usize, text: &str| {
        header[offset..offset + text.len()].copy_from_slice(text.as_bytes());
    };
    write(0, name);
    write(100, &format!("{EXECUTABLE:07o}"));
    write(108, &format!("{:07o}", 0));
    write(116, &format!("{:07o}", 0));
    write(124, &format!("{:011o}", content.len()));
    write(136, &format!("{:011o}", 0));
    write(148, "        ");
    write(156, "0");
    write(257, "ustar\u{0}00");
    let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    let checksum = format!("{sum:06o}\0 ");
    header[148..156].copy_from_slice(checksum.as_bytes());
    header.extend(content);
    header.resize(header.len().next_multiple_of(BLOCK), 0);
    header
}
