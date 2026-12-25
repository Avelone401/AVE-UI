use std::path::{Path, PathBuf};

use slu_utils::{brand::apply_brand, checksums::CheckSums, signature::sign_minisign};

/// Private key (and its password) that signs the checksums of the bundled files.
const PRIVATE_KEY_ENV: &str = "TAURI_SIGNING_PRIVATE_KEY";
const PRIVATE_KEY_PASSWORD_ENV: &str = "TAURI_SIGNING_PRIVATE_KEY_PASSWORD";
/// Public key embedded in the app, see `utils/integrity/checksums.rs`.
const PUBLIC_KEY_ENV: &str = "AVE_UI_PUBLIC_KEY";

const TRANSLATIONS: &str = "background/i18n";
/// Read by the `i18n!` macro of the app.
const BRANDED_TRANSLATIONS: &str = "gen/i18n";

/// Made while building the interface, embedded by `background/ui_icons.rs`.
const ICONS_PACK: &str = "gen/icons.pack";

fn main() {
    // also covers the files added to the folder, tauri only watches the ones that already exist
    println!("cargo:rerun-if-changed=static");
    println!("cargo:rerun-if-changed={TRANSLATIONS}");
    write_branded_translations();

    // enough to compile and test the app, not to give it to someone
    if !Path::new(ICONS_PACK).exists() {
        std::fs::write(ICONS_PACK, []).unwrap();
        println!("cargo:warning=The interface has to be built first, the app won't have its icons");
    }

    let mut checksums = CheckSums::new();
    read_folder_recursive(PathBuf::from("static"), &mut |path| {
        checksums.add(&path).unwrap();
    });

    let target_dir = target_dir();
    let sums_path = target_dir.join("SHA256SUMS");
    checksums.write(&sums_path).unwrap();

    sign_sha256sums(&sums_path);

    tauri_build::build();
}

/// The translations keep the name of the original project, see `slu_utils::brand`.
fn write_branded_translations() {
    std::fs::create_dir_all(BRANDED_TRANSLATIONS).unwrap();
    read_folder_recursive(PathBuf::from(TRANSLATIONS), &mut |path| {
        let text = std::fs::read_to_string(&path).unwrap();
        let target = Path::new(BRANDED_TRANSLATIONS).join(path.file_name().unwrap());
        std::fs::write(target, apply_brand(&text)).unwrap();
    });
}

fn target_dir() -> PathBuf {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    // see <https://github.com/rust-lang/cargo/issues/5457>
    out_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn read_folder_recursive<F>(path: PathBuf, cb: &mut F)
where
    F: FnMut(PathBuf),
{
    for entry in std::fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            read_folder_recursive(path, cb);
        } else {
            cb(path);
        }
    }
}

/// Signing is optional: without keys the app only compares the checksums. Defining just the public
/// key would build an app that refuses to open, so that fails here.
fn sign_sha256sums(path: &Path) {
    for name in [PRIVATE_KEY_ENV, PRIVATE_KEY_PASSWORD_ENV, PUBLIC_KEY_ENV] {
        println!("cargo:rerun-if-env-changed={name}");
    }

    let sig_path = path.with_extension("sig");
    let Some(private_key) = non_empty_env(PRIVATE_KEY_ENV) else {
        assert!(
            non_empty_env(PUBLIC_KEY_ENV).is_none(),
            "{PUBLIC_KEY_ENV} needs {PRIVATE_KEY_ENV}"
        );
        std::fs::write(&sig_path, "NOT SIGNED").expect("Failed to write signature");
        return;
    };

    let password = std::env::var(PRIVATE_KEY_PASSWORD_ENV).unwrap_or_default();
    let data = std::fs::read(path).expect("Failed to read SHA256SUMS file");
    let signature = sign_minisign(&data, &private_key, password).expect("Failed to sign data");
    std::fs::write(&sig_path, signature).expect("Failed to write signature");
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}
