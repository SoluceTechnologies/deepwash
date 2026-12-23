pub const UNREADABLE_FOLDER: &str = "Documents/private";
#[cfg(unix)]
pub const OUTSIDE_LINK: &str = "Projects/cli-tool/sysroot";
pub const HARD_LINKED_NAME: &str = "left.tgz";
pub const INSTALL_RECORD_NAME: &str = ".package-lock.json";

pub const ARTIFACTS: &[&str] = &[
    "android-app/.gradle",
    "android-app/build",
    "cli-tool/target",
    "data-science/.venv",
    "data-science/app/__pycache__",
    "ui-lib/node_modules",
    "web-app/dist",
    "web-app/node_modules",
];
pub const PROJECT_TRAPS: &[&str] = &["ui-lib/dist", "ui-lib/src/build"];
pub const EXTENSION_TRAP: &str = ".vscode/extensions/acme.helper-1.2.0/node_modules";

pub const GIT_PROJECTS: [&str; 4] = ["android-app", "data-science", "ui-lib", "web-app"];

#[rustfmt::skip]
pub const PROJECT_FILES: &[(&str, &str)] = &[
    ("web-app/package.json", "{\"name\": \"web-app\"}\n"),
    ("web-app/package-lock.json", "{\"lockfileVersion\": 3}\n"),
    ("web-app/.gitignore", "node_modules/\ndist/\n"),
    ("web-app/src/main.js", "import left from 'left';\n"),
    ("web-app/node_modules/.package-lock.json", "{\"lockfileVersion\": 3, \"packages\": {\"node_modules/left\": {}}}\n"),
    ("web-app/node_modules/left/package.json", "{\"name\": \"left\"}\n"),
    ("web-app/dist/bundle.js", "console.log('bundle');\n"),
    ("ui-lib/package.json", "{\"name\": \"ui-lib\"}\n"),
    ("ui-lib/package-lock.json", "{\"lockfileVersion\": 3}\n"),
    ("ui-lib/.gitignore", "node_modules/\n"),
    ("ui-lib/src/index.js", "export * from './build/config.js';\n"),
    ("ui-lib/src/build/config.js", "export const minify = true;\n"),
    ("ui-lib/dist/index.js", "export const published = true;\n"),
    ("ui-lib/node_modules/.package-lock.json", "{\"lockfileVersion\": 3, \"packages\": {\"node_modules/right\": {}}}\n"),
    ("ui-lib/node_modules/right/package.json", "{\"name\": \"right\"}\n"),
    ("cli-tool/Cargo.toml", "[package]\nname = \"cli-tool\"\n"),
    ("cli-tool/src/main.rs", "fn main() {}\n"),
    ("cli-tool/target/CACHEDIR.TAG", "Signature: 8a477f597d28d172789f06886806bc55\n"),
    ("data-science/pyproject.toml", "[project]\nname = \"data-science\"\n"),
    ("data-science/.gitignore", ".venv/\n__pycache__/\n"),
    ("data-science/app/main.py", "print('hello')\n"),
    ("data-science/app/__pycache__/main.cpython-312.pyc", "bytecode\n"),
    ("data-science/.venv/pyvenv.cfg", "home = /usr/bin\n"),
    ("android-app/settings.gradle", "rootProject.name = 'android-app'\n"),
    ("android-app/build.gradle", "plugins { id 'java' }\n"),
    ("android-app/.gitignore", "build/\n.gradle/\n"),
    ("android-app/src/main/java/Main.java", "class Main {}\n"),
    ("android-app/build/outputs/app.jar", "jar\n"),
    ("android-app/.gradle/8.9/checksums.lock", "lock\n"),
];

#[rustfmt::skip]
pub const HOME_FILES: &[(&str, &str)] = &[
    (".vscode/extensions/acme.helper-1.2.0/package.json", "{\"name\": \"helper\"}\n"),
    (".vscode/extensions/acme.helper-1.2.0/extension.js", "exports.activate = () => {};\n"),
    (".vscode/extensions/acme.helper-1.2.0/node_modules/dep/package.json", "{\"name\": \"dep\"}\n"),
    (".npm/_cacache/content-v2/left.tgz", "tarball\n"),
    (".cache/pip/http/response", "cached\n"),
    ("Documents/notes.txt", "notes\n"),
    ("Documents/private/secret.txt", "secret\n"),
];

pub fn place_in_project_set(project_or_path_inside_it: &str, set_index: u64) -> String {
    let (project, rest) = project_or_path_inside_it
        .split_once('/')
        .unwrap_or((project_or_path_inside_it, ""));
    match set_index {
        0 => format!("Projects/{project}/{rest}"),
        _ => format!("Projects/{project}-{set_index:04}/{rest}"),
    }
}
