use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SIGDN_FILESYSPATH,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

use crate::model::FileIdentity;
use crate::platform::metadata;
use crate::scan::locking::lock;

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Seen {
    #[default]
    Nothing,
    Started,
    WouldBeDestroyed,
    Replaced,
    Destroyed,
    Arrived(PathBuf),
}

#[implement(IFileOperationProgressSink)]
pub struct OnlyToTheRecycleBin {
    pub item: PathBuf,
    pub identity: FileIdentity,
    pub seen: Arc<Mutex<Seen>>,
}

impl OnlyToTheRecycleBin {
    fn judge(&self, flags: u32) -> Seen {
        let recycles = TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned();
        if flags & recycles == 0 {
            return Seen::WouldBeDestroyed;
        }
        match metadata(&self.item) {
            Ok(found) if found.identity == self.identity => Seen::Started,
            _ => Seen::Replaced,
        }
    }
}

fn read_place(item: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let text = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let place = text.to_hstring();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        Some(PathBuf::from(place.to_os_string()))
    }
}

impl IFileOperationProgressSink_Impl for OnlyToTheRecycleBin_Impl {
    fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> Result<()> {
        let seen = self.judge(flags);
        let may_go = seen == Seen::Started;
        *lock(&self.seen) = seen;
        if may_go { Ok(()) } else { Err(E_ABORT.into()) }
    }

    fn PostDeleteItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        outcome: HRESULT,
        recycled: Ref<IShellItem>,
    ) -> Result<()> {
        if outcome.is_ok() {
            let place = recycled.as_ref().and_then(read_place);
            *lock(&self.seen) = place.map_or(Seen::Destroyed, Seen::Arrived);
        }
        Ok(())
    }

    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }

    fn FinishOperations(&self, _outcome: HRESULT) -> Result<()> {
        Ok(())
    }

    fn PreRenameItem(&self, _flags: u32, _item: Ref<IShellItem>, _name: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostRenameItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _name: &PCWSTR,
        _outcome: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreMoveItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }

    fn PostMoveItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
        _outcome: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreCopyItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }

    fn PostCopyItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
        _outcome: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreNewItem(&self, _flags: u32, _folder: Ref<IShellItem>, _name: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostNewItem(
        &self,
        _flags: u32,
        _folder: Ref<IShellItem>,
        _name: &PCWSTR,
        _template: &PCWSTR,
        _attributes: u32,
        _outcome: HRESULT,
        _created: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn UpdateProgress(&self, _total: u32, _so_far: u32) -> Result<()> {
        Ok(())
    }

    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }

    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }

    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}
