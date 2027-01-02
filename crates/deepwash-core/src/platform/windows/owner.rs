use std::fs::File;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::slice;
use std::sync::LazyLock;

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows::Win32::Security::{
    GetLengthSid, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, TOKEN_INFORMATION_CLASS, TOKEN_OWNER, TOKEN_QUERY, TOKEN_USER,
    TokenOwner, TokenUser, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::handle::borrow_handle;

type SecurityIdentifier = Vec<u8>;
type TokenBuffer = [u64; 32];

static MY_IDENTIFIERS: LazyLock<Option<[SecurityIdentifier; 2]>> =
    LazyLock::new(read_my_identifiers);

pub fn is_owned_by_me(file: &File) -> Option<bool> {
    let owner = read_owner(file)?;
    let my_identifiers = MY_IDENTIFIERS.as_ref()?;
    Some(my_identifiers.contains(&owner))
}

pub fn is_owned_by_the_system(file: &File) -> Option<bool> {
    let mut owner = read_owner(file)?;
    let owner = PSID(owner.as_mut_ptr().cast());
    let kinds = [WinLocalSystemSid, WinBuiltinAdministratorsSid];
    Some(
        kinds
            .into_iter()
            .any(|kind| unsafe { IsWellKnownSid(owner, kind) }.as_bool()),
    )
}

fn read_owner(file: &File) -> Option<SecurityIdentifier> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let status = unsafe {
        GetSecurityInfo(
            borrow_handle(file),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    unsafe {
        let owner = copy_identifier(owner);
        LocalFree(Some(HLOCAL(descriptor.0)));
        owner
    }
}

fn read_my_identifiers() -> Option<[SecurityIdentifier; 2]> {
    let token = open_process_token()?;
    let user = read_token_information(&token, TokenUser)?;
    let default_owner = read_token_information(&token, TokenOwner)?;
    unsafe {
        Some([
            copy_identifier(user.as_ptr().cast::<TOKEN_USER>().read().User.Sid)?,
            copy_identifier(default_owner.as_ptr().cast::<TOKEN_OWNER>().read().Owner)?,
        ])
    }
}

pub fn open_process_token() -> Option<OwnedHandle> {
    let mut token = HANDLE::default();
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token).ok()?;
        Some(OwnedHandle::from_raw_handle(token.0))
    }
}

pub fn read_token_information(
    token: &OwnedHandle,
    class: TOKEN_INFORMATION_CLASS,
) -> Option<Box<TokenBuffer>> {
    let mut buffer = Box::new(TokenBuffer::default());
    let mut written_bytes = 0;
    unsafe {
        GetTokenInformation(
            borrow_handle(token),
            class,
            Some(buffer.as_mut_ptr().cast()),
            size_of::<TokenBuffer>() as u32,
            &raw mut written_bytes,
        )
    }
    .ok()?;
    Some(buffer)
}

unsafe fn copy_identifier(identifier: PSID) -> Option<SecurityIdentifier> {
    if identifier.is_invalid() {
        return None;
    }
    unsafe {
        let length = GetLengthSid(identifier) as usize;
        Some(slice::from_raw_parts(identifier.0.cast::<u8>(), length).to_vec())
    }
}
