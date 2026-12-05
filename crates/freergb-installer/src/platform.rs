//! Install / uninstall steps for Windows and Linux. Everything runs on a
//! worker thread and reports progress through `report`.

use crate::payload;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg_attr(not(windows), allow(dead_code))]
pub const APP_NAME: &str = "freeRGB";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MANIFEST: &str = "install-manifest.txt";
#[cfg(windows)]
pub const UNINSTALLER: &str = "uninstall.exe";
#[cfg(not(windows))]
pub const UNINSTALLER: &str = "freergb-uninstall";

#[derive(Clone)]
pub struct Options {
    pub dir: PathBuf,
    pub start_menu: bool,
    pub desktop: bool,
    pub autostart: bool,
    pub launch: bool,
}

pub fn default_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into());
        PathBuf::from(base).join(APP_NAME)
    }
    #[cfg(not(windows))]
    {
        if is_root() {
            PathBuf::from("/opt/freergb")
        } else {
            home().join(".local/share/freergb")
        }
    }
}

#[cfg(not(windows))]
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

#[cfg(not(windows))]
pub fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .map(|o| o.stdout.starts_with(b"0"))
        .unwrap_or(false)
}

/// Windows: true when we may write below Program Files.
#[cfg(windows)]
pub fn is_elevated() -> bool {
    Command::new("net")
        .arg("session")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Restarts this executable elevated (UAC) with the same arguments.
#[cfg(windows)]
pub fn relaunch_elevated() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let args: Vec<String> = std::env::args()
        .skip(1)
        .map(|a| format!("'{}'", a.replace('\'', "''")))
        .collect();
    let mut script = format!(
        "Start-Process -FilePath '{}' -Verb RunAs",
        exe.display().to_string().replace('\'', "''")
    );
    if !args.is_empty() {
        script.push_str(&format!(" -ArgumentList {}", args.join(",")));
    }
    hidden(Command::new("powershell").args(["-NoProfile", "-Command", &script]))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn run_quiet(cmd: &mut Command) {
    let _ = hidden(cmd)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

pub fn install(opts: &Options, report: &dyn Fn(f32, String)) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let entries = payload::read_index(&exe)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Dieses Setup enthält keine Programmdateien (Payload fehlt).",
        )
    })?;
    fs::create_dir_all(&opts.dir)?;

    report(0.02, "Laufende freeRGB-Prozesse werden beendet …".into());
    stop_running(&opts.dir);

    let total: u64 = entries.iter().map(|e| e.len).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut manifest = String::new();
    for entry in &entries {
        report(
            0.05 + 0.80 * done as f32 / total as f32,
            format!("Kopiere {}", entry.path),
        );
        let dest = opts
            .dir
            .join(entry.path.replace('/', std::path::MAIN_SEPARATOR_STR));
        payload::extract(&exe, entry, &dest)?;
        manifest.push_str(&entry.path);
        manifest.push('\n');
        done += entry.len;
    }

    report(0.86, "Deinstallationsprogramm wird angelegt …".into());
    let uninstaller = opts.dir.join(UNINSTALLER);
    if exe != uninstaller {
        write_stub(&exe, &uninstaller)?;
    }
    manifest.push_str(UNINSTALLER);
    manifest.push('\n');

    report(0.90, "Verknüpfungen und Systemintegration …".into());
    let extra = integrate(opts)?;
    for path in extra {
        manifest.push_str("@");
        manifest.push_str(&path.to_string_lossy());
        manifest.push('\n');
    }
    fs::write(opts.dir.join(MANIFEST), manifest)?;
    report(1.0, "Fertig.".into());
    Ok(())
}

/// Copies only the executable part (without payload) of `exe` to `dest`.
fn write_stub(exe: &Path, dest: &Path) -> io::Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(exe)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(16)))?;
    let mut trailer = [0u8; 16];
    file.read_exact(&mut trailer)?;
    let stub_len = u64::from_le_bytes(trailer[..8].try_into().unwrap_or([0; 8]));
    file.seek(SeekFrom::Start(0))?;
    let mut out = fs::File::create(dest)?;
    io::copy(&mut file.take(stub_len), &mut out)?;
    drop(out);
    payload::set_executable(dest)
}

fn stop_running(dir: &Path) {
    #[cfg(windows)]
    {
        let cli = dir.join("freergb.exe");
        if cli.exists() {
            run_quiet(
                Command::new(&cli)
                    .arg("stop-installed-daemon")
                    .arg("--directory")
                    .arg(dir),
            );
        }
        for name in [
            "freergb-tray.exe",
            "freergb-desktop.exe",
            "freergb-gui.exe",
            "freergb-launcher.exe",
        ] {
            run_quiet(Command::new("taskkill").args(["/F", "/IM", name]));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        run_quiet(Command::new("systemctl").args(["--user", "stop", "freergbd.service"]));
        for name in ["freergb-gui", "freergb-tray", "freergbd"] {
            run_quiet(Command::new("pkill").args(["-x", name]));
        }
    }
}

/// Shortcuts, registry, desktop files … Returns extra paths for the manifest.
#[cfg(windows)]
fn integrate(opts: &Options) -> io::Result<Vec<PathBuf>> {
    let dir = &opts.dir;
    let launcher = dir.join("freergb-launcher.exe");
    let mut extra = Vec::new();
    let common = |var: &str| std::env::var_os(var).map(PathBuf::from);
    if opts.start_menu {
        if let Some(pd) = common("ProgramData") {
            let group = pd.join("Microsoft\\Windows\\Start Menu\\Programs\\freeRGB");
            fs::create_dir_all(&group)?;
            shortcut(&group.join("freeRGB.lnk"), &launcher, "", dir);
            shortcut(
                &group.join("freeRGB deinstallieren.lnk"),
                &dir.join(UNINSTALLER),
                "--uninstall",
                dir,
            );
            extra.push(group);
        }
    }
    if opts.desktop {
        if let Some(public) = common("PUBLIC") {
            let link = public.join("Desktop\\freeRGB.lnk");
            shortcut(&link, &launcher, "", dir);
            extra.push(link);
        }
    }
    let key = "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\freeRGB";
    let uninstall = format!("\"{}\" --uninstall", dir.join(UNINSTALLER).display());
    let icon = launcher.display().to_string();
    let location = dir.display().to_string();
    for (name, value) in [
        ("DisplayName", APP_NAME),
        ("DisplayVersion", VERSION),
        ("Publisher", "freeRGB Team"),
        ("DisplayIcon", icon.as_str()),
        ("InstallLocation", location.as_str()),
        ("UninstallString", uninstall.as_str()),
    ] {
        run_quiet(
            Command::new("reg").args(["add", key, "/v", name, "/t", "REG_SZ", "/d", value, "/f"]),
        );
    }
    run_quiet(Command::new("reg").args([
        "add",
        key,
        "/v",
        "NoModify",
        "/t",
        "REG_DWORD",
        "/d",
        "1",
        "/f",
    ]));
    let run_key = "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    if opts.autostart {
        let tray = format!("\"{}\"", dir.join("freergb-tray.exe").display());
        run_quiet(Command::new("reg").args([
            "add", run_key, "/v", "freeRGB", "/t", "REG_SZ", "/d", &tray, "/f",
        ]));
    } else {
        run_quiet(Command::new("reg").args(["delete", run_key, "/v", "freeRGB", "/f"]));
    }
    Ok(extra)
}

#[cfg(windows)]
fn shortcut(link: &Path, target: &Path, args: &str, workdir: &Path) {
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Arguments='{}';$s.WorkingDirectory='{}';$s.Save()",
        q(link),
        q(target),
        args.replace('\'', "''"),
        q(workdir)
    );
    run_quiet(Command::new("powershell").args(["-NoProfile", "-Command", &script]));
}

#[cfg(not(windows))]
fn integrate(opts: &Options) -> io::Result<Vec<PathBuf>> {
    let dir = &opts.dir;
    let root = is_root();
    let mut extra = Vec::new();
    let (bin_dir, apps_dir, icon_dir, unit_dir) = if root {
        (
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/usr/share/applications"),
            PathBuf::from("/usr/share/icons/hicolor/256x256/apps"),
            PathBuf::from("/usr/lib/systemd/user"),
        )
    } else {
        let h = home();
        (
            h.join(".local/bin"),
            h.join(".local/share/applications"),
            h.join(".local/share/icons/hicolor/256x256/apps"),
            h.join(".config/systemd/user"),
        )
    };
    fs::create_dir_all(&bin_dir)?;
    for item in fs::read_dir(dir.join("bin"))? {
        let path = item?.path();
        if let Some(name) = path.file_name() {
            let link = bin_dir.join(name);
            let _ = fs::remove_file(&link);
            std::os::unix::fs::symlink(&path, &link)?;
            extra.push(link);
        }
    }
    let share = dir.join("share");
    let icon_src = share.join("freergb.png");
    if icon_src.exists() {
        fs::create_dir_all(&icon_dir)?;
        let icon = icon_dir.join("freergb.png");
        fs::copy(&icon_src, &icon)?;
        extra.push(icon);
    }
    if opts.start_menu {
        if let Ok(text) = fs::read_to_string(share.join("freergb.desktop")) {
            fs::create_dir_all(&apps_dir)?;
            let gui = dir.join("bin/freergb-gui");
            let text: String = text
                .lines()
                .map(|l| {
                    if l.starts_with("Exec=") {
                        format!("Exec={}", gui.display())
                    } else {
                        l.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let desktop = apps_dir.join("freergb.desktop");
            fs::write(&desktop, &text)?;
            extra.push(desktop);
            if opts.desktop {
                if let Some(desk) = desktop_dir() {
                    let file = desk.join("freergb.desktop");
                    if fs::write(&file, &text).is_ok() {
                        let _ = payload::set_executable(&file);
                        extra.push(file);
                    }
                }
            }
        }
    }
    if let Ok(unit) = fs::read_to_string(share.join("freergbd.service")) {
        fs::create_dir_all(&unit_dir)?;
        let daemon = dir.join("bin/freergbd");
        let unit: String = unit
            .lines()
            .map(|l| {
                if l.starts_with("ExecStart=") {
                    format!("ExecStart={}", daemon.display())
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let path = unit_dir.join("freergbd.service");
        fs::write(&path, unit)?;
        extra.push(path);
        if !root {
            run_quiet(Command::new("systemctl").args(["--user", "daemon-reload"]));
            let verb = if opts.autostart { "enable" } else { "disable" };
            run_quiet(Command::new("systemctl").args([
                "--user",
                verb,
                "--now",
                "freergbd.service",
            ]));
        }
    }
    let rules = share.join("60-freergb.rules");
    if root && rules.exists() {
        let dest = PathBuf::from("/etc/udev/rules.d/60-freergb.rules");
        fs::copy(&rules, &dest)?;
        extra.push(dest);
        run_quiet(Command::new("udevadm").args(["control", "--reload-rules"]));
        run_quiet(Command::new("udevadm").arg("trigger"));
    }
    Ok(extra)
}

#[cfg(not(windows))]
fn desktop_dir() -> Option<PathBuf> {
    let out = Command::new("xdg-user-dir").arg("DESKTOP").output().ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim().to_string());
    path.is_dir().then_some(path)
}

/// Linux: true when udev rules could not be installed (non-root install).
pub fn needs_udev_hint(opts: &Options) -> bool {
    #[cfg(windows)]
    {
        let _ = opts;
        false
    }
    #[cfg(not(windows))]
    {
        !is_root() && opts.dir.join("share/60-freergb.rules").exists()
    }
}

/// Directory of an installed copy when running as its uninstaller.
pub fn installed_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    dir.join(MANIFEST).exists().then_some(dir)
}

pub fn uninstall(dir: &Path, report: &dyn Fn(f32, String)) -> io::Result<()> {
    report(0.05, "Laufende freeRGB-Prozesse werden beendet …".into());
    stop_running(dir);
    #[cfg(not(windows))]
    run_quiet(Command::new("systemctl").args(["--user", "disable", "freergbd.service"]));
    let manifest = fs::read_to_string(dir.join(MANIFEST))?;
    let lines: Vec<&str> = manifest.lines().filter(|l| !l.is_empty()).collect();
    let count = lines.len().max(1) as f32;
    for (i, line) in lines.iter().enumerate() {
        report(0.1 + 0.8 * i as f32 / count, format!("Entferne {line}"));
        if let Some(abs) = line.strip_prefix('@') {
            let p = Path::new(abs);
            let _ = if p.is_dir() {
                fs::remove_dir_all(p)
            } else {
                fs::remove_file(p)
            };
        } else if *line != UNINSTALLER {
            let _ = fs::remove_file(dir.join(line.replace('/', std::path::MAIN_SEPARATOR_STR)));
        }
    }
    let _ = fs::remove_file(dir.join(MANIFEST));
    #[cfg(windows)]
    {
        run_quiet(Command::new("reg").args([
            "delete",
            "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\freeRGB",
            "/f",
        ]));
        run_quiet(Command::new("reg").args([
            "delete",
            "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "/v",
            "freeRGB",
            "/f",
        ]));
        // A running exe cannot delete itself: let cmd remove the folder after we exit.
        let script = format!(
            "ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"",
            dir.display()
        );
        let _ = hidden(Command::new("cmd").args(["/C", &script])).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = fs::remove_file(dir.join(UNINSTALLER));
        remove_empty_dirs(dir);
    }
    report(1.0, "Fertig.".into());
    Ok(())
}

#[cfg(not(windows))]
fn remove_empty_dirs(dir: &Path) {
    if let Ok(items) = fs::read_dir(dir) {
        for item in items.flatten() {
            if item.path().is_dir() {
                remove_empty_dirs(&item.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

pub fn launch_app(dir: &Path) {
    #[cfg(windows)]
    let target = dir.join("freergb-launcher.exe");
    #[cfg(not(windows))]
    let target = dir.join("bin/freergb-gui");
    let _ = Command::new(target).current_dir(dir).spawn();
}
