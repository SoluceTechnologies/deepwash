type MakeFile = fn() -> Vec<u8>;

pub const KINDS: [(&str, MakeFile); 12] = [
    ("dmg", disk_image),
    ("pkg", mac_package),
    ("xip", mac_package),
    ("msi", windows_installer),
    ("msix", windows_package),
    ("exe", nullsoft),
    ("exe", inno),
    ("exe", wix),
    ("deb", debian),
    ("rpm", rpm),
    ("AppImage", app_image),
    ("iso", iso),
];

pub fn disk_image() -> Vec<u8> {
    let mut file = vec![7; 1_000];
    file.extend(b"koly\0\0\0\x04\0\0\x02\0");
    file.resize(1_512, 0);
    file
}

pub fn mac_package() -> Vec<u8> {
    b"xar!\0\x1c\0\x01and more".to_vec()
}

pub fn windows_installer() -> Vec<u8> {
    b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1and more".to_vec()
}

pub fn windows_package() -> Vec<u8> {
    archive(&["AppxManifest.xml", "app/program.exe"])
}

pub fn debian() -> Vec<u8> {
    b"!<arch>\ndebian-binary   1700000000  0     0     100644  4         `\n2.0\n".to_vec()
}

pub fn rpm() -> Vec<u8> {
    b"\xed\xab\xee\xdb\x03\0".to_vec()
}

pub fn app_image() -> Vec<u8> {
    b"\x7fELF\x02\x01\x01\0AI\x02\0\0\0\0\0".to_vec()
}

pub fn iso() -> Vec<u8> {
    let mut file = vec![0; 32_768];
    file.extend(b"\x01CD001\x01");
    file
}

pub fn nullsoft() -> Vec<u8> {
    let mut file = program(b".data\0\0\0", b"content");
    file.extend(b"\0\0\0\0\xef\xbe\xad\xdeNullsoftInst\0\0\0\0");
    file
}

pub fn nullsoft_uninstaller() -> Vec<u8> {
    let mut file = program(b".data\0\0\0", b"content");
    file.extend(b"\x01\0\0\0\xef\xbe\xad\xdeNullsoftInst\0\0\0\0");
    file
}

pub fn inno() -> Vec<u8> {
    program(b".rsrc\0\0\0", b"icons rDlPtS\xcd\xe6\xd7\x7b\x0b\x2a more")
}

pub fn wix() -> Vec<u8> {
    program(b".wixburn", b"content")
}

pub fn program(section: &[u8; 8], content: &[u8]) -> Vec<u8> {
    let mut file = b"MZ".to_vec();
    file.resize(60, 0);
    file.extend(64_u32.to_le_bytes());
    file.extend(b"PE\0\0\x4c\x01\x01\0");
    file.resize(84, 0);
    file.extend([0, 0, 2, 1]);
    file.extend(section);
    file.extend([0; 8]);
    file.extend(u32::try_from(content.len()).unwrap().to_le_bytes());
    file.extend(128_u32.to_le_bytes());
    file.extend([0; 16]);
    assert_eq!(file.len(), 128);
    file.extend(content);
    file
}

pub fn archive(names: &[&str]) -> Vec<u8> {
    let mut file = b"PK\x03\x04 the files".to_vec();
    let start = file.len();
    for name in names {
        file.extend(b"PK\x01\x02");
        file.extend([0; 24]);
        file.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        file.extend([0; 16]);
        file.extend(name.as_bytes());
    }
    let length = file.len() - start;
    let count = u16::try_from(names.len()).unwrap();
    file.extend(b"PK\x05\x06\0\0\0\0");
    file.extend(count.to_le_bytes());
    file.extend(count.to_le_bytes());
    file.extend(u32::try_from(length).unwrap().to_le_bytes());
    file.extend(u32::try_from(start).unwrap().to_le_bytes());
    file.extend([0; 2]);
    file
}
