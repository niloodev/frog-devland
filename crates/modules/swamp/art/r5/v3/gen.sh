#!/usr/bin/env bash
# Gera wooglet.px (R5 v3: teste às cegas: indignado com pálpebra reta e bufada, orgulhoso estufado com brilhos, triste com duas lágrimas, preocupado com a boca tremida, acordar com espreguiçada. R5 v2: crítico de movimento (acordar enxuto, afago corado, pufe nos corações, rindo com balanço, sonolento sem bocejo). R5 v1: o carinho; clicar no sapo solta corações. Base: R3 v1: animações do dia a dia revistas por 3 críticos): expressões na vitória-régia + pulo para a água e volta
# (v2: arco e respingo revistos pelo crítico de movimento; a folha afunda com o peso.
#  v3: a expressão "cunt", com cílios gigantes, batom e unhas feitas, pedida pelo usuário.
#  v4: cunt revista pelos críticos: piscadela, delineado gatinho, lábio de beijo, mão espalmada, estrela.)
# Cena 32 × 20 px: 0-3 céu (arco do pulo), 4-13 sapo, 14-15 folha/linha d'água, 16-19 pântano.
set -euo pipefail
W=32; H=20
blank() { local i; CANVAS=(); for ((i=0;i<H;i++)); do CANVAS+=("$(printf '%*s' $W '' | tr ' ' '.')"); done; }
# put x y clip linha...: escreve pixels não vazios; clip=1 esconde o que fica na água (linha >= 14, coluna >= 16)
put() {
  local x=$1 y=$2 clip=$3; shift 3; local r=0
  for row in "$@"; do
    local yy=$((y+r)); r=$((r+1)); ((yy<0||yy>=H)) && continue
    local line=${CANVAS[$yy]}
    for ((c=0;c<${#row};c++)); do
      local ch=${row:c:1} xx=$((x+c)); [[ $ch == . ]] && continue; ((xx<0||xx>=W)) && continue
      ((clip==1 && yy>=14 && xx>=16)) && continue
      line="${line:0:xx}${ch}${line:xx+1}"
    done
    CANVAS[$yy]=$line
  done
}
scene() { # $1 = linha d'água da marca no lugar de dormir (1) ou tracinhos (0); $2 = folha afundada (1)
  local dy=${2:-0}
  put 0 $((14+dy)) 0 "..VVVVVVVVVVVVVV" ".VVVVVVVVVVVVVVVVVV"
  if [[ $1 == 1 ]]; then put 19 15 0 "LLLLLLLLLLLL"; else put 20 15 0 "WWW..WWWW..W"; fi
  put 0 16 0 "................................" "WW..WWWW...WWW..WWWWW...WW..WWW." "................................" ".WWW...WW..WWWW...WWW...WWWW..WW"
}
emit() { echo "grid $1"; printf '%s\n' "${CANVAS[@]}"; echo end; }
# --- partes do sapo (16 × 10 local) ---
declare -A EYE=( [up]=".GGG. GGPPG GGGGG" [open]=".GGG. GGPPG GGPPG" [left]=".GGG. GPPGG GPPGG" [closed]="..... .GGG. GGGGG" [happy]=".GGG. GPPPG PGGGP"
  [lid]=".GGG. GGGGG GGPPG" [wide]=".GGG. GGPGG GGGGG" [heart]="CC.CC CCCCC GCCCG" [shy]=".GGG. GGGGG GPPGG" [flatL]="GGGGG GPPGG GPPGG" [flatR]="GGGGG GGPPG GGPPG" [smugeye]="..... GPPPG GGGGG" )
declare -A BROW=( [none]="................ ................" [angry]="..GG........GG.. ....GGG..GGG...." [worried]="....GGG..GGG.... ..GG........GG.."
  [raised]="...GGG....GGG... ................" [ind]="..........GGG... ..GGGGG........." )
declare -A MOUTH=( [w]="GBGGBG GGBBGG" [open]="GGBBGG GGBBGG" [open2]="GBBBBG GGBBGG" [smile]="BGGGGB GBBBBG" [laugh]="BBBBBB GBBBBG"
  [frown]="GGBBGG GBGGBG" [flat]="GGGGGG GBBBBG" [step]="GGGBBG GBBGGG" [smug]="GGGGGB GGBBBG" [hmph]="GGGGGG GGGBBB" [tremble]="GGGBGG GGBGBG" [tiny]="GGGGGG GGBBGG" )
declare -A FX=( [none]="" [bang]=".F.. .F.. .F.. .... .F.." [what]="FFF. ...F .FF. .... .F.." [heart]="C.C. CCC. .C.." [vein]="F.F. .... F.F."
  [spark]=".F.. FFF. .F.." [zz]="FFFFF ...F. ..F.. .F... FFFFF" [sweat]=".F.. FF.. FF.." [huff]="..... ..... ..... ..... FF... .FFF." )
FROG=()
frog() { # brows eyeL eyeR mouth blush tear
  local b=(${BROW[$1]}) l=(${EYE[$2]}) r=(${EYE[$3]}) m=(${MOUTH[$4]}) blush=$5 tear=$6
  FROG=("${b[0]}" "${b[1]}" "..${l[0]}..${r[0]}.." "..${l[1]}..${r[1]}.." ".G${l[2]}GG${r[2]}G." ".GGGGGGGGGGGGGG."
        "GGCCG${m[0]}GCCGG" "GGCCG${m[1]}GCCGG" "GGGGGGGGGGGGGGGG" ".GGG........GGG.")
  [[ $blush == 1 ]] && FROG[5]=".GCCGGGGGGGGCCG."
  if [[ $tear == 1 ]]; then FROG[5]="${FROG[5]:0:5}F${FROG[5]:6}"; FROG[6]="${FROG[6]:0:5}F${FROG[6]:6}"; fi
}
expr() { # nome brows eyeL eyeR mouth fx blush tear
  blank; scene 0; frog "$2" "$3" "$4" "$5" "${7:-0}" "${8:-0}"; put 2 4 0 "${FROG[@]}"
  [[ -n ${FX[$6]} ]] && put 19 4 0 ${FX[$6]}; emit "$1"
}
# corpo agachado (sem a linha 5) e esticado (linha 5 repetida, pés juntos)
squash() { SQ=("${FROG[@]:0:5}" "${FROG[@]:6:4}"); SQ2=("${FROG[@]:0:5}" "${FROG[@]:6:2}" "${FROG[9]}"); }
stretch() { ST=("${FROG[@]:0:6}" "${FROG[5]}" "${FROG[@]:6:3}" "..GGG......GGG.."); }
SYM_OPEN=".GGG....GGG. GGPPG..GGPPG GGPPG..GGPPG"; SYM_LEFT=".GGG....GGG. GPPGG..GPPGG GPPGG..GPPGG"; SYM_CLOSED="............ .GGG....GGG. GGGGG..GGGGG"
sleeper() { put 19 12 0 $1; }
{
cat <<'HEAD'
sprite r5-wooglet-v3
name Wooglet na vitória-régia
note Expressões depois dos críticos; a folha arredondada com o corte em V; o pântano em tracinhos (Noite no Nilo).
note Para dormir ele pula na água e vira o símbolo; para acordar, volta pulando para a folha.
eye open
.GGG.
GGPPG
GGPPG
eye left
.GGG.
GPPGG
GPPGG
eye closed
.....
.GGG.
GGGGG
HEAD
blank; scene 0; put 2 4 0 "................" "................" "..11111..11111.." "..22222..22222.." ".G33333GG33333G." ".GGGGGGGGGGGGGG." "GGCCGGBGGBGGCCGG" "GGCCGGGBBGGGCCGG" "GGGGGGGGGGGGGGGG" ".GGG........GGG."; emit base
expr neutro none open open w none
expr falando2 none open open open none
expr falando3 none open open open2 none
expr feliz none happy happy smile none
expr rindo none happy happy laugh none
frog none happy happy open2 0 0; squash; blank; scene 0; put 2 5 0 "${SQ[@]}"; emit rindo2
expr bravinho angry open left frown vein 1
expr indignado none flatL flatR hmph huff
expr surpreso raised wide wide open bang
expr envergonhado none shy shy tremble none 1
expr preocupado worried open open tremble sweat
frog worried lid lid frown 0 1; FROG[5]="${FROG[5]:0:12}F${FROG[5]:13}"; FROG[6]="${FROG[6]:0:12}F${FROG[6]:13}"; FROG[7]="${FROG[7]:0:5}F${FROG[7]:6:6}F${FROG[7]:13}"; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit triste
# orgulhoso: estufado (uma linha mais alto, pés na folha), nariz empinado e brilhos que piscam
frog none smugeye smugeye smug 1 0; stretch
blank; scene 0; put 2 3 0 "${ST[@]}"; put 19 2 0 ".F.." "FFF." ".F.."; put 25 6 0 "F"; emit orgulhoso
blank; scene 0; put 2 3 0 "${ST[@]}"; put 22 4 0 ".F.." "FFF." ".F.."; put 19 1 0 "F"; emit orgulhoso2
expr confuso ind open lid step what
expr apaixonado none heart heart smile heart 1
expr sonolento-bocejo none lid lid open zz
frog none lid lid tiny 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; put 21 6 0 FFF ..F .F. FFF; emit sonolento
# cunt: piscadela e olhar semicerrado com delineado gatinho (cílios só no canto de fora), lábio de beijo
# com arco do cupido e brilho, mão espalmada com as unhas feitas encostada no rosto, estrela vazada rosa
blank; scene 0
put 2 4 0 "................" ".............K.K" "K.K.......GGG.K." ".K.GGG...GBBBG.." ".GBBBBBGGGGPPGG." ".GGGGRRGGRRGGGG." "GCCGRRRRRRRRGCCG" "GCCGRBBBBBBRGCCG" "GGGGGRRCRRRGGGGG" ".GGG........GGG."
put 18 7 0 "R.R.R" "G.G.G" "GGGGG" "GGGG."
put 24 2 0 "..C.." "..C.." "CC.CC" "..C.." "..C.."
emit cunt
# dormindo
blank; scene 1; sleeper "$SYM_CLOSED"; put 26 5 0 FFFFF ...F. ..F.. .F... FFFFF; emit dormindo
blank; scene 1; sleeper "$SYM_CLOSED"; put 23 8 0 FFF ..F .F. FFF; emit dormindo2
# pulo para a água (indo dormir)
frog none open open w 0 0; squash
blank; scene 0; put 2 5 0 "${SQ[@]}"; emit pulo1
frog none closed closed w 0 0; squash; blank; scene 0; put 2 6 0 "${SQ2[@]}"; emit pulo1b
frog none open open open 0 0; stretch; blank; scene 0 1; put 5 1 0 "${ST[@]}"; emit pulo2
frog none happy happy smile 0 0; blank; scene 0; put 8 -1 0 "${FROG[@]}"; emit pulo3
blank; scene 0; put 12 -1 0 "${FROG[@]}"; emit pulo4
blank; scene 0; put 14 1 0 "${FROG[@]}"; emit pulo4b
frog none closed closed open 0 0; stretch; blank; scene 0; put 16 5 1 "${ST[@]}"; emit pulo5
blank; scene 0; put 18 11 0 F...........F F...........F; put 18 9 1 "${ST[@]}"; emit pulo6
blank; scene 1; put 18 11 0 "F..F......F..F" ".F.F......F.F." "..FF......FF.."; emit splash1
blank; scene 1; put 18 9 0 "......FF......"; put 18 12 0 "F............F" ".F..........F."; emit splash2
blank; scene 1; put 20 14 0 "F........F"; emit calma1
blank; scene 1; emit calma
blank; scene 1; put 19 14 0 ".GGG....GGG."; emit emerge1
blank; scene 1; put 19 13 0 ".GGG....GGG." "GGPPG..GGPPG"; emit emerge2
blank; scene 1; sleeper "$SYM_OPEN"; emit simbolo
blank; scene 1; sleeper "$SYM_CLOSED"; emit simbolo-fecha
blank; scene 1; sleeper "$SYM_LEFT"; emit simbolo-olha
blank; scene 1; put 19 13 0 ".GGG....GGG." "GPPGG..GPPGG"; emit simbolo-fundo
# volta para a folha (acordando)
frog none open open open 0 0; stretch; blank; scene 1; put 17 12 0 "F............F" ".F..........F."; put 17 5 1 "${ST[@]}"; emit volta1
frog none happy happy smile 0 0; blank; scene 0; put 19 13 0 "F.........F"; put 13 1 0 "${FROG[@]}"; emit volta2
blank; scene 0; put 9 0 0 "${FROG[@]}"; emit volta2b
frog none open open open 0 0; stretch; blank; scene 0; put 5 1 0 "${ST[@]}"; emit volta3
frog none closed closed w 0 0; squash; blank; scene 0 1; put 2 6 0 "${SQ[@]}"; emit volta4
# ===== R3: animações do dia a dia (v1: revistas pelo Impeccable, pelo crítico de movimento e pelo às cegas) =====
# Uma mão só em todas as poses; objetos com contorno K (legível nos dois temas).
HAND=("G.G.G" "GGGGG" "GGGG.")
HAND_UP=("G.G.G" "GGGGG" ".GGG." "..GG." "...GG")
# ouvindo: pose parada olhando para a caixa de texto (a piscada é a global)
expr ouvindo none shy shy w none
# pensando: olhar para cima, boquinha, bolhas que crescem e estouram com calma
frog none up up tiny 0 0
for i in 1 2 3 4 5; do blank; scene 0; put 2 4 0 "${FROG[@]}"
  ((i<=3)) && put 18 9 0 "F"
  ((i>=2 && i<=4)) && put 19 6 0 "FF" "FF"
  ((i==3)) && put 21 1 0 ".FFF." "F...F" "F...F" ".FFF."
  ((i==4)) && put 21 1 0 "F...F" "....." "....." "F...F"
  emit pensa$i; done
# ferramentas: concentrado (olhos para cima, no objeto), a mão segura, o objeto muda
tool() { local n=$1 ox=$2 oy=$3; shift 3; blank; scene 0; frog none up up tiny 0 0; put 2 4 0 "${FROG[@]}"; put 18 8 0 "${HAND[@]}"; put "$ox" "$oy" 0 "$@"; emit "$n"; }
tool lupa1 18 1 ".KKK." "K...K" "K.F.K" "K...K" ".KKK." "....K" "....."
tool lupa2 19 1 ".KKK." "K...K" "K.F.K" "K...K" ".KKK." "...K." "....."
tool lapis1 19 3 "....CC" "...KK." "..FF.." ".FF..." "KF...."
tool lapis2 19 2 "....CC" "...KK." "..FF.." ".FF..." "KF...."
tool terminal1 19 2 "KKKKKKK" "K.....K" "K.F...K" "K..F..K" "K.F.FFK" "KKKKKKK"
tool terminal2 19 2 "KKKKKKK" "K.....K" "K.F...K" "K..F..K" "K.F...K" "KKKKKKK"
tool web1 19 2 ".FFF." "F.FFF" "FFFFF" "FFF.F" ".FFF."
tool web2 19 2 ".FFF." "FFF.F" "FFFFF" "F.FFF" ".FFF."
# terminou: pulinho feliz (o longo) e só o brilho (o curto)
frog none happy happy smile 1 0; squash; stretch
SPARK=(".F." "F.F" ".F.")
blank; scene 0; put 2 5 0 "${SQ[@]}"; emit fim1
blank; scene 0 1; put 2 1 0 "${ST[@]}"; emit fim2
blank; scene 0; put 2 1 0 "${FROG[@]}"; emit fim3
blank; scene 0 1; put 2 6 0 "${SQ[@]}"; emit fim4
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 20 4 0 "${SPARK[@]}"; emit fim5
# esperando aprovação: olha para você e levanta a mão (sem "?")
frog none open open w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 18 8 0 "${HAND[@]}"; emit aprova1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 17 3 0 "${HAND_UP[@]}"; emit aprova2
# guardando memória: livrinho aberto com fitinha; o texto cresce na página direita
diario() { blank; scene 0; frog none up up tiny 0 0; put 2 4 0 "${FROG[@]}"; put 18 8 0 "KKK.KKK" "KF.K..K" "K..K..K" "KKKKKKK"; put 21 12 0 "C"; put "$1" 5 0 "..C" ".F." "K.."; [[ -n ${2:-} ]] && put 22 9 0 "$2"; emit "$3"; }
diario 20 "" diario1
diario 21 "F" diario2
diario 22 "FF" diario3
# erro: o susto (surpreso) e depois preocupado, parado
expr erro worried lid lid frown sweat
# raras do ocioso
# mosca: chega em 3 passos, ele mira, a língua pega, mastiga (bochecha alterna) e fica feliz
FLY=("L.L" ".K.")
frog none open open w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 27 2 0 "${FLY[@]}"; emit mosca1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 25 3 0 "${FLY[@]}"; emit mosca1b
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 23 4 0 "${FLY[@]}"; emit mosca2
frog none open open tiny 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; put 23 4 0 "${FLY[@]}"; emit mosca-mira
frog none open open open 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; put 10 10 0 "CCC"; put 13 9 0 "CCC"; put 16 8 0 "CCC"; put 19 7 0 "CC"; put 20 5 0 "${FLY[@]}"; emit mosca3
frog none happy happy w 1 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit mosca4
frog none happy happy tiny 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit mosca5
frog none happy happy smile 1 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit mosca6
# ribbit: o papo infla embaixo do queixo, a nota sobe e some
frog none happy happy w 0 0
NOTE=(".FF" ".F." "FF.")
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 8 12 0 "CCCC"; put 21 4 0 "${NOTE[@]}"; emit ribbit1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 7 12 0 "CCCCCC" ".CCCC."; put 22 2 0 "${NOTE[@]}"; emit ribbit2
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 8 12 0 "CCCC"; put 23 0 0 "${NOTE[@]}"; emit ribbit3
# bolha: sobe da água em passos de 3 px e estoura; os olhos acompanham
BUB=(".F." "F.F" ".F.")
for i in 1 2 3 4 5; do case $i in 1|2) e=lid;; 3) e=open;; *) e=up;; esac; frog none $e $e w 0 0
  blank; scene 0; put 2 4 0 "${FROG[@]}"
  case $i in 1) put 26 16 0 "${BUB[@]}";; 2) put 26 13 0 "${BUB[@]}";; 3) put 26 10 0 "${BUB[@]}";; 4) put 26 7 0 "${BUB[@]}";; 5) put 25 4 0 "F...F" "....." "F...F";; esac
  emit bolha$i; done
# coçar o olho: a mão vem de fora e esfrega o olho direito (fechado)
frog none open closed w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 15 5 0 "GGG" "PPGG" "..GG" "..GG"; emit cocar1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 15 6 0 "GGG" "PPGG" "..GG"; emit cocar2
# espreguiçar: estica com os braços presos aos ombros e boceja
frog none closed closed open 0 0; stretch
blank; scene 0; put 2 1 0 "${ST[@]}"; put 0 1 0 "G.." "G.." ".G." ".G." "..G"; put 17 1 0 "..G" "..G" ".G." ".G." "G.."; emit espreguica1
frog none closed closed tiny 0 0; squash; blank; scene 0; put 2 5 0 "${SQ[@]}"; emit espreguica2
# ===== R5: carinho (clique no sapo) =====
# Um afago: a cabeça afunda com o toque (olhos fechados de gosto), volta feliz e corada, e corações sobem em
# arco, um de cada vez, ficando menores no alto até sumir. Sem mão na cena: o toque é o seu.
HEART=("CC.CC" "CCCCC" ".CCC." "..C..")
HEART_S=("C.C" "CCC" ".C.")
HEART_T=("C.C" ".C.")
frog none closed closed w 0 0; squash; blank; scene 0 1; put 2 6 0 "${SQ[@]}"; emit carinho1
# v2: o afago se encosta na mão, corado (o rubor nasce do toque)
frog none closed closed w 1 0; squash; blank; scene 0 1; put 2 6 0 "${SQ[@]}"; emit carinho1b
frog none happy happy smile 1 0; squash; SQH=("${SQ[@]}")
# o coração 1 nasce pequeno; cada coração novo vem com um pufe (agachado 1 px)
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 19 8 0 "${HEART_S[@]}"; emit carinho2
blank; scene 0; put 2 5 0 "${SQH[@]}"; put 20 4 0 "${HEART[@]}"; put 19 9 0 "${HEART_S[@]}"; emit carinho3
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 22 1 0 "${HEART_S[@]}"; put 18 6 0 "${HEART[@]}"; emit carinho4
blank; scene 0; put 2 5 0 "${SQH[@]}"; put 23 0 0 "${HEART_T[@]}"; put 19 3 0 "${HEART_S[@]}"; put 24 8 0 "${HEART_S[@]}"; emit carinho5
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 20 0 0 "${HEART_T[@]}"; put 26 5 0 "${HEART_S[@]}"; emit carinho6
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 25 2 0 "${HEART_T[@]}"; emit carinho7
frog none happy happy smile 1 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit carinho8
echo "anim orgulhoso loop"; echo "frame dur=420 grid=orgulhoso"; echo "frame dur=420 grid=orgulhoso2"
for g in neutro feliz bravinho indignado surpreso envergonhado preocupado triste confuso apaixonado cunt sonolento; do echo "anim $g"; echo "frame grid=$g"; done
echo "anim falando loop"; for f in "180 neutro" "160 falando2" "140 neutro" "200 falando3"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim carinho"; for f in "120 carinho1" "300 carinho1b" "220 carinho2" "240 carinho3" "240 carinho4" "260 carinho5" "260 carinho6" "280 carinho7" "450 carinho8" "250 feliz"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim rindo loop"; for f in "140 rindo" "140 rindo2" "140 rindo" "140 rindo2" "140 rindo" "300 rindo2"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim dormindo loop"; echo "frame dur=2500 grid=dormindo2"; echo "frame dur=2500 grid=dormindo"
echo "anim indo-dormir"
for f in "900 sonolento-bocejo" "220 pulo1" "140 pulo1b" "80 pulo2" "90 pulo3" "90 pulo4" "80 pulo4b" "80 pulo5" "70 pulo6" "120 splash1" "140 splash2" "250 calma1" "400 calma" "300 emerge1" "300 emerge2" "700 simbolo" "600 simbolo-fecha"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim acordando"
for f in "150 simbolo-fecha" "500 simbolo" "120 simbolo-fecha" "200 simbolo" "700 simbolo-olha" "160 simbolo-fundo" "80 volta1" "90 volta2" "100 volta2b" "90 volta3" "240 volta4" "700 espreguica1" "220 espreguica2" "160 neutro" "600 feliz"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim ouvindo"; echo "frame grid=ouvindo"
echo "anim pensando loop"; for f in "500 pensa1" "500 pensa2" "700 pensa3" "200 pensa4" "900 pensa5"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim lupa loop"; echo "frame dur=450 grid=lupa1"; echo "frame dur=450 grid=lupa2"
echo "anim lapis loop"; for f in "320 lapis1" "320 lapis2" "320 lapis1" "320 lapis2" "320 lapis1" "920 lapis2"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim terminal loop"; echo "frame dur=530 grid=terminal1"; echo "frame dur=530 grid=terminal2"
echo "anim web loop"; echo "frame dur=450 grid=web1"; echo "frame dur=450 grid=web2"
echo "anim terminou"; for f in "120 fim1" "90 fim2" "140 fim3" "120 fim4" "1100 fim5" "600 feliz"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim terminou-curto"; echo "frame dur=700 grid=fim5"; echo "frame dur=600 grid=feliz"
echo "anim aprovacao loop"; for f in "700 aprova2" "700 aprova1" "700 aprova2" "700 aprova1" "700 aprova2" "4000 aprova1"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim guardando loop"; for f in "300 diario1" "300 diario2" "600 diario3"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim erro"; echo "frame dur=140 grid=surpreso"; echo "frame dur=4000 grid=erro"
echo "anim mosca"; for f in "500 mosca1" "400 mosca1b" "400 mosca2" "150 mosca-mira" "120 mosca3" "200 mosca4" "180 mosca5" "200 mosca4" "180 mosca5" "1000 mosca6"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim ribbit"; for f in "250 ribbit1" "320 ribbit2" "250 ribbit3" "400 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim bolha"; for f in "400 bolha1" "350 bolha2" "350 bolha3" "350 bolha4" "250 bolha5" "600 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim cocar-olho"; for f in "200 cocar1" "160 cocar2" "160 cocar1" "160 cocar2" "300 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim espreguicar"; for f in "260 espreguica2" "900 espreguica1" "260 espreguica2" "500 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
} > wooglet.px
echo ok
