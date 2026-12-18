#!/usr/bin/env perl
# R7 v3: depois do teste às cegas (13/13) e do crítico visual (6,8) da v2. (v2: sem sobrancelhas, boca de ventríloquo, cor pelo significado; v1: respiração.)
# Atuação: olhos da logo com variações à mão em 2× (a cúpula nunca muda), sobrancelhas de feltro (D)
# por cima das cúpulas, a linha da boca (sorriso, reta, triste, tremida, bico), a dobradiça, o blush,
# as mãos na borda do palco e efeitos (F, ou C quando é coração/estrela).
# Cena 44 × 30 px. Gera wooglet.px nesta pasta; depois `cargo run -p swamp --example px -- wooglet.px wooglet.txt`.
use strict;
use warnings;
use File::Basename qw(dirname);

my ($W, $H) = (44, 30);
my @C;
sub blank { @C = map { [('.') x $W] } 1 .. $H }
# put x y linhas...: escreve os pixels que não são '.'
sub put {
    my ($x, $y, @rows) = @_;
    for my $r (0 .. $#rows) {
        my $yy = $y + $r;
        next if $yy < 0 || $yy >= $H;
        my @ch = split //, $rows[$r];
        for my $c (0 .. $#ch) {
            next if $ch[$c] eq '.';
            my $xx = $x + $c;
            next if $xx < 0 || $xx >= $W;
            $C[$yy][$xx] = $ch[$c];
        }
    }
}
sub grid { my $n = shift; "grid $n\n" . join('', map { join('', @$_) . "\n" } @C) . "end\n" }

# --- lago (wallpaper "Noite no Nilo"): curtos e densos perto do horizonte, longos e espaçados embaixo ---
# [linha, comprimento mín, máx, vão mín, máx]; sorteio com semente fixa. Faixa de reflexo Y em x 37-40.
my @LAKE = ([16, 2, 3, 2, 4], [18, 2, 4, 2, 4], [20, 3, 5, 2, 5], [22, 3, 6, 3, 5], [24, 4, 8, 3, 6], [27, 6, 10, 3, 7], [29, 7, 12, 4, 8]);
my @WATER;
{
    srand(20261218);
    for my $l (@LAKE) {
        my ($y, $lo, $hi, $glo, $ghi) = @$l;
        my $x = int(rand($ghi));
        while ($x < $W) {
            my $n = $lo + int(rand($hi - $lo + 1));
            push @WATER, [$y, $x, $n];
            $x += $n + $glo + int(rand($ghi - $glo + 1));
        }
    }
}
sub water {
    for my $d (@WATER) {
        my ($y, $x, $n) = @$d;
        for my $xx ($x .. $x + $n - 1) { $C[$y][$xx] = ($xx >= 37 && $xx <= 40) ? 'Y' : 'W' if $xx < $W }
    }
}
# --- vitória-régia: parede de dentro iluminada atrás (J), superfície O com nervuras J de 1 px que saem do
# meio, parede de fora (Q) na frente e uma linha d'água quebrada no contato ---
my @PAD = (
    q(..........JJJJJJJJJJJJ..........),
    q(......JJJJOOOOOOOOOOOOJJJJ......),
    q(...JJJOOOOOOOOOOOOOOOOOOOOJJJ...),
    q(.QJOOOOOOOOOOOOOOOOOOOOOOOOOOJQ.),
    q(QOOJJJJOOOOOOOOOOOOOOOOOOJJJJOOQ),
    q(QOOOOOJJJJOOOOOOOOOOOOJJJJOOOOOQ),
    q(.QOOOOOOOOJJJOOOOOOJJJOOOOOOOOQ.),
    q(..QQOOOOOOOOOOOOOOOOOOOOOOOOQQ..),
    q(...QQQQQQQQQQQQQQQQQQQQQQQQQQ...),
    q(.....QQQQQQQQQQQQQQQQQQQQQQ.....),
    q(...WWW..WWWWWWW..WWWWW..WWWW....),
);
length($_) == 32 or die "folha: $_" for @PAD;
my ($PX, $PY) = (3, 17);
sub pad { my ($from) = @_; $from //= 0; put($PX, $PY + $from, @PAD[$from .. $#PAD]) }

# --- olhos da logo (cúpula 5 × 3, pupila à direita), 1× ou 2× exatos; o fechado ganha pálpebra ---
my %EYE = (
    open   => ['.GGG.', 'GGPPG', 'GGPPG'],
    left   => ['.GGG.', 'GPPGG', 'GPPGG'],
    half   => ['.GGG.', 'GGGGG', 'GGPPG'],
    closed => ['.GGG.', 'GGGGG', 'GPPPG'],
);
# 2× (v2, pedido do usuário): sem sobrancelhas; quem atua é o formato do olho. A cúpula da logo é o
# olho em repouso; nos humores ela se inclina (bravo: o lado de dentro desce; preocupado/triste: o de
# fora desce), arredonda (surpreso), achata (indignado, confuso) ou vira arco (feliz, rindo).
my %EYE2 = (
    closed   => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGPG', 'GGPPPPPPGG', 'GGGGGGGGGG'],
    happy    => ['..GGGGGG..', '..GGGGGG..', 'GGGPPPPGGG', 'GGPGGGGPGG', 'GGGGGGGGGG', 'GGGGGGGGGG'],
    laugh    => ['..........', '..GGGGGG..', 'GGGPPPPGGG', 'GGPGGGGPGG', 'GGGGGGGGGG', 'GGGGGGGGGG'],
    wide     => ['.GGGGGGGG.', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGGGGPPGGG', 'GGGGGPPGGG', 'GGGGGGGGGG'],
    angryL   => ['..GGG.....', '..GGGGG...', 'GGGGGGGDD.', 'GGGGPPPDGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    angryR   => ['.....GGG..', '...GGGGG..', '.GGDDGGGGG', 'GGGGDPPPGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    sadL     => ['.....GGG..', '...GGGGG..', '.GGGGGGGGG', 'GGGGGGGGGG', 'GGGGPPPPGG', 'GGGGPPPPGG'],
    sadR     => ['..GGG.....', '..GGGGG...', 'GGGGGGGGG.', 'GGGGGGGGGG', 'GGGGPPPPGG', 'GGGGPPPPGG'],
    flatleft => ['..........', '..........', 'DDDDDDDDDD', 'GGPPPPGGGG', 'GGPPPPGGGG', 'GGGGGGGGGG'],
    squint   => ['..........', '..........', '..........', 'DDDDDDDDDD', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    smug     => ['..........', '..DDDDDD..', 'DDDDDDDDDD', 'GGGGPPPPGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    down     => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGGGPPPPGG', 'GGGGPPPPGG'],
    heart    => ['..GGGGGG..', '..GGGGGG..', 'GGJCGGJCGG', 'GGCCCCCCGG', 'GGGCCCCGGG', 'GGGGCCGGGG'],
    proud    => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGPGGGGPGG', 'GGGPPPPGGG', 'GGGGGGGGGG'],
    downleft => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGPPPPGGGG', 'GGPPPPGGGG'],
);
# preocupado (v3): a cúpula do triste com a pupila pequena, que treme 1 px no 2º quadro
my @WL = ('.....GGG..', '...GGGGG..', '.GGGGGGGGG');
my @WR = ('..GGG.....', '..GGGGG...', 'GGGGGGGGG.');
$EYE2{worriedL}  = [@WL, 'GGGGGPPGGG', 'GGGGGPPGGG', 'GGGGGGGGGG'];
$EYE2{worriedR}  = [@WR, 'GGGGGPPGGG', 'GGGGGPPGGG', 'GGGGGGGGGG'];
$EYE2{worriedL2} = [@WL, 'GGGGPPGGGG', 'GGGGPPGGGG', 'GGGGGGGGGG'];
$EYE2{worriedR2} = [@WR, 'GGGGPPGGGG', 'GGGGPPGGGG', 'GGGGGGGGGG'];
sub eye {
    my ($s, $v) = @_;
    return @{ $EYE2{$v} } if $s == 2 && $EYE2{$v};
    my @out;
    for my $r (@{ $EYE{$v} }) { my $w = join '', map { $_ x $s } split //, $r; push @out, ($w) x $s }
    @out;
}

# O molde do Palco (R6 v3).
my %PALCO = (
    scale => 2, eyeL => [2, 0], eyeR => [14, 0], at => [6, 7], mouth => 9, squash => [6],
    tpl => [
        '..........................',
        '..........................',
        '..........................',
        '..........................',
        '..HGGGGGGGGGDDGGGGGGGGGD..',
        '.HHGGGGGGGGGGGGGGGGGGGGGD.',
        'HHHGGGGGGGGGGGGGGGGGGGGGDD',
        'GGCCGGGGGGGGGGGGGGGGGGCCDD',
        'BDGGGGGGGGGGGGGGGGGGGGGGDB',
        'DBBBBBBBBBBBBBBBBBBBBBBBBD',
        'DGGGGGGGGGGGGGGGGGGGGGGGGD',
        '.DGGGUUUUUUUUUUUUUUUUGGGD.',
        '..DDGGUUUUUUUUUUUUUUGGDD..',
        '....DDDGGGGGGGGGGGGDDD....',
        '......DGGGGGGGGGGGGD......',
    ],
);

# Linha da boca fechada (v2): a boca do boneco de ventríloquo tem sempre o mesmo tamanho; o humor muda
# só os cantos (sorriso, reto, triste, de lado), o meio tremido e, no cunt, os lábios pintados.
sub mouth_shape {
    my ($t, $m, $s) = @_;
    return if !$s || $s eq 'smile';
    my $w = length $t->[$m];
    my $c = int($w / 2);
    my $set = sub { my ($r, $i, $ch) = @_; substr($t->[$r], $i, 1) = $ch };
    my $downR = sub { $set->($m - 1, $w - 1, 'D'); $set->($m, $w - 2, 'G'); $set->($m + 1, $_, 'B') for $w - 3, $w - 2 };
    if ($s eq 'flat') {
        $set->($m - 1, 0, 'D'); $set->($m - 1, $w - 1, 'D');
    } elsif ($s eq 'frown') {
        $set->($m - 1, 0, 'D'); $set->($m - 1, $w - 1, 'D');
        $set->($m, 1, 'G'); $set->($m, $w - 2, 'G');
        $set->($m + 1, $_, 'B') for 1, 2, $w - 3, $w - 2;
    } elsif ($s eq 'wavy') {
        $set->($m - 1, 0, 'D'); $set->($m - 1, $w - 1, 'D');
        for my $seg (1, 3) {
            for my $i ($c - 6 + 3 * $seg .. $c - 4 + 3 * $seg) { $set->($m, $i, 'G'); $set->($m + 1, $i, 'B') }
        }
    } elsif ($s eq 'sulk') {                      # um canto reto, o outro caído
        $set->($m - 1, 0, 'D');
        $downR->();
    } elsif ($s eq 'smirk') {                     # um canto reto, o outro sobe mais
        $set->($m - 1, 0, 'D');
        $set->($m - 1, $w - 2, 'B');
    } elsif ($s eq 'asym') {                      # um canto sobe, o outro cai
        $downR->();
    } elsif ($s eq 'lips') {                      # cunt: lábios grandes pintados na boca inteira
        $set->($m - 1, 0, 'D'); $set->($m - 1, $w - 1, 'D');
        $set->($m - 1, $_, 'R') for 3 .. $w - 4;
        $set->($m + 1, $_, 'R') for 3 .. $w - 4;
        $set->($m + 2, $_, 'R') for 6 .. $w - 7;
        $set->($m - 2, $_, 'R') for $c - 3, $c - 2, $c + 1, $c + 2;
        $set->($m + 1, $_, 'J') for $c - 4, $c - 3;
    }
}

# Fantoche (boca da R6 v3) com opções: k, eL/eR, dy, mouth, blush, gasp (boca aberta sem
# língua), breath (respirar: a cabeça enche 1 px, repete uma linha lisa). Devolve a linha de cima.
sub frog {
    my ($p, %o) = @_;
    my ($k, $dy, $bth) = ($o{k} // 0, $o{dy} // 0, $o{breath} ? 1 : 0);
    my @t = @{ $p->{tpl} };
    my $w0 = length $t[0];
    my $m = $p->{mouth};
    mouth_shape(\@t, $m, $o{mouth}) if $k <= 0;
    if ($o{blush}) {
        substr($t[7], $_, 1) = 'C' for 1 .. 4, $w0 - 5 .. $w0 - 2;
        substr($t[6], $_, 1) = 'C' for 2, 3, $w0 - 4, $w0 - 3;
    }
    my @U = map { [split //, $_] } @t[0 .. $m - 1];
    for my $side (['eyeL', $o{eL} // 'open'], ['eyeR', $o{eR} // $o{eL} // 'open']) {
        my ($ex, $ey) = @{ $p->{ $side->[0] } };
        my @rows = eye($p->{scale}, $side->[1]);
        for my $r (0 .. $#rows) {
            my @ch = split //, $rows[$r];
            for my $c (0 .. $#ch) { $U[$ey + $r][$ex + $c] = $ch[$c] if $ch[$c] ne '.' }
        }
    }
    my @up = map { join '', @$_ } @U;
    my ($x, $y) = @{ $p->{at} };
    $y += $dy;
    my $sq = $p->{squash}[0];
    my $top;
    if ($k == 0) {
        splice(@up, $sq, 0, $up[$sq]) if $bth;
        put($x, $y + $m, @t[$m .. $#t]);
        $top = $y - $bth;
        put($x, $top, @up);
    } elsif ($k < 0) {
        splice(@up, $sq, 1) unless $bth;
        put($x, $y + $m, @t[$m .. $#t]);
        $top = $y + 1 - $bth;
        put($x, $top, @up);
    } else {
        my $cut = $k >= 4 ? 2 : $k >= 2 ? 1 : 0;
        $cut = @{ $p->{squash} } if $cut > @{ $p->{squash} };
        splice(@up, $_, 1) for @{ $p->{squash} }[0 .. $cut - 1];
        splice(@up, $sq, 0, $up[$sq]) if $bth;
        my $drop = $k >= 4 ? 1 : 0;
        my $n = $k + $drop;
        my ($a, $b) = (index($t[$m], 'B') - 1, rindex($t[$m], 'B') + 1);
        my $inset = sub { 1 + int(($n - $_[0] + 1) / 2) };
        {
            my @r = split //, $up[-1];
            my ($l, $h) = ($a + $inset->(0), $b - $inset->(0));
            for my $i (0 .. $#r) {
                $r[$i] = 'D' if $r[$i] eq 'B';
                $r[$i] = 'D' if $k >= 2 && $i >= $l && $i <= $h && $r[$i] =~ /[GHC]/;
            }
            $up[-1] = join '', @r;
            if ($k >= 4) { my $c = int($w0 / 2); substr($up[-2], $c - 4, 8) =~ s/[GHC]/D/g }
        }
        put($x, $y + $m + 1 + $drop, @t[$m + 1 .. $#t]);
        my $span = sub {
            my ($s, $w, $tw, $ch) = @_;
            $tw = int($tw + 0.5);
            $tw++ if ($w - $tw) % 2;
            $tw = $w if $tw > $w;
            substr($$s, ($w - $tw) / 2, $tw) = $ch x $tw if $tw > 0;
            $tw;
        };
        my $tongue = !$o{gasp};
        for my $j (0 .. $n) {
            my $in = $inset->($j);
            my $w = $b - $a - 1 - 2 * $in;
            my $mid = 'I' x $w;
            if ($j == 0) {
                $span->(\$mid, $w, $w * 0.75, 'T') if $n >= 4;
            } elsif ($j < $n) {
                my $f = $n >= 4 ? ($j == 1 ? 0.25 : $j == 2 ? 0.5 : 0.55) : 0.4;
                my $tw = $w * $f;
                $tw = 10 if $tw > 10;
                my $th = $span->(\$mid, $w, $tw, 'B');
                $span->(\$mid, $w, $th - 2, 'T') if $tongue && $j == $n - 1 && $n >= 3;
            } elsif (!$tongue) {
            } elsif ($n >= 3) {
                my $tw = $span->(\$mid, $w, $w * 0.6, 'T');
                substr($mid, ($w - $tw) / 2 + 2, 2) = 'JJ';
            } else {
                $span->(\$mid, $w, 8, 'T');
            }
            put($x, $y + $m - $k + $j, ('.' x $a) . 'D' . ($in == 1 ? 'B' : ('G' x ($in - 1)) . 'D') . $mid . ($in == 1 ? 'B' : 'D' . ('G' x ($in - 1))) . 'D');
        }
        $top = $y - $k + $cut - $bth;
        put($x, $top, @up);
    }
    $top;
}

# Mãos (v1): na borda do palco; fora dela levam contorno D e dedos para cima.
my $HAND = ['.HGG.', 'HGGGD', 'GDGDG'];
my $PRESS = ['.HGG.', 'HGGGD', 'DGDGD'];
my $FIST = ['.DDD.', 'HGGGD', 'GGGGD'];
my $UP = ['DGDGD', 'DGGGD', 'DHGGD', '.DDD.'];
my %HANDS = (
    base      => [[7, 19, $HAND], [27, 19, $HAND]],
    up        => [[7, 18, $HAND], [27, 18, $HAND]],
    press     => [[7, 19, $PRESS], [27, 19, $PRESS]],
    pressup   => [[7, 19, $PRESS], [27, 18, $HAND]],
    uppress   => [[7, 18, $HAND], [27, 19, $PRESS]],
    fistL     => [[7, 18, $FIST], [27, 19, $FIST]],
    fistR     => [[7, 19, $FIST], [27, 18, $FIST]],
    cover     => [[14, 15, $UP], [19, 15, $UP]],
    coverpeek => [[7, 19, $HAND], [19, 15, $UP]],
    cheeks    => [[6, 12, $UP], [27, 12, $UP]],
    scratch   => [[7, 19, $HAND], [30, 8, $UP]],
    clasp     => [[14, 19, $HAND], [18, 19, $HAND]],
    raise     => [[7, 19, $HAND], [28, 15, $UP]],
    nails     => [[7, 19, $HAND], [30, 11, ['.R.R.', @$UP]]],
);

# Um quadro: água, sapo, palco, mãos, efeitos ([x, y, linhas...]) e efeitos presos à cabeça (rel: y a partir do topo).
sub scene {
    my (%o) = @_;
    blank();
    water();
    my $top = frog(\%PALCO, %o);
    pad(3);
    my $k = $o{k} // 0;
    my $h = $o{hands} // (($k >= 4 || ($o{dy} // 0) > 0) ? 'up' : $k < 0 ? 'press' : 'base');
    put(@$_[0, 1], @{ $_->[2] }) for @{ $HANDS{$h} };
    put(@$_) for @{ $o{fx} // [] };
    put($_->[0], $top + $_->[1], @$_[2 .. $#$_]) for @{ $o{rel} // [] };
    $top;
}

# Respirar (pedido do usuário; v3 depois do crítico): puxa rápido e solta devagar (solta 1,5 s, enche
# 0,9 s); o período é o mmc entre a sequência do humor e 2,4 s, para o loop nunca cortar o humor no
# meio. Ação secundária: com as mãos em repouso, elas apertam a borda 120 ms depois de encher.
my ($EXH, $BREATH, $LAG) = (1500, 2400, 120);
sub gcd { my ($a, $b) = @_; ($a, $b) = ($b, $a % $b) while $b; $a }
sub breathe {
    my @fr = @_;
    my $sum = 0;
    $sum += $_->[0] for @fr;
    my $period = $sum / gcd($sum, $BREATH) * $BREATH;
    my ($t, $i, $left, @out) = (0, 0, $fr[0][0]);
    while ($t < $period) {
        my $ph = $t % $BREATH;
        my $b = $ph >= $EXH ? 1 : 0;
        my $p = $ph >= $EXH + $LAG ? 1 : 0;
        my $nb = $t - $ph + ($ph < $EXH ? $EXH : $ph < $EXH + $LAG ? $EXH + $LAG : $BREATH);
        my $seg = $left;
        $seg = $nb - $t if $nb - $t < $seg;
        $seg = $period - $t if $period - $t < $seg;
        if (@out && $out[-1][1] == $i && $out[-1][2] == $b && $out[-1][3] == $p) { $out[-1][0] += $seg } else { push @out, [$seg, $i, $b, $p] }
        $t += $seg;
        $left -= $seg;
        if ($left == 0) { $i = ($i + 1) % @fr; $left = $fr[$i][0] }
    }
    @out;
}

# Efeitos (v2): cor pelo significado. Veia de raiva em R (vermelho), lágrima e suor em X (azul-água fixo),
# corações e estrela em C; o resto (!, ?, brilho, bufada) na cor de destaque (F).
# v3: durações que dividem 2,4 s; rindo sem marcas (liam como lágrima); orgulhoso com olho contente (‿);
# preocupado com pupila pequena que treme; indignado apertando a borda e bufando do canto da boca;
# envergonhado olhando de lado; lágrima parando antes da boca; cílios presos ao olho.
my $VEIN = ['.R.R.', 'RR.RR', '.....', 'RR.RR', '.R.R.'];
my $SPARK = ['.F.', 'FFF', '.F.'];
my $HEART = ['C.C', 'CCC', '.C.'];
my $Q = ['FFF.', '...F', '.FF.', '....', '.F..'];
my %bravo = (eL => 'angryL', eR => 'angryR', mouth => 'frown');
my %indig = (eL => 'flatleft', eR => 'flatleft', mouth => 'sulk', hands => 'press');
my %rindo = (eL => 'laugh', blush => 1);
my %preoc = (eL => 'worriedL', eR => 'worriedR', mouth => 'wavy', hands => 'cheeks');
my %trist = (eL => 'sadL', eR => 'sadR', mouth => 'frown', dy => 1, hands => 'base');
my %orgul = (eL => 'proud', mouth => 'smirk', dy => -1, hands => 'raise');
my %confu = (eL => 'wide', eR => 'squint', mouth => 'asym', hands => 'scratch');
my %cunt = (eL => 'smug', eR => 'happy', mouth => 'lips', dy => -1, hands => 'nails', rel => [[6, 0, 'K.', '.K'], [28, 1, '.K', 'K.']]);
my @MOODS = (
    [neutro => [1200, {}]],
    [feliz => [1040, { k => 2, eL => 'happy', blush => 1 }], [160, { k => 1, eL => 'happy', blush => 1, dy => 1 }]],
    [rindo => [160, { %rindo, k => 4, hands => 'pressup' }], [140, { %rindo, k => 2, dy => 1, hands => 'uppress' }],
        [160, { %rindo, k => 5, hands => 'pressup' }], [140, { %rindo, k => 2, dy => 1, hands => 'uppress' }]],
    [bravinho => [300, { %bravo, hands => 'fistL', fx => [[33, 3, @$VEIN]] }], [300, { %bravo, hands => 'fistR', fx => [[33, 3, @$VEIN]] }],
        [300, { %bravo, hands => 'fistL' }], [300, { %bravo, hands => 'fistR' }]],
    [indignado => [300, { %indig, fx => [[3, 14, '.FF', 'FF.']] }], [300, { %indig, fx => [[2, 13, '.FF', 'FF.']] }], [600, { %indig }]],
    [surpreso => [500, { k => 3, gasp => 1, eL => 'wide', hands => 'up', fx => [[36, 2, '.F.', '.F.', '.F.', '...', '.F.']] }],
        [300, { k => 3, gasp => 1, eL => 'wide', hands => 'up' }]],
    [envergonhado => [1300, { eL => 'downleft', blush => 1, mouth => 'wavy', hands => 'cover' }], [1100, { eL => 'downleft', blush => 1, mouth => 'wavy', hands => 'coverpeek' }]],
    [preocupado => [600, { %preoc, fx => [[33, 8, '.X', 'XX', 'XX']] }], [600, { %preoc, eL => 'worriedL2', eR => 'worriedR2', fx => [[33, 9, '.X', 'XX', 'XX']] }]],
    [triste => [400, { %trist, fx => [[26, 14, 'X', 'X']] }], [400, { %trist, fx => [[26, 15, 'X', 'X']] }], [400, { %trist, fx => [[26, 16, 'X']] }]],
    [orgulhoso => [400, { %orgul, fx => [[34, 3, @$SPARK], [3, 6, 'F']] }], [400, { %orgul, fx => [[37, 6, @$SPARK], [2, 3, 'F']] }]],
    [confuso => [600, { %confu, fx => [[36, 1, @$Q]] }], [600, { %confu, fx => [[36, 2, @$Q]] }]],
    [apaixonado => [600, { k => 1, eL => 'heart', blush => 1, hands => 'clasp', fx => [[35, 9, @$HEART]] }],
        [600, { k => 1, eL => 'heart', blush => 1, hands => 'clasp', fx => [[37, 5, @$HEART], [34, 11, 'C']] }]],
    [cunt => [800, { %cunt, fx => [[36, 2, '..C..', '..C..', 'CC.CC', '..C..', '..C..']] }], [400, { %cunt, fx => [[16, 19, 'C.C', 'CCC', '.C.']] }],
        [600, { %cunt, fx => [[14, 12, 'C.C', 'CCC', '.C.']] }], [600, { %cunt, fx => [[11, 4, 'C.C', 'CCC', '.C.']] }]],
);

my $dir = dirname(__FILE__ =~ s{\\}{/}gr);
my $out = "sprite r7-wooglet-v3\nname Wooglet · humores\n";
$out .= "note Os 13 humores no Palco, v2: o olho muda de forma no lugar das sobrancelhas e a boca tem sempre o mesmo tamanho; todos respiram (a cabeça enche 1 px a cada 2,4 s).\n";
$out .= "eye open\n.....\n.....\n.....\n";
scene();                    $out .= grid('base');
scene(eL => 'closed');      $out .= grid('fechado');
scene(eL => 'left');        $out .= grid('lado');
my $anims = '';
for my $md (@MOODS) {
    my ($name, @fr) = @$md;
    $anims .= "anim $name loop\n";
    my %done;
    for my $s (breathe(@fr)) {
        my ($ms, $i, $b, $pr) = @$s;
        my %o = (%{ $fr[$i][1] }, breath => $b);
        # a mão aperta a borda logo depois de encher (só com as mãos em repouso)
        my $rest = !exists $o{hands} && !($o{k} // 0) && !($o{dy} // 0);
        $o{hands} = 'press' if $pr && $rest;
        my $g = "$name$i" . ($b ? 'b' : '') . ($pr && $rest ? 'p' : '');
        unless ($done{$g}++) { scene(%o); $out .= grid($g) }
        if ($anims =~ s/frame dur=(\d+) grid=\Q$g\E\n\z//) { $ms += $1 }
        $anims .= "frame dur=$ms grid=$g\n";
    }
}
# Ocioso que respira (ritmo da v3): 4 respirações; piscar (3 tempos) na 2ª, olhar de lado na 4ª, sempre no "soltar".
my %IN = (breath => 1);
my %INP = (breath => 1, hands => 'press');
my @IDLE = (
    [1500, {}], [120, {%IN}], [780, {%INP}],
    [300, {}], [40, { eL => 'half' }], [110, { eL => 'closed' }], [40, { eL => 'half' }], [1010, {}], [120, {%IN}], [780, {%INP}],
    [1500, {}], [120, {%IN}], [780, {%INP}],
    [100, {}], [1300, { eL => 'left' }], [100, {}], [120, {%IN}], [780, {%INP}],
);
$anims .= "anim ocioso loop\n";
my %idg;
for my $f (@IDLE) {
    my ($ms, $o) = @$f;
    my $key = join ',', map { "$_=$o->{$_}" } sort keys %$o;
    my $g = $idg{$key} //= do { my $n = 'ocioso' . scalar(keys %idg); scene(%$o); $out .= grid($n); $n };
    $anims .= "frame dur=$ms grid=$g\n";
}
$out .= $anims . "anim eye-closed\nframe grid=fechado\nanim eye-left\nframe grid=lado\n";
open my $fh, '>', "$dir/wooglet.px" or die $!;
print $fh $out;
close $fh;
print "$dir/wooglet.px\n";
