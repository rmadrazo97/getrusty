//! Self-install on macOS: an app started from outside an Applications folder (for example by
//! double-clicking it inside the dmg) copies itself to `/Applications` (or `~/Applications`
//! without admin rights), relaunches from there and ejects the dmg.
//!
//! The decision ([`decide`]) and the argument and path helpers are pure and compiled on every
//! OS, so they are unit-tested everywhere. The effects ([`at_start`]) exist on macOS only.

use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// The argument the relaunched app receives, naming the dmg volume to eject.
pub const EJECT_ARG: &str = "--eject-volume";

/// A copy of the app found in an Applications folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// The `.app` bundle.
    pub path: PathBuf,
    /// Its `CFBundleShortVersionString`, as read (may be empty or unparseable).
    pub version: String,
}

/// Everything the decision needs, gathered by the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inputs<'a> {
    /// The running `.app` bundle, or `None` when not running from one (`cargo run`, tests).
    pub bundle: Option<&'a Path>,
    /// The user's home folder, if known.
    pub home: Option<&'a Path>,
    /// Whether a file can be created in `/Applications`.
    pub system_writable: bool,
    /// The copy in `/Applications`, if any.
    pub in_system: Option<Installed>,
    /// The copy in `~/Applications`, if any.
    pub in_user: Option<Installed>,
    /// The running app's version.
    pub version: &'a str,
    /// The app's name; the bundle is `<app_name>.app`.
    pub app_name: &'a str,
}

/// What to do at start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Start normally, here.
    Stay,
    /// An equal or newer copy is installed: open it instead.
    OpenInstalled(PathBuf),
    /// Copy this bundle to `dest`; `replace` when an older copy is there.
    Install { dest: PathBuf, replace: bool },
}

/// The system Applications folder.
pub fn system_applications() -> &'static Path {
    Path::new("/Applications")
}

/// True when `bundle` is anywhere under `/Applications` or `~/Applications`.
pub fn in_applications(bundle: &Path, home: Option<&Path>) -> bool {
    bundle.starts_with(system_applications())
        || home.is_some_and(|h| bundle.starts_with(h.join("Applications")))
}

/// Decide what to do at start. Never replaces an installed copy that is newer than this one, or
/// whose version cannot be read.
pub fn decide(i: &Inputs) -> Decision {
    let Some(bundle) = i.bundle else {
        return Decision::Stay;
    };
    if in_applications(bundle, i.home) {
        return Decision::Stay;
    }
    let Some(ours) = Version::parse(i.version) else {
        return Decision::Stay;
    };
    let installed: Vec<&Installed> = [i.in_system.as_ref(), i.in_user.as_ref()]
        .into_iter()
        .flatten()
        .collect();
    let mut versions = Vec::new();
    for copy in &installed {
        match Version::parse(&copy.version) {
            // It may be newer: leave everything as it is.
            None => return Decision::Stay,
            Some(v) => versions.push((*copy, v)),
        }
    }
    // The newest installed copy that is at least as new as this one wins.
    let newest = versions
        .iter()
        .filter(|(_, v)| v.cmp(&ours) != Ordering::Less)
        .max_by(|a, b| a.1.cmp(&b.1));
    if let Some((copy, _)) = newest {
        return Decision::OpenInstalled(copy.path.clone());
    }
    // Every installed copy is older: replace one where it is, so there are never two copies.
    let system_old = i.in_system.as_ref().filter(|_| i.system_writable);
    if let Some(old) = system_old.or(i.in_user.as_ref()).or(i.in_system.as_ref()) {
        return Decision::Install {
            dest: old.path.clone(),
            replace: true,
        };
    }
    let name = format!("{}.app", i.app_name);
    let dest = if i.system_writable {
        system_applications().join(name)
    } else {
        match i.home {
            Some(home) => home.join("Applications").join(name),
            None => return Decision::Stay,
        }
    };
    Decision::Install {
        dest,
        replace: false,
    }
}

/// A dotted numeric version with an optional pre-release suffix (`0.10.0`, `1.2.0-beta`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    numbers: Vec<u64>,
    pre: Option<String>,
}

impl Version {
    /// Parse `1.2.3`, `1.2` or `1.2.3-beta.1` (build metadata after `+` is ignored).
    /// `None` when it is not a version.
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text.split('+').next().unwrap_or("");
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, Some(pre.to_string())),
            Some(_) => return None,
            None => (text, None),
        };
        let numbers = core
            .split('.')
            .map(|part| {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    None
                } else {
                    part.parse::<u64>().ok()
                }
            })
            .collect::<Option<Vec<u64>>>()?;
        Some(Version { numbers, pre })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let len = self.numbers.len().max(other.numbers.len());
        for n in 0..len {
            let a = self.numbers.get(n).copied().unwrap_or(0);
            let b = other.numbers.get(n).copied().unwrap_or(0);
            match a.cmp(&b) {
                Ordering::Equal => {}
                unequal => return unequal,
            }
        }
        // A pre-release sorts before the plain release.
        match (&self.pre, &other.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The `.app` bundle that holds `exe` (`<X>.app/Contents/MacOS/<exe>`), or `None`.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_app = bundle
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("app"));
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && is_app)
        .then(|| bundle.to_path_buf())
}

/// A path of the form `/Volumes/<name>` (exactly one plain name after `/Volumes`).
pub fn is_volume(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(Component::RootDir), Some(Component::Normal(v)), Some(Component::Normal(_)), None)
            if v == "Volumes"
    )
}

/// The dmg volume to eject once the app runs from Applications: the `/Volumes/<name>` holding
/// the bundle; when macOS runs a translocated copy, `/Volumes/<app_name>` if `exists` says it
/// holds `<app_name>.app`; otherwise `None`.
pub fn source_volume(
    bundle: &Path,
    app_name: &str,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let mut parts = bundle.components();
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Component::RootDir), Some(Component::Normal(v)), Some(Component::Normal(name)))
            if v == "Volumes" =>
        {
            return Some(Path::new("/Volumes").join(name));
        }
        _ => {}
    }
    let translocated = bundle
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation");
    if translocated {
        let volume = Path::new("/Volumes").join(app_name);
        if exists(&volume.join(format!("{app_name}.app"))) {
            return Some(volume);
        }
    }
    None
}

/// The volume named by `--eject-volume <path>` in `args`, accepted only as `/Volumes/<name>`.
pub fn eject_volume(args: &[OsString]) -> Option<PathBuf> {
    let at = args.iter().position(|a| a == EJECT_ARG)?;
    let path = PathBuf::from(args.get(at + 1)?);
    is_volume(&path).then_some(path)
}

/// macOS: run at the very start, before any window or tray. Ejects a volume named by
/// `--eject-volume` (in the background, silently), then installs or opens the app from
/// Applications when needed and exits this process. On failure it shows one alert and returns,
/// so the app keeps running from where it was started.
#[cfg(target_os = "macos")]
pub fn at_start(app_name: &str, version: &str, args: &[OsString]) {
    if let Some(volume) = eject_volume(args) {
        std::thread::spawn(move || mac::eject(&volume));
    }
    let Some(bundle) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.canonicalize().ok())
        .and_then(|exe| bundle_of(&exe))
    else {
        return;
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if in_applications(&bundle, home.as_deref()) {
        return;
    }
    let name = format!("{app_name}.app");
    let inputs = Inputs {
        bundle: Some(&bundle),
        home: home.as_deref(),
        system_writable: mac::writable(system_applications()),
        in_system: mac::installed(&system_applications().join(&name)),
        in_user: home
            .as_ref()
            .and_then(|h| mac::installed(&h.join("Applications").join(&name))),
        version,
        app_name,
    };
    let volume = source_volume(&bundle, app_name, |p| p.exists());
    let result = match decide(&inputs) {
        Decision::Stay => return,
        Decision::OpenInstalled(path) => mac::open(&path, volume.as_deref())
            .map_err(|e| format!("Could not open the installed {app_name}: {e}")),
        Decision::Install { dest, replace } => mac::install(&bundle, &dest, replace)
            .map_err(|e| format!("Could not copy {app_name} to {}: {e}", parent_name(&dest)))
            .and_then(|()| {
                mac::open(&dest, volume.as_deref()).map_err(|e| {
                    format!("Could not open {app_name} from {}: {e}", parent_name(&dest))
                })
            }),
    };
    match result {
        Ok(()) => std::process::exit(0),
        Err(message) => mac::alert(
            &format!("{app_name} could not install itself"),
            &format!("{message}\n\n{app_name} will keep running from where it is."),
        ),
    }
}

/// Other platforms: nothing to do.
#[cfg(not(target_os = "macos"))]
pub fn at_start(_app_name: &str, _version: &str, _args: &[OsString]) {}

/// [`at_start`] with this process's arguments (without the program name), for `main`.
pub fn at_launch(app_name: &str, version: &str) {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    at_start(app_name, version, &args);
}

#[cfg(target_os = "macos")]
fn parent_name(dest: &Path) -> String {
    dest.parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{is_volume, Installed};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::Duration;

    /// True when a file can be created (and removed) in `dir`.
    pub fn writable(dir: &Path) -> bool {
        let probe = dir.join(format!(".self-install-probe-{}", std::process::id()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
        {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    }

    /// The copy at `bundle` with its version, or `None` when there is none. An unreadable
    /// version is returned as empty text (which the decision treats as possibly newer).
    pub fn installed(bundle: &Path) -> Option<Installed> {
        if !bundle.exists() {
            return None;
        }
        let plist = bundle.join("Contents").join("Info.plist");
        let version = Command::new("plutil")
            .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
            .arg(&plist)
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default();
        Some(Installed {
            path: bundle.to_path_buf(),
            version,
        })
    }

    /// Copy `source` to `dest` with `ditto` under a temporary name in the same folder, then
    /// swap it into place. An old bundle at `dest` is removed only after the copy succeeded,
    /// and is put back if the swap fails.
    pub fn install(source: &Path, dest: &Path, replace: bool) -> Result<(), String> {
        let folder = dest.parent().ok_or("no destination folder")?;
        let name = dest
            .file_name()
            .ok_or("no destination name")?
            .to_string_lossy()
            .to_string();
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let pid = std::process::id();
        let temp = folder.join(format!(".{name}.installing-{pid}"));
        let _ = std::fs::remove_dir_all(&temp);
        let copied = Command::new("ditto")
            .arg(source)
            .arg(&temp)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())
            .and_then(|s| {
                if s.success() {
                    Ok(())
                } else {
                    Err(format!("the copy failed ({s})"))
                }
            });
        if let Err(e) = copied {
            let _ = std::fs::remove_dir_all(&temp);
            return Err(e);
        }
        let exists = dest.symlink_metadata().is_ok();
        if exists && !replace {
            let _ = std::fs::remove_dir_all(&temp);
            return Err(format!("{} already exists", dest.display()));
        }
        let old: Option<PathBuf> = exists.then(|| folder.join(format!(".{name}.old-{pid}")));
        if let Some(old) = &old {
            let _ = std::fs::remove_dir_all(old);
            if let Err(e) = std::fs::rename(dest, old) {
                let _ = std::fs::remove_dir_all(&temp);
                return Err(e.to_string());
            }
        }
        if let Err(e) = std::fs::rename(&temp, dest) {
            if let Some(old) = &old {
                let _ = std::fs::rename(old, dest);
            }
            let _ = std::fs::remove_dir_all(&temp);
            return Err(e.to_string());
        }
        if let Some(old) = &old {
            let _ = std::fs::remove_dir_all(old);
        }
        Ok(())
    }

    /// Open a new instance of `bundle`, asking it to eject `volume`.
    pub fn open(bundle: &Path, volume: Option<&Path>) -> Result<(), String> {
        let mut command = Command::new("open");
        command.arg("-n").arg(bundle);
        if let Some(volume) = volume {
            command.arg("--args").arg(super::EJECT_ARG).arg(volume);
        }
        let status = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("open failed ({status})"))
        }
    }

    /// Eject the dmg, retrying while the instance that started from it exits. Silent.
    pub fn eject(volume: &Path) {
        if !is_volume(volume) {
            return;
        }
        for _ in 0..20 {
            if !volume.exists() {
                return;
            }
            let detached = Command::new("hdiutil")
                .arg("detach")
                .arg(volume)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if detached {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Show one native alert and wait until it is dismissed.
    pub fn alert(title: &str, message: &str) {
        let _ = Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "display alert (item 1 of argv) message (item 2 of argv) as warning",
                "-e",
                "end run",
            ])
            .arg(title)
            .arg(message)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/ana";

    fn copy(path: &str, version: &str) -> Option<Installed> {
        Some(Installed {
            path: PathBuf::from(path),
            version: version.to_string(),
        })
    }

    fn inputs(bundle: Option<&Path>) -> Inputs<'_> {
        Inputs {
            bundle,
            home: Some(Path::new(HOME)),
            system_writable: true,
            in_system: None,
            in_user: None,
            version: "0.2.0",
            app_name: "Test App",
        }
    }

    fn dmg() -> &'static Path {
        Path::new("/Volumes/Test App/Test App.app")
    }

    #[test]
    fn already_in_an_applications_folder_stays() {
        for path in [
            "/Applications/Test App.app",
            "/Applications/Sub/Test App.app",
            "/Users/ana/Applications/Test App.app",
            "/Users/ana/Applications/Tools/Test App.app",
        ] {
            assert_eq!(
                decide(&inputs(Some(Path::new(path)))),
                Decision::Stay,
                "{path}"
            );
        }
    }

    #[test]
    fn not_in_a_bundle_stays() {
        assert_eq!(decide(&inputs(None)), Decision::Stay);
    }

    #[test]
    fn similar_folder_names_are_not_applications() {
        let i = inputs(Some(Path::new("/ApplicationsOld/Test App.app")));
        assert!(matches!(decide(&i), Decision::Install { .. }));
    }

    #[test]
    fn from_the_dmg_installs_to_applications_when_writable() {
        assert_eq!(
            decide(&inputs(Some(dmg()))),
            Decision::Install {
                dest: PathBuf::from("/Applications/Test App.app"),
                replace: false
            }
        );
    }

    #[test]
    fn from_the_dmg_installs_to_user_applications_when_not_writable() {
        let mut i = inputs(Some(dmg()));
        i.system_writable = false;
        assert_eq!(
            decide(&i),
            Decision::Install {
                dest: PathBuf::from("/Users/ana/Applications/Test App.app"),
                replace: false
            }
        );
        i.home = None;
        assert_eq!(decide(&i), Decision::Stay);
    }

    #[test]
    fn a_newer_or_equal_installed_copy_is_opened_never_replaced() {
        for version in ["0.2.0", "0.2.1", "0.10.0", "1.0"] {
            let mut i = inputs(Some(dmg()));
            i.in_system = copy("/Applications/Test App.app", version);
            assert_eq!(
                decide(&i),
                Decision::OpenInstalled(PathBuf::from("/Applications/Test App.app")),
                "{version}"
            );
            let mut i = inputs(Some(dmg()));
            i.in_user = copy("/Users/ana/Applications/Test App.app", version);
            assert_eq!(
                decide(&i),
                Decision::OpenInstalled(PathBuf::from("/Users/ana/Applications/Test App.app")),
                "{version}"
            );
        }
    }

    #[test]
    fn the_newest_of_two_installed_copies_is_opened() {
        let mut i = inputs(Some(dmg()));
        i.in_system = copy("/Applications/Test App.app", "0.1.0");
        i.in_user = copy("/Users/ana/Applications/Test App.app", "0.3.0");
        assert_eq!(
            decide(&i),
            Decision::OpenInstalled(PathBuf::from("/Users/ana/Applications/Test App.app"))
        );
    }

    #[test]
    fn an_older_installed_copy_is_replaced_where_it_is() {
        let mut i = inputs(Some(dmg()));
        i.in_system = copy("/Applications/Test App.app", "0.1.9");
        assert_eq!(
            decide(&i),
            Decision::Install {
                dest: PathBuf::from("/Applications/Test App.app"),
                replace: true
            }
        );
        let mut i = inputs(Some(dmg()));
        i.in_user = copy("/Users/ana/Applications/Test App.app", "0.2.0-beta");
        assert_eq!(
            decide(&i),
            Decision::Install {
                dest: PathBuf::from("/Users/ana/Applications/Test App.app"),
                replace: true
            }
        );
    }

    #[test]
    fn an_unreadable_installed_version_stays() {
        for version in ["", "abc", "1..2", "v1.0"] {
            let mut i = inputs(Some(dmg()));
            i.in_system = copy("/Applications/Test App.app", version);
            assert_eq!(decide(&i), Decision::Stay, "{version:?}");
            let mut i = inputs(Some(dmg()));
            i.in_system = copy("/Applications/Test App.app", "9.0.0");
            i.in_user = copy("/Users/ana/Applications/Test App.app", version);
            assert_eq!(decide(&i), Decision::Stay, "{version:?}");
        }
    }

    #[test]
    fn versions_compare_as_dotted_numbers() {
        let v = |t: &str| Version::parse(t).unwrap();
        assert!(v("0.10.0") > v("0.9.1"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(v("1.2").cmp(&v("1.2.0")), Ordering::Equal);
        assert!(v("0.2.0-beta") < v("0.2.0"));
        assert!(v("0.2.0-beta") > v("0.1.9"));
        assert!(v("0.2.0-alpha") < v("0.2.0-beta"));
        assert_eq!(v(" 0.2.0\n").cmp(&v("0.2.0+build.5")), Ordering::Equal);
        for bad in ["", "x", "1.", ".1", "1.a", "1.2.3-", "-1"] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_bundle_is_found_from_the_executable() {
        assert_eq!(
            bundle_of(Path::new(
                "/Volumes/Test App/Test App.app/Contents/MacOS/test"
            )),
            Some(PathBuf::from("/Volumes/Test App/Test App.app"))
        );
        assert_eq!(bundle_of(Path::new("/home/ana/target/debug/test")), None);
        assert_eq!(
            bundle_of(Path::new("/x/Test.app/Contents/Other/test")),
            None
        );
        assert_eq!(bundle_of(Path::new("test")), None);
    }

    #[test]
    fn the_source_volume_is_the_dmg_holding_the_bundle() {
        let never = |_: &Path| false;
        assert_eq!(
            source_volume(dmg(), "Test App", never),
            Some(PathBuf::from("/Volumes/Test App"))
        );
        assert_eq!(
            source_volume(
                Path::new("/Users/ana/Downloads/Test App.app"),
                "Test App",
                never
            ),
            None
        );
        let translocated =
            Path::new("/private/var/folders/xy/T/AppTranslocation/1234-ABCD/d/Test App.app");
        assert_eq!(source_volume(translocated, "Test App", never), None);
        let found = |p: &Path| p == Path::new("/Volumes/Test App/Test App.app");
        assert_eq!(
            source_volume(translocated, "Test App", found),
            Some(PathBuf::from("/Volumes/Test App"))
        );
    }

    #[test]
    fn eject_volume_accepts_only_volumes() {
        let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            eject_volume(&args(&["--eject-volume", "/Volumes/Test App"])),
            Some(PathBuf::from("/Volumes/Test App"))
        );
        assert_eq!(
            eject_volume(&args(&["-psn_0_1", "--eject-volume", "/Volumes/X"])),
            Some(PathBuf::from("/Volumes/X"))
        );
        for bad in [
            vec!["--eject-volume"],
            vec!["--eject-volume", "/"],
            vec!["--eject-volume", "/Volumes"],
            vec!["--eject-volume", "/Volumes/X/sub"],
            vec!["--eject-volume", "/Volumes/.."],
            vec!["--eject-volume", "Volumes/X"],
            vec!["--eject-volume", "/Users/ana"],
            vec!["/Volumes/X"],
            vec![],
        ] {
            assert_eq!(eject_volume(&args(&bad)), None, "{bad:?}");
        }
    }

    #[test]
    fn at_start_does_nothing_outside_a_bundle() {
        // Tests run from target/, never from a .app bundle: this must return, not exit.
        at_start("Test App", "0.2.0", &[]);
        at_launch("Test App", "0.2.0");
    }

    #[test]
    fn an_unreadable_own_version_stays() {
        let mut i = inputs(Some(dmg()));
        i.version = "dev";
        assert_eq!(decide(&i), Decision::Stay);
    }

    #[test]
    fn an_older_system_copy_is_replaced_even_when_not_writable() {
        // Never leave two copies: the install then fails and says so, rather than duplicating.
        let mut i = inputs(Some(dmg()));
        i.system_writable = false;
        i.in_system = copy("/Applications/Test App.app", "0.1.0");
        assert_eq!(
            decide(&i),
            Decision::Install {
                dest: PathBuf::from("/Applications/Test App.app"),
                replace: true
            }
        );
        i.in_user = copy("/Users/ana/Applications/Test App.app", "0.1.0");
        assert_eq!(
            decide(&i),
            Decision::Install {
                dest: PathBuf::from("/Users/ana/Applications/Test App.app"),
                replace: true
            }
        );
    }
}
