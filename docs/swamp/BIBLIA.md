# Wooglet: bíblia de animação

O contrato do app (`mascot.rs`). Fonte dos desenhos: `crates/modules/swamp/art/` (rodadas R1 a R8, um gerador por versão); o app usa `sprites/wooglet.txt`, gerado por `art/r8/v3/gen.pl` (folha `b`). As páginas de rodada guardam cada versão.

## Personagem e cena
- **O fantoche "Palco"** (R6 a R8, desde 2026-12-18): um sapo fantoche de mão / boneco de ventríloquo, de ~26 × 15 px (o brief pedia ~24 × 16). A vitória-régia rosa é o palco: a cabeça aparece por trás da borda e as mãos (que levitam) se apoiam nela. A bocona abre na dobradiça: a parte de cima da cabeça sobe, os cantos ficam presos e aparece o céu da boca, a garganta e a língua.
- **Os olhos**: a cúpula da logo ("Olhar emergindo", `.GGG.`/`GGPPG`/`GGPPG` em 2×) é o olho em repouso. Nos humores o formato do olho atua (inclina, arredonda, achata, vira arco); **não há sobrancelhas**.
- **A boca**: sempre do mesmo tamanho (boneco de ventríloquo). O humor muda só os cantos, o meio, a abertura e a pintura (os lábios do cunt).
- **A cena**: grade de 44 × 30 px (pixel de 3; numa ilha estreita, 2; numa ilha baixa, sem as 6 linhas de céu do alto). Vitória-régia rosa com a parede da borda e nervuras; o lago como o wallpaper "Noite no Nilo" (fileiras de traços de vários comprimentos, curtos no alto e longos embaixo, com uma faixa de reflexo estreita). O app estende o lago até a borda da ilha, esmaecendo para a direita e com a faixa de reflexo de vez em quando.
- **Dormindo**: ele afunda atrás do palco (saída de fantoche) e reaparece na água como o **símbolo** da logo (só os olhos, 1×, com a linha d'água). Acordar é o contrário: o símbolo afunda, ele volta de trás do palco e se espreguiça.
- **Tudo respira**: humores e estados parados têm uma respiração de 4,8 s (solta 3,6 s, enche 1,2 s: a cabeça cresce 1 px); com as mãos em repouso, elas apertam a borda 120 ms depois de encher. O loop nunca corta a sequência do humor no meio (período = mmc com 4,8 s).
- **Papéis de cor**:

  | Letra | Papel |
  |---|---|
  | `b` / `d` / `h` | corpo / sombra / luz (feltro com volume, luz de cima à esquerda) |
  | `u` | barriga e queixo claro |
  | `p` / `m` | tinta (pupila, linha da boca, garganta) |
  | `i` / `t` | interior da boca / língua e forro |
  | `c` | bochecha, coração, estrela |
  | `f` | efeito (cor de destaque do Windows) |
  | `x` | lágrima e suor (azul-água fixo, não segue o destaque) |
  | `r` | vermelho: batom, esmalte, veia de raiva |
  | `k` | contorno de objetos e cílios |
  | `o` / `q` / `j` | vitória-régia rosa / sombra e parede da borda / luz e nervuras |
  | `w` / `y` | traço d'água / reflexo (a linha d'água do símbolo é `d`) |
  | `v` / `l` | folha verde e linha d'água (até a R5; o Palco não usa) |

  O corpo fica sempre verde, sem a cor de destaque. A cor dos efeitos segue o significado.

## Emoções (etiqueta `[[nome]]`)
- **As 13**: neutro, feliz, rindo, bravinho, indignado, surpreso, envergonhado, preocupado, triste, orgulhoso, confuso, apaixonado, cunt.
- **No começo da resposta**: o humor dela, mostrado no fim do turno por 3 s (rindo: o loop enquanto dura).
- **No meio da resposta**: reação na hora, 2,4 s (meia respiração: volta antes do "encher"), e volta ao que fazia.
- **Reações automáticas** (também 2,4 s):
  - teste ou checagem que passou: orgulhoso;
  - ferramenta que falhou: preocupado;
  - comando perigoso pedindo aprovação: preocupado;
  - API cheia: bravinho;
  - interrompido: surpreso;
  - recusou um cartão: envergonhado;
  - aprovou o plano: feliz;
  - mensagem do usuário com agradecimento ou carinho: apaixonado; com risada: rindo; com grosseria: indignado.
- **Carinho** (spammável): clicar afunda a cabeça, ele volta corado e corações sobem. **Cada clique recomeça o afago e agenda 3 corações** nos próximos instantes da grade de 180 ms (um por instante, em 3 trilhas que se revezam), somados aos que ainda sobem. São partículas do app por cima da cena: 5 passos, subindo 3 px por passo, esmaecendo nos 2 últimos, até 15 no ar. Dormindo, ele acorda inteiro e o carinho vem logo depois. No afago (quadros 0 a 3) só aprovação ou erro cortam. Movimento reduzido: a pose feliz parada, sem corações.
- **Etiqueta desconhecida**: vira neutro.
- **Sonolento**: a pose parada depois de 10 min sem ninguém. Não é uma etiqueta.
- **Volta de uma reação**: uma piscada de 110 ms esconde a troca de feições.

## Estados e transições
Prioridade: erro > aprovação > ouvindo > trabalhando > falando > pensando > guardando (mesma animação do trabalhando) > ocioso > dormindo.
- **Um "trabalhando" só**: ler, editar, rodar comando, pesquisar e guardar tocam a mesma animação; trocar de ferramenta não troca nem recomeça nada.
- **Histerese**: uma troca de estado só aparece se o novo estado durar 400 ms (uma ferramenta rápida não dispara nada). Aprovação e erro entram na hora.
- **Fila de transições**: trocar de estado toca a **saída** do atual (`-sai`) e a **entrada** do próximo (`-entra`), e só então o loop do estado. O fim do turno toca a saída antes do "terminou".
- **Atividade de prioridade maior que a anterior** corta a reação em curso (sem histerese); menor ou igual espera ela acabar.
- **Transições inteiras**: acordar (~4,1 s; inteiro até o pouso, ~2,3 s) e ir dormir (~4,1 s) não são cortados; o que chegar no meio (mensagem, carinho) espera. Exceções: depois do pouso (quadro 12 do acordar) o rabo sai se algo espera; no 1º quadro do ir dormir (ainda na folha, o começo do bocejo), voltar desiste sem afundar; chamado de volta quando os olhos já voltaram à tona (quadro 10 do ir dormir), pula para o "hã?" (quadro 4 do acordar).

| Estado | Quadros (ms) | Loop | Respira | Entrada / saída | Pose no movimento reduzido |
|---|---|---|---|---|---|
| ouvindo (olha a caixa de texto) | 3600/120/1080 (uma respiração); sai 4 s depois da última tecla, com a saída | sim | sim | olhar baixando 80 / 80 | quadro 0 |
| pensando (olho para cima, bolhas) | 300/300/300/900 (anel)/200 (estoura)/400 | sim | não | 80 / 80 | o anel (3) |
| trabalhando (tela flutuando, digita) | 300 × 4 | sim | não | 100/100/100 (a tela cresce) / 100/100 | quadro 0 |
| falando | frases da R6 v3: uma abertura por sílaba, aperto no "m", aceno na ênfase | sim | não | 80 / 60 | quadro 0 |
| aprovacao (mão levantada acena) | ciclo de 24 s: acenos de 600 com pausas de 1,2 a 3 s | sim | sim | a mão sobe 100/100 / desce 100/100 | quadro 0 |
| erro | susto 140 + 600 | não | | é a entrada da `erro-pose` | (não toca) |
| erro-pose | 1200 × 4 (a gota escorre) | sim | sim | `erro` / 150 | quadro 0 |
| terminou | agacha, pulinho, pousa, brilho 1100, feliz 600 (~2,2 s; turno ≥ 20 s) | não | | | o brilho (5) 1,5 s |
| terminou-curto | brilho 700, feliz 600 | não | | | o último |
| sonolento | pose parada (o sprite respira, mas o mascot não anima: é o fim do decaimento) | não | | | quadro 0 |
| indo-dormir / acordando | ver acima e `art/r8/v3/gen.pl` | não | | | corte para dormindo / o estado |
| dormindo (símbolo e Z) | 2000/2000/1000 (sem Z) | sim | não | | quadro 0 |

Decaimento: os loops param numa pose depois de 60 s na tela (dormindo, 10 min; o ocioso dá voltas até os 10 min e depois fica sonolento).

## Ocioso
- **O loop `ocioso`** (28,8 s, 6 respirações): respira sem nunca ser cortado; piscadas (3 tempos: meia, fechada, meia) e um olhar de lado caem sempre no "soltar" e terminam bem antes de encher.
- **Depois de 2 min sem ninguém**: a pose parada do ocioso (o "soltar"); só as raras e o sonolento seguem no horário (decisão do usuário: menos acordadas do app parado).
- **Raras**: mosca, ribbit, bolha, coçar o olho, espreguiçar. Entram no fim de uma volta do ocioso, a partir de 20 s sem atividade (a 1ª entre 15 e 45 s depois), uma a cada 35 a 90 s, sem repetir a última.
- **Depois de 10 min sem ninguém**: sonolento e parado até o próximo sinal de vida.
- **Movimento reduzido**: sem respirar, piscar nem raras. Cada estado vira uma pose, com troca seca; sem entradas e saídas.
- **Ilha oculta**: sem timer. Ao voltar, vai direto para a pose do estado.
