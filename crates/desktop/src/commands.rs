use crate::DesktopError;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

pub(crate) fn default_desktop_dirs() -> Vec<PathBuf> {
    let data_home = env::var_os("XDG_DATA_HOME");
    let data_dirs = env::var_os("XDG_DATA_DIRS");
    desktop_dirs_from(data_home, data_dirs)
}

fn desktop_dirs_from(data_home: Option<OsString>, data_dirs: Option<OsString>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = data_home.filter(|value| !value.is_empty()) {
        dirs.push(PathBuf::from(home).join("applications"));
    } else if let Some(home) = env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let raw_dirs = data_dirs.unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
    for entry in env::split_paths(&raw_dirs) {
        dirs.push(entry.join("applications"));
    }
    dirs
}

pub(crate) fn find_desktop_id(app: &str, dirs: &[PathBuf]) -> Option<String> {
    let needle = app.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".desktop") {
                continue;
            }
            let stem = name.trim_end_matches(".desktop").to_ascii_lowercase();
            if stem == needle || name.to_ascii_lowercase() == needle {
                return Some(name);
            }
            if let Ok(contents) = fs::read_to_string(entry.path())
                && desktop_name_matches(&contents, &needle)
            {
                return Some(name);
            }
        }
    }
    None
}

fn desktop_name_matches(contents: &str, needle: &str) -> bool {
    contents.lines().any(|line| {
        line.strip_prefix("Name=")
            .is_some_and(|name| name.trim().to_ascii_lowercase() == needle)
            || line
                .strip_prefix("Name[es]=")
                .is_some_and(|name| name.trim().to_ascii_lowercase() == needle)
            || line
                .strip_prefix("Name[en]=")
                .is_some_and(|name| name.trim().to_ascii_lowercase() == needle)
    })
}

pub(crate) fn wtype_key_args(key: &str) -> Result<Vec<String>, DesktopError> {
    let parts: Vec<&str> = key
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let Some((key_name, modifiers)) = parts.split_last() else {
        return Err(DesktopError::InvalidKey(key.to_owned()));
    };
    let mut args = Vec::new();
    let mut modifier_names = Vec::new();
    for modifier in modifiers {
        let mapped = match modifier.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "ctrl",
            "alt" | "option" => "alt",
            "shift" => "shift",
            "super" | "meta" | "win" | "cmd" | "command" => "logo",
            _ => return Err(DesktopError::InvalidKey(key.to_owned())),
        };
        modifier_names.push(mapped);
        args.push("-M".to_owned());
        args.push(mapped.to_owned());
    }
    args.push("-k".to_owned());
    args.push(normalize_key(key_name));
    for modifier in modifier_names.iter().rev() {
        args.push("-m".to_owned());
        args.push((*modifier).to_owned());
    }
    Ok(args)
}

fn normalize_key(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    match lower.as_str() {
        "enter" | "return" => "Return".to_owned(),
        "esc" | "escape" => "Escape".to_owned(),
        "tab" => "Tab".to_owned(),
        "space" => "space".to_owned(),
        "backspace" => "BackSpace".to_owned(),
        "delete" | "del" => "Delete".to_owned(),
        "up" | "down" | "left" | "right" => {
            let mut chars = lower.chars();
            let first = chars.next().map(|ch| ch.to_ascii_uppercase());
            match first {
                Some(upper) => format!("{upper}{}", chars.as_str()),
                None => key.to_owned(),
            }
        }
        _ if key.len() == 1
            && key
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_alphabetic()) =>
        {
            lower
        }
        _ => key.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_dirs_prefer_xdg_and_add_system_dirs() {
        let dirs = desktop_dirs_from(
            Some(OsString::from("/tmp/home")),
            Some(OsString::from("/opt/share")),
        );
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/tmp/home/applications"),
                PathBuf::from("/opt/share/applications")
            ]
        );
    }

    #[test]
    fn finds_desktop_id_by_file_or_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("firefox.desktop"),
            "[Desktop Entry]\nName=Firefox\nExec=firefox %u\n",
        )
        .unwrap();
        assert_eq!(
            find_desktop_id("Firefox", &[dir.path().to_path_buf()]),
            Some("firefox.desktop".to_owned())
        );
        assert_eq!(
            find_desktop_id("firefox.desktop", &[dir.path().to_path_buf()]),
            Some("firefox.desktop".to_owned())
        );
        assert_eq!(find_desktop_id("nope", &[dir.path().to_path_buf()]), None);
    }

    #[test]
    fn maps_key_combinations_to_wtype_args() {
        assert_eq!(
            wtype_key_args("Control+S").unwrap(),
            vec!["-M", "ctrl", "-k", "s", "-m", "ctrl"]
        );
        assert_eq!(wtype_key_args("Return").unwrap(), vec!["-k", "Return"]);
        assert!(wtype_key_args("Hyper+S").is_err());
    }
}
