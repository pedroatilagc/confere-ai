use keyring::{Entry, Error};

#[cfg(windows)]
const SERVICE: &str = "com.confereai.app";
#[cfg(not(windows))]
const SERVICE: &str = "io.github.pedroatilagc.confereai";
const BOT_TOKEN: &str = "telegram_bot_token";
const OPENROUTER_KEY: &str = "openrouter_api_key";
const STT_KEY: &str = "stt_api_key";
const NO_VAULT: &str = "Não encontrei um cofre de senhas (Secret Service). Instale o GNOME Keyring ou o KWallet, entre de novo na sua conta e tente outra vez.";
const LOCKED_VAULT: &str =
    "O cofre de senhas do sistema está bloqueado. Desbloqueie e tente de novo.";

fn entry_for(name: &str) -> Result<Entry, String> {
    Entry::new(SERVICE, name).map_err(message)
}

fn entry() -> Result<Entry, String> {
    entry_for(BOT_TOKEN)
}

fn message(error: Error) -> String {
    if cfg!(target_os = "linux") {
        linux_message(&error).map_or_else(|| error.to_string(), String::from)
    } else {
        error.to_string()
    }
}

fn linux_message(error: &Error) -> Option<&'static str> {
    match error {
        Error::PlatformFailure(_) => Some(NO_VAULT),
        Error::NoStorageAccess(_) => Some(LOCKED_VAULT),
        _ => None,
    }
}

fn read(name: &str) -> Option<String> {
    entry_for(name)
        .ok()?
        .get_password()
        .ok()
        .filter(|t| !t.is_empty())
}

fn has(name: &str) -> Result<bool, String> {
    match entry_for(name)?.get_password() {
        Ok(value) => Ok(!value.is_empty()),
        Err(Error::NoEntry) => Ok(false),
        Err(e) => Err(message(e)),
    }
}

fn delete(name: &str) -> Result<(), String> {
    match entry_for(name)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(message(e)),
    }
}

pub fn bot_token() -> Option<String> {
    read(BOT_TOKEN)
}

pub fn openrouter_key() -> Option<String> {
    read(OPENROUTER_KEY)
}

pub fn stt_key() -> Option<String> {
    read(STT_KEY)
}

// Não existe comando que devolva o token ao JavaScript: ele só sai do cofre dentro do Rust.
#[tauri::command(async)]
pub fn set_bot_token(token: String) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("token vazio".into());
    }
    entry()?.set_password(token).map_err(message)
}

#[tauri::command(async)]
pub fn clear_bot_token() -> Result<(), String> {
    delete(BOT_TOKEN)
}

#[tauri::command(async)]
pub fn has_bot_token() -> Result<bool, String> {
    has(BOT_TOKEN)
}

#[tauri::command(async)]
pub fn set_openrouter_key(key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("chave vazia".into());
    }
    entry_for(OPENROUTER_KEY)?
        .set_password(key)
        .map_err(message)
}

#[tauri::command(async)]
pub fn clear_openrouter_key() -> Result<(), String> {
    delete(OPENROUTER_KEY)
}

#[tauri::command(async)]
pub fn has_openrouter_key() -> Result<bool, String> {
    has(OPENROUTER_KEY)
}

#[tauri::command(async)]
pub fn set_stt_key(key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("chave vazia".into());
    }
    entry_for(STT_KEY)?.set_password(key).map_err(message)
}

#[tauri::command(async)]
pub fn clear_stt_key() -> Result<(), String> {
    delete(STT_KEY)
}

#[tauri::command(async)]
pub fn has_stt_key() -> Result<bool, String> {
    has(STT_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cofre_ausente_ou_bloqueado_tem_mensagem_clara() {
        let cause = || Box::new(std::io::Error::other("dbus"));
        assert_eq!(
            linux_message(&Error::PlatformFailure(cause())),
            Some(NO_VAULT)
        );
        assert_eq!(
            linux_message(&Error::NoStorageAccess(cause())),
            Some(LOCKED_VAULT)
        );
        assert_eq!(linux_message(&Error::NoEntry), None);
    }
}
