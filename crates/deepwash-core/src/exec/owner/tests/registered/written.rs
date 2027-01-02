use crate::applications::{RegistryKey, RegistryView};
use crate::exec::owner::registered::written::{
    Entry, NotAccepted, Surroundings, Uninstaller, object_to_the_rights, read_uninstaller,
};

const PRODUCT: &str = "{0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9}";
const DRAW: &str = r"C:\Program Files\Acme Draw\unins000.exe";

struct Registered {
    view: RegistryView,
    name: &'static str,
    is_elevated: bool,
    files: Vec<(&'static str, &'static str)>,
    known_product: Option<&'static str>,
}

impl Registered {
    fn with(files: &[&'static str]) -> Self {
        Self {
            view: RegistryView::Machine64,
            name: "Acme Draw_is1",
            is_elevated: false,
            known_product: Some("Acme Draw"),
            files: files.iter().map(|file| (*file, *file)).collect(),
        }
    }

    fn read(&self, text: &str) -> Result<Uninstaller, NotAccepted> {
        self.read_as(false, text)
    }

    fn read_as(&self, is_product: bool, text: &str) -> Result<Uninstaller, NotAccepted> {
        let find_real_file = |wanted: &str| {
            let mut files = self.files.iter();
            let (_, real) = files.find(|(file, _)| file.eq_ignore_ascii_case(wanted))?;
            Some((*real).to_string())
        };
        let around = Surroundings {
            is_elevated: self.is_elevated,
            windows: r"C:\Windows".into(),
            temporary: vec![
                r"C:\Users\Zoe\AppData\Local\Temp\".into(),
                r"C:\Windows\Temp".into(),
            ],
            find_real_file: &find_real_file,
            find_product_name: &|_| self.known_product.map(str::to_string),
        };
        let key = RegistryKey {
            view: self.view,
            name: self.name.into(),
        };
        let entry = Entry {
            key: &key,
            name: "Acme Draw",
            is_product,
            text,
        };
        read_uninstaller(entry, &around)
    }
}

fn start(file: &str, arguments: &str) -> Result<Uninstaller, NotAccepted> {
    Ok(Uninstaller::Program {
        file: file.into(),
        arguments: arguments.into(),
    })
}

#[test]
fn a_program_and_its_arguments_are_told_apart() {
    let registered = Registered::with(&[DRAW]);
    for (text, arguments) in [
        (format!("\"{DRAW}\""), ""),
        (DRAW.to_string(), ""),
        (
            format!("  \"{DRAW}\" /LOG=\"a b\" \\\"x "),
            "/LOG=\"a b\" \\\"x",
        ),
        (format!("{DRAW} /S _?=C:\\x"), "/S _?=C:\\x"),
    ] {
        assert_eq!(registered.read(&text), start(DRAW, arguments), "{text}");
    }
}

#[test]
fn a_path_with_spaces_and_no_quotes_is_refused_when_two_programs_fit() {
    for other in [
        r"C:\Program.exe",
        r"C:\Program Files\Acme.exe",
        r"C:\Program Files\Acme Draw\unins000.exe /S.exe",
    ] {
        let registered = Registered::with(&[DRAW, other]);
        let answer = registered.read(&format!("{DRAW} /S"));
        assert!(
            matches!(answer, Err(NotAccepted::TwoPrograms(..))),
            "{answer:?}"
        );
        assert!(registered.read(&format!("\"{DRAW}\" /S")).is_ok());
    }
    let only_another = Registered::with(&[r"C:\Program.exe"]);
    assert_eq!(only_another.read(DRAW), Err(NotAccepted::NoFullPath));
}

#[test]
fn only_a_full_path_to_a_program_that_is_there_is_started() {
    let registered = Registered::with(&[
        DRAW,
        "unins000.exe",
        r"C:\Draw\remove.bat",
        r"C:\Draw\remove",
        r"\\server\share\unins000.exe",
        r"C:\Draw\..\unins000.exe",
        r"C:\Draw\notes.txt:unins000.exe",
        r"C:/Draw/unins000.exe",
    ]);
    for text in [
        "",
        "unins000.exe",
        "\"unins000.exe\" /S",
        r"C:\Draw\remove.bat",
        r#""C:\Draw\remove.bat""#,
        r#""C:\Draw\remove""#,
        r#""\\server\share\unins000.exe""#,
        r#""C:\Draw\..\unins000.exe""#,
        r#""C:\Draw\notes.txt:unins000.exe""#,
        r#""C:/Draw/unins000.exe""#,
        r#""C:\Program Files\Acme Draw\unins000.exe"#,
        r#""C:\Program Files\Acme Draw\unins000.exe"/S"#,
        "\"C:\\Program Files\\Acme Draw\\unins000.exe\"\n/S",
    ] {
        assert_eq!(
            registered.read(text),
            Err(NotAccepted::NoFullPath),
            "{text}"
        );
    }
    for text in [r#""C:\Draw\gone.exe" /S"#, r"C:\Draw\gone.exe /S"] {
        let answer = registered.read(text);
        assert!(matches!(answer, Err(NotAccepted::Missing(_))), "{answer:?}");
    }
    for text in [
        r#""%ProgramFiles%\Acme Draw\unins000.exe""#.to_string(),
        format!("\"{DRAW}\" /D=%TEMP%"),
    ] {
        assert_eq!(registered.read(&text), Err(NotAccepted::HoldsAVariable));
    }
}

#[test]
fn a_program_in_a_temporary_folder_is_refused() {
    for (file, real) in [
        (
            r"C:\Users\Zoe\AppData\Local\Temp\u.exe",
            r"C:\Users\Zoe\AppData\Local\Temp\u.exe",
        ),
        (
            r"C:\USERS\ZOE\APPDATA\LOCAL\TEMP\a\u.exe",
            r"C:\USERS\ZOE\APPDATA\LOCAL\TEMP\a\u.exe",
        ),
        (r"C:\Windows\temp\u.exe", r"C:\Windows\temp\u.exe"),
        (
            r"C:\Users\ZOE~1\AppData\Local\Temp\u.exe",
            r"C:\Users\Zoe\AppData\Local\Temp\u.exe",
        ),
        (r"C:\Draw\u.exe", r"C:\Windows\Temp\u.exe"),
    ] {
        let registered = Registered {
            files: vec![(file, real)],
            ..Registered::with(&[])
        };
        let answer = registered.read(&format!("\"{file}\""));
        assert_eq!(answer, Err(NotAccepted::Temporary(file.into())));
    }
    let beside = r"C:\Users\Zoe\AppData\Local\Temporary\u.exe";
    assert!(Registered::with(&[beside]).read(beside).is_ok());
}

#[test]
fn a_program_of_windows_itself_is_refused() {
    for (file, real) in [
        (
            r"C:\Windows\System32\cmd.exe",
            r"C:\Windows\System32\cmd.exe",
        ),
        (
            r"c:\windows\SysWOW64\RunDll32.EXE",
            r"C:\Windows\SysWOW64\RunDll32.EXE",
        ),
        (r"C:\Draw\u.exe", r"C:\Windows\System32\wscript.exe"),
        (r"C:\Windows\link.exe", r"C:\Draw\u.exe"),
        (r"C:\Windows\py.exe", r"C:\Windows\py.exe"),
    ] {
        let registered = Registered {
            files: vec![(file, real)],
            ..Registered::with(&[])
        };
        let answer = registered.read(&format!("\"{file}\" /c del"));
        assert_eq!(answer, Err(NotAccepted::PartOfWindows(file.into())));
    }
    let beside = r"C:\WindowsTools\u.exe";
    assert!(Registered::with(&[beside]).read(beside).is_ok());
}

#[test]
fn an_elevated_terminal_starts_nothing_that_the_registry_names() {
    for view in [
        RegistryView::Machine64,
        RegistryView::Machine32,
        RegistryView::User,
    ] {
        let mut registered = Registered::with(&[DRAW]);
        registered.view = view;
        registered.name = PRODUCT;
        for (is_product, text) in [
            (false, format!("\"{DRAW}\"")),
            (false, format!("MsiExec.exe /X{PRODUCT}")),
            (true, String::new()),
        ] {
            registered.is_elevated = false;
            assert!(registered.read_as(is_product, &text).is_ok());
            registered.is_elevated = true;
            let refused = Err(NotAccepted::NotAsTheAdministrator);
            let answer = registered.read_as(is_product, &text);
            assert_eq!(answer, refused, "{view:?} {text}");
        }
    }
}

#[test]
fn a_product_that_windows_installer_knows_under_another_name_is_refused() {
    let mut registered = Registered::with(&[]);
    registered.name = PRODUCT;
    let by_command = format!("MsiExec.exe /X{PRODUCT}");
    for (known, expected) in [
        (Some("Acme Draw"), None),
        (Some(" Acme Draw "), None),
        (
            Some("Office"),
            Some(NotAccepted::AnotherProduct("Office".into())),
        ),
        (Some(""), Some(NotAccepted::AnotherProduct(String::new()))),
        (None, Some(NotAccepted::UnknownProduct)),
    ] {
        registered.known_product = known;
        for answer in [registered.read_as(true, ""), registered.read(&by_command)] {
            assert_eq!(answer.err(), expected, "{known:?}");
        }
    }
}

#[test]
fn only_a_program_that_the_account_cannot_change_may_ask_for_the_rights() {
    let programs = [
        r"C:\Program Files".to_string(),
        r"C:\Program Files (x86)".into(),
    ];
    let object = |view, typed, real| object_to_the_rights(view, [typed, real], &programs);
    let machine = RegistryView::Machine64;
    let open = r"C:\Tools\u.exe";
    assert_eq!(object(machine, DRAW, DRAW), None);
    let other_case = r"c:\program files (X86)\a\u.exe";
    assert_eq!(object(RegistryView::Machine32, other_case, DRAW), None);
    let beside = r"C:\Program Files Extra\u.exe";
    for (view, typed, real, part) in [
        (RegistryView::User, DRAW, DRAW, "its entry in the registry"),
        (machine, open, open, "outside"),
        (machine, DRAW, open, "outside"),
        (machine, beside, beside, "outside"),
        (machine, open, DRAW, "another way"),
        (
            machine,
            r"C:\PROGRA~1\ACMEDR~1\unins000.exe",
            DRAW,
            "short name",
        ),
    ] {
        let why = object(view, typed, real).unwrap();
        assert!(why.contains(part), "{typed}: {why}");
    }
}

#[test]
fn msiexec_gets_a_product_code_and_nothing_else() {
    let product = Registered {
        name: PRODUCT,
        ..Registered::with(&["msiexec.exe"])
    };
    let removal = Ok(Uninstaller::Product(PRODUCT.into()));
    assert_eq!(product.read_as(true, "anything at all"), removal);
    for text in [
        format!("MsiExec.exe /X{PRODUCT}"),
        format!("msiexec /x {PRODUCT}"),
        format!(r#""C:\Windows\System32\msiexec.exe" /X{PRODUCT}"#),
        format!(r"c:\windows\syswow64\MSIEXEC.EXE /X{PRODUCT}"),
    ] {
        assert_eq!(product.read(&text), removal, "{text}");
    }
    let another = "{FFFFFFFF-4E5F-6071-8293-A4B5C6D7E8F9}";
    for given in [
        String::new(),
        format!("/I{PRODUCT}"),
        format!("/X{PRODUCT} /qn"),
        format!("/X{PRODUCT} TRANSFORMS=C:\\x.mst"),
        format!("/qn /X{PRODUCT}"),
        format!("/X{another}"),
        r"/X C:\Users\Zoe\evil.msi".into(),
        r"/i \\server\evil.msi".into(),
    ] {
        let answer = product.read(&format!("MsiExec.exe {given}"));
        assert_eq!(
            answer,
            Err(NotAccepted::AnotherUseOfTheInstaller),
            "{given}"
        );
    }
    let named = Registered::with(&[]);
    let answer = named.read_as(true, &format!("MsiExec.exe /X{PRODUCT}"));
    assert_eq!(answer, Err(NotAccepted::AnotherUseOfTheInstaller));
    let elsewhere = Registered::with(&[r"C:\Draw\msiexec.exe"]);
    let answer = elsewhere.read(&format!(r#""C:\Draw\msiexec.exe" /X{PRODUCT}"#));
    assert!(matches!(answer, Ok(Uninstaller::Program { .. })));
}
