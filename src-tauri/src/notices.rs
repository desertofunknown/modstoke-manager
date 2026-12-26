//! Windows notifications, for news that comes while the Manager is behind other windows.
use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

fn escaped(text: &str) -> String {
    text.chars()
        .filter(|letter| !letter.is_control())
        .map(|letter| match letter {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            _ => letter.to_string(),
        })
        .collect()
}

fn show(id: &str, title: &str, text: &str) -> Result<(), String> {
    // Windows only shows notifications of programs it knows. The setup's shortcut makes the Manager known, and this
    // does it for the portable copy.
    let known = format!("Software\\Classes\\AppUserModelId\\{id}");
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(known)
        .and_then(|(key, _)| key.set_value("DisplayName", &"Modstoke Manager"))
        .map_err(|error| error.to_string())?;
    let toast = format!(
        r#"<toast launch="modstoke://show" activationType="protocol"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        escaped(title),
        escaped(text)
    );
    let send = || {
        let content = XmlDocument::new()?;
        content.LoadXml(HSTRING::from(toast))?;
        let toast = ToastNotification::CreateToastNotification(&content)?;
        ToastNotificationManager::CreateToastNotifierWithId(HSTRING::from(id))?.Show(&toast)
    };
    send().map_err(|error: windows::core::Error| error.to_string())
}

/// Shows a notification. A click on it opens the Manager through its own link.
#[tauri::command(async)]
pub fn show_notice(app: tauri::AppHandle, title: String, text: String) -> Result<(), String> {
    show(&app.config().identifier, &title, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "shows a notification for a moment"]
    fn windows_takes_a_notice() {
        let id = "com.alexcooper.openacai.modmanager.noticetest";
        show(
            id,
            "Modstoke \"test\" & <check>",
            "This goes away by itself.",
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
        let history = ToastNotificationManager::History().unwrap();
        let shown = history
            .GetHistoryWithId(HSTRING::from(id))
            .unwrap()
            .Size()
            .unwrap();
        history.ClearWithId(HSTRING::from(id)).unwrap();
        let known = format!("Software\\Classes\\AppUserModelId\\{id}");
        RegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(known)
            .unwrap();
        assert_eq!(shown, 1);
    }
}
