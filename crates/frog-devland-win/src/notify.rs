//! Notificações nativas do Windows (toast) para app fora da Store: registra um AppUserModelID em
//! `HKCU\Software\Classes\AppUserModelId\<id>` (nome de exibição) e envia pelo WinRT
//! `ToastNotificationManager`. Respeita "Não perturbe"/jogo em tela cheia (é o Windows que decide).
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegSetValueExW};
use windows::core::HSTRING;

/// AppUserModelID do Frog Devland (com o sufixo da instância de teste: ver [`crate::app::aumid`]).
fn aumid() -> &'static str {
    crate::app::aumid()
}

/// Registra o AUMID (nome `app::display_name`) e o associa a este processo. Uma vez no início.
pub fn register() -> windows::core::Result<()> {
    let path = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{}", aumid()));
    let mut k = HKEY::default();
    // SAFETY: cria/abre a chave do usuário; `k` fechado no fim; nome e dados vivos durante as chamadas.
    unsafe {
        if RegCreateKeyExW(HKEY_CURRENT_USER, &path, None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None) != ERROR_SUCCESS {
            return Err(windows::core::Error::from_thread());
        }
        let name: Vec<u16> = crate::app::display_name().encode_utf16().chain(Some(0)).collect();
        let bytes = std::slice::from_raw_parts(name.as_ptr().cast::<u8>(), name.len() * 2);
        let r = RegSetValueExW(k, &HSTRING::from("DisplayName"), Some(0), REG_SZ, Some(bytes));
        let _ = RegCloseKey(k);
        r.ok()?;
        windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(aumid()))
    }
}

/// Escapa texto para XML.
fn esc(s: &str) -> String {
    s.chars()
        .take(200)
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&apos;".to_owned(),
            c if c.is_control() => " ".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

/// XML do toast (título + texto). Puro.
pub fn toast_xml(title: &str, body: &str) -> String {
    format!(r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#, esc(title), esc(body))
}

/// Mostra um toast. Bloqueia (WinRT): chamar fora da UI, numa thread com COM inicializado.
pub fn show(title: &str, body: &str) -> windows::core::Result<()> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(toast_xml(title, body)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(aumid()))?.Show(&toast)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_is_escaped() {
        let x = toast_xml("api <caiu>", "a & b");
        assert!(x.contains("api &lt;caiu&gt;") && x.contains("a &amp; b"));
    }
}
