//! Packaging for BlindFB releases, via shipfitter, and the updater's helpers.
//!
//! `cargo xtask package` builds the release binary and writes the one asset each
//! platform's updater (ship-shape) looks for: `dist/BlindFB.zip` on Windows (plus the
//! per-user installer `dist/BlindFB-Setup.exe` from `packaging/blindfb.iss`),
//! `dist/BlindFB.tar.gz` on Linux, and `dist/BlindFB-<arch>.dmg` on macOS.
//! Each asset is signed with minisign when `MINISIGN_KEY` is set.
//!
//! `cargo xtask i18n` refreshes the messages of the French catalog from the code.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;

use shipfitter::macos::MacApp;
use shipfitter::package::{TarGz, Zip};

const APP: &str = "BlindFB";

fn main() -> Result<(), Box<dyn Error>> {
    match env::args().nth(1).as_deref() {
        Some("package") => package(),
        Some("sign") => sign(),
        Some("verify") => verify(),
        Some("minisign-key") => minisign_key(),
        #[cfg(feature = "update-check")]
        Some("update-check") => update_check(),
        Some("i18n") => i18n(),
        _ => {
            eprintln!("usage: cargo xtask package|sign <file>...|verify <file>...|minisign-key <dir>|update-check [version]|i18n");
            std::process::exit(2);
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

fn package() -> Result<(), Box<dyn Error>> {
    let root = root();
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    // The build runs in its own target directory. With the workspace target
    // shared (the runners' persistent folder), the inner cargo deletes the
    // debug xtask.exe this very process is running from, and Windows refuses.
    let inner = root.join("package-target");
    if !Command::new(&cargo)
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", &inner)
        .args(["build", "--release", "--locked", "-p", "blindfb"])
        .status()?
        .success()
    {
        return Err("cargo build failed for blindfb".into());
    }
    let version = env!("CARGO_PKG_VERSION");
    let dist = root.join("dist");
    fs::create_dir_all(&dist)?;
    let exe_name = if cfg!(windows) {
        "blindfb.exe"
    } else {
        "blindfb"
    };
    let binary = inner.join("release").join(exe_name);
    let readme = root.join("README.md");

    let asset = if cfg!(windows) {
        let out = dist.join(format!("{APP}.zip"));
        let mut zip = Zip::create(&out)?;
        zip.file(&binary, "blindfb.exe")?
            .file(&readme, "README.md")?;
        zip.finish()?;
        out
    } else if cfg!(target_os = "macos") {
        let app = MacApp {
            name: APP,
            identifier: "com.serrebidev.blindfb",
            executable: "blindfb",
            version,
            icon: None,
            // Lets macOS draw its own panels (Save, Open) in BlindFB's language.
            extra: "\t<key>CFBundleDevelopmentRegion</key>\n\t<string>en</string>\n\t<key>CFBundleLocalizations</key>\n\t<array>\n\t\t<string>en</string>\n\t\t<string>fr</string>\n\t\t<string>et</string>\n\t\t<string>nl</string>\n\t\t<string>ru</string>\n\t\t<string>tr</string>\n\t</array>\n",
        };
        let bundle = app.bundle(&dist, &binary, &[], &[])?;
        // Ad-hoc: BlindFB is distributed unsigned, so the updater offers the image
        // to drag into Applications instead of replacing the bundle itself.
        if !shipfitter::macos::sign(&bundle, &[])? {
            // Without a Developer ID only the executable carries the linker's ad-hoc
            // signature, and the bundle's own signature is broken ("code has no
            // resources but signature indicates they must be present"): a downloaded
            // copy then says it "is damaged and can't be opened" (issue #10). An ad-hoc
            // signature over the whole bundle is valid, so macOS offers Open Anyway
            // (System Settings, Privacy & Security) instead.
            let status = Command::new("codesign")
                .args(["--force", "--deep", "--sign", "-"])
                .arg(&bundle)
                .status()?;
            if !status.success() {
                return Err(format!("ad-hoc signing {} failed", bundle.display()).into());
            }
            let status = Command::new("codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(&bundle)
                .status()?;
            if !status.success() {
                return Err(format!("{} has no valid signature", bundle.display()).into());
            }
        }
        let out = dist.join(format!("{APP}-{}.dmg", shipfitter::host_arch_suffix()));
        shipfitter::macos::dmg(&bundle, &out)?;
        out
    } else {
        let launcher = inner.join("release").join("blindfb-launcher");
        fs::write(&launcher, include_str!("../../packaging/linux-launcher.sh"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))?;
        }
        let out = dist.join(format!("{APP}.tar.gz"));
        let mut tar = TarGz::create(&out)?;
        tar.file(&launcher, "blindfb")?;
        tar.file(&binary, "blindfb-bin")?;
        tar.file(&readme, "README.md")?;
        tar.finish()?;
        out
    };

    println!("wrote {}", asset.display());
    sign_asset(&asset)?;
    // Windows also gets a per-user installer beside the zip the updater uses.
    if cfg!(windows) && shipfitter::package::inno_setup(&root.join("packaging/blindfb.iss"))? {
        let setup = dist.join(format!("{APP}-Setup.exe"));
        println!("wrote {}", setup.display());
        sign_asset(&setup)?;
    }
    Ok(())
}

/// Writes `<file>.minisig` beside the release asset; that signature is what ship-shape checks.
/// `MINISIGN_KEY` holds the key, `MINISIGN_PASSWORD` unlocks it if it is encrypted.
fn sign_asset(path: &Path) -> Result<(), Box<dyn Error>> {
    let Ok(key) = env::var("MINISIGN_KEY") else {
        eprintln!(
            "xtask: MINISIGN_KEY is not set, so {} is unsigned and the updater will reject it",
            path.display()
        );
        return Ok(());
    };
    let password = env::var("MINISIGN_PASSWORD").ok();
    sign_with(path, &key, password.as_deref())
}

fn sign_with(path: &Path, key: &str, password: Option<&str>) -> Result<(), Box<dyn Error>> {
    let boxed = minisign::SecretKeyBox::from_string(key)?;
    // An unset CI secret arrives as an empty string, which the minisign crate would take
    // as the password for a key that has none.
    let key = match password.filter(|password| !password.is_empty()) {
        Some(password) => boxed.into_secret_key(Some(password.to_owned())),
        None => boxed.into_unencrypted_secret_key(),
    }?;
    let name = path
        .file_name()
        .ok_or("path has no file name")?
        .to_string_lossy();
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let trusted = format!("timestamp:{timestamp}\tfile:{name}\thashed");
    let reader = std::io::BufReader::new(File::open(path)?);
    let signature = minisign::sign(None, &key, reader, Some(&trusted), None)?;
    let mut out = path.as_os_str().to_owned();
    out.push(".minisig");
    fs::write(&out, signature.into_string())?;
    println!("signed {}", Path::new(&out).display());
    Ok(())
}

fn sign() -> Result<(), Box<dyn Error>> {
    let files: Vec<String> = env::args().skip(2).collect();
    if files.is_empty() {
        return Err("sign needs at least one file".into());
    }
    if env::var("MINISIGN_KEY").is_err() {
        return Err("MINISIGN_KEY is not set".into());
    }
    for file in files {
        sign_asset(Path::new(&file))?;
    }
    Ok(())
}

/// Checks `<file>.minisig` against the public key the app ships, as the updater will.
fn verify() -> Result<(), Box<dyn Error>> {
    let files: Vec<String> = env::args().skip(2).collect();
    if files.is_empty() {
        return Err("verify needs at least one file".into());
    }
    let key = fs::read_to_string(root().join("app/assets/minisign.pub"))?;
    let key = key.lines().nth(1).unwrap_or_default().trim();
    let public =
        minisign_verify::PublicKey::from_base64(key).map_err(|e| format!("public key: {e}"))?;
    for file in files {
        let signature = fs::read_to_string(format!("{file}.minisig"))
            .map_err(|e| format!("{file}.minisig: {e}"))?;
        let signature = minisign_verify::Signature::decode(&signature)
            .map_err(|e| format!("{file}.minisig: {e}"))?;
        public
            .verify(&fs::read(&file)?, &signature, false)
            .map_err(|e| format!("{file}: {e}"))?;
        println!("verified {file}");
    }
    Ok(())
}

/// Writes an unencrypted key pair; the secret half goes in the `MINISIGN_KEY` secret and
/// in Vaultwarden, never in git. The second line of the public half goes into the app.
fn minisign_key() -> Result<(), Box<dyn Error>> {
    let dir = env::args()
        .nth(2)
        .ok_or("minisign-key needs a folder, such as ~/.minisign/blindfb")?;
    // Ed25519 explicitly: minisign 0.11 defaults to SLH-DSA, whose signatures the
    // updater's minisign-verify cannot check.
    let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)?;
    fs::create_dir_all(&dir)?;
    fs::write(
        Path::new(&dir).join("minisign.key"),
        pair.sk.to_box(None)?.into_string(),
    )?;
    let public = pair.pk.to_box()?.into_string();
    fs::write(Path::new(&dir).join("minisign.pub"), &public)?;
    println!("{public}");
    Ok(())
}

/// Asks GitHub what a copy running `version` would be offered, downloads that asset and
/// verifies it, exactly as the app does.
#[cfg(feature = "update-check")]
fn update_check() -> Result<(), Box<dyn Error>> {
    let current = env::args()
        .nth(2)
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    let key = fs::read_to_string(root().join("app/assets/minisign.pub"))?;
    let key = key.lines().nth(1).unwrap_or_default().trim().to_owned();
    let config = ship_shape::UpdaterConfig::new(
        "serrebi/BlindFB",
        APP,
        APP,
        key,
        current.trim_start_matches('v'),
    )
    .with_install_kind(ship_shape::InstallKind::Portable)
    .with_api_base_url("https://git.serrebiradio.com/api/v1")
    .with_fallback("https://api.github.com", "serrebidev/BlindFB");
    let config = if cfg!(target_os = "macos") {
        config.with_asset_suffix(if cfg!(target_arch = "aarch64") {
            "-arm64"
        } else {
            "-x64"
        })
    } else {
        config
    };

    let update = match ship_shape::check_for_updates(&config, ship_shape::UpdateChannel::Stable)
        .map_err(|e| format!("check: {e}"))?
    {
        ship_shape::UpdateCheckOutcome::UpToDate(version) => {
            println!("up to date at {version}");
            return Ok(());
        }
        ship_shape::UpdateCheckOutcome::UpdateAvailable(update) => update,
    };
    println!(
        "{} would be offered {} from {}",
        config.current_version, update.latest_version, update.download_url
    );
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let path = ship_shape::download_update_file(
        &config,
        &update.download_url,
        &update.signature_url,
        &cancelled,
        |_, _| {},
    )
    .map_err(|e| format!("download: {e}"))?;
    println!("verified and saved to {}", path.display());
    Ok(())
}

/// Refresh every catalog under `app/locale` from the code: xgettext reads
/// every `t`, `tf!`, `nt` and `ntf!`, then msgmerge adds new messages with an
/// empty translation and marks removed ones obsolete. Needs GNU gettext 0.24
/// or newer (Rust support). New languages need a folder with an empty
/// `blindfb.po` header; empty translations fall back to English at runtime.
fn i18n() -> Result<(), Box<dyn Error>> {
    let root = root();
    let mut sources = Vec::new();
    for dir in ["app/src", "crates/core/src"] {
        collect_rust(&root.join(dir), &mut sources)?;
    }
    sources.sort();
    let template = root.join("target").join("blindfb.pot");
    fs::create_dir_all(root.join("target"))?;
    let status = Command::new("xgettext")
        .current_dir(&root)
        .args([
            "--language=Rust",
            "--from-code=UTF-8",
            "--keyword=t",
            "--keyword=tf!",
            "--keyword=nt:1,2",
            "--keyword=ntf!:1,2",
            "--add-comments=TRANSLATORS:",
            "--no-wrap",
            "--sort-by-file",
            "--package-name=BlindFB",
            "-o",
        ])
        .arg(&template)
        .args(sources.iter().map(|p| p.strip_prefix(&root).unwrap_or(p)))
        .status()?;
    if !status.success() {
        return Err("xgettext failed".into());
    }
    for language in fs::read_dir(root.join("app/locale"))? {
        let catalog = language?.path().join("LC_MESSAGES/blindfb.po");
        if !catalog.is_file() {
            continue;
        }
        let status = Command::new("msgmerge")
            .args(["--update", "--no-fuzzy-matching", "--no-wrap", "--backup=none"])
            .arg(&catalog)
            .arg(&template)
            .status()?;
        if !status.success() {
            return Err("msgmerge failed".into());
        }
        println!("updated {}", catalog.display());
    }
    Ok(())
}

fn collect_rust(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rust(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signed_asset_verifies_and_a_tampered_one_does_not() {
        let dir = std::env::temp_dir().join(format!("blindfb-sign-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("BlindFB.zip");
        fs::write(&file, b"release contents").unwrap();
        let pair =
            minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
                .unwrap();
        // An unset MINISIGN_PASSWORD in CI reaches us as Some("").
        sign_with(
            &file,
            &pair.sk.to_box(None).unwrap().into_string(),
            Some(""),
        )
        .unwrap();

        let public = pair.pk.to_box().unwrap().into_string();
        let public =
            minisign_verify::PublicKey::from_base64(public.lines().nth(1).unwrap()).unwrap();
        let signature = minisign_verify::Signature::decode(
            &fs::read_to_string(dir.join("BlindFB.zip.minisig")).unwrap(),
        )
        .unwrap();
        public
            .verify(&fs::read(&file).unwrap(), &signature, false)
            .unwrap();
        assert!(public.verify(b"tampered", &signature, false).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
