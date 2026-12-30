//! What a file on Windows carries besides its bytes, read from one file and given to another: the
//! access list, the integrity label and the names of its streams (ADR 10486).
//!
//! `pdf-vfs` replaces a document by a new file renamed over it, and a new file has none of the
//! three. The calls are here because that crate reads the document and forbids `unsafe`; what is to
//! be done where one cannot be carried is its own decision.
//!
//! **The list is given as it is, not worked out again.** `SetKernelObjectSecurity` stores the
//! entries it is handed, those inherited from the folder among them and marked so; the
//! `SetSecurityInfo` of `aclapi.h` would merge in what the new file's folder grants, which is not
//! what the document had. The mark that the list takes changes made to the folder is asked for by
//! `SE_DACL_AUTO_INHERIT_REQ`, without which the system leaves it out
//! (<https://learn.microsoft.com/windows/win32/secauthz/security-descriptor-control>).

use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::AsRawHandle as _;

use windows::Win32::Foundation::{
    ERROR_HANDLE_EOF, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_PARAMETER, HANDLE,
};
use windows::Win32::Security::{
    ACL, ACL_SIZE_INFORMATION, AclSizeInformation, DACL_SECURITY_INFORMATION, GetAclInformation,
    GetKernelObjectSecurity, GetSecurityDescriptorControl, GetSecurityDescriptorDacl,
    GetSecurityDescriptorSacl, LABEL_SECURITY_INFORMATION, OBJECT_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, SE_DACL_AUTO_INHERIT_REQ, SE_DACL_AUTO_INHERITED, SE_DACL_PROTECTED,
    SetKernelObjectSecurity, SetSecurityDescriptorControl,
};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FindClose, FindFirstStreamW, FindNextStreamW,
    FindStreamInfoStandard, GetFileInformationByHandle, WIN32_FIND_STREAM_DATA,
};
use windows::core::{BOOL, PCWSTR};

use super::{aligned, failed, refused};
use crate::CallError as Error;

/// Which part of a file's security descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// Who may do what: the discretionary access list.
    AccessList,
    /// The integrity label, which keeps a less trusted process of the same person out.
    IntegrityLabel,
}

impl Guard {
    /// Windows' name for the part.
    fn information(self) -> OBJECT_SECURITY_INFORMATION {
        match self {
            Self::AccessList => DACL_SECURITY_INFORMATION,
            Self::IntegrityLabel => LABEL_SECURITY_INFORMATION,
        }
    }
}

/// One [`Guard`] of one file, as the system states it.
#[derive(Debug)]
pub struct Guarded {
    guard: Guard,
    /// The self-relative security descriptor holding that part and no other.
    descriptor: Vec<u64>,
}

/// What of a [`Guarded`] decides who may do what, for one to be compared with another.
#[derive(Debug, PartialEq, Eq)]
struct Meaning {
    /// How many entries there are and the bytes of them; `None` where the file has no list, which
    /// is not a list of nothing.
    entries: Option<(u32, Vec<u8>)>,
    /// Whether changes to the folder's list are kept out.
    protected: bool,
}

impl Guarded {
    /// What `file`, opened to read, has of `guard`.
    ///
    /// # Errors
    ///
    /// The [`CallError`](crate::CallError) of the call that failed.
    pub fn of(file: &std::fs::File, guard: Guard) -> Result<Self, Error> {
        const CALL: &str = "GetKernelObjectSecurity";
        let handle = HANDLE(file.as_raw_handle());
        let mut descriptor: Vec<u64> = Vec::new();
        // The first call states the length; one more where the list grew in between.
        for _ in 0..4 {
            let room = u32::try_from(size_of_val(descriptor.as_slice()))
                .map_err(|_| refused(CALL, "a security descriptor of more than four gigabytes"))?;
            let mut needed = 0;
            // SAFETY: the handle is `file`'s own and open across the call; the buffer is `room`
            // bytes long, aligned for the records in it, and alive.
            let read = unsafe {
                GetKernelObjectSecurity(
                    handle,
                    guard.information().0,
                    (room > 0).then(|| PSECURITY_DESCRIPTOR(descriptor.as_mut_ptr().cast())),
                    room,
                    &raw mut needed,
                )
            };
            match read {
                Ok(()) => return Ok(Self { guard, descriptor }),
                Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {
                    descriptor = aligned(needed);
                }
                Err(error) => return Err(failed(CALL)(error)),
            }
        }
        Err(refused(
            CALL,
            "the security descriptor grew at every reading",
        ))
    }

    /// Gives this to `file`, and answers whether `file` has it afterwards, read back.
    ///
    /// `file` is one opened with `WRITE_DAC` for an access list and `WRITE_OWNER` for a label.
    ///
    /// # Errors
    ///
    /// The [`CallError`](crate::CallError) of the call that failed.
    pub fn give(&self, file: &std::fs::File) -> Result<bool, Error> {
        let wanted = self.meaning()?;
        if Self::of(file, self.guard)?.meaning()? == wanted {
            return Ok(true);
        }
        let mut descriptor = self.descriptor.clone();
        let pointer = PSECURITY_DESCRIPTOR(descriptor.as_mut_ptr().cast());
        if self.guard == Guard::AccessList && self.control()? & SE_DACL_AUTO_INHERITED.0 != 0 {
            // SAFETY: a whole security descriptor the system wrote, copied, and alive.
            unsafe {
                SetSecurityDescriptorControl(
                    pointer,
                    SE_DACL_AUTO_INHERIT_REQ,
                    SE_DACL_AUTO_INHERIT_REQ,
                )
            }
            .map_err(failed("SetSecurityDescriptorControl"))?;
        }
        // SAFETY: the handle is `file`'s own and open across the call; the descriptor as above.
        unsafe {
            SetKernelObjectSecurity(
                HANDLE(file.as_raw_handle()),
                self.guard.information(),
                pointer,
            )
        }
        .map_err(failed("SetKernelObjectSecurity"))?;
        Ok(Self::of(file, self.guard)?.meaning()? == wanted)
    }

    /// Whether `other` says the same as this does.
    ///
    /// # Errors
    ///
    /// The [`CallError`](crate::CallError) of the call that failed.
    pub fn says_as(&self, other: &Self) -> Result<bool, Error> {
        Ok(self.meaning()? == other.meaning()?)
    }

    /// The descriptor, for a call that reads it.
    fn pointer(&self) -> PSECURITY_DESCRIPTOR {
        PSECURITY_DESCRIPTOR(self.descriptor.as_ptr().cast_mut().cast())
    }

    /// The descriptor's control bits.
    fn control(&self) -> Result<u16, Error> {
        let (mut control, mut revision) = (0_u16, 0_u32);
        // SAFETY: a whole security descriptor the system wrote, only read, and two values to
        // write, all alive across the call.
        unsafe {
            GetSecurityDescriptorControl(self.pointer(), &raw mut control, &raw mut revision)
        }
        .map_err(failed("GetSecurityDescriptorControl"))?;
        Ok(control)
    }

    /// What this says, without the marks that say how it came to be.
    fn meaning(&self) -> Result<Meaning, Error> {
        let mut present = BOOL::default();
        let mut defaulted = BOOL::default();
        let mut list: *mut ACL = std::ptr::null_mut();
        // SAFETY: a whole security descriptor the system wrote, only read, and three values to
        // write, all alive across either call.
        let read = unsafe {
            match self.guard {
                Guard::AccessList => GetSecurityDescriptorDacl(
                    self.pointer(),
                    &raw mut present,
                    &raw mut list,
                    &raw mut defaulted,
                ),
                Guard::IntegrityLabel => GetSecurityDescriptorSacl(
                    self.pointer(),
                    &raw mut present,
                    &raw mut list,
                    &raw mut defaulted,
                ),
            }
        };
        read.map_err(failed("GetSecurityDescriptorDacl"))?;
        let entries = if present.as_bool() && !list.is_null() {
            Some(entries(list)?)
        } else {
            None
        };
        Ok(Meaning {
            entries,
            protected: self.guard == Guard::AccessList
                && self.control()? & SE_DACL_PROTECTED.0 != 0,
        })
    }
}

/// How many entries the list at `list`, inside a descriptor the caller holds, has, and the bytes
/// of them.
fn entries(list: *const ACL) -> Result<(u32, Vec<u8>), Error> {
    const CALL: &str = "GetAclInformation";
    let mut size = ACL_SIZE_INFORMATION::default();
    // SAFETY: a list the system wrote, inside a descriptor alive across the call, and a record of
    // the stated size to write.
    unsafe {
        GetAclInformation(
            list,
            (&raw mut size).cast(),
            u32::try_from(size_of::<ACL_SIZE_INFORMATION>()).unwrap_or(u32::MAX),
            AclSizeInformation,
        )
    }
    .map_err(failed(CALL))?;
    let used = usize::try_from(size.AclBytesInUse).unwrap_or(0);
    let entries = used
        .checked_sub(size_of::<ACL>())
        .ok_or_else(|| refused(CALL, "an access list shorter than its own header"))?;
    // SAFETY: the system states that the list's first `used` bytes are in use, the header first,
    // and they lie inside the descriptor, which is alive and is only read.
    let bytes =
        unsafe { std::slice::from_raw_parts(list.cast::<u8>().add(size_of::<ACL>()), entries) };
    Ok((size.AceCount, bytes.to_vec()))
}

/// Which file a handle leads to, as far as Windows can say it, and how many names that file has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileIdentity {
    /// The volume's serial number.
    pub volume: u32,
    /// The file's number on it. On `ReFS` two files may have the same one
    /// (<https://learn.microsoft.com/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information>),
    /// so a caller that must not take one file for another compares more than this.
    pub number: u64,
    /// How many names lead to the file: more than one where somebody made a hard link.
    pub names: u32,
}

/// The [`FileIdentity`] of `file`.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn file_identity(file: &std::fs::File) -> Result<FileIdentity, Error> {
    let mut found = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is `file`'s own and open across the call, and the record is one to write,
    // alive.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &raw mut found) }
        .map_err(failed("GetFileInformationByHandle"))?;
    Ok(FileIdentity {
        volume: found.dwVolumeSerialNumber,
        number: u64::from(found.nFileIndexHigh) << 32 | u64::from(found.nFileIndexLow),
        names: found.nNumberOfLinks,
    })
}

/// The names of the streams the file at `path` has beside its bytes, as a path spells them after
/// the file's own name (`:Zone.Identifier:$DATA`). A file system that keeps none has none.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn stream_names(path: &std::path::Path) -> Result<Vec<std::ffi::OsString>, Error> {
    use std::os::windows::ffi::OsStringExt as _;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut data = WIN32_FIND_STREAM_DATA::default();
    // SAFETY: a terminated path and the record the information level names, both alive.
    let found = unsafe {
        FindFirstStreamW(
            PCWSTR(wide.as_ptr()),
            FindStreamInfoStandard,
            (&raw mut data).cast(),
            None,
        )
    };
    let search = match found {
        Ok(search) => search,
        Err(error)
            if error.code() == ERROR_HANDLE_EOF.to_hresult()
                || error.code() == ERROR_INVALID_PARAMETER.to_hresult() =>
        {
            return Ok(Vec::new());
        }
        Err(error) => return Err(failed("FindFirstStreamW")(error)),
    };
    let mut names = Vec::new();
    let ended = loop {
        let name = data
            .cStreamName
            .split(|unit| *unit == 0)
            .next()
            .unwrap_or_default();
        let name = std::ffi::OsString::from_wide(name);
        // The file's own bytes are the stream without a name.
        if name != "::$DATA" {
            names.push(name);
        }
        // SAFETY: the search is the one begun above and not closed yet, and the record is alive.
        if let Err(error) = unsafe { FindNextStreamW(search, (&raw mut data).cast()) } {
            break if error.code() == ERROR_HANDLE_EOF.to_hresult() {
                Ok(())
            } else {
                Err(failed("FindNextStreamW")(error))
            };
        }
    };
    // SAFETY: the search begun above, closed once and not used again.
    unsafe { FindClose(search) }.map_err(failed("FindClose"))?;
    ended.map(|()| names)
}
