//! O protocolo do `claude -p --input-format stream-json --output-format stream-json` (validado em
//! `docs/swamp/SPIKE.md`). Leitura tolerante: tipo ou campo desconhecido vira `Event::Other`, nunca
//! erro, porque o Claude Code se atualiza sozinho.

use serde_json::{Value, json};

/// Versão mínima testada do Claude Code (abaixo dela a ilha pede `claude update`).
pub const MIN_CLAUDE: (u32, u32, u32) = (2, 1, 352);

/// Uma ferramenta pedida pelo modelo.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolUse {
    pub id: String,
    pub name: String,
    pub input: Value,
    /// Subagente que pediu (`None` = conversa principal).
    pub parent: Option<String>,
}

/// Pedido de aprovação (`can_use_tool`): ferramenta comum, `AskUserQuestion` ou `ExitPlanMode`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub request_id: String,
    pub tool: String,
    pub input: Value,
    pub tool_use_id: Option<String>,
    /// Regras sugeridas para "Sempre permitir" (`permission_suggestions`).
    pub suggestions: Vec<Value>,
}

/// Uma janela de limite (`rate_limit_event`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// 0 a 1.
    pub utilization: f64,
    /// Unix (s).
    pub resets_at: i64,
}

/// Um evento do stream.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `system/init`: sessão, modelo, modo e servidores MCP (nome, estado).
    Init { session_id: String, model: String, permission_mode: Option<String>, mcp: Vec<(String, String)> },
    /// Mudou o modo de permissão (`system/status`).
    Mode(String),
    /// Pedaço de texto da resposta.
    TextDelta { text: String, parent: Option<String> },
    /// O modelo está pensando (deltas de thinking).
    Thinking,
    /// Mensagem completa do assistente (texto já mostrado pelos deltas) com as ferramentas pedidas.
    Assistant { text: String, tools: Vec<ToolUse>, parent: Option<String> },
    /// Resultado de uma ferramenta.
    ToolResult { tool_use_id: String, is_error: bool, summary: String },
    /// Fim do turno.
    Result { ok: bool, interrupted: bool, session_id: String, cost_usd: f64, text: String },
    /// `can_use_tool`: a ilha mostra um cartão e responde com `allow`/`deny`.
    Ask(Ask),
    /// Resposta a um pedido nosso (`initialize`, modo, modelo, interromper).
    Reply { request_id: String, ok: bool, body: Value },
    /// Limites da assinatura (a ilha não usa; filtrado na leitura).
    RateLimit { five_hour: Option<Window>, seven_day: Option<Window> },
    /// `system/api_retry`: a API está cheia e o CLI tenta de novo.
    Retry { attempt: u32, delay_ms: u64, error: String },
    /// `compact_boundary`: a conversa foi resumida (tokens antes e depois).
    Compacted { before: u64, after: u64 },
    /// Ferramenta negada pelas regras (a ilha não usa).
    Denied { tool: String },
    /// Qualquer outra linha (tolerância a versões novas).
    Other(String),
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn window(v: Option<&Value>) -> Option<Window> {
    let v = v?;
    Some(Window { utilization: v.get("utilization")?.as_f64()?, resets_at: v.get("resetsAt").or_else(|| v.get("resets_at"))?.as_i64()? })
}

/// Lê uma linha do stdout do Claude Code. Linha inválida ou desconhecida = `Other`.
pub fn parse(line: &str) -> Event {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Event::Other(String::from("json")) };
    let kind = s(&v, "type");
    let parent = v.get("parent_tool_use_id").and_then(Value::as_str).map(str::to_string);
    match kind.as_str() {
        "system" => match s(&v, "subtype").as_str() {
            "init" => Event::Init {
                session_id: s(&v, "session_id"),
                model: s(&v, "model"),
                permission_mode: v.get("permissionMode").and_then(Value::as_str).map(str::to_string),
                mcp: v.get("mcp_servers").and_then(Value::as_array).map(|a| a.iter().map(|m| (s(m, "name"), s(m, "status"))).collect()).unwrap_or_default(),
            },
            "status" => match v.get("permissionMode").and_then(Value::as_str) {
                Some(m) => Event::Mode(m.to_string()),
                None => Event::Other(String::from("status")),
            },
            "api_retry" => Event::Retry {
                attempt: v.get("attempt").and_then(Value::as_u64).unwrap_or(0) as u32,
                delay_ms: v.get("retry_delay_ms").and_then(Value::as_u64).unwrap_or(0),
                error: s(&v, "error"),
            },
            "compact_boundary" => {
                let m = v.get("compact_metadata");
                let n = |k: &str| m.and_then(|m| m.get(k)).and_then(Value::as_u64).unwrap_or(0);
                Event::Compacted { before: n("pre_tokens"), after: n("post_tokens") }
            }
            "permission_denied" => Event::Denied { tool: s(&v, "tool_name") },
            other => Event::Other(format!("system/{other}")),
        },
        "stream_event" => {
            let e = v.get("event").unwrap_or(&Value::Null);
            let d = e.get("delta").unwrap_or(&Value::Null);
            match (s(e, "type").as_str(), s(d, "type").as_str()) {
                ("content_block_delta", "text_delta") => Event::TextDelta { text: s(d, "text"), parent },
                ("content_block_delta", "thinking_delta") => Event::Thinking,
                (t, _) => Event::Other(format!("stream/{t}")),
            }
        }
        "assistant" => {
            let blocks = v.pointer("/message/content").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            let mut text = String::new();
            let mut tools = Vec::new();
            for b in blocks {
                match s(b, "type").as_str() {
                    "text" => text.push_str(&s(b, "text")),
                    "tool_use" => tools.push(ToolUse { id: s(b, "id"), name: s(b, "name"), input: b.get("input").cloned().unwrap_or(Value::Null), parent: parent.clone() }),
                    _ => {}
                }
            }
            Event::Assistant { text, tools, parent }
        }
        "user" => {
            let blocks = v.pointer("/message/content").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            blocks
                .iter()
                .find(|b| s(b, "type") == "tool_result")
                .map(|b| {
                    let summary = match b.get("content") {
                        Some(Value::String(t)) => t.lines().next().unwrap_or_default().to_string(),
                        Some(Value::Array(a)) => a.iter().find_map(|c| c.get("text").and_then(Value::as_str)).and_then(|t| t.lines().next()).unwrap_or_default().to_string(),
                        _ => String::new(),
                    };
                    Event::ToolResult { tool_use_id: s(b, "tool_use_id"), is_error: b.get("is_error").and_then(Value::as_bool).unwrap_or(false), summary }
                })
                .unwrap_or(Event::Other(String::from("user")))
        }
        "result" => {
            let sub = s(&v, "subtype");
            Event::Result {
                ok: !v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
                interrupted: sub == "error_during_execution",
                session_id: s(&v, "session_id"),
                cost_usd: v.get("total_cost_usd").and_then(Value::as_f64).unwrap_or(0.0),
                text: s(&v, "result"),
            }
        }
        "control_request" => {
            let r = v.get("request").unwrap_or(&Value::Null);
            if s(r, "subtype") == "can_use_tool" {
                Event::Ask(Ask {
                    request_id: s(&v, "request_id"),
                    tool: s(r, "tool_name"),
                    input: r.get("input").cloned().unwrap_or(Value::Null),
                    tool_use_id: r.get("tool_use_id").and_then(Value::as_str).map(str::to_string),
                    suggestions: r.get("permission_suggestions").and_then(Value::as_array).cloned().unwrap_or_default(),
                })
            } else {
                Event::Other(format!("control/{}", s(r, "subtype")))
            }
        }
        "control_response" => {
            let r = v.get("response").unwrap_or(&Value::Null);
            Event::Reply { request_id: s(r, "request_id"), ok: s(r, "subtype") == "success", body: r.get("response").or_else(|| r.get("error")).cloned().unwrap_or(Value::Null) }
        }
        "rate_limit_event" => {
            let w = v.pointer("/rate_limit_info/unifiedWindows");
            Event::RateLimit { five_hour: window(w.and_then(|w| w.get("five_hour"))), seven_day: window(w.and_then(|w| w.get("seven_day"))) }
        }
        other => Event::Other(other.to_string()),
    }
}

/// Versão "2.1.352 (Claude Code)" → (2, 1, 352).
pub fn version(text: &str) -> Option<(u32, u32, u32)> {
    let t = text.split_whitespace().next()?;
    let mut p = t.split('.').map(|n| n.parse::<u32>().ok());
    Some((p.next()??, p.next()??, p.next()??))
}

// ---------- o que mandamos (uma linha JSON por mensagem no stdin) ----------

/// Imagem anexada (PNG/JPEG/GIF/WebP, em base64).
pub struct Image<'a> {
    pub media_type: &'a str,
    pub base64: &'a str,
}

/// Mensagem do usuário (texto e imagens em base64).
pub fn user(text: &str, images: &[Image]) -> String {
    let content = if images.is_empty() {
        json!(text)
    } else {
        let mut blocks: Vec<Value> = images.iter().map(|i| json!({"type": "image", "source": {"type": "base64", "media_type": i.media_type, "data": i.base64}})).collect();
        blocks.push(json!({"type": "text", "text": text}));
        Value::Array(blocks)
    };
    json!({"type": "user", "message": {"role": "user", "content": content}, "parent_tool_use_id": null}).to_string()
}

/// Envelope de um pedido de controle.
pub fn control(request_id: &str, request: Value) -> String {
    json!({"type": "control_request", "request_id": request_id, "request": request}).to_string()
}

/// `initialize`: comandos, modelos, versão e modo atual (sem gastar token).
pub fn initialize(id: &str) -> String {
    control(id, json!({"subtype": "initialize"}))
}

/// Interrompe o turno (o processo continua).
pub fn interrupt(id: &str) -> String {
    control(id, json!({"subtype": "interrupt"}))
}

/// `default`, `acceptEdits`, `plan` ou `auto` (o `bypassPermissions` não é oferecido).
pub fn set_mode(id: &str, mode: &str) -> String {
    control(id, json!({"subtype": "set_permission_mode", "mode": mode}))
}

/// Troca o modelo para os próximos turnos.
pub fn set_model(id: &str, model: &str) -> String {
    control(id, json!({"subtype": "set_model", "model": model}))
}

fn reply(request_id: &str, body: Value) -> String {
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": request_id, "response": body}}).to_string()
}

/// "Pode": `updated_input` é o input original (ou com as respostas); `rules` = o "Sempre permitir" (já filtrado).
pub fn allow(ask: &Ask, updated_input: Value, rules: &[Value]) -> String {
    let mut body = json!({"behavior": "allow", "updatedInput": updated_input});
    if !rules.is_empty() {
        body["updatedPermissions"] = Value::Array(rules.to_vec());
    }
    reply(&ask.request_id, body)
}

/// "Não pode", com o motivo que o modelo lê.
pub fn deny(ask: &Ask, message: &str) -> String {
    reply(&ask.request_id, json!({"behavior": "deny", "message": message}))
}

/// Resposta do `AskUserQuestion`: o input com `answers {pergunta: rótulo}` (multisseleção: rótulos com ", ").
pub fn answers(ask: &Ask, picked: &[(String, String)]) -> String {
    let mut input = ask.input.clone();
    let map: serde_json::Map<String, Value> = picked.iter().map(|(q, a)| (q.clone(), Value::String(a.clone()))).collect();
    input["answers"] = Value::Object(map);
    allow(ask, input, &[])
}

// ---------- etiqueta de humor ----------

/// Tira as etiquetas `[[humor]]` da resposta, mesmo partidas entre deltas. A do começo é o humor da
/// resposta (`mood`, mostrado no fim do turno); as do meio são reações na hora (`take_inline`). Segura no
/// máximo `HOLD` caracteres; o que não for etiqueta sai como veio.
#[derive(Debug, Default)]
pub struct MoodTag {
    buf: String,
    /// Já saiu texto visível (uma etiqueta depois disso é do meio).
    emitted: bool,
    /// O último texto que saiu terminava em espaço.
    ends_space: bool,
    /// Humor do começo da resposta.
    pub mood: Option<String>,
    inline: Vec<String>,
}

impl MoodTag {
    const HOLD: usize = 24;

    /// Etiqueta que parece de humor: curta, só letras, espaço e hífen (`[[feliz demais]]` também some do
    /// texto; vale a 1ª palavra). Lista ou código (`[[a, b]]`) fica como está.
    fn tag_like(t: &str) -> bool {
        (2..=20).contains(&t.chars().count()) && t.chars().all(|c| c.is_alphabetic() || c == '-' || c == ' ') && !t.trim().is_empty()
    }

    /// Recebe um delta e devolve o texto que já pode aparecer.
    pub fn push(&mut self, delta: &str) -> String {
        self.buf.push_str(delta);
        let mut out = String::new();
        loop {
            let Some(p) = self.buf.find("[[") else {
                // Um "[" no fim pode ser o começo de uma etiqueta: espera o próximo delta.
                let keep = usize::from(self.buf.ends_with('['));
                let cut = self.buf.len() - keep;
                out.push_str(&self.buf[..cut]);
                self.buf.drain(..cut);
                break;
            };
            out.push_str(&self.buf[..p]);
            self.buf.drain(..p);
            match self.buf.find("]]") {
                Some(end) if Self::tag_like(&self.buf[2..end]) => {
                    let tag = self.buf[2..end].to_string();
                    self.buf.drain(..end + 2);
                    if !self.emitted && out.trim().is_empty() && self.mood.is_none() {
                        self.mood = Some(tag);
                        out.clear();
                        // O texto começa logo depois da etiqueta.
                        let trimmed = self.buf.trim_start_matches([' ', '\n']).len();
                        self.buf.drain(..self.buf.len() - trimmed);
                    } else {
                        self.inline.push(tag);
                        // Sem espaço duplo onde a etiqueta estava.
                        let before_space = if out.is_empty() { self.ends_space } else { out.ends_with(' ') };
                        if before_space && self.buf.starts_with(' ') {
                            self.buf.remove(0);
                        }
                    }
                }
                Some(_) => {
                    out.push_str("[[");
                    self.buf.drain(..2);
                }
                None if self.buf.chars().count() > Self::HOLD => {
                    out.push_str("[[");
                    self.buf.drain(..2);
                }
                None => break,
            }
        }
        if !out.trim().is_empty() {
            self.emitted = true;
        }
        if !out.is_empty() {
            self.ends_space = out.ends_with(' ');
        }
        out
    }

    /// Reações do meio da resposta desde a última chamada.
    pub fn take_inline(&mut self) -> Vec<String> {
        std::mem::take(&mut self.inline)
    }

    /// Fim do texto: solta o que estiver preso.
    pub fn flush(&mut self) -> String {
        std::mem::take(&mut self.buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etiqueta_partida_entre_deltas() {
        let mut m = MoodTag::default();
        assert_eq!(m.push("[["), "");
        assert_eq!(m.push("indig"), "");
        assert_eq!(m.push("nado]]Rodei"), "Rodei");
        assert_eq!(m.push(" os testes"), " os testes");
        assert_eq!(m.mood.as_deref(), Some("indignado"));
    }

    #[test]
    fn sem_etiqueta_solta_na_hora() {
        let mut m = MoodTag::default();
        assert_eq!(m.push("Oi"), "Oi");
        assert_eq!(m.mood, None);
        let mut m = MoodTag::default();
        assert_eq!(m.push("[colchete] normal"), "[colchete] normal");
        let mut m = MoodTag::default();
        assert_eq!(m.push("[[nunca fecha e segue escrevendo"), "[[nunca fecha e segue escrevendo");
    }

    #[test]
    fn etiqueta_no_meio_vira_reacao() {
        let mut m = MoodTag::default();
        assert_eq!(m.push("[[feliz]]Rodei. "), "Rodei. ");
        assert_eq!(m.push("Mas [[sur"), "Mas ");
        assert_eq!(m.push("preso]] quebrou"), "quebrou");
        assert_eq!(m.mood.as_deref(), Some("feliz"));
        assert_eq!(m.take_inline(), vec!["surpreso".to_string()]);
        assert!(m.take_inline().is_empty());
        assert_eq!(m.push("lista [[a, b]] fica"), "lista [[a, b]] fica");
    }

    #[test]
    fn versao() {
        assert_eq!(version("2.1.352 (Claude Code)"), Some((2, 1, 352)));
        assert!(version("2.1.352 (Claude Code)").unwrap() >= MIN_CLAUDE);
        assert_eq!(version("x"), None);
    }

    #[test]
    fn resposta_da_pergunta_e_sempre_permitir() {
        let ask = Ask { request_id: "r1".into(), tool: "AskUserQuestion".into(), input: json!({"questions": [{"question": "Cor?"}]}), tool_use_id: None, suggestions: vec![json!({"type": "addRules"})] };
        let v: Value = serde_json::from_str(&answers(&ask, &[("Cor?".into(), "Verde".into())])).unwrap();
        assert_eq!(v["response"]["response"]["updatedInput"]["answers"]["Cor?"], "Verde");
        assert!(v["response"]["response"].get("updatedPermissions").is_none());
        let v: Value = serde_json::from_str(&allow(&ask, ask.input.clone(), &ask.suggestions)).unwrap();
        assert_eq!(v["response"]["response"]["updatedPermissions"][0]["type"], "addRules");
    }
}
