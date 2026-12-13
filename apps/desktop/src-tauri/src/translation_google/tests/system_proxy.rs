use std::{ffi::c_void, ptr};

const CURRENT_USER: *mut c_void = 0x8000_0001_u32 as i32 as isize as *mut c_void;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        key: *mut c_void,
        subkey: *const u16,
        options: u32,
        access: u32,
        result: *mut *mut c_void,
    ) -> i32;
    fn RegOverridePredefKey(key: *mut c_void, replacement: *mut c_void) -> i32;
    fn RegCloseKey(key: *mut c_void) -> i32;
}

struct RegistryMapping;

impl RegistryMapping {
    fn open() -> Self {
        let path = std::env::var("LEXIQUE_TEST_OS_PROXY_ROOT").unwrap();
        assert!(path.starts_with("Software\\LexiqueIssue259-"));
        assert!(!path.contains('\0'));
        let path = path.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
        let mut key = ptr::null_mut();
        // The supplied key is a synthetic test subtree. The override affects this
        // process only, and is restored before the test process returns.
        unsafe {
            assert_eq!(
                RegOpenKeyExW(CURRENT_USER, path.as_ptr(), 0, 0x20019, &mut key),
                0
            );
            let mapped = RegOverridePredefKey(CURRENT_USER, key);
            let closed = RegCloseKey(key);
            assert_eq!(mapped, 0);
            assert_eq!(closed, 0);
        }
        Self
    }
}

impl Drop for RegistryMapping {
    fn drop(&mut self) {
        // Restore the predefined key even when an assertion unwinds.
        assert_eq!(
            unsafe { RegOverridePredefKey(CURRENT_USER, ptr::null_mut()) },
            0
        );
    }
}

#[test]
#[ignore = "Process-scoped Windows OS proxy route acceptance"]
fn configured_os_proxy_route() {
    let _mapping = RegistryMapping::open();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let google = super::super::translate("Bonjour", "fr", "zh-CN", |_, _, _| {}).await;
        let microsoft =
            crate::translation_microsoft::translate("Bonjour", "fr", "zh-CN", |_, _, _| {}).await;
        assert_eq!(google.unwrap_err(), "network_or_timeout");
        assert_eq!(microsoft.unwrap_err(), "network_or_timeout");
    });
}
