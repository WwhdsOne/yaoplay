use windows_sys::{
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::{
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NOT_FOUND, GetLastError},
        NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRROW_XP, MIB_IPADDRTABLE},
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
        System::SystemInformation::OSVERSIONINFOW,
        UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
    },
    core::w,
};

pub fn supported() -> bool {
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    unsafe { RtlGetVersion(&mut info) == 0 && info.dwMajorVersion >= 10 }
}

pub fn alert(message: &str) {
    let message: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            w!("YaoPlay"),
            MB_ICONERROR,
        );
    }
}

pub fn ipv4_addresses(add: &mut impl FnMut(u32, u32)) {
    let mut size = 0;
    // IP Helper returns a count followed by a variable-size array in network byte order.
    unsafe {
        if GetIpAddrTable(std::ptr::null_mut(), &mut size, 0) != ERROR_INSUFFICIENT_BUFFER {
            return;
        }
        let mut buffer = vec![
            MIB_IPADDRTABLE::default();
            (size as usize).div_ceil(size_of::<MIB_IPADDRTABLE>())
        ];
        let table = buffer.as_mut_ptr();
        if GetIpAddrTable(table, &mut size, 0) != 0 {
            return;
        }
        let rows = (&raw const (*table).table).cast::<MIB_IPADDRROW_XP>();
        for row in std::slice::from_raw_parts(rows, (*table).dwNumEntries as usize) {
            if row.dwAddr != 0 && row.dwBCastAddr != 0 {
                add(row.dwAddr, row.dwMask);
            }
        }
    }
}

fn target(id: &str) -> Vec<u16> {
    format!("app.yaoplay.desktop/{id}\0")
        .encode_utf16()
        .collect()
}

pub fn save_keys(id: &str, keys: &[u8; 32]) -> bool {
    let mut name = target(id);
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        TargetName: name.as_mut_ptr(),
        CredentialBlob: keys.as_ptr().cast_mut(),
        CredentialBlobSize: keys.len() as u32,
        ..Default::default()
    };
    // CredWriteW copies the input blob into the signed-in user's local credential store.
    unsafe { CredWriteW(&credential, 0) != 0 }
}

pub fn read_keys(id: &str) -> Option<[u8; 32]> {
    let mut entry = std::ptr::null_mut();
    // CredReadW owns the blob until CredFree. Reject truncated and foreign records.
    unsafe {
        if CredReadW(target(id).as_ptr(), CRED_TYPE_GENERIC, 0, &mut entry) == 0 {
            return None;
        }
        let blob = (*entry).CredentialBlob;
        let keys = ((*entry).CredentialBlobSize == 32 && !blob.is_null())
            .then(|| blob.cast::<[u8; 32]>().read());
        CredFree(entry.cast());
        keys
    }
}

pub fn delete_keys(id: &str) -> bool {
    let name = target(id);
    unsafe {
        CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) != 0 || GetLastError() == ERROR_NOT_FOUND
    }
}
