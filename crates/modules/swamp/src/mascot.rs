//! A máquina de estados do Wooglet (contrato: `docs/swamp/BIBLIA.md`). Pura: o relógio entra por
//! parâmetro (ms) e a saída é a animação/quadro atual e o **próximo prazo**. Sem prazo, nada roda
//! (ADR 0004: timer por deadline, nunca polling).

/// O que o assistente está fazendo (vem da sessão).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    /// O usuário digitando.
    Listening,
    /// Esperando a 1ª resposta.
    Thinking,
    Tool(Tool),
    /// Chegando texto da resposta.
    Talking,
    /// Pedido de aprovação, pergunta ou plano esperando o usuário.
    Approval,
    /// Compactação ou diário.
    Saving,
    Error,
    Sleeping,
}

/// O acessório de cada ferramenta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Ler e buscar (Read, Grep, Glob, LS, MCP de leitura).
    Read,
    /// Editar e escrever.
    Edit,
    /// Bash, PowerShell e afins.
    Command,
    /// WebFetch e WebSearch.
    Web,
}

impl Tool {
    /// Classifica pelo nome da ferramenta do Claude Code.
    pub fn of(name: &str) -> Tool {
        match name {
            "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => Tool::Edit,
            "Bash" | "PowerShell" | "BashOutput" | "KillShell" | "Monitor" => Tool::Command,
            "WebFetch" | "WebSearch" => Tool::Web,
            _ => Tool::Read,
        }
    }
}

/// As 13 emoções da etiqueta `[[nome]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Neutro,
    Feliz,
    Bravinho,
    Indignado,
    Surpreso,
    Envergonhado,
    Preocupado,
    Triste,
    Orgulhoso,
    Confuso,
    Apaixonado,
    Cunt,
    /// Gargalhada (a animação `rindo`, em loop enquanto dura).
    Rindo,
}

impl Mood {
    /// Todos os humores (etiquetas aceitas).
    pub const ALL: [Mood; 13] = [
        Mood::Neutro,
        Mood::Feliz,
        Mood::Bravinho,
        Mood::Indignado,
        Mood::Surpreso,
        Mood::Envergonhado,
        Mood::Preocupado,
        Mood::Triste,
        Mood::Orgulhoso,
        Mood::Confuso,
        Mood::Apaixonado,
        Mood::Cunt,
        Mood::Rindo,
    ];

    /// Nome da etiqueta e da animação.
    pub fn name(self) -> &'static str {
        match self {
            Mood::Neutro => "neutro",
            Mood::Feliz => "feliz",
            Mood::Bravinho => "bravinho",
            Mood::Indignado => "indignado",
            Mood::Surpreso => "surpreso",
            Mood::Envergonhado => "envergonhado",
            Mood::Preocupado => "preocupado",
            Mood::Triste => "triste",
            Mood::Orgulhoso => "orgulhoso",
            Mood::Confuso => "confuso",
            Mood::Apaixonado => "apaixonado",
            Mood::Cunt => "cunt",
            Mood::Rindo => "rindo",
        }
    }

    /// Etiqueta desconhecida = `None` (a UI usa neutro).
    pub fn parse(tag: &str) -> Option<Mood> {
        let t = tag.split_whitespace().next().unwrap_or_default().to_lowercase();
        Mood::ALL.into_iter().find(|m| m.name() == t)
    }
}

/// Duração de cada quadro de uma animação: o que a máquina precisa saber do sprite.
pub trait Timeline {
    /// Durações (ms) dos quadros e se repete; `None` se a animação não existe.
    fn frames(&self, anim: &str) -> Option<(&[u32], bool)>;
}

/// Prioridade (maior corta a atual). BIBLIA: erro > aprovação > ouvindo > ferramenta > falando >
/// pensando > guardando > ocioso > dormindo.
fn priority(a: Activity) -> u8 {
    match a {
        Activity::Error => 8,
        Activity::Approval => 7,
        Activity::Listening => 6,
        Activity::Tool(_) => 5,
        Activity::Talking => 4,
        Activity::Thinking => 3,
        Activity::Saving => 2,
        Activity::Idle => 1,
        Activity::Sleeping => 0,
    }
}

/// Quanto uma expressão fica na tela depois da resposta.
const MOOD_HOLD: u64 = 3_000;
/// Uma reação no meio (etiqueta, teste, erro) fica isto na tela.
const EMOTE_HOLD: u64 = 1_800;
/// O carinho (corações) dura isto.
const PET_HOLD: u64 = 2_650;
/// Quadro do `acordando` em que o pulo já pousou: daqui em diante o rabo (neutro, feliz) pode ser cortado.
const WAKE_LANDED: usize = 11;
/// Quadros do carinho com coração no ar (não se cortam, e um clique a mais só estende).
const PET_HEARTS: usize = 8;
/// Quadro do `indo-dormir` em que os olhos voltam à tona (símbolo): voltar daqui pula para o "hã?" do acordar.
const DIVE_SURFACED: usize = 15;
/// Quadro do `acordando` com o olhar para a folha (o "hã?").
const WAKE_LOOK: usize = 4;
/// No movimento reduzido, o "terminou" fica isto antes do ocioso.
const REDUCED_DONE: u64 = 1_500;
/// Sem tecla por este tempo, "ouvindo" volta ao ocioso.
const LISTEN_HOLD: u64 = 4_000;
/// Turno a partir do qual o "terminou" é o longo (pulinho).
const LONG_TURN: u64 = 20_000;
/// Ocioso: raras só depois disto sem atividade…
const RARE_AFTER: u64 = 20_000;
/// Ocioso (ms, mín. e máx. sorteados): piscar, olhar de lado, a 1ª rara (depois de `RARE_AFTER`) e as seguintes.
const BLINK_EVERY: (u64, u64) = (2_500, 6_000);
const LOOK_EVERY: (u64, u64) = (10_000, 25_000);
const RARE_FIRST: (u64, u64) = (15_000, 45_000);
const RARE_EVERY: (u64, u64) = (35_000, 90_000);
/// …olhar de lado só antes disto…
const LOOK_UNTIL: u64 = 6 * 60_000;
/// …e parado de vez depois disto.
const STILL_AFTER: u64 = 10 * 60_000;
/// Loops param numa pose depois deste tempo na tela (sem timer eterno; BIBLIA › Decaimento).
const LOOP_DECAY: u64 = 60_000;
/// Dormindo anima mais tempo (a cena da noite), depois fica parado.
const SLEEP_DECAY: u64 = 10 * 60_000;
const RARES: [&str; 5] = ["mosca", "ribbit", "bolha", "cocar-olho", "espreguicar"];

/// Pose parada de cada animação no movimento reduzido (índice do quadro).
fn still_frame(anim: &str) -> usize {
    match anim {
        "pensando" | "guardando" => 2,
        "terminou" => 4,
        "aprovacao" | "erro" => 1,
        // O carinho parado mostra os corações (o sinal pedido), não a pose final sem eles.
        "carinho" => 4,
        _ => 0,
    }
}

/// O que está tocando.
#[derive(Debug, Clone, PartialEq)]
struct Playing {
    anim: &'static str,
    frame: usize,
    /// Fim do quadro atual (`None` = parado).
    until: Option<u64>,
}

/// Passo do ocioso: piscar, olhar ou rara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Idle {
    Open,
    Blink { second: bool },
    BlinkGap,
    Look,
    LookBlink,
}

/// O Wooglet.
pub struct Mascot {
    activity: Activity,
    /// Tocando uma sequência de uma vez só (expressão, terminou, rara, pulo); depois volta à atividade.
    oneshot: bool,
    play: Playing,
    idle: Idle,
    reduced: bool,
    rng: u64,
    /// Último sinal de vida (tecla, mensagem, evento da sessão).
    active_at: u64,
    next_look: u64,
    next_rare: u64,
    last_rare: Option<&'static str>,
    turn_started: u64,
    mood: Mood,
    /// Quando a animação atual começou (para o decaimento dos loops).
    entered_at: u64,
    /// Até quando o "ouvindo" vale (a última tecla + `LISTEN_HOLD`).
    listen_until: u64,
    /// O susto do erro já tocou (voltar ao erro depois de uma reação não repete o susto).
    err_shown: bool,
    /// Fim de uma reação (expressão, carinho): até lá ela segura; depois volta à atividade.
    hold_end: Option<u64>,
    /// Reação que chegou durante uma transição (acordar, ir dormir): toca quando ela acabar.
    pending: Option<(&'static str, u64)>,
}

impl Mascot {
    /// Sapo no ocioso; `seed` sorteia piscadas e raras (fixa nos testes).
    pub fn new(now: u64, seed: u64) -> Self {
        let mut m = Mascot {
            activity: Activity::Idle,
            oneshot: false,
            play: Playing { anim: "eye-open", frame: 0, until: None },
            idle: Idle::Open,
            reduced: false,
            rng: seed | 1,
            active_at: now,
            next_look: 0,
            next_rare: 0,
            last_rare: None,
            turn_started: now,
            mood: Mood::Neutro,
            entered_at: now,
            listen_until: 0,
            err_shown: false,
            hold_end: None,
            pending: None,
        };
        m.next_look = now + m.between(LOOK_EVERY.0, LOOK_EVERY.1);
        m.next_rare = now + RARE_AFTER + m.between(RARE_FIRST.0, RARE_FIRST.1);
        m.enter_idle(now);
        m
    }

    /// Animação e quadro a desenhar.
    pub fn frame(&self) -> (&'static str, usize) {
        (self.play.anim, self.play.frame)
    }

    /// Quando acordar de novo (`None` = nada a fazer até o próximo evento).
    pub fn deadline(&self) -> Option<u64> {
        match (self.play.until, self.hold_end) {
            (Some(u), Some(h)) => Some(u.min(h)),
            (u, h) => u.or(h),
        }
    }

    /// Tocando acordar ou ir dormir (não se corta: o resto espera). O rabo do acordar (depois do pouso) e o
    /// 1º quadro do ir dormir (ainda na folha) podem ser cortados.
    fn in_transition(&self) -> bool {
        self.oneshot && match self.play.anim {
            "acordando" => self.play.frame < WAKE_LANDED,
            "indo-dormir" => self.play.frame > 0,
            _ => false,
        }
    }

    /// Corações no ar: o carinho só é cortado por aprovação ou erro.
    fn petting(&self) -> bool {
        self.oneshot && self.play.anim == "carinho" && self.play.frame < PET_HEARTS
    }

    /// Reação na hora (etiqueta no meio da resposta, teste que passou, erro…): a expressão segura `hold`
    /// e o sapo volta ao que fazia. Dormindo, nada; no meio de uma transição, espera ela acabar.
    pub fn emote(&mut self, m: Mood, now: u64, tl: &impl Timeline) {
        self.react(m.name(), EMOTE_HOLD, now, tl);
    }

    /// Carinho (clique no sapo): corações e carinha feliz.
    pub fn pet(&mut self, now: u64, tl: &impl Timeline) {
        // Outro clique com corações no ar: estende, sem recomeçar (nem apagar os corações).
        if self.petting() {
            self.touch(now);
            self.hold_end = self.hold_end.map(|h| h.max(now + 1_300));
            return;
        }
        self.react("carinho", PET_HOLD, now, tl);
    }

    fn react(&mut self, anim: &'static str, hold: u64, now: u64, tl: &impl Timeline) {
        if self.activity == Activity::Sleeping && !self.in_transition() {
            return;
        }
        self.touch(now);
        // Transição ou corações no ar: a reação espera e toca logo depois.
        if self.in_transition() || self.petting() {
            self.pending = Some((anim, hold));
            return;
        }
        self.run(anim, now, tl);
        self.hold_end = Some(now + hold);
    }

    /// A atividade atual.
    pub fn activity(&self) -> Activity {
        self.activity
    }

    /// Movimento reduzido (animações do Windows desligadas): poses paradas, troca seca. Só age se mudou.
    pub fn set_reduced(&mut self, on: bool, now: u64, tl: &impl Timeline) {
        if on == self.reduced {
            return;
        }
        self.reduced = on;
        // A reação em curso continua (com o mesmo prazo); nada pendente nem prazo velho sobra.
        let r = self.hold_end.filter(|_| self.oneshot && self.play.anim != "eye-closed").map(|h| (self.play.anim, h));
        self.pending = None;
        self.enter_activity(now, tl);
        self.hold_end = None;
        if let Some((a, h)) = r {
            self.run(a, now, tl);
            self.hold_end = Some(h.max(now + 1));
        }
    }

    /// Sinal de vida do usuário (tecla, clique): adia o sono e o decaimento do ocioso.
    pub fn touch(&mut self, now: u64) {
        self.active_at = now;
        self.next_rare = self.next_rare.max(now + RARE_AFTER);
    }

    /// Muda a atividade. Maior prioridade corta na hora; menor ou igual espera o quadro atual.
    pub fn set_activity(&mut self, a: Activity, now: u64, tl: &impl Timeline) {
        if a == Activity::Listening {
            self.listen_until = now + LISTEN_HOLD;
        }
        if a == self.activity {
            // Digitando de novo: segue ouvindo um pouco mais.
            if a == Activity::Listening && self.play.anim == "ouvindo" && !self.oneshot {
                self.touch(now);
                self.play.until = Some(self.listen_until);
            }
            return;
        }
        let was = self.activity;
        self.activity = a;
        self.touch(now);
        if matches!(a, Activity::Thinking) && !matches!(was, Activity::Tool(_) | Activity::Talking) {
            self.turn_started = now;
        }
        // Ainda na folha (1º quadro do ir dormir): desiste de dormir, sem pulo.
        if self.oneshot && self.play.anim == "indo-dormir" && self.play.frame == 0 && a != Activity::Sleeping {
            self.oneshot = false;
            self.enter_activity(now, tl);
            return;
        }
        // Acordar e ir dormir tocam inteiros, e o carinho não perde os corações: a atividade nova só entra
        // quando acabam (aprovação e erro cortam o carinho).
        if self.in_transition() || (self.petting() && priority(a) < 7) {
            return;
        }
        let cut = priority(a) > priority(was) || !self.oneshot || self.play.until.is_none();
        if cut {
            self.hold_end = None;
        }
        match (was, a) {
            (Activity::Sleeping, _) => self.run("acordando", now, tl),
            (_, Activity::Sleeping) => self.run("indo-dormir", now, tl),
            _ if cut => self.enter_activity(now, tl),
            _ => {}
        }
        self.err_shown = self.activity == Activity::Error;
    }

    /// Etiqueta de humor da resposta (guardada para o fim do turno).
    pub fn set_mood(&mut self, m: Mood) {
        self.mood = m;
    }

    /// Fim do turno: "terminou" (longo ou curto) e depois a expressão da resposta.
    pub fn finish(&mut self, now: u64, tl: &impl Timeline) {
        self.activity = Activity::Idle;
        self.touch(now);
        let long = now.saturating_sub(self.turn_started) >= LONG_TURN;
        let anim = match self.mood {
            Mood::Neutro if long => "terminou",
            Mood::Neutro => "terminou-curto",
            m => m.name(),
        };
        self.mood = Mood::Neutro;
        let done = anim.starts_with("terminou");
        // Corações no ar: o carinho já termina feliz; a expressão da resposta (se houver) vem depois dele.
        if self.petting() {
            if !done {
                self.pending = Some((anim, MOOD_HOLD));
            }
            return;
        }
        if self.in_transition() {
            self.pending = Some((anim, MOOD_HOLD));
            return;
        }
        self.run(anim, now, tl);
        if !done {
            // A expressão (pose ou o loop do rindo) fica MOOD_HOLD na tela.
            self.hold_end = Some(now + MOOD_HOLD);
        } else if self.reduced {
            // Parado, o "terminou" não fica para sempre.
            self.hold_end = Some(now + REDUCED_DONE);
        }
    }

    /// Avança se o prazo chegou. Devolve se o quadro mudou (a UI redesenha só então).
    pub fn tick(&mut self, now: u64, tl: &impl Timeline) -> bool {
        let before = self.play.clone();
        // Fim de uma reação: volta ao que fazia.
        if self.hold_end.is_some_and(|h| now >= h) {
            self.hold_end = None;
            if self.reduced {
                self.oneshot = false;
                self.enter_activity(now, tl);
            } else {
                // Uma piscada esconde a troca de feições (como o piscar do ocioso).
                self.oneshot = true;
                self.play = Playing { anim: "eye-closed", frame: 0, until: Some(now + 110) };
            }
            return self.play != before;
        }
        let Some(until) = self.play.until else { return false };
        if now < until {
            return false;
        }
        // Parou de digitar: volta ao ocioso.
        if self.activity == Activity::Listening && self.play.anim == "ouvindo" && !self.oneshot {
            self.activity = Activity::Idle;
            self.enter_idle(now);
            return self.play != before;
        }
        if self.idle_step(now, tl) {
            return self.play != before;
        }
        let Some((durs, looped)) = tl.frames(self.play.anim) else {
            self.enter_activity(now, tl);
            return self.play != before;
        };
        if self.play.anim == "acordando" && self.play.frame + 1 == WAKE_LANDED && self.activity == Activity::Sleeping {
            // Mandaram dormir enquanto acordava: do pouso, o mergulho inteiro (nada de teletransporte).
            self.run("indo-dormir", now, tl);
        } else if self.play.anim == "indo-dormir" && self.play.frame + 1 == DIVE_SURFACED && self.activity != Activity::Sleeping && durs.len() > DIVE_SURFACED {
            // Chamaram de volta logo depois do mergulho: os olhos já na tona vão direto ao "hã?" do acordar.
            self.run("acordando", now, tl);
            if let Some((d, _)) = tl.frames("acordando").filter(|(d, _)| d.len() > WAKE_LOOK) {
                self.play.frame = WAKE_LOOK;
                self.play.until = Some(now + u64::from(d[WAKE_LOOK]));
            }
        } else if self.play.anim == "acordando" && self.play.frame + 1 == WAKE_LANDED && (!matches!(self.activity, Activity::Idle | Activity::Listening) || self.pending.is_some()) {
            // Pousou e já tem algo esperando (mais que só ouvir): o rabo do acordar sai.
            self.oneshot = false;
            match self.pending.take() {
                Some((anim, hold)) => {
                    self.run(anim, now, tl);
                    self.hold_end = Some(now + hold);
                }
                None => self.enter_activity(now, tl),
            }
        } else if self.play.frame + 1 < durs.len() {
            self.play.frame += 1;
            self.play.until = Some(now + u64::from(durs[self.play.frame]));
        } else if looped {
            let decay = if self.play.anim == "dormindo" { SLEEP_DECAY } else { LOOP_DECAY };
            if now.saturating_sub(self.entered_at) >= decay {
                // Decaimento: pose parada até o próximo evento.
                let f = still_frame(self.play.anim).min(durs.len() - 1);
                self.play = Playing { anim: self.play.anim, frame: f, until: None };
            } else {
                self.play.frame = 0;
                self.play.until = Some(now + u64::from(durs[0]));
            }
        } else if self.activity == Activity::Error && self.play.anim == "erro" {
            // O erro segura o último quadro (não recomeça).
            self.play.until = None;
        } else if self.hold_end.is_some() {
            // Reação de pose: segura o último quadro até o fim dela.
            self.play.until = self.hold_end;
        } else {
            // Fim de uma sequência de uma vez: a transição que faltou, a reação que esperava, ou a atividade.
            let ended = self.play.anim;
            self.oneshot = false;
            match (ended, self.activity) {
                ("indo-dormir", a) if a != Activity::Sleeping => self.run("acordando", now, tl),
                // Mandaram dormir no meio de outra coisa (carinho, reação): o mergulho inteiro, sem teletransporte.
                (e, Activity::Sleeping) if e != "indo-dormir" => self.run("indo-dormir", now, tl),
                _ => match self.pending.take() {
                    Some((anim, hold)) if self.activity != Activity::Sleeping => {
                        self.run(anim, now, tl);
                        self.hold_end = Some(now + hold);
                    }
                    _ => self.enter_activity(now, tl),
                },
            }
        }
        self.play != before
    }

    // ---------- internos ----------

    fn between(&mut self, lo: u64, hi: u64) -> u64 {
        // xorshift64: determinístico com a semente (testes), barato.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        lo + self.rng % (hi - lo).max(1)
    }

    fn chance(&mut self, pct: u64) -> bool {
        self.between(0, 100) < pct
    }

    /// Animação de cada atividade.
    fn activity_anim(&self) -> &'static str {
        match self.activity {
            Activity::Idle => "eye-open",
            Activity::Listening => "ouvindo",
            Activity::Thinking => "pensando",
            Activity::Tool(Tool::Read) => "lupa",
            Activity::Tool(Tool::Edit) => "lapis",
            Activity::Tool(Tool::Command) => "terminal",
            Activity::Tool(Tool::Web) => "web",
            Activity::Talking => "falando",
            Activity::Approval => "aprovacao",
            Activity::Saving => "guardando",
            Activity::Error => "erro",
            Activity::Sleeping => "dormindo",
        }
    }

    fn enter_activity(&mut self, now: u64, tl: &impl Timeline) {
        self.oneshot = false;
        // "Ouvindo" só enquanto vale a última tecla (depois de um carinho, não volta sem ninguém digitar).
        if self.activity == Activity::Listening && now >= self.listen_until {
            self.activity = Activity::Idle;
        }
        if self.activity == Activity::Idle {
            self.enter_idle(now);
        } else if self.activity == Activity::Error && self.err_shown {
            // Voltando ao erro (depois de uma reação): a pose parada, sem repetir o susto.
            let last = tl.frames("erro").map_or(0, |(d, _)| d.len().saturating_sub(1));
            self.play = Playing { anim: "erro", frame: last, until: None };
        } else {
            let a = self.activity_anim();
            self.start(a, now, tl);
            if self.activity == Activity::Listening {
                self.play.until = Some(self.listen_until);
            }
        }
    }

    /// Toca uma sequência de uma vez e depois volta à atividade.
    fn run(&mut self, anim: &'static str, now: u64, tl: &impl Timeline) {
        // Uma sequência nova encerra a reação anterior: o prazo dela não pode cair no meio desta.
        self.hold_end = None;
        // Indo dormir: a reação que esperava não toca mais (acordar mantém o carinho que pediu para acordar).
        if anim == "indo-dormir" {
            self.pending = None;
        }
        self.oneshot = true;
        self.start(anim, now, tl);
        if self.reduced {
            // Corte seco: a pose final da sequência (ou a da atividade, se for de transição).
            self.oneshot = false;
            if matches!(anim, "acordando" | "indo-dormir") {
                self.enter_activity(now, tl);
            }
        }
    }

    fn start(&mut self, anim: &'static str, now: u64, tl: &impl Timeline) {
        self.entered_at = now;
        let Some((durs, looped)) = tl.frames(anim) else {
            self.play = Playing { anim: "eye-open", frame: 0, until: None };
            return;
        };
        if self.reduced {
            // Pose parada: a escolhida para os loops; a final para as sequências de uma vez.
            let f = if looped || still_frame(anim) > 0 { still_frame(anim) } else { durs.len() - 1 }.min(durs.len() - 1);
            self.play = Playing { anim, frame: f, until: None };
            return;
        }
        let one_frame_pose = durs.len() == 1 && !looped;
        self.play = Playing { anim, frame: 0, until: if one_frame_pose && !self.oneshot { None } else { Some(now + u64::from(durs[0])) } };
    }

    fn enter_idle(&mut self, now: u64) {
        self.idle = Idle::Open;
        self.play = Playing { anim: "eye-open", frame: 0, until: None };
        if self.reduced {
            return;
        }
        let quiet = now.saturating_sub(self.active_at);
        if quiet >= STILL_AFTER {
            // Muito tempo sem ninguém: fica sonolento, parado, até o próximo sinal de vida.
            self.play = Playing { anim: "sonolento", frame: 0, until: None };
            return;
        }
        let wait = self.between(BLINK_EVERY.0, BLINK_EVERY.1);
        self.play.until = Some(now + wait);
    }

    /// Um passo do ocioso (piscar, olhar, rara). `false` se não está no ocioso.
    fn idle_step(&mut self, now: u64, tl: &impl Timeline) -> bool {
        if self.activity != Activity::Idle || self.oneshot {
            return false;
        }
        let quiet = now.saturating_sub(self.active_at);
        match self.idle {
            Idle::Open => {
                if (RARE_AFTER..STILL_AFTER).contains(&quiet) && now >= self.next_rare {
                    let mut pick = RARES[self.between(0, RARES.len() as u64) as usize];
                    if Some(pick) == self.last_rare {
                        pick = RARES[(RARES.iter().position(|r| *r == pick).unwrap_or(0) + 1) % RARES.len()];
                    }
                    self.last_rare = Some(pick);
                    self.next_rare = now + self.between(RARE_EVERY.0, RARE_EVERY.1);
                    self.run(pick, now, tl);
                } else if quiet < LOOK_UNTIL && now >= self.next_look {
                    self.next_look = now + self.between(LOOK_EVERY.0, LOOK_EVERY.1);
                    self.idle = Idle::Look;
                    let hold = self.between(700, 1_600);
                    self.play = Playing { anim: "eye-left", frame: 0, until: Some(now + hold) };
                } else {
                    let second = self.chance(12);
                    self.idle = Idle::Blink { second };
                    self.play = Playing { anim: "eye-closed", frame: 0, until: Some(now + if second { 100 } else { 110 }) };
                }
            }
            Idle::Blink { second: true } => {
                self.idle = Idle::BlinkGap;
                self.play = Playing { anim: "eye-open", frame: 0, until: Some(now + 90) };
            }
            Idle::BlinkGap => {
                self.idle = Idle::Blink { second: false };
                self.play = Playing { anim: "eye-closed", frame: 0, until: Some(now + 100) };
            }
            Idle::Look => {
                if self.chance(30) {
                    self.idle = Idle::LookBlink;
                    self.play = Playing { anim: "eye-closed", frame: 0, until: Some(now + 100) };
                } else {
                    self.enter_idle(now);
                }
            }
            Idle::Blink { second: false } | Idle::LookBlink => self.enter_idle(now),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Fake(HashMap<&'static str, (Vec<u32>, bool)>);
    impl Timeline for Fake {
        fn frames(&self, anim: &str) -> Option<(&[u32], bool)> {
            self.0.get(anim).map(|(d, l)| (d.as_slice(), *l))
        }
    }
    fn tl() -> Fake {
        let mut m = HashMap::new();
        for a in ["eye-open", "eye-closed", "eye-left", "ouvindo", "neutro", "feliz", "bravinho", "cunt", "surpreso"] {
            m.insert(a, (vec![1000], false));
        }
        for a in ["pensando", "lupa", "lapis", "terminal", "web", "falando", "aprovacao", "guardando", "dormindo"] {
            m.insert(a, (vec![300, 300, 300], true));
        }
        for a in ["terminou", "terminou-curto", "erro", "indo-dormir", "acordando", "carinho", "mosca", "ribbit", "bolha", "cocar-olho", "espreguicar"] {
            m.insert(a, (vec![100, 100, 100, 100, 100], false));
        }
        Fake(m)
    }
    fn run_until(m: &mut Mascot, t: &Fake, from: u64, to: u64) -> Vec<(&'static str, usize)> {
        let mut seen = Vec::new();
        let mut now = from;
        while let Some(d) = m.deadline() {
            if d > to {
                break;
            }
            now = now.max(d);
            if m.tick(now, t) {
                seen.push(m.frame());
            }
        }
        let _ = now;
        seen
    }

    #[test]
    fn ocioso_so_pisca_com_prazo_e_para_depois_de_10_min() {
        let t = tl();
        let mut m = Mascot::new(0, 42);
        let d = m.deadline().expect("próxima piscada");
        assert!((3_000..9_000).contains(&d));
        let seen = run_until(&mut m, &t, 0, 30_000);
        assert!(seen.iter().any(|f| f.0 == "eye-closed"), "piscou");
        // Depois de 10 min sem sinal de vida, fica sonolento e parado (sem prazo).
        let _ = run_until(&mut m, &t, 30_000, 11 * 60_000);
        assert_eq!(m.deadline(), None);
        assert_eq!(m.frame().0, "sonolento");
    }

    #[test]
    fn raras_so_depois_de_20_s_e_sem_repetir() {
        let t = tl();
        let mut m = Mascot::new(0, 7);
        let seen = run_until(&mut m, &t, 0, 19_000);
        assert!(!seen.iter().any(|f| RARES.contains(&f.0)), "nada de rara antes de 20 s");
        let seen = run_until(&mut m, &t, 19_000, 9 * 60_000);
        let rares: Vec<_> = seen.iter().filter(|f| RARES.contains(&f.0) && f.1 == 1).map(|f| f.0).collect();
        assert!(rares.len() >= 3, "várias raras entre 20 s e 10 min (ativo, não parado): {rares:?}");
        assert!(rares.windows(2).all(|w| w[0] != w[1]), "não repete a última");
    }

    #[test]
    fn prioridade_corta_e_ferramenta_troca_so_o_acessorio() {
        let t = tl();
        let mut m = Mascot::new(0, 1);
        m.set_activity(Activity::Thinking, 100, &t);
        assert_eq!(m.frame(), ("pensando", 0));
        m.set_activity(Activity::Tool(Tool::of("Grep")), 200, &t);
        assert_eq!(m.frame().0, "lupa");
        m.set_activity(Activity::Tool(Tool::of("Edit")), 300, &t);
        assert_eq!(m.frame().0, "lapis");
        m.set_activity(Activity::Approval, 400, &t);
        assert_eq!(m.frame().0, "aprovacao");
        m.set_activity(Activity::Error, 500, &t);
        assert_eq!(m.frame().0, "erro");
    }

    #[test]
    fn fim_do_turno_curto_longo_e_com_humor() {
        let t = tl();
        let mut m = Mascot::new(0, 1);
        m.set_activity(Activity::Thinking, 0, &t);
        m.set_activity(Activity::Talking, 1_000, &t);
        m.finish(5_000, &t);
        assert_eq!(m.frame().0, "terminou-curto");
        m.set_activity(Activity::Thinking, 10_000, &t);
        m.finish(40_000, &t);
        assert_eq!(m.frame().0, "terminou");
        m.set_activity(Activity::Thinking, 50_000, &t);
        m.set_mood(Mood::parse("CUNT").unwrap());
        m.finish(52_000, &t);
        assert_eq!(m.frame().0, "cunt");
        // A pose segura até MOOD_HOLD (o fim do quadro não a tira antes).
        let _ = m.tick(53_000, &t);
        assert_eq!((m.frame().0, m.deadline()), ("cunt", Some(52_000 + MOOD_HOLD)));
        assert!(m.tick(52_000 + MOOD_HOLD, &t));
        assert!(m.frame().0.starts_with("eye-"), "volta ao ocioso");
    }

    #[test]
    fn dormir_e_acordar_passam_pelo_pulo() {
        let t = tl();
        let mut m = Mascot::new(0, 1);
        m.set_activity(Activity::Sleeping, 1_000, &t);
        assert_eq!(m.frame().0, "indo-dormir");
        let _ = run_until(&mut m, &t, 1_000, 2_000);
        assert_eq!(m.frame().0, "dormindo");
        m.set_activity(Activity::Listening, 3_000, &t);
        assert_eq!(m.frame().0, "acordando");
        let _ = run_until(&mut m, &t, 3_000, 4_000);
        assert_eq!(m.frame().0, "ouvindo");
    }

    #[test]
    fn movimento_reduzido_so_poses_paradas() {
        let t = tl();
        let mut m = Mascot::new(0, 1);
        m.set_reduced(true, 0, &t);
        assert_eq!(m.deadline(), None, "ocioso parado, sem piscar");
        m.set_activity(Activity::Thinking, 10, &t);
        assert_eq!((m.frame(), m.deadline()), (("pensando", 2), None));
        m.set_activity(Activity::Sleeping, 20, &t);
        assert_eq!((m.frame().0, m.deadline()), ("dormindo", None), "sem o pulo");
        m.set_activity(Activity::Idle, 30, &t);
        m.finish(40, &t);
        assert_eq!(m.deadline(), Some(40 + REDUCED_DONE), "o terminou parado sai depois de 1,5 s");
    }

    #[test]
    fn acordar_toca_inteiro_e_carinho_espera() {
        let t = tl();
        let mut m = Mascot::new(0, 3);
        m.set_activity(Activity::Sleeping, 0, &t);
        run_until(&mut m, &t, 0, 10_000);
        m.set_activity(Activity::Listening, 20_000, &t);
        assert_eq!(m.frame().0, "acordando");
        // A mensagem chega no meio: o acordar não é cortado.
        m.set_activity(Activity::Thinking, 20_050, &t);
        m.pet(20_060, &t);
        assert_eq!(m.frame().0, "acordando");
        let seen = run_until(&mut m, &t, 20_060, 21_000);
        assert!(seen.iter().any(|f| f.0 == "carinho"), "o carinho veio depois do acordar: {seen:?}");
        run_until(&mut m, &t, 21_000, 30_000);
        assert_eq!(m.frame().0, "pensando", "e voltou ao que fazia");
        // Uma reação no meio da fala volta à fala.
        m.set_activity(Activity::Talking, 40_000, &t);
        m.emote(Mood::Surpreso, 40_000, &t);
        assert_eq!(m.frame().0, "surpreso");
        run_until(&mut m, &t, 40_000, 43_000);
        assert_eq!(m.frame().0, "falando");
    }

    #[test]
    fn carinho_repetido_nao_recomeca_e_nao_e_cortado() {
        let t = tl();
        let mut m = Mascot::new(0, 5);
        m.pet(1_000, &t);
        m.tick(1_100, &t);
        let f = m.frame();
        m.pet(1_150, &t);
        assert_eq!(m.frame(), f, "o 2º clique não volta ao 1º quadro");
        m.set_activity(Activity::Listening, 1_200, &t);
        assert_eq!(m.frame().0, "carinho", "digitar não apaga os corações");
        m.set_activity(Activity::Approval, 1_250, &t);
        assert_eq!(m.frame().0, "aprovacao", "aprovação corta");
    }

    #[test]
    fn dormir_logo_depois_de_uma_reacao_nao_pisca_no_meio() {
        let t = tl();
        let mut m = Mascot::new(0, 9);
        m.set_activity(Activity::Thinking, 0, &t);
        m.set_mood(Mood::Feliz);
        m.finish(1_000, &t);
        m.set_activity(Activity::Sleeping, 1_200, &t);
        let seen = run_until(&mut m, &t, 1_200, 6_000);
        let first_sleep = seen.iter().position(|f| f.0 == "dormindo").expect("dormiu");
        assert!(seen[..first_sleep].iter().all(|f| f.0 == "indo-dormir"), "nada no meio do pulo: {seen:?}");
        assert!(!seen.iter().any(|f| f.0.starts_with("eye-")), "o prazo da reação antiga não volta à folha: {seen:?}");
    }

    #[test]
    fn conflitos_da_rodada_3() {
        let t = tl();
        // N1: acordar só para ouvir toca o rabo inteiro (o pouso não corta sozinho).
        let mut m = Mascot::new(0, 11);
        m.set_activity(Activity::Sleeping, 0, &t);
        run_until(&mut m, &t, 0, 5_000);
        m.set_activity(Activity::Listening, 6_000, &t);
        let seen = run_until(&mut m, &t, 6_000, 7_000);
        assert_eq!(seen.iter().filter(|f| f.0 == "acordando").count(), 4, "todos os quadros do acordar: {seen:?}");
        // N3: dormir no meio do carinho = carinho, depois o mergulho inteiro.
        let mut m = Mascot::new(0, 12);
        m.pet(1_000, &t);
        m.set_activity(Activity::Sleeping, 1_200, &t);
        let seen = run_until(&mut m, &t, 1_200, 10_000);
        let last_pet = seen.iter().rposition(|f| f.0 == "carinho").unwrap_or(0);
        let first_sleep = seen.iter().position(|f| f.0 == "dormindo").expect("dormiu");
        assert!(seen[last_pet..first_sleep].iter().any(|f| f.0 == "indo-dormir"), "mergulhou: {seen:?}");
        // N4: reação e fim do turno no meio do carinho não apagam os corações.
        let mut m = Mascot::new(0, 13);
        m.set_activity(Activity::Thinking, 0, &t);
        m.pet(1_000, &t);
        m.emote(Mood::Surpreso, 1_050, &t);
        assert_eq!(m.frame().0, "carinho");
        m.set_mood(Mood::Feliz);
        m.finish(1_100, &t);
        assert_eq!(m.frame().0, "carinho");
        let seen = run_until(&mut m, &t, 1_100, 8_000);
        assert!(seen.iter().any(|f| f.0 == "surpreso" || f.0 == "feliz"), "a reação veio depois: {seen:?}");
        // N5: movimento reduzido não prende o "terminou".
        let mut m = Mascot::new(0, 14);
        m.set_reduced(true, 0, &t);
        m.finish(100, &t);
        assert_eq!(m.deadline(), Some(100 + REDUCED_DONE));
    }

    #[test]
    fn loops_param_e_erro_segura() {
        let t = tl();
        let mut m = Mascot::new(0, 7);
        m.set_activity(Activity::Approval, 0, &t);
        run_until(&mut m, &t, 0, 2 * 60_000);
        assert_eq!(m.deadline(), None, "aprovação para depois de 60 s");
        m.set_activity(Activity::Sleeping, 200_000, &t);
        run_until(&mut m, &t, 200_000, 200_000 + 11 * 60_000);
        assert_eq!((m.frame().0, m.deadline()), ("dormindo", None), "dormindo para depois de 10 min");
        let mut m = Mascot::new(0, 7);
        m.set_activity(Activity::Error, 0, &t);
        run_until(&mut m, &t, 0, 10_000);
        assert_eq!((m.frame(), m.deadline()), (("erro", 4), None), "o erro segura o último quadro");
    }

    #[test]
    fn etiqueta_desconhecida_e_none() {
        assert_eq!(Mood::parse("Feliz"), Some(Mood::Feliz));
        assert_eq!(Mood::parse("furioso"), None);
    }
}
