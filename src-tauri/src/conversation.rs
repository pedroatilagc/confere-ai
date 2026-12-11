use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::llm::ChatMessage;

pub const MAX_MESSAGES: usize = 12;
pub const TTL: Duration = Duration::from_secs(2 * 60 * 60);

struct Thread {
    messages: VecDeque<ChatMessage>,
    last: Instant,
}

#[derive(Default)]
pub struct Conversations {
    chats: Mutex<HashMap<String, Thread>>,
}

impl Conversations {
    pub fn history(&self, chat: &str, now: Instant) -> Vec<ChatMessage> {
        let mut chats = self.chats.lock().unwrap();
        match chats.get(chat) {
            Some(t) if now.duration_since(t.last) < TTL => t.messages.iter().cloned().collect(),
            Some(_) => {
                chats.remove(chat);
                vec![]
            }
            None => vec![],
        }
    }

    pub fn push(&self, chat: &str, messages: impl IntoIterator<Item = ChatMessage>, now: Instant) {
        let mut chats = self.chats.lock().unwrap();
        let thread = chats.entry(chat.to_string()).or_insert_with(|| Thread {
            messages: VecDeque::new(),
            last: now,
        });
        if now.duration_since(thread.last) >= TTL {
            thread.messages.clear();
        }
        thread.messages.extend(messages);
        while thread.messages.len() > MAX_MESSAGES {
            thread.messages.pop_front();
        }
        thread.last = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(msgs: &[ChatMessage]) -> Vec<String> {
        msgs.iter().map(|m| m.content.clone().unwrap()).collect()
    }

    #[test]
    fn guarda_e_devolve_na_ordem() {
        let c = Conversations::default();
        let t0 = Instant::now();
        c.push(
            "1",
            [
                ChatMessage::assistant("ritual"),
                ChatMessage::user("só a primeira"),
            ],
            t0,
        );
        assert_eq!(texts(&c.history("1", t0)), ["ritual", "só a primeira"]);
        assert!(c.history("outro", t0).is_empty());
    }

    #[test]
    fn expira_depois_de_duas_horas_sem_mensagens() {
        let c = Conversations::default();
        let t0 = Instant::now();
        c.push("1", [ChatMessage::assistant("ritual")], t0);
        assert_eq!(c.history("1", t0 + TTL - Duration::from_secs(1)).len(), 1);
        assert!(c.history("1", t0 + TTL).is_empty());
    }

    #[test]
    fn mensagem_nova_renova_o_prazo_e_historico_velho_e_descartado() {
        let c = Conversations::default();
        let t0 = Instant::now();
        c.push("1", [ChatMessage::assistant("a")], t0);
        c.push(
            "1",
            [ChatMessage::user("b")],
            t0 + Duration::from_secs(3600),
        );
        assert_eq!(c.history("1", t0 + TTL + Duration::from_secs(60)).len(), 2);

        c.push("1", [ChatMessage::user("c")], t0 + TTL * 3);
        assert_eq!(texts(&c.history("1", t0 + TTL * 3)), ["c"]);
    }

    #[test]
    fn limita_o_numero_de_mensagens() {
        let c = Conversations::default();
        let t0 = Instant::now();
        c.push("1", (0..20).map(|i| ChatMessage::user(i.to_string())), t0);
        let h = c.history("1", t0);
        assert_eq!(h.len(), MAX_MESSAGES);
        assert_eq!(h[0].content.as_deref(), Some("8"));
        assert_eq!(h[MAX_MESSAGES - 1].content.as_deref(), Some("19"));
    }
}
