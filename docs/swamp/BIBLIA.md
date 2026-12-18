# Wooglet: bíblia de animação

O contrato do app (`mascot.rs`). Fonte dos desenhos: `crates/modules/swamp/art/` (rodadas R1 a R5, um gerador por versão); o app usa `sprites/wooglet.txt`. As páginas de rodada guardam cada versão.

## Personagem e cena
- **A Bolinha** (R1): pera de 16 × 10 px, com os olhos da marca, pupila e boca em tinta, bochechas rosa e um tom só de verde.
- **A cena**: uma vitória-régia no pântano, com tracinhos em ritmo de tijolo (como o wallpaper "Noite no Nilo"), numa grade de 32 × 20 px.
- **Dormindo**: ele pula na água e vira o **símbolo** (só os olhos acima da linha d'água). Acordar é o pulo de volta para a folha.
- **Papéis de cor**:

  | Letra | Papel |
  |---|---|
  | `b` | corpo |
  | `p`/`m` | tinta |
  | `c` | rosa |
  | `f` | efeito |
  | `w` | água |
  | `l` | linha d'água |
  | `v` | folha |
  | `k` | contorno de objetos e cílios (claro no escuro, tinta no claro) |
  | `r` | batom e esmalte |

  O corpo fica sempre verde, sem a cor de destaque.

## Emoções (etiqueta `[[nome]]`)
- **As 13**: neutro, feliz, rindo, bravinho, indignado, surpreso, envergonhado, preocupado, triste, orgulhoso, confuso, apaixonado, cunt.
- **No começo da resposta**: o humor dela, mostrado no fim do turno por 3 s (rindo: o loop da boca enquanto dura).
- **No meio da resposta**: reação na hora, 1,8 s, e volta ao que fazia (falando, pensando).
- **Reações automáticas** (também 1,8 s):
  - teste ou checagem que passou: orgulhoso;
  - ferramenta que falhou: preocupado;
  - comando perigoso pedindo aprovação: preocupado;
  - API cheia: bravinho;
  - interrompido: surpreso;
  - recusou um cartão: envergonhado;
  - aprovou o plano: feliz;
  - mensagem do usuário com agradecimento ou carinho: apaixonado; com risada: rindo; com grosseria: indignado.
- **Carinho**: clicar no sapo afunda a cabeça, ele volta corado e corações sobem (2,6 s); dormindo, ele acorda inteiro e o carinho vem logo depois.
- **Etiqueta desconhecida**: vira neutro.
- **Sonolento**: abre o pulo para a água e é a pose parada depois de 10 min sem ninguém. Não é uma etiqueta.
- **Transições inteiras**: acordar (4,1 s; inteiro até o pouso, ~3,1 s; R5 v2: o Z some na hora como "ouvi você") e ir dormir (4,6 s) não são cortados; o que chegar no meio (mensagem, carinho) espera. Exceções: depois do pouso (quadro 11 do acordar) o rabo sai se algo espera; no 1º quadro do ir dormir (ainda na folha), voltar desiste sem pulo.
- **Carinho com corações no ar**: só aprovação ou erro cortam; outro clique estende sem recomeçar. Movimento reduzido: a pose parada com corações (quadro 4).
- **Volta de uma reação**: uma piscada de 110 ms esconde a troca de feições.
- **Ouvindo**: pose enquanto digita; 4 s sem tecla, volta ao ocioso.

## Estados
Prioridade: erro > aprovação > ouvindo > ferramenta > falando > pensando > terminou > ocioso > dormindo.
- Uma prioridade maior corta a atual.
- Uma igual ou menor espera o quadro acabar.
- Um estado com menos de 400 ms não dispara entrada. *(histerese ainda não no `mascot.rs`)*
- **Corte no ar**: se o quadro atual está fora da linha de base (pulo, espreguiçar), toca `fim4` (agachado) por 80 ms antes do corte. *(ainda não no `mascot.rs`)*

| Estado | Quadros (ms) | Loop | Decaimento | Pose no movimento reduzido |
|---|---|---|---|---|
| ouvindo | pose | segura | sai 4 s depois da última tecla | ouvindo |
| pensando | 500/500/700/200 (estoura)/900 (vazio) | sim | depois de 20 s, vazio de 3 s; depois de 60 s, `pensa3` parado | pensa3 |
| lupa / web | 450/450 | sim | depois de 30 s, +2 s parado por ciclo | lupa1 / web1 |
| lapis | 320 ×5, 920 (pausa) | sim | igual | lapis1 |
| terminal | 530/530 (cursor) | sim | depois de 60 s, cursor aceso parado | terminal1 |
| terminou | longo 2,2 s (turno ≥ 20 s) / curto 1,3 s | não | pelo tempo do turno | fim5 1,5 s, depois neutro |
| aprovacao | 3 acenos de 700, depois 4 s parado | sim | depois de 60 s, parado | aprova1 |
| guardando | 300/300/600 | sim | depois de 20 s, +1,5 s parado | diario3 |
| erro | 140 (susto) + pose | não | segura até a próxima entrada | erro |
| falando | 180/160/140/200 | sim | some 300 ms depois do último delta | neutro |
| indo-dormir / acordando | ver gerador R5 v3 | não | | corte para dormindo / neutro |
| dormindo | z sobe a cada 2,5 s | sim | parado depois de 10 min | dormindo2 |

## Ocioso
- **Piscar**: a cada 2,5 a 6 s, com 110 ms fechado. Em 12% das vezes é duplo.
- **Olhar de lado**: a cada 10 a 25 s (nos primeiros 6 min quieto), com hold de 700 a 1600 ms. Em 30% das vezes ele pisca na volta.
- **Raras**: mosca, ribbit, bolha, coçar o olho, espreguiçar.
  - A partir de 20 s sem atividade (a 1ª entre 15 e 45 s depois), uma a cada 35 a 90 s, sem repetir a última.
  - Nada depois de 10 min: fica sonolento e parado até o próximo sinal de vida.
- **Movimento reduzido**: sem piscar e sem raras. Cada estado vira uma pose, com troca seca.
- **Ilha oculta**: sem timer. Ao voltar, vai direto para a pose do estado.
