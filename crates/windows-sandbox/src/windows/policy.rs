//! The values of one key in the machine's policies, which its administrator alone writes (ADR 11537).

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND,
    ERROR_SUCCESS, WIN32_ERROR,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
    RegEnumValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PWSTR};

use super::{Error, failed};

/// One value of a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyValue {
    /// Its name.
    pub name: String,
    /// What it says: a text, or a number in digits. `None` for a value of another kind, and for one that
    /// is no Unicode.
    pub text: Option<String>,
}

/// What a key of the machine's policies holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Policy {
    /// There is no such key, as on nearly every machine.
    None,
    /// Its values, in no order that means anything.
    Values(Vec<PolicyValue>),
    /// More bytes than were asked for.
    TooLarge,
}

/// A key that is closed when this is dropped.
struct Open(HKEY);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the handle is the one `RegOpenKeyExW` answered, and nothing else closes it. A key that
        // was only read has nothing left to go wrong as it closes.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// The values of `key`, beneath `HKEY_LOCAL_MACHINE`, where their names and texts take no more than
/// `most` bytes as UTF-8. Keys beneath it are not looked at.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed: the key is there and cannot be read.
pub fn machine_policy(key: &str, most: usize) -> Result<Policy, Error> {
    let mut open = HKEY::default();
    // SAFETY: the name is a string of Windows' own that outlives the call, and the handle is written to a
    // local of its type.
    let found = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(key),
            None,
            KEY_QUERY_VALUE,
            &raw mut open,
        )
    };
    if found == ERROR_FILE_NOT_FOUND || found == ERROR_PATH_NOT_FOUND {
        return Ok(Policy::None);
    }
    asked("RegOpenKeyExW", found)?;
    let open = Open(open);
    // Room for the longest there may be of each, and the zero that ends it: a sign of UTF-16 is a byte of
    // UTF-8 at the least.
    let room = most.saturating_add(1);
    let mut name = vec![0_u16; room];
    let mut data = vec![0_u8; room.saturating_mul(2)];
    let mut values = Vec::new();
    let mut taken = 0_usize;
    for index in 0.. {
        let mut signs = length(name.len());
        let mut bytes = length(data.len());
        let mut kind = REG_VALUE_TYPE::default();
        // SAFETY: both buffers are locals that outlive the call, each with its own length beside it, which
        // the call does not write past and replaces with what it wrote.
        let found = unsafe {
            RegEnumValueW(
                open.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut signs,
                None,
                Some(&raw mut kind.0),
                Some(data.as_mut_ptr()),
                Some(&raw mut bytes),
            )
        };
        if found == ERROR_NO_MORE_ITEMS {
            break;
        }
        if found == ERROR_MORE_DATA {
            return Ok(Policy::TooLarge);
        }
        asked("RegEnumValueW", found)?;
        let value = PolicyValue {
            name: String::from_utf16_lossy(&name[..signs as usize]),
            text: text(kind, &data[..bytes as usize]),
        };
        // A byte for the value itself, so that many of nothing are too many as well.
        taken = taken
            .saturating_add(1)
            .saturating_add(value.name.len())
            .saturating_add(value.text.as_ref().map_or(bytes as usize, String::len));
        if taken > most {
            return Ok(Policy::TooLarge);
        }
        values.push(value);
    }
    Ok(Policy::Values(values))
}

/// A buffer's length as Windows takes one.
fn length(of: usize) -> u32 {
    u32::try_from(of).unwrap_or(u32::MAX) // Less than there is, which the call then does not fill.
}

/// `found` as this crate's answer to `call`.
fn asked(call: &'static str, found: WIN32_ERROR) -> Result<(), Error> {
    if found == ERROR_SUCCESS {
        return Ok(());
    }
    Err(failed(call)(found.into()))
}

/// What `data` says, where it is of a `kind` that says something.
fn text(kind: REG_VALUE_TYPE, data: &[u8]) -> Option<String> {
    if kind == REG_DWORD {
        return Some(u32::from_le_bytes(data.try_into().ok()?).to_string());
    }
    if kind != REG_SZ || !data.len().is_multiple_of(2) {
        return None;
    }
    let signs: Vec<u16> = data
        .as_chunks()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    // It is stored with the zero that ends it, by most programs and not by all.
    let signs = signs.strip_suffix(&[0]).unwrap_or(&signs); // not a repair: both are a text.
    String::from_utf16(signs)
        .ok()
        .filter(|text| !text.contains('\0'))
}

#[cfg(test)]
mod tests {
    use super::{Policy, REG_DWORD, REG_SZ, REG_VALUE_TYPE, machine_policy, text};

    fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    /// A text with or without the zero that ends it, and a number; nothing for any other kind, for half a
    /// sign, for half a pair, and for a zero inside.
    #[test]
    fn a_text_and_a_number_say_something_and_nothing_else_does() {
        assert_eq!(text(REG_SZ, &wide("ask\0")).as_deref(), Some("ask"));
        assert_eq!(text(REG_SZ, &wide("Büro")).as_deref(), Some("Büro"));
        assert_eq!(text(REG_SZ, &[]).as_deref(), Some(""));
        assert_eq!(text(REG_DWORD, &[1, 1, 0, 0]).as_deref(), Some("257"));
        assert_eq!(text(REG_DWORD, &[1]), None);
        assert_eq!(text(REG_SZ, &[0x41]), None);
        assert_eq!(text(REG_SZ, &[0, 0xD8]), None);
        assert_eq!(text(REG_SZ, &wide("a\0b")), None);
        assert_eq!(text(REG_VALUE_TYPE(3), &wide("ask")), None);
    }

    /// No key is no policy, and one that every Windows has is read, and is too large for a byte.
    #[test]
    fn a_key_is_read_where_there_is_one_and_only_so_far() {
        let none = r"SOFTWARE\Policies\quorra-has-no-such-key";
        assert_eq!(machine_policy(none, 4096), Ok(Policy::None));
        let version = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let Ok(Policy::Values(values)) = machine_policy(version, 1 << 16) else {
            panic!("Windows states its version there");
        };
        let named = |name: &str| values.iter().find(|value| value.name == name);
        assert!(named("ProductName").is_some_and(|value| value.text.is_some()));
        assert_eq!(machine_policy(version, 1), Ok(Policy::TooLarge));
    }
}
