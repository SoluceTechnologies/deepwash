use std::fs;

use toml_edit::{DocumentMut, Value};

use super::sources::find_repository;

const BANNED_CALLS: [&str; 87] = [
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
    "objc2_foundation::NSFileManager::copyItemAtPath_toPath_error",
    "objc2_foundation::NSFileManager::copyItemAtURL_toURL_error",
    "objc2_foundation::NSFileManager::createFileAtPath_contents_attributes",
    "objc2_foundation::NSFileManager::moveItemAtPath_toPath_error",
    "objc2_foundation::NSFileManager::moveItemAtURL_toURL_error",
    "objc2_foundation::NSFileManager::removeItemAtPath_error",
    "objc2_foundation::NSFileManager::removeItemAtURL_error",
    "objc2_foundation::NSFileManager::replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error",
    "objc2_foundation::NSFileManager::movePath_toPath_handler",
    "objc2_foundation::NSFileManager::removeFileAtPath_handler",
    "objc2_foundation::NSFileManager::setUbiquitous_itemAtURL_destinationURL_error",
    "objc2_foundation::NSFileManager::trashItemAtURL_resultingItemURL_error",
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
    "windows::Win32::UI::Shell::IFileOperation::CopyItem",
    "windows::Win32::UI::Shell::IFileOperation::CopyItems",
    "windows::Win32::UI::Shell::IFileOperation::DeleteItem",
    "windows::Win32::UI::Shell::IFileOperation::DeleteItems",
    "windows::Win32::UI::Shell::IFileOperation::MoveItem",
    "windows::Win32::UI::Shell::IFileOperation::MoveItems",
    "windows::Win32::UI::Shell::IFileOperation::NewItem",
    "windows::Win32::UI::Shell::IFileOperation::PerformOperations",
    "windows::Win32::UI::Shell::IFileOperation::RenameItem",
    "windows::Win32::UI::Shell::IFileOperation::RenameItems",
    "windows::Win32::UI::Shell::ITransferSource::MoveItem",
    "windows::Win32::UI::Shell::ITransferSource::RecycleItem",
    "windows::Win32::UI::Shell::ITransferSource::RemoveItem",
    "windows::Management::Deployment::PackageManager::DeprovisionPackageForAllUsersAsync",
    "windows::Management::Deployment::PackageManager::RemovePackageAsync",
    "windows::Management::Deployment::PackageManager::RemovePackageByUriAsync",
    "windows::Management::Deployment::PackageManager::RemovePackageWithOptionsAsync",
    "windows::Win32::UI::Shell::SHEmptyRecycleBinA",
    "windows::Win32::UI::Shell::SHEmptyRecycleBinW",
    "windows::Win32::UI::Shell::SHFileOperationA",
    "windows::Win32::UI::Shell::SHFileOperationW",
    "windows::Win32::UI::Shell::ShellExecuteExW",
    "windows::Win32::UI::Shell::ShellExecuteW",
];

const CONNECTIONS_THAT_CHOOSE_BY_THEMSELVES: [&str; 13] = [
    "connect_with_defaults",
    "connect_with_socket_defaults",
    "connect_with_unix_defaults",
    "connect_with_local_defaults",
    "connect_with_http_defaults",
    "connect_with_ssl_defaults",
    "connect_with_ssh_defaults",
    "connect_with_named_pipe_defaults",
    "connect_with_host",
    "connect_with_current_context",
    "connect_with_context",
    "connect_with_podman_defaults",
    "connect_with_ssh",
];

fn list_banned_paths(settings: &str) -> Vec<String> {
    list_paths(settings, "disallowed-methods")
}

fn list_paths(settings: &str, list: &str) -> Vec<String> {
    let settings: DocumentMut = settings.parse().unwrap();
    let rows = settings[list].as_array().unwrap().iter();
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

#[test]
fn every_connection_that_could_reach_a_remote_engine_unasked_is_banned() {
    let settings = fs::read_to_string(find_repository().join("clippy.toml")).unwrap();
    let banned = list_banned_paths(&settings);
    for connection in CONNECTIONS_THAT_CHOOSE_BY_THEMSELVES {
        let path = format!("bollard::Docker::{connection}");
        assert!(banned.contains(&path), "'{path}' is not in clippy.toml");
    }
}

#[test]
fn the_macro_that_calls_anything_of_macos_is_banned() {
    let settings = fs::read_to_string(find_repository().join("clippy.toml")).unwrap();
    let banned = list_paths(&settings, "disallowed-macros");
    assert_eq!(banned, ["objc2::msg_send"]);
}
