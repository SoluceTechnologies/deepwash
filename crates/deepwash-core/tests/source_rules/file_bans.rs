use std::fs;

use toml_edit::{DocumentMut, Value};

use super::sources::find_repository;

const BANNED_CALLS: [&str; 57] = [
    "std::fs::File::set_len",
    "std::fs::remove_dir",
    "std::fs::remove_dir_all",
    "std::fs::remove_file",
    "std::fs::rename",
    "std::process::Command::new",
    "tokio::fs::remove_dir",
    "tokio::fs::remove_dir_all",
    "tokio::fs::remove_file",
    "tokio::fs::rename",
    "tokio::process::Command::new",
    "trash::delete",
    "trash::delete_all",
    "rustix::fs::ftruncate",
    "rustix::fs::rename",
    "rustix::fs::renameat",
    "rustix::fs::renameat_with",
    "rustix::fs::rmdir",
    "rustix::fs::unlink",
    "rustix::fs::unlinkat",
    "libc::creat",
    "libc::execv",
    "libc::execve",
    "libc::execvp",
    "libc::fork",
    "libc::ftruncate",
    "libc::popen",
    "libc::posix_spawn",
    "libc::posix_spawnp",
    "libc::remove",
    "libc::rename",
    "libc::renameat",
    "libc::rmdir",
    "libc::syscall",
    "libc::system",
    "libc::truncate",
    "libc::unlink",
    "libc::unlinkat",
    "windows::Wdk::Storage::FileSystem::NtCreateFile",
    "windows::Wdk::Storage::FileSystem::NtDeleteFile",
    "windows::Wdk::Storage::FileSystem::NtSetInformationFile",
    "windows::Win32::Storage::FileSystem::CopyFileExW",
    "windows::Win32::Storage::FileSystem::CopyFileW",
    "windows::Win32::Storage::FileSystem::CreateFile2",
    "windows::Win32::Storage::FileSystem::CreateFileW",
    "windows::Win32::Storage::FileSystem::DeleteFileW",
    "windows::Win32::Storage::FileSystem::MoveFileExW",
    "windows::Win32::Storage::FileSystem::MoveFileW",
    "windows::Win32::Storage::FileSystem::RemoveDirectoryW",
    "windows::Win32::Storage::FileSystem::ReplaceFileW",
    "windows::Win32::Storage::FileSystem::SetEndOfFile",
    "windows::Win32::Storage::FileSystem::SetFileInformationByHandle",
    "windows::Win32::System::Threading::CreateProcessW",
    "windows::Win32::System::Threading::WinExec",
    "windows::Win32::UI::Shell::SHFileOperationW",
    "windows::Win32::UI::Shell::ShellExecuteExW",
    "windows::Win32::UI::Shell::ShellExecuteW",
];

fn list_banned_paths(settings: &str) -> Vec<String> {
    let settings: DocumentMut = settings.parse().unwrap();
    let rows = settings["disallowed-methods"].as_array().unwrap().iter();
    let paths = rows.filter_map(|row| row.as_inline_table()?.get("path"));
    let paths = paths.filter_map(Value::as_str);
    paths.map(str::to_string).collect()
}

#[test]
fn every_call_that_deletes_moves_or_starts_a_program_is_banned() {
    let settings = fs::read_to_string(find_repository().join("clippy.toml")).unwrap();
    let banned = list_banned_paths(&settings);
    let is_allowed = |call: &&str| !banned.iter().any(|path| path == call);
    let allowed: Vec<&str> = BANNED_CALLS.into_iter().filter(is_allowed).collect();
    assert!(allowed.is_empty(), "not in clippy.toml: {allowed:#?}");
}

#[test]
fn a_row_that_is_only_a_comment_bans_nothing() {
    let settings = "disallowed-methods = [\n# { path = \"a\" },\n{ path = \"b\" },\n]";
    assert_eq!(list_banned_paths(settings), ["b"]);
}
