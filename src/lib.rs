#![forbid(unsafe_code)]
//! SigmaOS-login-manager-backend — display-manager session backend.
//!
//! Discovers Wayland/X11 session desktop files, detects the active
//! display manager, and reports session availability + autologin
//! posture.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionKind {
    Wayland,
    X11,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub name: String,
    pub exec: String,
    pub kind: SessionKind,
    pub desktop_file: PathBuf,
}

/// Parse a .desktop session file for Name= and Exec= (first).
pub fn parse_desktop(text: &str) -> Option<(String, String)> {
    let mut name = None;
    let mut exec = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("Name=") {
            if name.is_none() && !v.contains('[') {
                name = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("Exec=") {
            if exec.is_none() {
                exec = Some(v.split_whitespace().next().unwrap_or("").to_string());
            }
        }
    }
    name.zip(exec)
}

/// Scan a sessions directory for .desktop files.
pub fn scan_sessions(dir: &Path, kind: SessionKind) -> Vec<Session> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        if let Some((name, exec)) = parse_desktop(&text) {
            out.push(Session {
                name,
                exec,
                kind: kind.clone(),
                desktop_file: p,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Detect display manager: check systemd DM service states.
pub fn detect_dm() -> Option<&'static str> {
    for svc in ["gdm", "gdm3", "sddm", "lightdm", "lxdm", "greetd"] {
        let out = std::process::Command::new("systemctl")
            .args(["is-active", "--quiet", &format!("{svc}.service")])
            .status();
        if matches!(out, Ok(s) if s.success()) {
            return Some(svc);
        }
    }
    None
}

/// Autologin check: grep DM config for AutomaticLoginEnable/yes.
pub fn autologin_enabled(dm: &str) -> bool {
    let candidates: &[&str] = match dm {
        "gdm" | "gdm3" => &["/etc/gdm3/custom.conf", "/etc/gdm/custom.conf"],
        "sddm" => &["/etc/sddm.conf", "/etc/sddm.conf.d/autologin.conf"],
        "lightdm" => &["/etc/lightdm/lightdm.conf"],
        _ => &[],
    };
    candidates.iter().any(|p| {
        std::fs::read_to_string(p)
            .map(|t| {
                let l = t.to_lowercase();
                l.contains("autologin") && l.contains("true")
                    || l.contains("automaticloginenable=true")
                    || l.contains("autologin=user")
            })
            .unwrap_or(false)
    })
}

/// Full session inventory: wayland-sessions + xsessions dirs.
pub fn inventory() -> (Vec<Session>, Vec<Session>) {
    (
        scan_sessions(
            Path::new("/usr/share/wayland-sessions"),
            SessionKind::Wayland,
        ),
        scan_sessions(Path::new("/usr/share/xsessions"), SessionKind::X11),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_desktop_basic() {
        let t = "[Desktop Entry]\nName=GNOME\nName[fr]=GNOME FR\nExec=gnome-session\nType=Application\n";
        let (n, e) = parse_desktop(t).unwrap();
        assert_eq!(n, "GNOME");
        assert_eq!(e, "gnome-session");
    }

    #[test]
    fn parse_desktop_skips_localized() {
        let t = "Name[de]=KDE\nExec=/usr/bin/startplasma\n";
        // first Name= wins only if unlocalized appears later
        let t2 = "Name[KDE]=x\nName=Plasma\nExec=startplasma-x11\n";
        let (n, _) = parse_desktop(t2).unwrap();
        assert_eq!(n, "Plasma");
        let _ = t;
    }

    #[test]
    fn scan_sessions_finds_desktops() {
        let d = std::env::temp_dir().join(format!("sigmaos-lmb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("test.desktop"),
            "[Desktop Entry]\nName=TestSess\nExec=test-session\n",
        )
        .unwrap();
        let s = scan_sessions(&d, SessionKind::X11);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].name, "TestSess");
        assert_eq!(s[0].kind, SessionKind::X11);
        let _ = std::fs::remove_dir_all(&d);
    }
}
