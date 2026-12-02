use std::path::Path;

/// Format canonical Windows paths for people without changing the stored path.
pub(super) fn display(path: &Path) -> String {
    let value = path.to_string_lossy();
    if let Some(unc) = value.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    if let Some(drive) = value.strip_prefix(r"\\?\") {
        let bytes = drive.as_bytes();
        if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1..3] == *b":\\" {
            return drive.to_owned();
        }
    }
    value.into_owned()
}

#[cfg(test)]
mod tests {
    use super::display;
    use std::path::Path;

    #[test]
    fn displays_drive_and_unc_paths_without_changing_device_paths() {
        for (input, expected) in [
            (r"\\?\E:\游戏\DNFC", r"E:\游戏\DNFC"),
            (r"\\?\UNC\server\share\DNFC", r"\\server\share\DNFC"),
            (r"E:\游戏\DNFC", r"E:\游戏\DNFC"),
            (r"\\?\Volume{abc}\DNFC", r"\\?\Volume{abc}\DNFC"),
        ] {
            assert_eq!(display(Path::new(input)), expected);
        }
    }
}
