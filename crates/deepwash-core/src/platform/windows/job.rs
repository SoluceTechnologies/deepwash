use std::io;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
};
use windows::core::PCWSTR;

use super::handle::borrow_handle;

const EVERY_PROCESS: u32 = 0;
const STOPPED: u32 = 1;
const NOT_RESUMED: u32 = u32::MAX;

pub struct Job(OwnedHandle);

impl Job {
    pub fn start(command: &mut Command) -> io::Result<(Child, Self)> {
        let job = Self::create()?;
        let mut child = command.creation_flags(CREATE_SUSPENDED.0).spawn()?;
        match job.hold(&child).and_then(|()| resume(&child)) {
            Ok(()) => Ok((child, job)),
            Err(error) => {
                let _ = child.kill();
                Err(error)
            }
        }
    }

    pub fn stop(&self) -> io::Result<()> {
        Ok(unsafe { TerminateJobObject(borrow_handle(&self.0), STOPPED) }?)
    }

    fn create() -> io::Result<Self> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe {
            let job = OwnedHandle::from_raw_handle(CreateJobObjectW(None, PCWSTR::null())?.0);
            SetInformationJobObject(
                borrow_handle(&job),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            Ok(Self(job))
        }
    }

    fn hold(&self, child: &Child) -> io::Result<()> {
        Ok(unsafe { AssignProcessToJobObject(borrow_handle(&self.0), borrow_handle(child)) }?)
    }
}

fn resume(child: &Child) -> io::Result<()> {
    let threads = unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, EVERY_PROCESS)?;
        OwnedHandle::from_raw_handle(snapshot.0)
    };
    let mut thread = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    unsafe { Thread32First(borrow_handle(&threads), &raw mut thread) }?;
    while thread.th32OwnerProcessID != child.id() {
        unsafe { Thread32Next(borrow_handle(&threads), &raw mut thread) }?;
    }
    resume_thread(thread.th32ThreadID)
}

fn resume_thread(identifier: u32) -> io::Result<()> {
    let thread = unsafe {
        let thread = OpenThread(THREAD_SUSPEND_RESUME, false, identifier)?;
        OwnedHandle::from_raw_handle(thread.0)
    };
    match unsafe { ResumeThread(borrow_handle(&thread)) } {
        NOT_RESUMED => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}
