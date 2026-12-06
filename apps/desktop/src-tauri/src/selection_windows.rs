use std::time::{Duration, Instant};

use windows::Win32::{
    Foundation::{HGLOBAL, HWND},
    System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        DataExchange::{
            CloseClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
        },
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    },
    UI::{
        Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_E_NOTSUPPORTED,
            UIA_TextPatternId,
        },
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
            VK_C, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL,
            VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::GetForegroundWindow,
    },
};
use windows::core::Interface;

use super::{MAX_TEXT, SelectionError};

pub struct Source {
    window: usize,
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn key(code: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                ..Default::default()
            },
        },
    }
}

fn copy_keys() -> Vec<INPUT> {
    // Mask Alt/Win menus before releasing the user's shortcut modifiers.
    let mut inputs = vec![key(VIRTUAL_KEY(0xE8), false), key(VIRTUAL_KEY(0xE8), true)];
    inputs.extend(
        [
            VK_CONTROL,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_SHIFT,
            VK_LSHIFT,
            VK_RSHIFT,
            VK_MENU,
            VK_LMENU,
            VK_RMENU,
            VK_LWIN,
            VK_RWIN,
        ]
        .map(|code| key(code, true)),
    );
    inputs.extend([
        key(VK_CONTROL, false),
        key(VK_C, false),
        key(VK_C, true),
        key(VK_CONTROL, true),
    ]);
    inputs
}

fn clipboard_text(units: &[u16]) -> Result<String, SelectionError> {
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    char::decode_utf16(units[..end].iter().copied())
        .take(MAX_TEXT)
        .collect::<Result<String, _>>()
        .map_err(|error| {
            SelectionError::new(
                "read_failed",
                format!("Copied text is invalid UTF-16: {error}"),
            )
        })
}

fn failure(error: windows::core::Error) -> SelectionError {
    SelectionError::new(
        "read_failed",
        format!("Windows selection read failed: {error}"),
    )
}

impl Source {
    fn check_focus(&self) -> Result<(), SelectionError> {
        if unsafe { GetForegroundWindow().0 as usize } == self.window {
            Ok(())
        } else {
            Err(SelectionError::new(
                "read_failed",
                "Source application focus changed during capture",
            ))
        }
    }

    pub fn current() -> Result<Self, SelectionError> {
        let window = unsafe { GetForegroundWindow().0 as usize };
        if window == 0 {
            return Err(SelectionError::new(
                "unsupported",
                "No foreground application",
            ));
        }
        Ok(Self { window })
    }

    pub fn read(self, current: impl Fn() -> bool) -> Result<String, SelectionError> {
        let deadline = Instant::now() + Duration::from_millis(1_800);
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(failure)?;
            let _apartment = Apartment;
            match self.read_uia()? {
                Some(text) => Ok(text),
                None => self.copy(&current, deadline),
            }
        }
    }

    unsafe fn read_uia(&self) -> Result<Option<String>, SelectionError> {
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(failure)?;
            let source = automation
                .ElementFromHandle(HWND(self.window as *mut _))
                .map_err(failure)?;
            let walker = automation.RawViewWalker().map_err(failure)?;
            let mut element = automation.GetFocusedElement().map_err(failure)?;
            let mut pattern: Option<IUIAutomationTextPattern> = None;
            loop {
                self.check_focus()?;
                if element.CurrentIsPassword().map_err(failure)?.as_bool() {
                    return Err(SelectionError::new(
                        "unsupported",
                        "Password fields are not read",
                    ));
                }
                if pattern.is_none() {
                    match element
                        .GetCurrentPattern(UIA_TextPatternId)
                        .and_then(|value| value.cast())
                    {
                        Ok(value) => pattern = Some(value),
                        Err(error)
                            if error.code().is_ok()
                                || error.code().0 as u32 == UIA_E_NOTSUPPORTED => {}
                        Err(error) => return Err(failure(error)),
                    }
                }
                // Verify ancestry before reading a pattern from the focused control or document.
                if automation
                    .CompareElements(&element, &source)
                    .map_err(failure)?
                    .as_bool()
                {
                    break;
                }
                element = walker.GetParentElement(&element).map_err(|error| {
                    if error.code().is_ok() {
                        SelectionError::new(
                            "read_failed",
                            "Focused control is outside the source window",
                        )
                    } else {
                        failure(error)
                    }
                })?;
            }
            let Some(pattern) = pattern else {
                return Ok(None);
            };
            let ranges = pattern.GetSelection().map_err(failure)?;
            let mut text = String::new();
            for index in 0..ranges.Length().map_err(failure)? {
                if index > 0 {
                    text.push('\n');
                }
                let remaining = MAX_TEXT.saturating_sub(text.chars().count());
                if remaining == 0 {
                    break;
                }
                let range = ranges.GetElement(index).map_err(failure)?;
                let part = range.GetText((remaining * 2 + 1) as i32).map_err(failure)?;
                text.extend(part.to_string().chars().take(remaining));
                if text.chars().count() == MAX_TEXT {
                    break;
                }
            }
            self.check_focus()?;
            Ok(Some(text))
        }
    }

    fn copy(
        &self,
        current: &impl Fn() -> bool,
        deadline: Instant,
    ) -> Result<String, SelectionError> {
        let check = || {
            self.check_focus()?;
            if !current() || Instant::now() >= deadline {
                return Err(SelectionError::new(
                    "read_failed",
                    "Selection capture expired before copy completed",
                ));
            }
            Ok(())
        };
        check()?;
        let sequence = unsafe { GetClipboardSequenceNumber() };
        let inputs = copy_keys();
        check()?;
        let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
        if sent != inputs.len() as u32 {
            let releases = [
                key(VK_C, true),
                key(VK_CONTROL, true),
                key(VIRTUAL_KEY(0xE8), true),
            ];
            unsafe {
                SendInput(&releases, size_of::<INPUT>() as i32);
            }
            return Err(SelectionError::new(
                "read_failed",
                format!(
                    "Could not send Ctrl+C ({sent} of {} key events)",
                    inputs.len()
                ),
            ));
        }
        // shortcut: sources without a selection API may copy a line; add a selection check when the source exposes one.
        let copy_deadline = deadline.min(Instant::now() + Duration::from_millis(500));
        while Instant::now() < copy_deadline {
            check()?;
            unsafe {
                if GetClipboardSequenceNumber() != sequence && OpenClipboard(None).is_ok() {
                    let _clipboard = Clipboard;
                    let handle = HGLOBAL(GetClipboardData(13).map_err(failure)?.0);
                    let count = GlobalSize(handle) / size_of::<u16>();
                    if count == 0 {
                        return Err(SelectionError::new(
                            "read_failed",
                            "Copied Unicode text has no readable buffer",
                        ));
                    }
                    let pointer = GlobalLock(handle).cast::<u16>();
                    if pointer.is_null() {
                        return Err(failure(windows::core::Error::from_thread()));
                    }
                    let result = clipboard_text(std::slice::from_raw_parts(
                        pointer,
                        count.min(MAX_TEXT * 2 + 1),
                    ));
                    let _ = GlobalUnlock(handle);
                    check()?;
                    return result;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(SelectionError::new(
            "read_failed",
            "Source did not provide readable clipboard text after Ctrl+C",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_text_preserves_unicode_whitespace_and_scalar_limit() {
        let text = "  côte\r\n😀  ";
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.extend([0, 65]);
        assert_eq!(clipboard_text(&units).unwrap(), text);
        let long: Vec<u16> = "😀".repeat(MAX_TEXT + 1).encode_utf16().collect();
        assert_eq!(clipboard_text(&long).unwrap().chars().count(), MAX_TEXT);
        assert_eq!(
            clipboard_text(&[0xD800, 0]).unwrap_err().code,
            "read_failed"
        );
    }

    #[test]
    fn copy_batch_clears_shortcut_modifiers_and_releases_copy_keys() {
        let inputs = copy_keys();
        let keys: Vec<_> = inputs
            .iter()
            .map(|input| unsafe { (input.Anonymous.ki.wVk, input.Anonymous.ki.dwFlags) })
            .collect();
        assert!(
            keys[2..13]
                .iter()
                .all(|(_, flags)| *flags == KEYEVENTF_KEYUP)
        );
        assert_eq!(keys[keys.len() - 2], (VK_C, KEYEVENTF_KEYUP));
        assert_eq!(keys[keys.len() - 1], (VK_CONTROL, KEYEVENTF_KEYUP));
    }
}
