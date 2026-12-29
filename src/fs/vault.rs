use std::sync::Mutex;

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

const MAGIC: &[u8] = b"ARC-SECRETS-1\n";
const KEY_LEN: usize = 32;

type Key = [u8; KEY_LEN];

static KEY: Mutex<Option<Key>> = Mutex::new(None);

pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
    let key = cipher(true)?;
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).ok()?;
    let mut sealed = plain.to_vec();
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(MAGIC), &mut sealed)
        .ok()?;
    Some([MAGIC, &nonce, &sealed].concat())
}

pub fn open(bytes: &[u8]) -> Option<Vec<u8>> {
    let rest = bytes.strip_prefix(MAGIC)?;
    if rest.len() < NONCE_LEN {
        return None;
    }
    let (nonce, sealed) = rest.split_at(NONCE_LEN);
    let key = cipher(false)?;
    let mut sealed = sealed.to_vec();
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    key.open_in_place(nonce, Aad::from(MAGIC), &mut sealed)
        .ok()
        .map(|plain| plain.to_vec())
}

fn cipher(make: bool) -> Option<LessSafeKey> {
    let bytes = key(make)?;
    UnboundKey::new(&AES_256_GCM, &bytes).ok().map(LessSafeKey::new)
}

fn key(make: bool) -> Option<Key> {
    let mut cached = KEY.lock().ok()?;
    if let Some(key) = *cached {
        return Some(key);
    }
    let key = match keeper::load() {
        Some(key) => key,
        None if make => {
            let mut key = [0u8; KEY_LEN];
            getrandom::fill(&mut key).ok()?;
            keeper::save(&key)?;
            key
        }
        None => return None,
    };
    *cached = Some(key);
    Some(key)
}

fn as_key(bytes: &[u8]) -> Option<Key> {
    bytes.try_into().ok()
}

#[cfg(not(target_os = "macos"))]
fn key_path() -> std::path::PathBuf {
    super::folders::local_dir().join("secrets.key")
}

#[cfg(not(target_os = "macos"))]
fn save_file(bytes: &[u8]) -> Option<()> {
    let path = key_path();
    std::fs::create_dir_all(path.parent()?).ok()?;
    super::atomic::write(&path, bytes.to_vec()).ok()?;
    owner_only(&path);
    Some(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn owner_only(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(windows)]
fn owner_only(_: &std::path::Path) {}

#[cfg(windows)]
mod keeper {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    use super::{Key, as_key, key_path, save_file};

    pub fn load() -> Option<Key> {
        let protected = std::fs::read(key_path()).ok()?;
        as_key(&run(&protected, false)?)
    }

    pub fn save(key: &Key) -> Option<()> {
        save_file(&run(key, true)?)
    }

    fn run(input: &[u8], protect: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(input.len()).ok()?,
            pbData: input.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        let done = unsafe {
            match protect {
                true => CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output),
                false => CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output),
            }
        };
        if done == 0 || output.pbData.is_null() {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        unsafe { LocalFree(output.pbData.cast()) };
        Some(bytes)
    }
}

#[cfg(target_os = "macos")]
mod keeper {
    use security_framework::passwords::{get_generic_password, set_generic_password};

    use super::{Key, as_key};

    const SERVICE: &str = "Arc secrets";

    fn account() -> String {
        super::super::secrets::place_of(&super::super::folders::local_dir())
    }

    pub fn load() -> Option<Key> {
        as_key(&get_generic_password(SERVICE, &account()).ok()?)
    }

    pub fn save(key: &Key) -> Option<()> {
        set_generic_password(SERVICE, &account(), key).ok()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod keeper {
    use super::{Key, as_key, key_path, save_file};

    pub fn load() -> Option<Key> {
        as_key(&std::fs::read(key_path()).ok()?)
    }

    pub fn save(key: &Key) -> Option<()> {
        save_file(key)
    }
}
