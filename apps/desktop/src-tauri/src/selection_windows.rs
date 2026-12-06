use windows::Win32::{
    Foundation::HWND,
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
    UI::{
        Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_E_NOTSUPPORTED,
            UIA_TextPatternId,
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

    pub fn read(self) -> Result<String, SelectionError> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(failure)?;
            let _apartment = Apartment;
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
            let pattern = pattern.ok_or_else(|| {
                SelectionError::new("unsupported", "Source does not expose text selection")
            })?;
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
            Ok(text)
        }
    }
}
