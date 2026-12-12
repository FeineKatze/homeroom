//! The system's regional format, for showing dates and times. Web views tend to
//! follow the display language instead, which can differ from it.

/// A language tag such as `de-DE`, or `None` to leave it to the web view.
#[cfg(target_os = "linux")]
pub fn format_locale() -> Option<String> {
    let value = ["LC_ALL", "LC_TIME", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())?;
    tag(&value)
}

#[cfg(windows)]
pub fn format_locale() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    // LOCALE_NAME_MAX_LENGTH
    let mut name = [0u16; 85];
    // SAFETY: the buffer is writable and its length is passed along.
    let len = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    // The length counts the terminating zero.
    let len = usize::try_from(len).ok()?.checked_sub(1)?;
    String::from_utf16(&name[..len]).ok()
}

/// On Android the web view already follows the system.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn format_locale() -> Option<String> {
    None
}

/// `de_DE.UTF-8@euro` to `de-DE`.
#[cfg(any(target_os = "linux", test))]
fn tag(posix: &str) -> Option<String> {
    let name = posix.split(['.', '@']).next()?;
    (!matches!(name, "" | "C" | "POSIX")).then(|| name.replace('_', "-"))
}

#[cfg(test)]
mod tests {
    use super::tag;

    #[test]
    fn posix_names_become_language_tags() {
        assert_eq!(tag("de_DE.UTF-8").as_deref(), Some("de-DE"));
        assert_eq!(tag("de_AT@euro").as_deref(), Some("de-AT"));
        assert_eq!(tag("C.UTF-8"), None);
        assert_eq!(tag("POSIX"), None);
    }
}
