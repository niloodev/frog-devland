#!/usr/bin/env perl
# R8 v0: estados, ocioso raro, carinho e dormir/acordar no Palco (mais os humores da R7 v3 e a fala da R6 v3: o sprite completo).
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
    up       => ['..GGGPPG..', '..GGGPPG..', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGGGGGGGGG'],
    sleepy   => ['..........', '..DDDDDD..', 'DDDDDDDDDD', 'GGGGGGGGGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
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
    none      => [],
    left      => [[7, 19, $HAND]],
    ask       => [[7, 19, $HAND], [31, 5, $UP]],
    ask2      => [[7, 19, $HAND], [31, 7, $UP]],
    stretch   => [[2, 7, $UP], [33, 7, $UP]],
    rub       => [[7, 19, $HAND], [22, 9, $UP]],
    rub2      => [[7, 19, $HAND], [23, 10, $UP]],
    typeL     => [[7, 19, $PRESS], [27, 19, $HAND]],
    typeR     => [[7, 19, $HAND], [27, 19, $PRESS]],
);

# Símbolo na água (a logo: só os olhos, 1×, com a linha d'água), para o dormir. Linhas 18-21, x 30-43.
my %SYM = (
    open   => ['.GGG....GGG.', 'GGPPG..GGPPG', 'GGPPG..GGPPG'],
    closed => ['............', '.GGG....GGG.', 'GPPPG..GPPPG'],
    left   => ['.GGG....GGG.', 'GPPGG..GPPGG', 'GPPGG..GPPGG'],
    up1    => ['............', '............', '.GGG....GGG.'],
    up2    => ['............', '.GGG....GGG.', 'GGPPG..GGPPG'],
    sink   => ['............', '.GGG....GGG.', 'GPPGG..GPPGG'],
);
sub symbol {
    my ($v, $ripple) = @_;
    for my $y (17 .. 22) { $C[$y][$_] = '.' for 29 .. 43 }
    put(31, 18, @{ $SYM{$v} }) if $v;
    put(30, 21, 'DDDDDDDDDDDDDD') if $v && $v !~ /^up1$/;
    put(29, 21, 'Y............Y', '.Y..........Y.') if $ripple;
}

# Um quadro: água, sapo, palco, mãos, efeitos ([x, y, linhas...]) e efeitos presos à cabeça (rel: y a partir do topo).
# nofrog: palco vazio; sym/ripple: o símbolo na água.
sub scene {
    my (%o) = @_;
    blank();
    water();
    symbol($o{sym}, $o{ripple}) if $o{sym} || $o{ripple};
    my $top = $o{nofrog} ? 0 : frog(\%PALCO, %o);
    my $k = $o{k} // 0;
    my $h = $o{nofrog} ? 'none' : $o{hands} // (($k >= 4 || ($o{dy} // 0) > 0) ? 'up' : $k < 0 ? 'press' : 'base');
    # mão erguida (ou que segura um objeto: hold) ganha o braço, uma vareta que desce para trás do palco
    my @hands = (@{ $HANDS{$h} }, $o{hold} ? [@{ $o{hold} }, $UP] : ());
    for my $hd (@hands) {
        my ($hx, $hy, $rows) = @$hd;
        put($hx + 1, $_, 'GD') for $hy + @$rows .. 20;
    }
    pad(3);
    put(@$_[0, 1], @{ $_->[2] }) for @hands;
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

# ===== R8: estados, ocioso raro, carinho, dormir/acordar =====
# Ferramentas: a mão direita segura o objeto (contorno K, legível nos dois temas); a esquerda fica na borda.
my $Z = ['FFF', '..F', '.F.', 'FFF'];
sub talk {    # a fala da R6 v3: frases com uma abertura por sílaba, aperto (M) e aceno (N)
    my @t = (
        [2, 90], [3, 150], [0, 70], [1, 60], [2, 140], [0, 90], [3, 160], [1, 70], [0, 380],
        [1, 70], [3, 170], [1, 60], [2, 130], [0, 420],
        ['M', 60], [4, 200], ['N', 80], [0, 90], [2, 130], [1, 60], [0, 460],
        [2, 120], ['M', 70], [3, 150], [1, 70], [2, 120], [0, 350],
    );
    map { my ($k, $ms) = @$_; [$ms, $k eq 'M' ? { k => -1 } : $k eq 'N' ? { dy => 1 } : { k => $k }] } @t;
}
my @LUPA = ('.KKK.', 'K...K', 'K.F.K', 'K...K', '.KKK.', '....K', '.....');
my @LUPA2 = ('.KKK.', 'K...K', 'K..FK', 'K...K', '.KKK.', '....K', '.....');
sub card { my ($n) = @_; ([32, 8, 'KKKKKKK', 'K.....K', 'K.....K', 'KKKKKKK'], $n ? [33, 9, 'F' x $n] : ()) }
sub pencil { my ($x) = @_; ([$x, 5, '....CC', '...KK.', '..KK..', '.KK...', 'F.....']) }
my @TERM = ('KKKKKKKKK', 'K.......K', 'K.F.....K', 'K..F....K', 'K.F.FFF.K', 'KKKKKKKKK');
my @TERM2 = ('KKKKKKKKK', 'K.......K', 'K.F.....K', 'K..F....K', 'K.F.....K', 'KKKKKKKKK');
my @GLOBE = ('.KKK.', 'KF.FK', 'KFFFK', 'KF.FK', '.KKK.');
my @GLOBE2 = ('.KKK.', 'K.FFK', 'KFFFK', 'KFF.K', '.KKK.');
sub book { my ($n, $rx) = @_; ([33, 9, 'KKKK.KKKK', 'KF.KK...K', 'K..KK...K', 'KKKKKKKKK'], [36, 12, 'C'], [$rx, 6, '..C', '.F.', 'K..'], $n ? [38, 10, 'F' x $n] : ()) }
my $FLY = ['Y.Y', '.K.'];
my $NOTE = ['.FF', '.F.', 'FF.'];
my $BUB = ['.F.', 'F.F', '.F.'];
my $HS = ['C.C', 'CCC', '.C.'];
my $HB = ['CC.CC', 'CCCCC', '.CCC.', '..C..'];
my $HT = ['C.C', '.C.'];
my %pensa = (eL => 'up', mouth => 'asym');
my %tool = (hands => 'left');
my @STATES = (
    # [nome, loop, respira, quadros...]
    [ouvindo => 1, 1, [1200, { eL => 'downleft' }]],
    [pensando => 1, 1, [400, { %pensa, fx => [[33, 12, 'F']] }], [400, { %pensa, fx => [[33, 12, 'F'], [34, 9, 'FF', 'FF']] }],
        [700, { %pensa, fx => [[33, 12, 'F'], [34, 9, 'FF', 'FF'], [36, 2, '.FFF.', 'F...F', 'F...F', '.FFF.']] }],
        [200, { %pensa, fx => [[34, 9, 'FF', 'FF'], [36, 2, 'F...F', '.....', '.....', 'F...F']] }], [700, { %pensa }]],
    [lupa => 1, 1, [400, { %tool, hold => [35, 10], fx => [[32, 3, @LUPA]] }], [400, { %tool, hold => [36, 9], fx => [[33, 2, @LUPA2]] }]],
    [lapis => 1, 1, (map { [300, { %tool, eL => 'down', hold => [35 + $_, 9], fx => [card($_), pencil(32 + $_)] }] } 1 .. 4), [1200, { %tool, eL => 'down', hold => [39, 9], fx => [card(4), pencil(36)] }]],
    [terminal => 1, 1, [600, { hands => 'typeL', fx => [[33, 3, @TERM]] }], [600, { hands => 'typeR', fx => [[33, 3, @TERM2]] }]],
    [web => 1, 1, [400, { %tool, eL => 'up', hold => [35, 9], fx => [[35, 3, @GLOBE]] }], [400, { %tool, eL => 'up', hold => [35, 9], fx => [[35, 3, @GLOBE2]] }]],
    [guardando => 1, 1, [300, { %tool, eL => 'down', fx => [book(0, 37)] }], [300, { %tool, eL => 'down', fx => [book(1, 38)] }], [600, { %tool, eL => 'down', fx => [book(2, 39)] }]],
    [aprovacao => 1, 1, (map { ([600, { hands => 'ask' }], [600, { hands => 'ask2' }]) } 1 .. 2), [600, { hands => 'ask' }], [3000, { hands => 'ask2' }]],
    [erro => 0, 0, [140, { k => 2, gasp => 1, eL => 'wide', hands => 'up' }],
        [4000, { eL => 'worriedL', eR => 'worriedR', mouth => 'frown', hands => 'press', fx => [[33, 8, '.X', 'XX', 'XX']] }]],
    [sonolento => 1, 1, [1200, { eL => 'sleepy', mouth => 'flat', dy => 1 }]],
    [terminou => 0, 0, [120, { k => -1 }], [140, { k => 1, eL => 'happy', blush => 1, dy => -2, hands => 'up' }], [120, { eL => 'happy', blush => 1 }],
        [100, { k => -1, eL => 'happy', blush => 1 }], [1100, { eL => 'happy', blush => 1, fx => [[35, 4, '.F.', 'F.F', '.F.']] }],
        [600, { k => 2, eL => 'happy', blush => 1 }]],
    [ 'terminou-curto' => 0, 0, [700, { eL => 'happy', blush => 1, fx => [[35, 4, '.F.', 'F.F', '.F.']] }], [600, { k => 2, eL => 'happy', blush => 1 }]],
    [carinho => 0, 0, [120, { eL => 'closed', dy => 2, hands => 'base' }], [300, { eL => 'closed', dy => 2, blush => 1, hands => 'base' }],
        [220, { eL => 'happy', blush => 1, fx => [[33, 9, @$HS]] }], [240, { k => -1, eL => 'happy', blush => 1, fx => [[34, 4, @$HB], [33, 10, @$HS]] }],
        [240, { eL => 'happy', blush => 1, fx => [[36, 1, @$HS], [32, 6, @$HB]] }], [260, { k => -1, eL => 'happy', blush => 1, fx => [[37, 0, @$HT], [33, 3, @$HS], [38, 8, @$HS]] }],
        [260, { eL => 'happy', blush => 1, fx => [[34, 0, @$HT], [40, 5, @$HS]] }], [280, { eL => 'happy', blush => 1, fx => [[39, 2, @$HT]] }],
        [450, { eL => 'happy', blush => 1 }], [250, { k => 2, eL => 'happy', blush => 1 }]],
    # dormir: boceja, afunda atrás do palco (saída de fantoche) e volta como o símbolo na água
    [ 'indo-dormir' => 0, 0, [900, { k => 3, gasp => 1, eL => 'closed', dy => 1 }], [220, { k => -1, eL => 'closed' }],
        [140, { eL => 'closed', dy => 2 }], [100, { eL => 'closed', dy => 5, hands => 'none' }], [90, { eL => 'closed', dy => 9, hands => 'none' }],
        [90, { eL => 'closed', dy => 13, hands => 'none' }], [80, { nofrog => 1 }], [250, { nofrog => 1 }], [300, { nofrog => 1, ripple => 1 }],
        [300, { nofrog => 1, sym => 'up1' }], [300, { nofrog => 1, sym => 'up2' }], [700, { nofrog => 1, sym => 'open' }], [600, { nofrog => 1, sym => 'closed' }]],
    [dormindo => 1, 0, [2500, { nofrog => 1, sym => 'closed', fx => [[38, 13, @$Z]] }], [2500, { nofrog => 1, sym => 'closed', fx => [[40, 9, @$Z]] }]],
    [acordando => 0, 0, [150, { nofrog => 1, sym => 'closed' }], [500, { nofrog => 1, sym => 'open' }], [120, { nofrog => 1, sym => 'closed' }],
        [200, { nofrog => 1, sym => 'open' }], [700, { nofrog => 1, sym => 'left' }], [160, { nofrog => 1, sym => 'sink' }],
        [100, { nofrog => 1, ripple => 1 }], [90, { dy => 12, hands => 'none' }], [90, { dy => 6, hands => 'none' }],
        [100, { dy => -1, hands => 'up' }], [90, {}], [240, { k => -1 }],
        [700, { k => 3, gasp => 1, eL => 'closed', dy => -1, hands => 'stretch' }], [220, { k => -1, eL => 'closed' }], [160, {}], [600, { k => 2, eL => 'happy', blush => 1 }]],
    # raras do ocioso
    [mosca => 0, 0, [500, { fx => [[40, 4, @$FLY]] }], [400, { fx => [[37, 6, @$FLY]] }], [400, { fx => [[35, 9, @$FLY]] }],
        [150, { k => -1, fx => [[35, 9, @$FLY]] }], [120, { k => 3, fx => [[35, 9, @$FLY], [26, 15, 'TT'], [28, 14, 'TT'], [30, 13, 'TT'], [32, 12, 'TT'], [34, 11, 'T']] }],
        [200, { k => -1, eL => 'happy', blush => 1 }], [180, { k => 1, eL => 'happy' }], [200, { k => -1, eL => 'happy', blush => 1 }], [180, { k => 1, eL => 'happy' }],
        [1000, { eL => 'happy', blush => 1 }]],
    [ribbit => 0, 0, [250, { k => 2, eL => 'happy', fx => [[34, 6, @$NOTE]] }], [120, { k => -1, eL => 'happy', fx => [[35, 4, @$NOTE]] }],
        [250, { k => 3, eL => 'happy', fx => [[36, 2, @$NOTE]] }], [400, { eL => 'happy' }]],
    [bolha => 0, 0, [400, { eL => 'down', fx => [[34, 24, @$BUB]] }], [350, { eL => 'down', fx => [[34, 20, @$BUB]] }], [350, { fx => [[34, 16, @$BUB]] }],
        [350, { eL => 'up', fx => [[34, 11, @$BUB]] }], [250, { eL => 'up', fx => [[33, 8, 'F...F', '.....', 'F...F']] }], [600, {}]],
    [ 'cocar-olho' => 0, 0, [200, { eR => 'closed', hands => 'rub' }], [160, { eR => 'closed', hands => 'rub2' }], [160, { eR => 'closed', hands => 'rub' }],
        [160, { eR => 'closed', hands => 'rub2' }], [300, {}]],
    [espreguicar => 0, 0, [260, { k => -1, eL => 'closed' }], [900, { k => 3, gasp => 1, eL => 'closed', dy => -1, hands => 'stretch' }], [260, { k => -1, eL => 'closed' }], [500, {}]],
);

# Saída: um grid por quadro diferente (chave = as opções), as animações e as poses do ocioso.
use Data::Dumper;
$Data::Dumper::Sortkeys = 1;
$Data::Dumper::Indent = 0;
my $dir = dirname(__FILE__ =~ s{\\}{/}gr);
my $out = "sprite r8-wooglet-v0\nname Wooglet · fantoche (completo)\n";
$out .= "note R8: estados, ocioso raro, carinho e dormir/acordar no Palco, mais os humores da R7 v3 e a fala da R6 v3; tudo o que fica parado respira.\n";
$out .= "eye open\n.....\n.....\n.....\n";
my (%grid, $anims);
my $g = sub {
    my %o = @_;
    my $key = Dumper(\%o);
    $grid{$key} //= do { my $n = 'q' . scalar(keys %grid); scene(%o); $out .= grid($n); $n };
};
scene();
$out .= grid('base');
my $emit = sub {
    my ($name, $loop, $breath, @fr) = @_;
    $anims .= "anim $name" . ($loop ? ' loop' : '') . "\n";
    my @seq;
    if ($breath) {
        for my $s (breathe(@fr)) {
            my ($ms, $i, $b, $pr) = @$s;
            my %o = (%{ $fr[$i][1] }, breath => $b);
            my $rest = !exists $o{hands} && !($o{k} // 0) && !($o{dy} // 0);
            $o{hands} = 'press' if $pr && $rest;
            push @seq, [$ms, \%o];
        }
    } else {
        @seq = map { [$_->[0], { %{ $_->[1] } }] } @fr;
    }
    for my $s (@seq) {
        my $n = $g->(%{ $s->[1] });
        my $ms = $s->[0];
        if ($anims =~ s/frame dur=(\d+) grid=\Q$n\E\n\z//) { $ms += $1 }
        $anims .= "frame dur=$ms grid=$n\n";
    }
};
$emit->($_->[0], 1, 1, @$_[1 .. $#$_]) for @MOODS;
$emit->('falando', 1, 0, talk());
$emit->(@$_) for @STATES;
my %IN = (breath => 1);
my %INP = (breath => 1, hands => 'press');
$emit->('ocioso', 1, 0,
    [1500, {}], [120, {%IN}], [780, {%INP}],
    [300, {}], [40, { eL => 'half' }], [110, { eL => 'closed' }], [40, { eL => 'half' }], [1010, {}], [120, {%IN}], [780, {%INP}],
    [1500, {}], [120, {%IN}], [780, {%INP}],
    [100, {}], [1300, { eL => 'left' }], [100, {}], [120, {%IN}], [780, {%INP}]);
$emit->('eye-closed', 0, 0, [1000, { eL => 'closed' }]);
$emit->('eye-left', 0, 0, [1000, { eL => 'left' }]);
$out .= $anims;
open my $fh, '>', "$dir/wooglet.px" or die $!;
print $fh $out;
close $fh;
print "$dir/wooglet.px (" . scalar(keys %grid) . " quadros)\n";
