// Spawning external CLIs (git, gh, claude, editors) portably.
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `Command::new(bin)` that also works on Windows for npm/editor shims
/// (`code.cmd`, `opencode.cmd`), which std only finds when given a full
/// path, and never flashes a console window from the GUI app.
/// Markers of the Claude Code session Orbit itself may have been started
/// from (e.g. `tauri dev` in a Claude terminal). Inherited, they make every
/// agent Orbit launches think it's a nested child: no transcripts, so no
/// `--resume`. User config vars (CLAUDE_CODE_GIT_BASH_PATH, ...) stay.
pub const CLAUDE_SESSION_ENV: &[&str] = &[
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
    "CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD",
];

/// What Claude Code sets in its tool shells besides its markers: under them,
/// agents lose their colors and git can neither prompt nor open an editor.
const CLAUDE_TOOL_SHELL_ENV: &[&str] =
    &["NO_COLOR", "AI_AGENT", "GIT_EDITOR", "GIT_TERMINAL_PROMPT", "GCM_INTERACTIVE", "PYTHONIOENCODING", "COREPACK_ENABLE_AUTO_PIN"];

/// Removes [`CLAUDE_TOOL_SHELL_ENV`] when Orbit was started from a Claude tool shell; else a user's own `NO_COLOR` stays.
fn claude_tool_shell_env(started_from_claude: bool) -> impl Iterator<Item = (OsString, Option<OsString>)> {
    CLAUDE_TOOL_SHELL_ENV.iter().filter(move |_| started_from_claude).map(|k| (OsString::from(k), None))
}

pub fn cmd(bin: &str) -> Command {
    let mut c = Command::new(resolve(bin));
    for k in CLAUDE_SESSION_ENV {
        c.env_remove(k);
    }
    for (k, v) in host_env() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    if bin == "git" {
        git_env(&mut c);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Git run from a GUI must never wait on a terminal prompt, and should
/// authenticate to GitHub with the user's `gh` login even when
/// `gh auth setup-git` was never run (an extra helper; existing ones still
/// apply). Env-based config (git >= 2.31) keeps every call site unchanged.
fn git_env(c: &mut Command) {
    c.env("GIT_TERMINAL_PROMPT", "0");
    if exists("gh") {
        c.env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "credential.https://github.com.helper")
            .env("GIT_CONFIG_VALUE_0", "!gh auth git-credential");
    }
}

/// Linux AppImage: its launcher points the loader, GTK, GIO, Python and
/// PATH at the bundled copies inside the mount. Inherited, they make the
/// host's git, shells and agents load the bundle's older libraries
/// (`libpcre2-8.so.0: no version information available`). Returns the
/// changes that give a child the environment it would have had outside:
/// `Some` sets a value with the bundle's entries dropped, `None` removes
/// it. Also drops what a Claude tool shell that started Orbit set.
pub fn host_env() -> Vec<(OsString, Option<OsString>)> {
    let mut out = match (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR")) {
        (Some(_), Some(dir)) if !dir.is_empty() => host_env_from(std::env::vars_os(), Path::new(&dir)),
        _ => Vec::new(),
    };
    out.extend(claude_tool_shell_env(std::env::var_os("CLAUDECODE").is_some()));
    out
}

fn host_env_from(vars: impl Iterator<Item = (OsString, OsString)>, appdir: &Path) -> Vec<(OsString, Option<OsString>)> {
    let mut out = Vec::new();
    for (k, v) in vars {
        let (key, val) = (k.to_string_lossy(), v.to_string_lossy());
        let launcher_only = matches!(key.as_ref(), "APPIMAGE" | "APPDIR" | "ARGV0" | "OWD" | "PYTHONDONTWRITEBYTECODE")
            || (key == "GDK_BACKEND" && val == "x11")
            || (key == "GTK_THEME" && val.starts_with("Adwaita:"));
        if launcher_only {
            out.push((k, None));
        } else if val.split(':').any(|e| in_bundle(e, appdir)) {
            let kept: Vec<&str> = val.split(':').filter(|e| !e.is_empty() && !in_bundle(e, appdir)).collect();
            out.push((k, (!kept.is_empty()).then(|| kept.join(":").into())));
        }
    }
    out
}

/// True for a path inside this AppImage's mount, or inside an earlier
/// instance's mount next to it: an update relaunches Orbit with the old
/// process's environment, so the old mount's entries come along too.
fn in_bundle(entry: &str, appdir: &Path) -> bool {
    let p = Path::new(entry);
    if p.starts_with(appdir) {
        return true;
    }
    let (Some(parent), Some(name)) = (appdir.parent(), appdir.file_name()) else { return false };
    let Some(prefix) = name.to_str().and_then(|n| n.strip_prefix(".mount_")).map(|n| &n[..n.find('.').unwrap_or(n.len())]) else {
        return false;
    };
    p.strip_prefix(parent)
        .ok()
        .and_then(|rest| rest.components().next())
        .and_then(|c| c.as_os_str().to_str())
        .is_some_and(|c| c.strip_prefix(".mount_").is_some_and(|m| m.starts_with(prefix)))
}

/// PATH as a child gets it (see `host_env`).
fn child_path() -> Option<OsString> {
    match host_env().into_iter().find(|(k, _)| k == "PATH") {
        Some((_, p)) => p,
        None => std::env::var_os("PATH"),
    }
}

/// Runs `bin args` (in `dir` when given) and returns stdout; a non-zero
/// exit becomes an error carrying stderr.
pub fn run(bin: &str, args: &[&str], dir: Option<&std::path::Path>) -> Result<String, String> {
    let mut c = cmd(bin);
    c.args(args);
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let out = c.output().map_err(|e| format!("failed to run {bin}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Absolute path of `bin` found on PATH (honouring PATHEXT on Windows),
/// or `bin` unchanged so the spawn error names what's missing.
pub fn resolve(bin: &str) -> PathBuf {
    find_in(bin, child_path(), &exts()).unwrap_or_else(|| PathBuf::from(bin))
}

/// True when `bin` is on PATH.
pub fn exists(bin: &str) -> bool {
    find_in(bin, child_path(), &exts()).is_some()
}

/// Windows: a GUI app inherits PATH from whatever launched it, which can
/// predate a git/gh install (a terminal opened before it, the installer, the
/// relaunch after an update), so the tools look missing. Rebuilds PATH from
/// the registry like a fresh login (machine, then user), keeping entries
/// only this process has. Call once at startup, before spawning threads.
#[cfg(windows)]
pub fn refresh_path() {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let read = |root, key: &str| RegKey::predef(root).open_subkey(key).ok()?.get_value::<String, _>("Path").ok();
    let registry = [
        read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
        read(HKEY_CURRENT_USER, "Environment"),
    ];
    let mut dirs: Vec<PathBuf> = registry
        .iter()
        .flatten()
        .flat_map(|p| std::env::split_paths(&expand_env(p)).collect::<Vec<_>>())
        .collect();
    if let Some(current) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&current) {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    dirs.retain(|d| !d.as_os_str().is_empty());
    if let Ok(joined) = std::env::join_paths(dirs) {
        std::env::set_var("PATH", joined);
    }
}

/// macOS/Linux: an app opened from Finder, the Dock or a launcher gets a
/// bare PATH (/usr/bin:/bin:/usr/sbin:/sbin), so Homebrew's gh, opencode,
/// claude and friends look missing. Adopts the login shell's PATH (what a
/// terminal sees), keeping this process's entries, plus the usual install
/// folders. Launched from a terminal (TERM set) PATH is already right.
/// Call once at startup, before spawning threads.
#[cfg(unix)]
pub fn refresh_path() {
    if std::env::var_os("TERM").is_some() {
        return;
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = login_shell_path().map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(current) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&current));
    }
    // Where the tools usually live, should the shell say nothing.
    dirs.extend(["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin"].map(PathBuf::from));
    if let Some(h) = &home {
        dirs.extend([".local/bin", ".opencode/bin", ".cargo/bin", ".bun/bin", ".npm-global/bin"].map(|d| h.join(d)));
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| !d.as_os_str().is_empty() && seen.insert(d.clone()));
    if let Ok(joined) = std::env::join_paths(dirs) {
        std::env::set_var("PATH", joined);
    }
}

/// PATH as the user's interactive login shell sets it (rc files included),
/// or None when the shell fails or takes over 4s (a slow rc file must not
/// hold the app's start).
#[cfg(unix)]
fn login_shell_path() -> Option<String> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    const MARK: &str = "__ORBIT_PATH__";
    let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/zsh".into());
    let mut shell = Command::new(shell);
    for (k, v) in host_env() {
        match v {
            Some(v) => shell.env(k, v),
            None => shell.env_remove(k),
        };
    }
    let mut child = shell
        .args(["-ilc", &format!("printf '{MARK}%s{MARK}' \"$PATH\"")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut out = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut out).ok()?;
    parse_marked_path(&out, MARK)
}

/// The PATH between the markers (rc files may print banners around it).
#[cfg_attr(not(unix), allow(dead_code))]
fn parse_marked_path(out: &str, mark: &str) -> Option<String> {
    let start = out.find(mark)? + mark.len();
    let end = out[start..].find(mark)? + start;
    let path = out[start..end].trim();
    (!path.is_empty()).then(|| path.to_string())
}

/// Expands `%NAME%` references (REG_EXPAND_SZ values like
/// `%SystemRoot%\system32`); unknown names stay as written.
#[cfg_attr(not(windows), allow(dead_code))]
fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &after[..end];
        match std::env::var(name) {
            Ok(v) if !name.is_empty() => out.push_str(&v),
            _ => out.push_str(&format!("%{name}%")),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn exts() -> Vec<String> {
    if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    }
}

fn find_in(bin: &str, path: Option<std::ffi::OsString>, exts: &[String]) -> Option<PathBuf> {
    if bin.contains('/') || bin.contains('\\') {
        return None;
    }
    std::env::split_paths(&path?).find_map(|dir| {
        exts.iter()
            .map(|ext| dir.join(format!("{bin}{ext}")))
            .find(|p| p.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claude_tool_shell_leaves_no_color_off_behind_only_when_it_started_orbit() {
        let removed: Vec<OsString> = claude_tool_shell_env(true).map(|(k, v)| {
            assert!(v.is_none());
            k
        })
        .collect();
        assert!(removed.contains(&"NO_COLOR".into()) && removed.contains(&"GIT_EDITOR".into()));
        assert_eq!(claude_tool_shell_env(false).count(), 0);
    }

    #[test]
    fn host_env_undoes_the_appimage_launcher() {
        let vars = [
            ("LD_LIBRARY_PATH", "/tmp/.mount_X/usr/lib/:/tmp/.mount_X/lib64/:"),
            ("PATH", "/tmp/.mount_X/usr/bin/:/home/u/.local/bin:/usr/bin"),
            ("XDG_DATA_DIRS", "/tmp/.mount_X//usr/share:/usr/share"),
            ("GTK_PATH", "/tmp/.mount_X//usr/lib/gtk-3.0"),
            ("GDK_BACKEND", "x11"),
            ("APPIMAGE", "/home/u/Applications/Orbit.AppImage"),
            ("HOME", "/home/u"),
            ("EDITOR", "nvim"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let mut got = host_env_from(vars.into_iter(), Path::new("/tmp/.mount_X"));
        got.sort();
        let s = |v: &str| Some(OsString::from(v));
        assert_eq!(
            got,
            vec![
                ("APPIMAGE".into(), None),
                ("GDK_BACKEND".into(), None),
                ("GTK_PATH".into(), None),
                ("LD_LIBRARY_PATH".into(), None),
                ("PATH".into(), s("/home/u/.local/bin:/usr/bin")),
                ("XDG_DATA_DIRS".into(), s("/usr/share")),
            ]
        );
    }

    #[test]
    fn host_env_drops_an_earlier_instances_mount_after_an_update() {
        let vars = [
            ("LD_LIBRARY_PATH", "/tmp/.mount_Orbit.New/usr/lib/:/tmp/.mount_Orbit.Old/usr/lib/:/opt/x/lib"),
            ("PWD", "/tmp/.mount_Orbit.Old/usr"),
            ("OTHER", "/tmp/.mount_Other.Abc/usr/lib"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let mut got = host_env_from(vars.into_iter(), Path::new("/tmp/.mount_Orbit.New"));
        got.sort();
        assert_eq!(got, vec![("LD_LIBRARY_PATH".into(), Some(OsString::from("/opt/x/lib"))), ("PWD".into(), None)]);
    }

    #[test]
    fn login_shell_path_survives_rc_noise() {
        let out = "Welcome!\n__ORBIT_PATH__/opt/homebrew/bin:/usr/bin__ORBIT_PATH__\nbye";
        assert_eq!(parse_marked_path(out, "__ORBIT_PATH__").as_deref(), Some("/opt/homebrew/bin:/usr/bin"));
        assert_eq!(parse_marked_path("no markers", "__ORBIT_PATH__"), None);
        assert_eq!(parse_marked_path("__ORBIT_PATH____ORBIT_PATH__", "__ORBIT_PATH__"), None);
    }

    #[test]
    fn expands_known_env_vars_and_keeps_the_rest() {
        std::env::set_var("ORBIT_TEST_ROOT", r"C:\Win");
        assert_eq!(expand_env(r"%ORBIT_TEST_ROOT%\system32;C:\x"), r"C:\Win\system32;C:\x");
        assert_eq!(expand_env("%ORBIT_NOPE%\\bin"), "%ORBIT_NOPE%\\bin");
        assert_eq!(expand_env("50% off"), "50% off");
    }

    #[test]
    fn finds_shim_by_extension_and_skips_extensionless_file() {
        let dir = std::env::temp_dir().join(format!("orbit-proc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tool"), "").unwrap();
        std::fs::write(dir.join("tool.cmd"), "").unwrap();
        let path = Some(dir.clone().into_os_string());
        let exts = vec![".exe".to_string(), ".cmd".to_string()];
        assert_eq!(find_in("tool", path.clone(), &exts), Some(dir.join("tool.cmd")));
        assert_eq!(find_in("missing", path, &exts), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
