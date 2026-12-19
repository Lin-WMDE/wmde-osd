use i18n_embed::DesktopLanguageRequester;
use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use rust_embed::RustEmbed;
use std::sync::LazyLock;

mod components;
mod config;
pub mod cosmic_session;
pub mod session_manager;
mod subscriptions;

pub static LANG_LOADER: LazyLock<FluentLanguageLoader> =
    LazyLock::new(|| fluent_language_loader!());

/// WMDE: the gettext domain that translates the layout names of xkeyboard-config.
const XKB_TEXT_DOMAIN: &str = "xkeyboard-config";

/// WMDE: the gettext domain of the prompts of Linux-PAM modules.
const PAM_TEXT_DOMAIN: &str = "Linux-PAM";

#[derive(RustEmbed)]
#[folder = "i18n"]
struct Localizations;

#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {{
        i18n_embed_fl::fl!($crate::LANG_LOADER, $message_id)
    }};

    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::LANG_LOADER, $message_id, $($args), *)
    }};
}

fn main() {
    let requested_languages = DesktopLanguageRequester::requested_languages();
    i18n_embed::select(&*LANG_LOADER, &Localizations, &requested_languages)
        .expect("Failed to load languages");

    env_logger::init();
    bind_catalogs();
    components::app::main().unwrap();
}

/// WMDE: the strings come out of the catalogs as UTF-8 whatever the character type of the
/// process, so Cyrillic is never transliterated.
fn bind_catalogs() {
    for domain in [XKB_TEXT_DOMAIN, PAM_TEXT_DOMAIN] {
        if let Err(why) = gettextrs::bind_textdomain_codeset(domain, "UTF-8") {
            log::warn!("could not set the codeset of {domain}: {why}");
        }
    }
}

/// WMDE: a layout description in the language of the session. xkeyboard-config names layouts
/// in English and ships a gettext catalog for them, the one the keyboard page of Settings
/// reads.
pub fn layout_description(description: &str) -> String {
    translate(XKB_TEXT_DOMAIN, description)
}

/// WMDE: a PAM prompt in the language of the session. polkit-agent-helper-1 never sets a
/// locale, so Linux-PAM modules prompt in English whatever the locale of the system; the prompt
/// is looked up in their catalog here. The helper line arrives trimmed, without the trailing
/// space the catalog keys carry (`"Password: "`), so the key is tried with it too. A prompt the
/// catalog does not know stays as it came.
pub fn pam_prompt(prompt: &str) -> String {
    for key in [prompt.to_owned(), format!("{prompt} ")] {
        let translated = translate(PAM_TEXT_DOMAIN, &key);
        if translated != key {
            return translated.trim_end().to_owned();
        }
    }
    prompt.to_owned()
}

/// WMDE: `msgid` of the gettext `domain` in the language of the session. The catalog is read
/// under a locale set for this call only: a process-wide setlocale would also turn glibc's own
/// messages, such as the errors in the log, into Ukrainian.
fn translate(domain: &str, msgid: &str) -> String {
    // gettext answers an empty msgid with the catalog header, and gettextrs panics on a NUL.
    if msgid.trim().is_empty() || msgid.contains('\0') {
        return msgid.to_owned();
    }
    // SAFETY: the locale object is created from the environment, installed for this thread
    // only, and the previous locale is restored before the object is freed.
    unsafe {
        let locale = libc::newlocale(
            libc::LC_MESSAGES_MASK | libc::LC_CTYPE_MASK,
            c"".as_ptr(),
            std::ptr::null_mut(),
        );
        if locale.is_null() {
            return msgid.to_owned();
        }
        let previous = libc::uselocale(locale);
        let translated = gettextrs::dgettext(domain, msgid);
        libc::uselocale(previous);
        libc::freelocale(locale);
        translated
    }
}
