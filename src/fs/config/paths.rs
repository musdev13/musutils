use std::path::PathBuf;

pub fn config_dir(app_name: &str) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            let xdg_path = PathBuf::from(xdg);
            if !xdg_path.as_os_str().is_empty() && xdg_path.is_absolute() {
                return xdg_path.join(app_name);
            }
        }
        let home = home::home_dir().unwrap_or_else(|| PathBuf::from("."));
        home.join(".config").join(app_name)
    }
    #[cfg(target_os = "macos")]
    {
        let home = home::home_dir().unwrap_or_else(|| PathBuf::from("."));
        home.join("Library")
            .join("Application Support")
            .join(app_name)
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let path = PathBuf::from(appdata);
            if !path.as_os_str().is_empty() {
                return path.join(app_name);
            }
        }
        let home = home::home_dir().unwrap_or_else(|| PathBuf::from("."));
        home.join("AppData").join("Roaming").join(app_name)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = app_name;
        PathBuf::from(".")
    }
}

pub fn config_path(app_name: &str, file_name: &str) -> PathBuf {
    config_dir(app_name).join(file_name)
}

pub fn cache_dir(app_name: &str) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        if let Some(path) = std::env::var_os("XDG_CACHE_HOME") {
            let path = PathBuf::from(path);
            if !path.as_os_str().is_empty() && path.is_absolute() {
                return path.join(app_name);
            }
        }
        home::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".cache")
            .join(app_name)
    }
    #[cfg(target_os = "macos")]
    {
        home::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("Caches")
            .join(app_name)
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(path) = std::env::var_os("LOCALAPPDATA") {
            let path = PathBuf::from(path);
            if !path.as_os_str().is_empty() {
                return path.join(app_name).join("Cache");
            }
        }
        home::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("AppData")
            .join("Local")
            .join(app_name)
            .join("Cache")
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = app_name;
        PathBuf::from(".").join("cache")
    }
}
