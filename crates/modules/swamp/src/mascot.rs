//! A máquina de estados do Wooglet (contrato: `docs/swamp/BIBLIA.md`). Pura: o relógio entra por
//! parâmetro (ms) e a saída é a animação/quadro atual e o **próximo prazo**. Sem prazo, nada roda
//! (ADR 0004: timer por deadline, nunca polling).

use std::collections::VecDeque;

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

/// O tipo de ferramenta (todas tocam o mesmo "trabalhando": trocar de ferramenta não troca de animação).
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

/// Prioridade: aprovação e erro entram na hora; uma maior que a anterior corta a reação em curso. BIBLIA: erro > aprovação > ouvindo > trabalhando > falando >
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

/// Aprovação e erro entram na hora; o resto espera `SETTLE` (histerese contra o pisca-pisca).
const URGENT: u8 = 7;
/// Uma troca de estado só aparece se o novo estado durar isto (uma ferramenta rápida não dispara nada).
const SETTLE: u64 = 400;
/// Quanto uma expressão fica na tela depois da resposta.
const MOOD_HOLD: u64 = 3_000;
/// Uma reação no meio (etiqueta, teste, erro) fica isto na tela (meia respiração: a volta cai antes do
/// "encher", que começa em 3,6 s).
const EMOTE_HOLD: u64 = 2_400;
/// O carinho dura isto (cada clique recomeça a conta).
const PET_HOLD: u64 = 2_650;
/// Quadro do `acordando` em que já pousou (depois do agachado): daqui em diante o rabo pode ser cortado.
const WAKE_LANDED: usize = 12;
/// Quadros do carinho que não se cortam (o afago até o sorriso; o último, o rabo, pode).
const PET_HEARTS: usize = 4;
/// Quadro do `indo-dormir` em que os olhos voltam à tona (símbolo): voltar daqui pula para o "hã?" do acordar.
const DIVE_SURFACED: usize = 10;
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
/// Ocioso (ms, mín. e máx. sorteados): a 1ª rara (depois de `RARE_AFTER`) e as seguintes. Elas entram no
/// fim de uma volta do `ocioso` (o loop que respira, pisca e olha de lado).
const RARE_FIRST: (u64, u64) = (15_000, 45_000);
const RARE_EVERY: (u64, u64) = (35_000, 90_000);
/// …e parado de vez (sonolento) depois disto.
const STILL_AFTER: u64 = 10 * 60_000;
/// O ocioso respira por isto depois do último sinal de vida; depois, a pose parada (só as raras e o sonolento
/// seguem no horário: menos acordadas do app parado).
const BREATH_FOR: u64 = 2 * 60_000;
/// Loops param numa pose depois deste tempo na tela (sem timer eterno; BIBLIA › Decaimento).
const LOOP_DECAY: u64 = 60_000;
/// Dormindo anima mais tempo (a cena da noite), depois fica parado.
const SLEEP_DECAY: u64 = 10 * 60_000;
const RARES: [&str; 5] = ["mosca", "ribbit", "bolha", "cocar-olho", "espreguicar"];
/// Corações do carinho (partículas): passo de subida, passos de vida, quantos por clique e o teto na tela.
const HEART_STEP: u64 = 180;
const HEART_STEPS: u64 = 5;
const HEARTS_PER_PET: u64 = 3;
const HEART_CAP: usize = 15;
/// Onde cada trilha de coração nasce (pixel da cena, ao lado da cabeça do Palco: `art/r8/v3/gen.pl`): a 4 px
/// uma da outra (o `<3` tem ~4 px: `scene::heart_size`), descendo 1 px cada; a última cabe no sprite (44).
// Com a subida de `HEART_RISE`, dois corações vivos ficam 4 px um acima do outro ou a 8 px de lado, nunca
// emendados ("<3<3"): a conta está no teste `os_coracoes_nao_se_encostam`.
const HEART_TRAILS: [(u16, u16); 3] = [(32, 12), (36, 13), (40, 14)];
/// Quanto um coração sobe a cada passo (pixel da cena).
const HEART_RISE: u16 = 3;
/// Vão entre os corações de um clique: um passo, um coração por instante da grade.
const HEART_GAP: u64 = HEART_STEP;

/// Pose parada de cada animação no movimento reduzido (índice do quadro).
fn still_frame(anim: &str) -> usize {
    match anim {
        // A bolha cheia; o brilho do "terminou"; o sorriso do carinho.
        "pensando" | "carinho" => 3,
        "terminou" => 5,
        _ => 0,
    }
}

/// Entrada e saída curtas de cada estado (a fila toca a saída do atual e a entrada do próximo).
fn entry(anim: &str) -> Option<&'static str> {
    Some(match anim {
        "ouvindo" => "ouvindo-entra",
        "pensando" => "pensando-entra",
        "trabalhando" => "trabalhando-entra",
        "aprovacao" => "aprovacao-entra",
        "falando" => "falando-entra",
        // O susto é a entrada do erro.
        "erro-pose" => "erro",
        _ => return None,
    })
}

fn exit(anim: &str) -> Option<&'static str> {
    Some(match anim {
        "ouvindo" => "ouvindo-sai",
        "pensando" => "pensando-sai",
        "trabalhando" => "trabalhando-sai",
        "aprovacao" => "aprovacao-sai",
        "falando" => "falando-sai",
        "erro-pose" => "erro-sai",
        _ => return None,
    })
}

/// O que está tocando.
#[derive(Debug, Clone, PartialEq)]
struct Playing {
    anim: &'static str,
    frame: usize,
    /// Fim do quadro atual (`None` = parado).
    until: Option<u64>,
}

/// Um coração do carinho: nasce em `born` e sobe pela trilha `trail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Heart {
    born: u64,
    trail: u8,
}

impl Heart {
    /// O coração que nasce em `born` (um instante da grade): a trilha roda com o instante.
    fn at(born: u64) -> Self {
        Self { born, trail: (born / HEART_STEP % HEART_TRAILS.len() as u64) as u8 }
    }

    /// Passo de vida em `now` (`None` antes de nascer ou depois de sumir).
    fn step(self, now: u64) -> Option<u64> {
        let s = now.checked_sub(self.born)? / HEART_STEP;
        (s < HEART_STEPS).then_some(s)
    }

    /// Onde está em `now`: (x, y) na cena, subindo `HEART_RISE` por passo, e se já está sumindo (os 2 últimos passos).
    fn place(self, now: u64) -> Option<(u16, u16, bool)> {
        let s = self.step(now)?;
        let (x, y) = HEART_TRAILS[usize::from(self.trail) % HEART_TRAILS.len()];
        Some((x, y.saturating_sub(HEART_RISE * s as u16), s >= 3))
    }

    /// Próxima mudança depois de `now` (nascer ou subir/sumir).
    fn next(self, now: u64) -> Option<u64> {
        if now < self.born {
            return Some(self.born);
        }
        let s = (now - self.born) / HEART_STEP;
        (s < HEART_STEPS).then_some(self.born + (s + 1) * HEART_STEP)
    }
}

/// O Wooglet.
pub struct Mascot {
    activity: Activity,
    /// Tocando uma sequência de uma vez só (expressão, terminou, rara, pulo, transição); depois volta à atividade.
    oneshot: bool,
    play: Playing,
    reduced: bool,
    rng: u64,
    /// Último sinal de vida (tecla, mensagem, evento da sessão).
    active_at: u64,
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
    /// Fila de transições (saída do estado atual, entrada do próximo) antes do loop do estado.
    queue: VecDeque<&'static str>,
    /// Troca de estado esperando a histerese (`SETTLE`).
    settle_at: Option<u64>,
    /// Corações do carinho no ar (partículas por cima da cena) e a próxima vez que um deles muda.
    hearts: Vec<Heart>,
    hearts_next: Option<u64>,
    /// Recém-criado: o ocioso começa de verdade no 1º prazo (só então o sprite é lido; sem a ilha no
    /// layout, nunca: o boot não paga o parse).
    boot: bool,
    /// O ocioso parado (depois de `BREATH_FOR`): o prazo é só o da próxima rara ou do sonolento.
    idle_still: bool,
}

impl Mascot {
    /// Sapo no ocioso; `seed` sorteia as raras (fixa nos testes).
    pub fn new(now: u64, seed: u64) -> Self {
        let mut m = Mascot {
            activity: Activity::Idle,
            oneshot: false,
            play: Playing { anim: "ocioso", frame: 0, until: Some(now) },
            reduced: false,
            rng: seed | 1,
            active_at: now,
            next_rare: 0,
            last_rare: None,
            turn_started: now,
            mood: Mood::Neutro,
            entered_at: now,
            listen_until: 0,
            err_shown: false,
            hold_end: None,
            pending: None,
            queue: VecDeque::new(),
            settle_at: None,
            hearts: Vec::new(),
            hearts_next: None,
            boot: true,
            idle_still: false,
        };
        m.next_rare = now + RARE_AFTER + m.between(RARE_FIRST.0, RARE_FIRST.1);
        m
    }

    /// Animação e quadro a desenhar.
    pub fn frame(&self) -> (&'static str, usize) {
        (self.play.anim, self.play.frame)
    }

    /// Corações do carinho no ar em `now`: (x, y) do pixel de cima à esquerda na cena e se já está sumindo.
    pub fn hearts(&self, now: u64) -> Vec<(u16, u16, bool)> {
        self.hearts.iter().filter_map(|h| h.place(now)).collect()
    }

    /// Capturas: os corações de um carinho spammado sem parar (um por passo, nas trilhas em rodízio), parados.
    #[cfg(feature = "fixture")]
    pub fn hearts_sample() -> Vec<(u16, u16, bool)> {
        let now = (HEART_STEPS - 1) * HEART_STEP + HEART_STEP / 2;
        (0..HEART_STEPS).filter_map(|i| Heart::at(i * HEART_STEP).place(now)).collect()
    }

    /// Quando acordar de novo (`None` = nada a fazer até o próximo evento).
    pub fn deadline(&self) -> Option<u64> {
        let listen = (self.activity == Activity::Listening && !self.oneshot).then_some(self.listen_until);
        // O fim da reação só conta com a fila vazia (é quando o `step` o atende: sem prazo no passado à toa).
        let hold = self.hold_end.filter(|_| self.queue.is_empty());
        [self.play.until, hold, self.settle_at, self.hearts_next, listen].into_iter().flatten().min()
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

    /// No meio do afago: o carinho só é cortado por aprovação ou erro.
    fn petting(&self) -> bool {
        self.oneshot && self.play.anim == "carinho" && self.play.frame < PET_HEARTS
    }

    /// Reação na hora (etiqueta no meio da resposta, teste que passou, erro…): a expressão segura `hold`
    /// e o sapo volta ao que fazia. Dormindo, nada; no meio de uma transição, espera ela acabar.
    pub fn emote(&mut self, m: Mood, now: u64, tl: &impl Timeline) {
        self.react(m.name(), EMOTE_HOLD, now, tl);
    }

    /// Carinho (clique no sapo): o afago e corações. "Spammável": outro clique recomeça o afago e solta
    /// mais corações, que se somam aos que ainda sobem.
    pub fn pet(&mut self, now: u64, tl: &impl Timeline) {
        if self.oneshot && self.play.anim == "carinho" {
            self.touch(now);
            self.start("carinho", now, tl);
            self.hold_end = Some(now + PET_HOLD);
            self.spawn_hearts(now);
            return;
        }
        self.react("carinho", PET_HOLD, now, tl);
    }

    fn react(&mut self, anim: &'static str, hold: u64, now: u64, tl: &impl Timeline) {
        if self.activity == Activity::Sleeping && !self.in_transition() {
            return;
        }
        self.touch(now);
        // Transição ou afago: a reação espera e toca logo depois.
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
        self.queue.clear();
        self.settle_at = None;
        if on {
            self.hearts.clear();
            self.hearts_next = None;
        }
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

    /// Muda a atividade. Aprovação e erro (e quem corta uma reação de prioridade menor) entram na hora; o
    /// resto espera `SETTLE` e troca com a fila de transições (saída do atual, entrada do próximo). Um
    /// estado com a mesma animação (outra ferramenta) não troca nada.
    pub fn set_activity(&mut self, a: Activity, now: u64, tl: &impl Timeline) {
        if a == Activity::Listening {
            self.listen_until = now + LISTEN_HOLD;
        }
        if a == self.activity {
            // Digitando de novo: segue ouvindo um pouco mais (o prazo vem de `listen_until`).
            if a == Activity::Listening {
                self.touch(now);
            }
            return;
        }
        let was = self.activity;
        self.activity = a;
        self.touch(now);
        if matches!(a, Activity::Thinking) && !matches!(was, Activity::Tool(_) | Activity::Talking) {
            self.turn_started = now;
        }
        // Erro novo: o susto toca de novo.
        if a == Activity::Error {
            self.err_shown = false;
        }
        // Ainda na folha (1º quadro do ir dormir): desiste de dormir, sem pulo.
        if self.oneshot && self.play.anim == "indo-dormir" && self.play.frame == 0 && a != Activity::Sleeping {
            self.oneshot = false;
            self.enter_activity(now, tl);
            return;
        }
        // Acordar e ir dormir tocam inteiros, e o afago não é cortado: a atividade nova só entra quando
        // acabam (aprovação e erro cortam o carinho).
        if self.in_transition() || (self.petting() && priority(a) < URGENT) {
            return;
        }
        match (was, a) {
            (Activity::Sleeping, _) => {
                self.settle_at = None;
                self.run("acordando", now, tl);
            }
            (_, Activity::Sleeping) => {
                self.settle_at = None;
                self.run("indo-dormir", now, tl);
            }
            _ if priority(a) >= URGENT || (self.oneshot && priority(a) > priority(was)) => {
                self.settle_at = None;
                // Aprovação e erro: os corações saem (não passam por cima da mão levantada nem da gota).
                if priority(a) >= URGENT {
                    self.hearts.clear();
                    self.hearts_next = None;
                }
                self.switch(now, tl);
            }
            // Uma reação (ou a fila) tocando: a atividade nova entra quando ela acabar.
            _ if self.oneshot => {}
            // A mesma animação (outra ferramenta, guardar no meio do trabalho): nada muda na tela.
            _ if self.play.anim == self.activity_anim() => self.settle_at = None,
            _ => {
                self.settle_at.get_or_insert(now + SETTLE);
            }
        }
    }

    /// Etiqueta de humor da resposta (guardada para o fim do turno).
    pub fn set_mood(&mut self, m: Mood) {
        self.mood = m;
    }

    /// Fim do turno: a saída do estado, o "terminou" (longo ou curto) ou a expressão da resposta.
    pub fn finish(&mut self, now: u64, tl: &impl Timeline) {
        self.activity = Activity::Idle;
        self.settle_at = None;
        self.touch(now);
        let long = now.saturating_sub(self.turn_started) >= LONG_TURN;
        let anim = match self.mood {
            Mood::Neutro if long => "terminou",
            Mood::Neutro => "terminou-curto",
            m => m.name(),
        };
        self.mood = Mood::Neutro;
        let done = anim.starts_with("terminou");
        // No afago: o carinho já termina feliz; a expressão da resposta (se houver) vem depois dele.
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
        // A saída do estado (fechar a boca, guardar a tela) antes do "terminou".
        let out = (!self.oneshot && !self.reduced).then(|| exit(self.play.anim)).flatten().filter(|x| tl.frames(x).is_some());
        self.run(out.unwrap_or(anim), now, tl);
        if out.is_some() {
            self.queue.push_back(anim);
        }
        if !done {
            // A expressão (pose ou o loop do rindo) fica MOOD_HOLD na tela.
            self.hold_end = Some(now + MOOD_HOLD);
        } else if self.reduced {
            // Parado, o "terminou" não fica para sempre.
            self.hold_end = Some(now + REDUCED_DONE);
        }
    }

    /// Avança se o prazo chegou. Devolve se o desenho mudou (a UI redesenha só então).
    pub fn tick(&mut self, now: u64, tl: &impl Timeline) -> bool {
        let before = self.play.clone();
        let hearts = self.hearts_tick(now);
        self.step(now, tl);
        hearts || self.play != before
    }

    // ---------- internos ----------

    fn step(&mut self, now: u64, tl: &impl Timeline) {
        // Fim de uma reação: volta ao que fazia.
        if self.hold_end.is_some_and(|h| now >= h) && self.queue.is_empty() {
            self.hold_end = None;
            if self.reduced {
                self.oneshot = false;
                self.enter_activity(now, tl);
            } else {
                // Uma piscada esconde a troca de feições.
                self.oneshot = true;
                self.play = Playing { anim: "eye-closed", frame: 0, until: Some(now + 110) };
            }
            return;
        }
        // Parou de digitar: sai do "ouvindo" (com a saída dele).
        if self.activity == Activity::Listening && !self.oneshot && now >= self.listen_until {
            self.activity = Activity::Idle;
            self.settle_at = None;
            self.switch(now, tl);
            return;
        }
        // A histerese venceu: troca para o estado que ficou.
        if self.settle_at.is_some_and(|s| now >= s) {
            self.settle_at = None;
            if !self.oneshot && self.play.anim != self.activity_anim() {
                self.switch(now, tl);
                return;
            }
        }
        let Some(until) = self.play.until else { return };
        if now < until {
            return;
        }
        // O 1º prazo depois de criado: o ocioso começa de verdade (agora com o sprite); uma troca pendente
        // entra depois, pela histerese, com a entrada dela.
        if self.boot {
            self.enter_idle(now, tl);
            return;
        }
        // O ocioso parado: só acorda para uma rara, o sonolento ou outra pose parada.
        if self.idle_still && !self.oneshot && self.activity == Activity::Idle {
            self.idle_wrap(now, tl);
            return;
        }
        let Some((durs, looped)) = tl.frames(self.play.anim) else {
            self.enter_activity(now, tl);
            return;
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
                None => self.switch(now, tl),
            }
        } else if self.play.frame + 1 < durs.len() {
            self.play.frame += 1;
            self.play.until = Some(now + u64::from(durs[self.play.frame]));
        } else if let Some(next) = self.queue.pop_front() {
            // A fila de transições: a próxima (a entrada, ou o "terminou" depois da saída).
            self.oneshot = true;
            self.start(next, now, tl);
        } else if looped && self.play.anim == "ocioso" && !self.oneshot {
            self.idle_wrap(now, tl);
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
                    // Uma entrada acabou: o loop do estado. Outra sequência: volta ao estado pela entrada dele.
                    _ if entry(self.activity_anim()) == Some(ended) => self.enter_activity(now, tl),
                    _ => self.switch(now, tl),
                },
            }
        }
    }

    fn between(&mut self, lo: u64, hi: u64) -> u64 {
        // xorshift64: determinístico com a semente (testes), barato.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        lo + self.rng % (hi - lo).max(1)
    }

    /// Animação de cada atividade (todas as ferramentas e o guardar são o mesmo "trabalhando").
    fn activity_anim(&self) -> &'static str {
        match self.activity {
            Activity::Idle => "ocioso",
            Activity::Listening => "ouvindo",
            Activity::Thinking => "pensando",
            Activity::Tool(_) | Activity::Saving => "trabalhando",
            Activity::Talking => "falando",
            Activity::Approval => "aprovacao",
            Activity::Error => "erro-pose",
            Activity::Sleeping => "dormindo",
        }
    }

    /// Troca para a atividade atual pela fila: a saída do que está em loop e a entrada do novo estado.
    fn switch(&mut self, now: u64, tl: &impl Timeline) {
        // Trocar de estado encerra a reação em curso (o prazo dela não pode piscar no meio do novo).
        self.hold_end = None;
        if self.activity == Activity::Listening && now >= self.listen_until {
            self.activity = Activity::Idle;
        }
        self.queue.clear();
        if !self.reduced {
            let to = self.activity_anim();
            let out = (!self.oneshot).then(|| exit(self.play.anim)).flatten();
            let skip_in = to == "erro-pose" && self.err_shown;
            let inn = entry(to).filter(|_| !skip_in);
            self.queue.extend([out, inn].into_iter().flatten().filter(|a| tl.frames(a).is_some()));
        }
        if self.activity == Activity::Error {
            self.err_shown = true;
        }
        match self.queue.pop_front() {
            Some(first) => {
                self.oneshot = true;
                self.start(first, now, tl);
            }
            None => self.enter_activity(now, tl),
        }
    }

    fn enter_activity(&mut self, now: u64, tl: &impl Timeline) {
        self.oneshot = false;
        // "Ouvindo" só enquanto vale a última tecla (depois de um carinho, não volta sem ninguém digitar).
        if self.activity == Activity::Listening && now >= self.listen_until {
            self.activity = Activity::Idle;
        }
        if self.activity == Activity::Error {
            self.err_shown = true;
        }
        if self.activity == Activity::Idle {
            self.enter_idle(now, tl);
        } else {
            let a = self.activity_anim();
            self.start(a, now, tl);
        }
    }

    /// Toca uma sequência de uma vez e depois volta à atividade.
    fn run(&mut self, anim: &'static str, now: u64, tl: &impl Timeline) {
        // Uma sequência nova encerra a reação anterior: o prazo dela não pode cair no meio desta.
        self.hold_end = None;
        self.queue.clear();
        // Indo dormir: a reação que esperava não toca mais (acordar mantém o carinho que pediu para acordar).
        if anim == "indo-dormir" {
            self.pending = None;
        }
        self.oneshot = true;
        self.start(anim, now, tl);
        if anim == "carinho" {
            self.spawn_hearts(now);
        }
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
        self.boot = false;
        self.idle_still = false;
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

    /// O ocioso: o loop `ocioso` (respira, pisca, olha de lado). Parado no movimento reduzido; sonolento
    /// depois de `STILL_AFTER` sem ninguém.
    fn enter_idle(&mut self, now: u64, tl: &impl Timeline) {
        self.entered_at = now;
        self.boot = false;
        self.idle_still = false;
        if self.reduced {
            self.play = Playing { anim: "eye-open", frame: 0, until: None };
            return;
        }
        let quiet = now.saturating_sub(self.active_at);
        if quiet >= STILL_AFTER {
            self.play = Playing { anim: "sonolento", frame: 0, until: None };
            return;
        }
        if quiet >= BREATH_FOR {
            self.idle_rest(now);
            return;
        }
        self.start("ocioso", now, tl);
    }

    /// A pose parada do ocioso (o 1º quadro, o "soltar"), com prazo só para a próxima rara ou o sonolento.
    fn idle_rest(&mut self, now: u64) {
        let until = self.next_rare.min(self.active_at + STILL_AFTER).max(now + 1);
        self.play = Playing { anim: "ocioso", frame: 0, until: Some(until) };
        self.idle_still = true;
    }

    /// Fim de uma volta do ocioso (ou do prazo da pose parada): sonolento depois de muito tempo, uma rara se for a
    /// vez, a pose parada depois de `BREATH_FOR`, ou outra volta.
    fn idle_wrap(&mut self, now: u64, tl: &impl Timeline) {
        let quiet = now.saturating_sub(self.active_at);
        if quiet >= STILL_AFTER {
            self.play = Playing { anim: "sonolento", frame: 0, until: None };
        } else if quiet >= RARE_AFTER && now >= self.next_rare {
            let mut pick = RARES[self.between(0, RARES.len() as u64) as usize];
            if Some(pick) == self.last_rare {
                pick = RARES[(RARES.iter().position(|r| *r == pick).unwrap_or(0) + 1) % RARES.len()];
            }
            self.last_rare = Some(pick);
            self.next_rare = now + self.between(RARE_EVERY.0, RARE_EVERY.1);
            self.run(pick, now, tl);
        } else if quiet >= BREATH_FOR {
            self.idle_rest(now);
        } else {
            self.start("ocioso", now, tl);
        }
    }

    /// Solta os corações de um clique (no movimento reduzido, nenhum: a pose parada basta).
    fn spawn_hearts(&mut self, now: u64) {
        if self.reduced {
            return;
        }
        self.hearts.retain(|h| h.next(now).is_some());
        // Os nascimentos caem numa grade de `HEART_STEP`: cliques em qualquer ritmo dividem os mesmos prazos.
        let t0 = now.next_multiple_of(HEART_STEP);
        // Um coração por instante da grade (o spam não empilha dois no mesmo lugar); a trilha vem do instante,
        // então corações seguidos sempre caem em trilhas vizinhas.
        for i in 0..HEARTS_PER_PET {
            let born = t0 + i * HEART_GAP;
            if !self.hearts.iter().any(|h| h.born == born) {
                self.hearts.push(Heart::at(born));
            }
        }
        let extra = self.hearts.len().saturating_sub(HEART_CAP);
        self.hearts.drain(..extra);
        self.hearts_next = self.hearts.iter().filter_map(|h| h.next(now)).min();
    }

    /// Os corações andam no passo deles; devolve se algum mudou (nasceu, subiu ou sumiu).
    fn hearts_tick(&mut self, now: u64) -> bool {
        let Some(due) = self.hearts_next else { return false };
        if now < due {
            return false;
        }
        self.hearts.retain(|h| h.next(now).is_some());
        self.hearts_next = self.hearts.iter().filter_map(|h| h.next(now)).min();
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
        for a in ["eye-open", "eye-closed", "eye-left", "neutro", "feliz", "bravinho", "cunt", "surpreso"] {
            m.insert(a, (vec![1000], false));
        }
        for a in ["ocioso", "ouvindo", "pensando", "trabalhando", "falando", "aprovacao", "erro-pose", "dormindo"] {
            m.insert(a, (vec![300, 300, 300], true));
        }
        for a in ["terminou", "terminou-curto", "erro", "indo-dormir", "acordando", "carinho", "mosca", "ribbit", "bolha", "cocar-olho", "espreguicar"] {
            m.insert(a, (vec![100, 100, 100, 100, 100], false));
        }
        Fake(m)
    }
    /// O mesmo, com as entradas e saídas dos estados.
    fn tl_trans() -> Fake {
        let mut t = tl();
        for a in ["pensando-entra", "pensando-sai", "trabalhando-entra", "trabalhando-sai", "falando-entra", "falando-sai", "aprovacao-entra", "erro-sai"] {
            t.0.insert(a, (vec![80], false));
        }
        t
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
        seen
    }

    #[test]
    fn ocioso_respira_em_loop_e_para_depois_de_10_min() {
        let t = tl();
        let mut m = Mascot::new(0, 42);
        assert_eq!(m.frame().0, "ocioso");
        let seen = run_until(&mut m, &t, 0, 10_000);
        assert!(seen.iter().filter(|f| *f == &("ocioso", 0)).count() >= 2, "o loop deu voltas: {seen:?}");
        // Depois de 10 min sem sinal de vida, fica sonolento e parado (sem prazo).
        let _ = run_until(&mut m, &t, 10_000, 11 * 60_000);
        assert_eq!(m.deadline(), None);
        assert_eq!(m.frame().0, "sonolento");
    }

    #[test]
    fn ocioso_respira_2_min_e_depois_para() {
        let t = tl();
        let mut m = Mascot::new(0, 21);
        let seen = run_until(&mut m, &t, 0, BREATH_FOR + 5_000);
        assert!(seen.iter().any(|f| f.0 == "ocioso" && f.1 > 0), "respirou");
        // Depois de 2 min: só a pose parada (quadro 0), as raras e, aos 10 min, o sonolento.
        let seen = run_until(&mut m, &t, BREATH_FOR + 5_000, STILL_AFTER + 60_000);
        assert!(!seen.iter().any(|f| f.0 == "ocioso" && f.1 > 0), "parado: {seen:?}");
        assert!(seen.iter().any(|f| RARES.contains(&f.0)), "as raras seguem");
        assert_eq!((m.frame().0, m.deadline()), ("sonolento", None));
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
    fn prioridade_histerese_e_trabalhando_unico() {
        let t = tl();
        let mut m = Mascot::new(0, 1);
        m.set_activity(Activity::Thinking, 100, &t);
        assert_eq!(m.frame().0, "ocioso", "espera a histerese");
        m.tick(500, &t);
        assert_eq!(m.frame(), ("pensando", 0));
        m.set_activity(Activity::Tool(Tool::of("Grep")), 600, &t);
        m.tick(1_000, &t);
        assert_eq!(m.frame().0, "trabalhando");
        // Outra ferramenta (e guardar) não troca nem recomeça a animação.
        m.tick(1_300, &t);
        let f = m.frame();
        m.set_activity(Activity::Tool(Tool::of("Edit")), 1_350, &t);
        m.set_activity(Activity::Saving, 1_360, &t);
        assert_eq!((m.frame(), m.deadline()), (f, Some(1_600)), "segue no mesmo quadro, sem histerese pendente");
        // Aprovação e erro entram na hora.
        m.set_activity(Activity::Approval, 1_400, &t);
        assert_eq!(m.frame().0, "aprovacao");
        m.set_activity(Activity::Error, 1_500, &t);
        assert_eq!(m.frame().0, "erro", "o susto entra antes da pose");
    }

    #[test]
    fn ferramenta_rapida_nao_pisca_animacao() {
        let t = tl();
        let mut m = Mascot::new(0, 2);
        m.set_activity(Activity::Thinking, 0, &t);
        m.tick(400, &t);
        assert_eq!(m.frame().0, "pensando");
        // Ferramenta de 200 ms e volta a pensar: a tela não troca.
        m.set_activity(Activity::Tool(Tool::Read), 1_000, &t);
        m.set_activity(Activity::Thinking, 1_200, &t);
        let seen = run_until(&mut m, &t, 1_200, 2_000);
        assert!(seen.iter().all(|f| f.0 == "pensando"), "{seen:?}");
    }

    #[test]
    fn fila_toca_saida_e_entrada() {
        let t = tl_trans();
        let mut m = Mascot::new(0, 3);
        m.set_activity(Activity::Thinking, 0, &t);
        let seen = run_until(&mut m, &t, 0, 1_000);
        let e = seen.iter().position(|f| f.0 == "pensando-entra").expect("entrada");
        let p = seen.iter().position(|f| f.0 == "pensando").expect("loop");
        assert!(e < p, "{seen:?}");
        m.set_activity(Activity::Tool(Tool::Command), 1_000, &t);
        let seen = run_until(&mut m, &t, 1_000, 2_000);
        let names: Vec<_> = seen.iter().map(|f| f.0).collect();
        let a = names.iter().position(|n| *n == "pensando-sai").expect("saída");
        let b = names.iter().position(|n| *n == "trabalhando-entra").expect("entrada");
        let c = names.iter().position(|n| *n == "trabalhando").expect("loop");
        assert!(a < b && b < c, "{names:?}");
        // Fim do turno: a saída antes do "terminou".
        m.set_activity(Activity::Talking, 2_000, &t);
        run_until(&mut m, &t, 2_000, 3_000);
        m.finish(3_000, &t);
        assert_eq!(m.frame().0, "falando-sai");
        let seen = run_until(&mut m, &t, 3_000, 3_200);
        assert!(seen.iter().any(|f| f.0 == "terminou-curto"), "{seen:?}");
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
        assert_eq!(m.frame().0, "eye-closed", "a piscada da volta");
        let _ = m.tick(52_000 + MOOD_HOLD + 110, &t);
        assert_eq!(m.frame().0, "ocioso", "volta ao ocioso");
    }

    #[test]
    fn dormir_e_acordar_passam_pela_folha() {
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
        // 4 s sem tecla: volta ao ocioso.
        let _ = run_until(&mut m, &t, 4_000, 8_000);
        assert_eq!(m.frame().0, "ocioso");
    }

    #[test]
    fn movimento_reduzido_so_poses_paradas() {
        let t = tl();
        let mut m = Mascot::new(0, 1);
        m.set_reduced(true, 0, &t);
        assert_eq!(m.deadline(), None, "ocioso parado, sem piscar");
        m.set_activity(Activity::Thinking, 10, &t);
        m.tick(410, &t);
        assert_eq!((m.frame(), m.deadline()), (("pensando", 2), None));
        m.set_activity(Activity::Sleeping, 420, &t);
        assert_eq!((m.frame().0, m.deadline()), ("dormindo", None), "sem o mergulho");
        m.set_activity(Activity::Idle, 430, &t);
        m.finish(440, &t);
        assert_eq!(m.deadline(), Some(440 + REDUCED_DONE), "o terminou parado sai depois de 1,5 s");
        m.pet(500, &t);
        assert!(m.hearts(600).is_empty(), "sem corações voando");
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
        run_until(&mut m, &t, 40_000, 40_500);
        m.emote(Mood::Surpreso, 40_500, &t);
        assert_eq!(m.frame().0, "surpreso");
        run_until(&mut m, &t, 40_500, 44_000);
        assert_eq!(m.frame().0, "falando");
    }

    #[test]
    fn carinho_e_spammavel_e_os_coracoes_se_somam() {
        let t = tl();
        let mut m = Mascot::new(0, 5);
        m.pet(1_000, &t);
        assert_eq!(m.frame(), ("carinho", 0));
        m.tick(1_100, &t);
        assert_eq!(m.frame(), ("carinho", 1));
        let one = m.hearts(1_150).len();
        m.pet(1_150, &t);
        assert_eq!(m.frame(), ("carinho", 0), "o 2º clique recomeça o afago");
        assert!(m.hearts(1_500).len() > one, "mais corações no ar");
        assert_eq!(m.deadline().map(|d| d <= 1_150 + HEART_STEP), Some(true), "os corações têm prazo próprio");
        m.set_activity(Activity::Listening, 1_200, &t);
        assert_eq!(m.frame().0, "carinho", "digitar não corta o afago");
        m.set_activity(Activity::Approval, 1_250, &t);
        assert_eq!(m.frame().0, "aprovacao", "aprovação corta");
        assert!(m.hearts(1_300).is_empty(), "a aprovação tira os corações (não passam por cima da mão levantada)");
        // Os corações sobem e somem sozinhos.
        run_until(&mut m, &t, 1_250, 5_000);
        assert!(m.hearts(5_000).is_empty());
    }

    #[test]
    fn os_coracoes_nao_se_encostam() {
        // O `<3` tem ~4 px de cena de largura: trilhas vizinhas a pelo menos isso, a última dentro do sprite (44).
        for w in HEART_TRAILS.windows(2) {
            assert!(w[1].0 - w[0].0 >= 4, "trilhas vizinhas se encostariam: {w:?}");
        }
        assert!(HEART_TRAILS.iter().all(|&(x, _)| x + 4 <= 44), "o coração sairia do sprite");
        assert!(HEART_TRAILS.iter().all(|&(_, y)| y >= HEART_RISE * (HEART_STEPS as u16 - 1)), "o coração bateria no teto da cena");
        // Spam de 2 s (um clique a cada 100 ms): em todo instante, nenhum par de corações no ar se encosta.
        let t = tl();
        let mut m = Mascot::new(0, 5);
        let mut most = 0;
        for now in (1_000u64..4_000).step_by(10) {
            if now < 3_000 && now.is_multiple_of(100) {
                m.pet(now, &t);
            }
            let hs = m.hearts(now);
            most = most.max(hs.len());
            for (i, a) in hs.iter().enumerate() {
                for b in &hs[i + 1..] {
                    // Na mesma altura, dois `<3` a 4 px viram "<3<3": lado a lado, só com uma trilha de folga.
                    assert!(a.0.abs_diff(b.0) >= 8 || a.1.abs_diff(b.1) >= 4, "corações emendados em {now}: {a:?} {b:?}");
                }
            }
        }
        assert!(most >= 4, "o spam segura vários corações no ar");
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
        assert!(seen[..first_sleep].iter().all(|f| f.0 == "indo-dormir"), "nada no meio do mergulho: {seen:?}");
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
        // N4: reação e fim do turno no meio do carinho não cortam o afago.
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
    fn loops_param_e_erro_respira_depois_do_susto() {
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
        assert_eq!(m.frame().0, "erro");
        let seen = run_until(&mut m, &t, 0, 2_000);
        assert!(seen.iter().any(|f| f.0 == "erro-pose"), "depois do susto, a pose que respira: {seen:?}");
        run_until(&mut m, &t, 2_000, 2 * 60_000);
        assert_eq!((m.frame(), m.deadline()), (("erro-pose", 0), None), "e para depois de 60 s");
    }

    #[test]
    fn etiqueta_desconhecida_e_none() {
        assert_eq!(Mood::parse("Feliz"), Some(Mood::Feliz));
        assert_eq!(Mood::parse("furioso"), None);
    }
}
