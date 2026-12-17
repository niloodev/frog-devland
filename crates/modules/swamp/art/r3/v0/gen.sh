#!/usr/bin/env bash
# Gera wooglet.px (R3 v0: animações do dia a dia sobre a R2 v4): expressões na vitória-régia + pulo para a água e volta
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
  [lid]=".GGG. GGGGG GGPPG" [wide]=".GGG. GGPGG GGGGG" [heart]="CC.CC CCCCC GCCCG" [shy]=".GGG. GGGGG GPPGG" )
declare -A BROW=( [none]="................ ................" [angry]="..GG........GG.. ....GGG..GGG...." [worried]="....GGG..GGG.... ..GG........GG.."
  [raised]="...GGG....GGG... ................" [ind]="..........GGG... ..GGGGG........." )
declare -A MOUTH=( [w]="GBGGBG GGBBGG" [open]="GGBBGG GGBBGG" [open2]="GBBBBG GGBBGG" [smile]="BGGGGB GBBBBG" [laugh]="BBBBBB GBBBBG"
  [frown]="GGBBGG GBGGBG" [flat]="GGGGGG GBBBBG" [step]="GGGBBG GBBGGG" [smug]="GGGGGB GGBBBG" [tremble]="GGGBGG GGBGBG" [tiny]="GGGGGG GGBBGG" )
declare -A FX=( [none]="" [bang]=".F.. .F.. .F.. .... .F.." [what]="FFF. ...F .FF. .... .F.." [heart]="C.C. CCC. .C.." [vein]="F.F. .... F.F."
  [spark]=".F.. FFF. .F.." [zz]="FFFFF ...F. ..F.. .F... FFFFF" [sweat]=".F.. FFF. FFF." )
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
sprite r3-wooglet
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
expr rindo2 none happy happy open2 none
expr bravinho angry open left frown vein 1
expr indignado ind lid lid flat none
expr surpreso raised wide wide open bang
expr envergonhado none shy shy tremble none 1
expr preocupado worried open open frown sweat
expr triste worried lid lid frown none 0 1
expr orgulhoso none happy happy smug spark
expr confuso ind open lid step what
expr apaixonado none heart heart smile heart 1
expr sonolento none lid lid open zz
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
# ===== R3: animações do dia a dia =====
HAND_UP=("G.G.G" "GGGGG" ".GGG." ".GG..")
# ouvindo: olha para a caixa de texto (embaixo, à esquerda)
expr ouvindo none shy shy w none
blank; scene 0; frog none closed closed w 0 0; put 2 4 0 "${FROG[@]}"; emit ouvindo-pisca
# pensando: olhos para cima, bolhas subindo
frog none up up flat 0 0
for i in 1 2 3 4; do blank; scene 0; put 2 4 0 "${FROG[@]}"
  ((i>=1 && i<=3)) && put 18 9 0 "F"
  ((i>=2)) && put 19 6 0 "FF" "FF"
  ((i>=3)) && put 21 1 0 ".FFF." "F...F" "F...F" ".FFF."
  ((i==4)) && put 21 1 0 "....." "....." "....."
  emit pensa$i; done
# ferramentas: olhos para baixo, a mão segura o objeto ao lado do rosto
tool() { # nome objeto-x objeto-y linhas...
  local n=$1 ox=$2 oy=$3; shift 3; blank; scene 0; frog none lid lid flat 0 0; put 2 4 0 "${FROG[@]}"; put 18 9 0 "GG" "GGG" "GG."; put "$ox" "$oy" 0 "$@"; emit "$n"; }
tool lupa1 19 3 ".LLL." "L...L" "L.F.L" "L...L" ".LLL." "....G" ".....G"
tool lupa2 20 3 ".LLL." "L...L" "L.F.L" "L...L" ".LLL." "...G." "..G.."
tool lapis1 19 3 "....C" "...F." "..F.." ".F..." "P...."
tool lapis2 19 4 "....C" "...F." "..F.." ".F..." "P...."
tool terminal1 19 3 "LLLLLLL" "L.....L" "L.F...L" "L..F..L" "L.F.FFL" "LLLLLLL"
tool terminal2 19 3 "LLLLLLL" "L.....L" "L.F...L" "L..F..L" "L.F...L" "LLLLLLL"
tool web1 19 3 ".FFF." "F.F.F" "FFFFF" "F.F.F" ".FFF."
tool web2 19 3 ".FFF." "FF.FF" "FFFFF" "FF.FF" ".FFF."
# terminou: pulinho feliz na folha
frog none happy happy smile 1 0; squash; stretch
blank; scene 0; put 2 5 0 "${SQ[@]}"; emit fim1
blank; scene 0 1; put 2 1 0 "${ST[@]}"; emit fim2
blank; scene 0; put 2 1 0 "${FROG[@]}"; emit fim3
blank; scene 0 1; put 2 5 0 "${SQ[@]}"; emit fim4
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 20 4 0 ".F.." "FFF." ".F.."; emit fim5
# esperando aprovação: olha para você e levanta a mãozinha
frog none open open w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 18 4 0 "${HAND_UP[@]}"; put 18 9 0 "G"; put 24 2 0 "FFF." "...F" ".FF." "...." ".F.."; emit aprova1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 18 3 0 "${HAND_UP[@]}"; put 18 7 0 "G" "G"; put 24 2 0 "FFF." "...F" ".FF." "...." ".F.."; emit aprova2
# guardando memória: escreve no diário
diario() { blank; scene 0; frog none lid lid tiny 0 0; put 2 4 0 "${FROG[@]}"; put 18 8 0 "LLLLLL" "L.FF.L" "L....L" "LLLLLL"; put 18 11 0 "GG"; put "$1" 6 0 "..C" ".F." "P.."; [[ -n ${2:-} ]] && put 19 9 0 "$2"; emit "$3"; }
diario 19 "" diario1
diario 21 "FF" diario2
diario 22 "FFF" diario3
# erro: um susto curto e cara de preocupado, sem drama
expr erro worried closed closed frown sweat
# raras do ocioso
# mosca: a mosca chega, ele acompanha, a língua pega, mastiga e fica feliz
frog none open open w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 27 2 0 "C.C" ".P."; emit mosca1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 23 4 0 "C.C" ".P."; emit mosca2
frog none open open open 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; put 10 10 0 "CCC"; put 13 9 0 "CCC"; put 16 8 0 "CCC"; put 19 7 0 "CC"; put 20 5 0 "C.C" ".P."; emit mosca3
frog none closed closed w 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit mosca4
frog none closed closed tiny 0 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit mosca5
frog none happy happy smile 1 0; blank; scene 0; put 2 4 0 "${FROG[@]}"; emit mosca6
# ribbit: o papo infla embaixo da boca, com uma notinha
frog none closed closed w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 8 12 0 "CCCC"; put 21 4 0 ".FF" ".F." "FF."; emit ribbit1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 7 11 0 ".CCCC." "CCCCCC" ".CCCC."; put 22 2 0 ".FF" ".F." "FF."; emit ribbit2
# bolha: sobe da água e estoura; ele acompanha com os olhos
for i in 1 2 3 4; do frog none up up w 0 0; [[ $i == 1 ]] && frog none open open w 0 0
  blank; scene 0; put 2 4 0 "${FROG[@]}"
  case $i in 1) put 26 16 0 ".F." "F.F" ".F.";; 2) put 26 12 0 ".F." "F.F" ".F.";; 3) put 26 8 0 ".F." "F.F" ".F.";; 4) put 25 5 0 "F...F" "....." "F...F";; esac
  emit bolha$i; done
# coçar o olho: a mão sobe até o olho direito
frog none open closed w 0 0
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 14 5 0 "GGG" "GGGG" ".GG"; emit cocar1
blank; scene 0; put 2 4 0 "${FROG[@]}"; put 14 6 0 "GGG" "GGGG" ".GG"; emit cocar2
# espreguiçar: estica, braços para cima, bocejo
frog none closed closed open 0 0; stretch
blank; scene 0; put 2 1 0 "${ST[@]}"; put 1 1 0 G G G G G G G G; put 18 1 0 G G G G G G G G; emit espreguica1
frog none closed closed open 0 0; squash; blank; scene 0; put 2 5 0 "${SQ[@]}"; emit espreguica2
for g in neutro feliz bravinho indignado surpreso envergonhado preocupado triste orgulhoso confuso apaixonado cunt sonolento; do echo "anim $g"; echo "frame grid=$g"; done
echo "anim falando loop"; for f in "180 neutro" "160 falando2" "140 neutro" "200 falando3"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim rindo loop"; echo "frame dur=150 grid=rindo"; echo "frame dur=150 grid=rindo2"
echo "anim dormindo loop"; echo "frame dur=2500 grid=dormindo2"; echo "frame dur=2500 grid=dormindo"
echo "anim indo-dormir"
for f in "900 sonolento" "220 pulo1" "140 pulo1b" "80 pulo2" "90 pulo3" "90 pulo4" "80 pulo4b" "80 pulo5" "70 pulo6" "120 splash1" "140 splash2" "250 calma1" "400 calma" "300 emerge1" "300 emerge2" "700 simbolo" "600 simbolo-fecha" "1400 dormindo2" "1400 dormindo"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim acordando"
for f in "900 dormindo" "500 simbolo" "120 simbolo-fecha" "200 simbolo" "700 simbolo-olha" "160 simbolo-fundo" "80 volta1" "90 volta2" "100 volta2b" "90 volta3" "240 volta4" "160 neutro" "900 feliz" "1500 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim ouvindo"; echo "frame dur=2600 grid=ouvindo"; echo "frame dur=110 grid=ouvindo-pisca"; echo "frame dur=1800 grid=ouvindo"
echo "anim pensando loop"; for f in "320 pensa1" "320 pensa2" "420 pensa3" "300 pensa4"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim lupa loop"; echo "frame dur=320 grid=lupa1"; echo "frame dur=320 grid=lupa2"
echo "anim lapis loop"; echo "frame dur=180 grid=lapis1"; echo "frame dur=180 grid=lapis2"
echo "anim terminal loop"; echo "frame dur=500 grid=terminal1"; echo "frame dur=500 grid=terminal2"
echo "anim web loop"; echo "frame dur=300 grid=web1"; echo "frame dur=300 grid=web2"
echo "anim terminou"; for f in "120 fim1" "90 fim2" "140 fim3" "120 fim4" "1100 fim5" "600 feliz"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim aprovacao loop"; echo "frame dur=700 grid=aprova1"; echo "frame dur=700 grid=aprova2"
echo "anim guardando loop"; for f in "260 diario1" "260 diario2" "260 diario3"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim erro"; echo "frame dur=140 grid=surpreso"; echo "frame dur=2400 grid=erro"
echo "anim mosca"; for f in "700 mosca1" "500 mosca2" "120 mosca3" "200 mosca4" "180 mosca5" "180 mosca4" "180 mosca5" "1000 mosca6"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim ribbit"; for f in "250 ribbit1" "300 ribbit2" "200 ribbit1" "300 ribbit2" "400 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim bolha"; for f in "500 bolha1" "450 bolha2" "450 bolha3" "250 bolha4" "600 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim cocar-olho"; for f in "200 cocar1" "160 cocar2" "160 cocar1" "160 cocar2" "300 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
echo "anim espreguicar"; for f in "260 espreguica2" "900 espreguica1" "260 espreguica2" "500 neutro"; do set -- $f; echo "frame dur=$1 grid=$2"; done
} > wooglet.px
echo ok
