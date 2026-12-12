use keyring::Entry;

const SERVICE: &str = "com.confereai.app";
const BOT_TOKEN: &str = "telegram_bot_token";
const OPENROUTER_KEY: &str = "openrouter_api_key";
const STT_KEY: &str = "stt_api_key";

fn entry_for(name: &str) -> Result<Entry, String> {
    Entry::new(SERVICE, name).map_err(|e| e.to_string())
}

fn entry() -> Result<Entry, String> {
    entry_for(BOT_TOKEN)
}

fn read(name: &str) -> Option<String> {
    entry_for(name)
        .ok()?
        .get_password()
        .ok()
        .filter(|t| !t.is_empty())
}

fn delete(name: &str) -> Result<(), String> {
    match entry_for(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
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
#[tauri::command]
pub fn set_bot_token(token: String) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("token vazio".into());
    }
    entry()?.set_password(token).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_bot_token() -> Result<(), String> {
    delete(BOT_TOKEN)
}

#[tauri::command]
pub fn has_bot_token() -> bool {
    bot_token().is_some()
}

#[tauri::command]
pub fn set_openrouter_key(key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("chave vazia".into());
    }
    entry_for(OPENROUTER_KEY)?
        .set_password(key)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_openrouter_key() -> Result<(), String> {
    delete(OPENROUTER_KEY)
}

#[tauri::command]
pub fn has_openrouter_key() -> bool {
    openrouter_key().is_some()
}

#[tauri::command]
pub fn set_stt_key(key: String) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("chave vazia".into());
    }
    entry_for(STT_KEY)?
        .set_password(key)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_stt_key() -> Result<(), String> {
    delete(STT_KEY)
}

#[tauri::command]
pub fn has_stt_key() -> bool {
    stt_key().is_some()
}
