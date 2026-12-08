// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Is this file signed, and by whom? Checks the file's own signature, then Windows' catalogues
//! (most of Windows itself is signed that way). Never goes online.
use crate::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Cryptography::{Catalog::*, *}, WinTrust::*},
    Storage::FileSystem::*,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Signed { By(String), Bad(String), No, Unknown }

/// Returns the trust result and the signer's name.
unsafe fn verify(path: *const u16) -> (i32, String) {
    let mut f: WINTRUST_FILE_INFO = std::mem::zeroed();
    f.cbStruct = size_of::<WINTRUST_FILE_INFO>() as u32;
    f.pcwszFilePath = path;
    let mut d: WINTRUST_DATA = std::mem::zeroed();
    d.cbStruct = size_of::<WINTRUST_DATA>() as u32;
    d.dwUIChoice = WTD_UI_NONE;
    d.fdwRevocationChecks = WTD_REVOKE_NONE;
    d.dwUnionChoice = WTD_CHOICE_FILE;
    d.Anonymous.pFile = &mut f;
    d.dwStateAction = WTD_STATEACTION_VERIFY;
    d.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let r = WinVerifyTrust(INVALID_HANDLE_VALUE as _, &mut action, &mut d as *mut _ as *mut _);
    let mut name = String::new();
    let p = WTHelperProvDataFromStateData(d.hWVTStateData);
    if !p.is_null() {
        let s = WTHelperGetProvSignerFromChain(p, 0, 0, 0);
        if !s.is_null() && (*s).csCertChain > 0 {
            let mut b = [0u16; 256];
            let n = CertGetNameStringW((*(*s).pasCertChain).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, null(), b.as_mut_ptr(), 256);
            name = String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]);
        }
    }
    d.dwStateAction = WTD_STATEACTION_CLOSE;
    WinVerifyTrust(INVALID_HANDLE_VALUE as _, &mut action, &mut d as *mut _ as *mut _);
    (r, name)
}

pub fn check(path: &str) -> Signed {
    if path.is_empty() { return Signed::Unknown; }
    unsafe {
        let p = wide(path);
        let (r, name) = verify(p.as_ptr());
        if r == 0 { return Signed::By(name); }
        if r != TRUST_E_NOSIGNATURE { return if name.is_empty() { Signed::Unknown } else { Signed::Bad(name) }; }
        let h = CreateFileW(p.as_ptr(), FILE_GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE { return Signed::Unknown; }
        let h = crate::info::Handle(h);
        for alg in [windows_sys::w!("SHA256"), windows_sys::w!("SHA1")] {
            let mut admin = 0;
            if CryptCATAdminAcquireContext2(&mut admin, null(), alg, null(), 0) == 0 { continue; }
            let (mut hash, mut n, mut found) = ([0u8; 64], 64, None);
            SetFilePointer(h.0, 0, null_mut(), FILE_BEGIN);
            if CryptCATAdminCalcHashFromFileHandle2(admin, h.0, &mut n, hash.as_mut_ptr(), 0) != 0 {
                let cat = CryptCATAdminEnumCatalogFromHash(admin, hash.as_ptr(), n, 0, null_mut());
                if cat != 0 {
                    let mut ci: CATALOG_INFO = std::mem::zeroed();
                    ci.cbStruct = size_of::<CATALOG_INFO>() as u32;
                    if CryptCATCatalogInfoFromContext(cat, &mut ci, 0) != 0 {
                        let file = ci.wszCatalogFile;
                        let (r, name) = verify(file.as_ptr());
                        if r == 0 { found = Some(Signed::By(name)); }
                    }
                    CryptCATAdminReleaseCatalogContext(admin, cat, 0);
                }
            }
            CryptCATAdminReleaseContext(admin, 0);
            if let Some(s) = found { return s; }
        }
        Signed::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_is_signed_and_a_fresh_build_is_not() {
        for f in ["C:\\Windows\\explorer.exe", "C:\\Windows\\System32\\PING.EXE", "C:\\Windows\\System32\\ntdll.dll"] {
            let s = check(f);
            assert!(matches!(&s, Signed::By(n) if n.contains("Microsoft")), "{f}: {s:?}");
        }
        assert_eq!(check(std::env::current_exe().unwrap().to_str().unwrap()), Signed::No);
    }
}
