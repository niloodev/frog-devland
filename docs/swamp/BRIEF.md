# Swamp Land: brief de design (Impeccable `shape`)

> Atualização: o resultado virou pixel art em meio bloco (pixel inteiro, ver a BIBLIA), não ASCII em Cascadia 14 px; ver a `BIBLIA.md`. Caminhos `career-kb/...` estão fora do repo (só referência).

## Redesenho de 2026-12-18 (R6 em diante): fantoche
Vale este bloco onde ele divergir do brief original abaixo.
- **Por quê**: o R5 tem cor chapada (um verde só) e desenho simples demais, com cara de sapinho genérico.
- **Direção**: fantoche de mão em pixel art. A bocona abre na dobradiça ao falar, a cabeça sobe junto e o interior aparece (céu da boca escuro e língua rosa). Feltro com volume (ver `PESQUISA.md`, Fantoche).
- **Fica**: os olhos da logo ("Olhar emergindo", cúpula 5 × 3 com a pupila à direita, em 1× ou 2× exatos), o nome, a persona, os 13 humores e o contrato de estados da `BIBLIA.md`.
- **Cresce**: o sapo vai para ~24 × 16 px e a cena acompanha. A vitória-régia fica rosa e com detalhe; o lago segue o wallpaper "Noite no Nilo" (fileiras de traços de vários comprimentos, uma faixa de reflexo mais clara).
- **Antimetas novas**: lembrar um fantoche famoso (gola de pontas, verde-feltro "clássico", olhos de bolinha de pingue-pongue com fenda); boca grande com lábios de meme (a bocona só existe como dobradiça); olhar para o teto de boca escancarada; textura em pontilhado ordenado (pisca e vira ruído).

## Brief original (2026-12-17)
Brief montado a partir das respostas do usuário em 2026-12-17. O projeto não tem `PRODUCT.md`; a verdade do produto vem de `ARCHITECTURE.md` e `docs/DESIGN.md`.

1. **Trabalho e público**:
   - O usuário é o único: um dev, no próprio desktop do Windows 11, ao longo do dia.
   - Ele conversa com o Wooglet, um sapinho de ASCII que é a cara de um assistente Claude Code de uso diário.
   - Modo **Operate**: ele vem resolver tarefas. A ilha fica aberta horas, na visão periférica.
2. **Resultado**:
   - Sentir que "está falando com uma IA de sapinho".
   - O Wooglet responde com falas e emoções (falando, bravinho, indignado…) que nascem da conversa.
   - Sucesso: dá vontade de puxar conversa, e o sapo nunca atrapalha a tarefa.
3. **Direção**:
   - Arte **ASCII** que **lembra o símbolo do usuário**: os olhos "Olhar emergindo" (`career-kb/canais/marca/simbolo/simbolo.txt`), saindo da água e olhando para o lado.
   - O sapo tem que ser **fofo e coeso**: um personagem só, não um monte de glifos.
   - A renderização é livre: os blocos viram pixel, como na marca.
   - Moldura Fluent do Devland (cor de destaque, claro/escuro, Cascadia Mono).
4. **Escopo**:
   - R1 = rosto e silhueta, parados + piscar.
   - Expressões (R2), animações (R3) e a ilha (R4) vêm depois.
   - **Antimetas**:
     - Clippy: interromper ou ocupar o caminho;
     - movimento constante;
     - dramatizar erro;
     - sapo de frente com boca grande (Pepe);
     - sapo visto de cima (Frogger);
     - verde "DevOps" genérico (JFrog);
     - emoji ou glifo solto no lugar do personagem.
5. **Tamanho e estados**:
   - Cabe numa ilha de ~3 × 3 células da grade: o sapo ocupa até ~20 colunas × 8 linhas de Cascadia Mono a 14 px.
   - Ele precisa ler bem a 1× nos dois temas, também em movimento reduzido (pose parada).
6. **Restrições**:
   - Só glifos que existem na Cascadia Mono (há teste para isso).
   - Os blocos `▀ ▄ █ ▌ ▐` são desenhados como retângulos, sem frestas.
   - Cor por papel: corpo, olhos, boca, bochecha, efeito e água.
   - Sem polling: o timer é por deadline (ADR 0004).
7. **Decisões que ficam com o usuário**: o conceito, a posição da ilha na grade e o nome das emoções.
