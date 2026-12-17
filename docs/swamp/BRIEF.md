# Swamp Land: brief de design (Impeccable `shape`)

> Atualização: o resultado virou pixel art em meio bloco (6 px por pixel), não ASCII em Cascadia 14 px; ver a `BIBLIA.md`. Caminhos `career-kb/...` estão fora do repo (só referência).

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
