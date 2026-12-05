//! Pure installer policy (ported from the former Inno Setup scripts
//! `installer-policy.iss` and `competitors-model.iss`), unit tested on all
//! platforms.
#![cfg_attr(not(windows), allow(dead_code))]

/// Explicit consent flag for motherboard components in silent installs.
pub fn is_mainboard_opt_in(arg: &str) -> bool {
    arg.eq_ignore_ascii_case("/WITHMAINBOARD") || arg.eq_ignore_ascii_case("--with-mainboard")
}

/// Only machine-wide (HKLM) uninstall entries may run from elevated setup.
pub fn machine_uninstaller(hive: &str) -> bool {
    hive.eq_ignore_ascii_case("HKLM")
}

/// Known RGB products that conflict with freeRGB, by Windows app entry.
pub fn product_family(name: &str, publisher: &str) -> Option<&'static str> {
    let name = name.trim().to_lowercase();
    let publisher = publisher.to_lowercase();
    let by = |vendor: &[&str]| publisher.is_empty() || vendor.iter().any(|v| publisher.contains(v));
    if (name.starts_with("signalrgb") || name.starts_with("signal rgb"))
        && by(&["whirlwind", "signalrgb"])
    {
        Some("SignalRGB")
    } else if (name.starts_with("razer synapse")
        || name.starts_with("razer chroma")
        || name == "razer central")
        && by(&["razer"])
    {
        Some("Razer")
    } else if (name.starts_with("corsair icue") || name.starts_with("icue ") || name == "icue")
        && by(&["corsair"])
    {
        Some("Corsair iCUE")
    } else if name == "openrgb" || name.starts_with("openrgb ") {
        Some("OpenRGB")
    } else if name == "logitech g hub" && by(&["logitech"]) {
        Some("Logitech G HUB")
    } else {
        None
    }
}

/// Splits a registered UninstallString into an absolute .exe and arguments.
/// Refuses shells, script hosts, relative paths and ambiguous unquoted paths.
pub fn split_uninstaller(command: &str, system_dir: &str) -> Option<(String, String)> {
    let command = command.trim();
    if command.is_empty() {
        return None;
    }
    let (mut file, mut params) = if let Some(rest) = command.strip_prefix('"') {
        let end = rest.find('"')?;
        let after = &rest[end + 1..];
        if !after.is_empty() && !after.starts_with(' ') {
            return None;
        }
        (rest[..end].to_string(), after.trim().to_string())
    } else {
        let p = command.to_lowercase().find(".exe")?;
        let after = &command[p + 4..];
        if !after.is_empty() && !after.starts_with(' ') {
            return None;
        }
        let file = &command[..p + 4];
        if file.contains(' ') {
            return None;
        }
        (file.to_string(), after.trim().to_string())
    };
    if !file.to_lowercase().ends_with(".exe") {
        return None;
    }
    if file.eq_ignore_ascii_case("msiexec.exe") {
        file = format!("{system_dir}\\msiexec.exe");
    }
    let absolute = file.len() >= 3 && (&file[1..3] == ":\\" || file.starts_with("\\\\"));
    if !absolute {
        return None;
    }
    let base = file.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    if [
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "rundll32.exe",
        "wscript.exe",
        "cscript.exe",
    ]
    .contains(&base.as_str())
    {
        return None;
    }
    if base == "msiexec.exe" && params.len() >= 2 && params[..2].eq_ignore_ascii_case("/I") {
        params = format!("/X{}", &params[2..]);
    }
    Some((file, params))
}

/// Inno-compatible command line (`/VERYSILENT /DIR="…" /TASKS=a,b /LOG="…"`).
#[derive(Default, Debug, PartialEq)]
pub struct Cli {
    pub uninstall: bool,
    pub silent: bool,
    pub dir: Option<String>,
    pub tasks: Option<Vec<String>>,
    pub log: Option<String>,
    pub with_mainboard: bool,
}

pub fn parse_cli(args: &[String]) -> Cli {
    let mut cli = Cli::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let value = |prefix: &str| -> Option<String> {
            (a.len() > prefix.len() && a[..prefix.len()].eq_ignore_ascii_case(prefix))
                .then(|| a[prefix.len()..].trim_matches('"').to_string())
        };
        let upper = a.to_ascii_uppercase();
        match upper.as_str() {
            "--UNINSTALL" | "/UNINSTALL" => cli.uninstall = true,
            "/SILENT" | "/VERYSILENT" | "--SILENT" => cli.silent = true,
            "/SUPPRESSMSGBOXES" | "/NORESTART" | "/SP-" => {}
            "--DIR" => {
                i += 1;
                cli.dir = args.get(i).cloned();
            }
            _ if is_mainboard_opt_in(a) => cli.with_mainboard = true,
            _ => {
                if let Some(v) = value("/DIR=") {
                    cli.dir = Some(v);
                } else if let Some(v) = value("/LOG=") {
                    cli.log = Some(v);
                } else if let Some(v) = value("/TASKS=") {
                    cli.tasks = Some(
                        v.split(',')
                            .map(|t| t.trim().to_lowercase())
                            .filter(|t| !t.is_empty())
                            .collect(),
                    );
                }
            }
        }
        i += 1;
    }
    cli
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mainboard_opt_in_is_exact() {
        assert!(is_mainboard_opt_in("/WITHMAINBOARD") && is_mainboard_opt_in("/withmainboard"));
        assert!(
            !is_mainboard_opt_in("/WITHMAINBOARD=0") && !is_mainboard_opt_in("/WITHOUTMAINBOARD")
        );
        assert!(
            !is_mainboard_opt_in("/DIR=C:\\WITHMAINBOARD\\test")
                && !is_mainboard_opt_in("/WITHMAINBOARDEVIL")
        );
    }

    #[test]
    fn only_machine_uninstallers_elevate() {
        assert!(machine_uninstaller("HKLM"));
        assert!(!machine_uninstaller("HKCU"));
    }

    #[test]
    fn product_detection() {
        assert_eq!(
            product_family("SignalRgb 2.5", "WhirlwindFX"),
            Some("SignalRGB")
        );
        assert_eq!(
            product_family("CORSAIR iCUE 5 Software", "Corsair"),
            Some("Corsair iCUE")
        );
        assert_eq!(product_family("Razer Synapse", "Razer Inc."), Some("Razer"));
        assert_eq!(product_family("Razer Mouse Driver", "Razer"), None);
        assert_eq!(product_family("Razer Synapse", "Unrelated Publisher"), None);
        assert_eq!(product_family("Unrelated application", ""), None);
    }

    #[test]
    fn uninstaller_parsing() {
        let sys = "C:\\Windows\\System32";
        assert_eq!(
            split_uninstaller(
                "\"C:\\Program Files\\Vendor\\uninstall.exe\" /uninstall",
                sys
            ),
            Some((
                "C:\\Program Files\\Vendor\\uninstall.exe".into(),
                "/uninstall".into()
            ))
        );
        assert_eq!(
            split_uninstaller("MsiExec.exe /I{1234}", sys),
            Some((
                "C:\\Windows\\System32\\msiexec.exe".into(),
                "/X{1234}".into()
            ))
        );
        assert_eq!(
            split_uninstaller("C:\\Program Files\\Vendor\\uninstall.exe /x", sys),
            None
        );
        assert_eq!(
            split_uninstaller("\"C:\\Windows\\System32\\cmd.exe\" /c anything", sys),
            None
        );
        assert_eq!(split_uninstaller("\"C:\\Vendor\\uninstall.exe", sys), None);
        assert_eq!(split_uninstaller("uninstall.exe", sys), None);
        assert_eq!(split_uninstaller("cleanup.ps1", sys), None);
    }

    #[test]
    fn inno_compatible_cli() {
        let args: Vec<String> = [
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/DIR=\"C:\\a b\"",
            "/TASKS=desktopicon",
            "/LOG=\"x.log\"",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let cli = parse_cli(&args);
        assert!(cli.silent && !cli.with_mainboard);
        assert_eq!(cli.dir.as_deref(), Some("C:\\a b"));
        assert_eq!(cli.tasks, Some(vec!["desktopicon".to_string()]));
        assert_eq!(cli.log.as_deref(), Some("x.log"));
    }
}
