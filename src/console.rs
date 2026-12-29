use base64::{Engine, engine::general_purpose::STANDARD};
#[cfg(target_os = "macos")]
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::{CString, c_char, c_int},
    fs,
    io::{ErrorKind, Write},
    net::Ipv4Addr,
    path::Path,
    sync::OnceLock,
};

#[cfg(target_os = "macos")]
const SERVICE: &str = "app.yaoplay.desktop";

unsafe extern "C" {
    fn chiaki_lib_init() -> c_int;
    fn yao_pair(
        ip: *const c_char,
        ps5: c_int,
        account: *const u8,
        pin: u32,
        mac: *mut u8,
        name: *mut u8,
        keys: *mut u8,
    ) -> c_int;
    fn yao_play(
        ip: *const c_char,
        ps5: c_int,
        regist: *const u8,
        key: *const u8,
        height: c_int,
        fps: c_int,
        bitrate: c_int,
        fullscreen: c_int,
        error: *mut c_char,
        size: usize,
    ) -> c_int;
}

#[derive(Serialize, Deserialize)]
pub struct Console {
    pub id: String,
    pub ip: Ipv4Addr,
    pub ps5: bool,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct Profile {
    height: u16,
    fps: u8,
    bitrate: u16,
    fullscreen: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            height: 720,
            fps: 60,
            bitrate: 0,
            fullscreen: false,
        }
    }
}

impl Profile {
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.height, 360 | 540 | 720 | 1080)
            || !matches!(self.fps, 30 | 60)
            || !matches!(
                self.bitrate,
                0 | 5000 | 10000 | 15000 | 20000 | 30000 | 50000
            )
        {
            return Err("画质参数无效。".into());
        }
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct State {
    pub consoles: Vec<Console>,
    pub profile: Profile,
    #[serde(default)]
    pub language: Option<String>,
}

fn check_ip(ip: Ipv4Addr) -> Result<(), String> {
    if ip.is_private() || ip.is_link_local() {
        Ok(())
    } else {
        Err("请输入主机的局域网 IPv4 地址。".into())
    }
}

impl State {
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err("无法读取遥映配置，请检查文件权限。".into()),
        };
        let invalid = "遥映配置已损坏，请检查 YaoPlay 的 state.json 文件。";
        let state: Self = serde_json::from_slice(&bytes).map_err(|_| invalid)?;
        state.profile.validate()?;
        for host in &state.consoles {
            check_ip(host.ip)?;
            if host.id.len() != 12 || !host.id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid.into());
            }
        }
        Ok(state)
    }

    pub fn save(&self, path: &Path, keys: Option<&[u8; 32]>) -> Result<(), String> {
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let error = "无法保存遥映配置，请检查磁盘空间和目录权限。";
        fs::create_dir_all(path.parent().unwrap()).map_err(|_| error)?;
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| error)?;
        let data = serde_json::to_vec_pretty(self).expect("serializable state");
        // Close the staged file before replacing it on Windows.
        let commit = || -> Result<(), String> {
            file.write_all(&data)
                .and_then(|_| file.sync_all())
                .map_err(|_| error)?;
            drop(file);
            if let Some(keys) = keys {
                let id = &self.consoles[0].id;
                #[cfg(target_os = "macos")]
                let saved = set_generic_password(SERVICE, id, keys).is_ok();
                #[cfg(windows)]
                let saved = crate::windows::save_keys(id, keys);
                if !saved {
                    return Err("无法将配对密钥保存到系统凭据库。".into());
                }
            }
            fs::rename(&tmp, path).map_err(|_| {
                if keys.is_some() {
                    "密钥与配置可能不同步，请重新配对。"
                } else {
                    error
                }
                .to_owned()
            })
        };
        commit().inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
    }

    pub fn find(&self, id: &str) -> Result<&Console, String> {
        self.consoles
            .iter()
            .find(|c| c.id == id)
            .ok_or("找不到已配对的主机。".into())
    }
}

fn account_id(input: &str) -> Result<[u8; 8], String> {
    let id = input.trim();
    if id.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = id.parse::<u64>()
    {
        return Ok(n.to_le_bytes());
    }
    STANDARD
        .decode(id)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or("请输入 8 字节的 Base64 账号 ID 或十进制账号 ID。".into())
}

impl Console {
    pub fn pair(
        ip: Ipv4Addr,
        ps5: bool,
        account: &str,
        pin: &str,
    ) -> Result<(Self, [u8; 32]), String> {
        check_ip(ip)?;
        let account = account_id(account)?;
        if pin.len() != 8 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err("配对码应为 8 位数字。".into());
        }
        static INITIALIZED: OnceLock<bool> = OnceLock::new();
        if !INITIALIZED.get_or_init(|| unsafe { chiaki_lib_init() == 0 }) {
            return Err("无法初始化配对服务。".into());
        }
        let addr = CString::new(ip.to_string()).unwrap();
        let (mut mac, mut name, mut keys) = ([0; 6], [0; 32], [0; 32]);
        // The bridge joins libchiaki's thread before returning these fixed-size fields.
        let result = unsafe {
            yao_pair(
                addr.as_ptr(),
                ps5.into(),
                account.as_ptr(),
                pin.parse().unwrap(),
                mac.as_mut_ptr(),
                name.as_mut_ptr(),
                keys.as_mut_ptr(),
            )
        };
        if result != 0 {
            return Err("配对失败。请确认主机已开机，检查 IP、账号 ID 和配对码是否正确。".into());
        }
        let id: String = mac.iter().map(|byte| format!("{byte:02x}")).collect();
        let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
        let name = String::from_utf8_lossy(&name[..end]).trim().to_owned();
        Ok((Self { ip, ps5, id, name }, keys))
    }

    pub fn forget(id: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        let removed = match delete_generic_password(SERVICE, id) {
            Ok(()) => true,
            Err(e) => e.code() == -25300, // errSecItemNotFound
        };
        #[cfg(windows)]
        let removed = crate::windows::delete_keys(id);
        removed
            .then_some(())
            .ok_or_else(|| "无法从系统凭据库删除配对密钥。".into())
    }

    fn keys(&self) -> Result<[u8; 32], String> {
        #[cfg(target_os = "macos")]
        let keys = get_generic_password(SERVICE, &self.id)
            .ok()
            .and_then(|v| v.try_into().ok());
        #[cfg(windows)]
        let keys = crate::windows::read_keys(&self.id);
        keys.ok_or_else(|| "无法读取配对密钥，请允许访问系统凭据或重新配对。".into())
    }

    pub fn wake(&self) -> Result<(), String> {
        let keys = self.keys()?;
        crate::discovery::wake(self.ip, self.ps5, keys.first_chunk().unwrap()).map_err(|e| {
            if e.kind() == ErrorKind::InvalidInput {
                e.to_string()
            } else {
                "无法唤醒主机".into()
            }
        })
    }

    pub fn play(&self, profile: &Profile) -> Result<(), String> {
        play(self.ip, self.ps5, profile, &self.keys()?)
    }
}

fn play(ip: Ipv4Addr, ps5: bool, profile: &Profile, keys: &[u8; 32]) -> Result<(), String> {
    let addr = CString::new(ip.to_string()).unwrap();
    let mut error = [0u8; 256];
    // The synchronous player copies both 16-byte keys and bounds writes to error_size.
    let status = unsafe {
        yao_play(
            addr.as_ptr(),
            ps5.into(),
            keys.as_ptr(),
            keys[16..].as_ptr(),
            profile.height.into(),
            profile.fps.into(),
            profile.bitrate.into(),
            profile.fullscreen.into(),
            error.as_mut_ptr().cast(),
            error.len(),
        )
    };
    if status == 0 {
        Ok(())
    } else {
        let end = error.iter().position(|b| *b == 0).unwrap_or(error.len());
        Err(String::from_utf8_lossy(&error[..end]).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_formats_and_pairing_validation() {
        assert_eq!(
            account_id("AQIDBAUGBwg=").unwrap(),
            0x0807060504030201u64.to_le_bytes()
        );
        assert_eq!(account_id("12345").unwrap(), 12345u64.to_le_bytes());
        assert!(account_id("user-name").is_err());
        assert!(check_ip(Ipv4Addr::BROADCAST).is_err());
        assert!(Console::pair(Ipv4Addr::new(192, 168, 1, 1), true, "123", "00000x01").is_err());
    }

    #[test]
    fn native_player_rejects_bad_profile_without_connecting() {
        let bad = Profile {
            height: 480,
            ..Profile::default()
        };
        assert!(bad.validate().is_err());
        assert!(play(Ipv4Addr::LOCALHOST, true, &bad, &[0; 32]).is_err_and(|e| !e.is_empty()));
    }

    #[test]
    fn config_roundtrip_and_corrupt_file_protection() {
        let path = std::env::temp_dir().join(format!("yaoplay-test-{}.json", std::process::id()));
        let mut state = State::default();
        state.consoles.push(Console {
            ip: Ipv4Addr::new(192, 168, 1, 12),
            id: "012345abcdef".into(),
            ps5: true,
            name: "书房".into(),
        });
        state.save(&path, None).unwrap();
        state.profile.height = 1080;
        state.save(&path, None).unwrap();
        let loaded = State::load(&path).unwrap();
        assert_eq!(loaded.profile.height, 1080);
        assert_eq!(loaded.find("012345abcdef").unwrap().name, "书房");
        let json = fs::read_to_string(&path).unwrap();
        assert!(!json.contains("key"));
        fs::write(&path, "{").unwrap();
        assert!(State::load(&path).is_err());
        fs::remove_file(path).unwrap();
    }
}
