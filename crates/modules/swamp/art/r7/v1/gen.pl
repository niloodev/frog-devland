#!/usr/bin/env perl
# R7 v1: os 13 humores depois do teste às cegas (13 de 13) e do crítico visual (5,8), mais a respiração em todos e no ocioso.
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
# 2×: variações à mão; a cúpula da logo nunca some (v1: a pálpebra brava pinta, não apaga).
my %EYE2 = (
    closed   => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGPG', 'GGPPPPPPGG', 'GGGGGGGGGG'],
    happy    => ['..GGGGGG..', '..GGGGGG..', 'GGGPPPPGGG', 'GGPGGGGPGG', 'GGGGGGGGGG', 'GGGGGGGGGG'],
    laughL   => ['..GGGGGG..', '..GGGGGG..', 'GGPPGGGGGG', 'GGGGPPPGGG', 'GGPPGGGGGG', 'GGGGGGGGGG'],
    laughR   => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGPPGG', 'GGGPPPGGGG', 'GGGGGGPPGG', 'GGGGGGGGGG'],
    wide     => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGPPGGG', 'GGGGGPPGGG', 'GGGGGGGGGG'],
    flatL    => ['..GGGGGG..', '..GGGGGG..', 'DDDDDDDDDD', 'GGGGPPPDDD', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    flatR    => ['..GGGGGG..', '..GGGGGG..', 'DDDDDDDDDD', 'DDDGPPPPGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    flatleft => ['..GGGGGG..', '..GGGGGG..', 'DDDDDDDDDD', 'GGPPPPGGGG', 'GGPPPPGGGG', 'GGGGGGGGGG'],
    smug     => ['..GGGGGG..', '..DDDDDD..', 'DDDDDDDDDD', 'GGGGPPPPGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    down     => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGGGPPPPGG', 'GGGGPPPPGG'],
    heart    => ['..GGGGGG..', '..GGGGGG..', 'GGCCGGCCGG', 'GGCCCCCCGG', 'GGGCCCCGGG', 'GGGGCCGGGG'],
);
sub eye {
    my ($s, $v) = @_;
    return @{ $EYE2{$v} } if $s == 2 && $EYE2{$v};
    my @out;
    for my $r (@{ $EYE{$v} }) { my $w = join '', map { $_ x $s } split //, $r; push @out, ($w) x $s }
    @out;
}
# Sobrancelhas de feltro (v1): 2 linhas logo acima da cúpula, no máximo 6 px (a largura dela).
my $BA_L = ['..DD......', '....DDDD..'];
my $BA_R = ['......DD..', '..DDDD....'];
my $BR = ['..DDDDDD..', '..........'];
my %BROW = (
    angry   => [$BA_L, $BA_R],
    worried => [$BA_R, $BA_L],
    raised  => [$BR, $BR],
    ind     => [$BA_L, $BR],
    quizz   => [$BR, ['..........', '..........']],
);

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

# Linha da boca fechada (v1: o triste com gancho de 2 px, a tremida só no meio, bico e "o" sem dobradiça).
sub mouth_shape {
    my ($t, $m, $s) = @_;
    return if !$s || $s eq 'smile';
    my $w = length $t->[$m];
    my $c = int($w / 2);
    my $set = sub { my ($r, $i, $ch) = @_; substr($t->[$r], $i, 1) = $ch };
    my $erase = sub { $set->($m, $_, 'G') for 1 .. $w - 2 };
    $set->($m - 1, 0, 'D'), $set->($m - 1, $w - 1, 'D') unless $s eq 'smirk';
    if ($s eq 'frown') {
        $set->($m, 1, 'G'); $set->($m, $w - 2, 'G');
        $set->($m + 1, $_, 'B') for 1, 2, $w - 3, $w - 2;
    } elsif ($s eq 'wavy') {
        for my $seg (0 .. 3) {
            for my $i ($c - 6 + 3 * $seg .. $c - 4 + 3 * $seg) {
                next if $seg % 2 == 0;
                $set->($m, $i, 'G');
                $set->($m + 1, $i, 'B');
            }
        }
    } elsif ($s eq 'pout') {
        $set->($m, $_, 'G') for 1 .. 7, $w - 8 .. $w - 2;
        $set->($m + 1, 7, 'B'); $set->($m + 1, $w - 8, 'B');
    } elsif ($s eq 'smirk') {
        $set->($m - 1, 0, 'D');
        $set->($m, $_, 'G') for 1 .. 6;
        $set->($m - 1, 7, 'B');
    } elsif ($s eq 'kiss') {
        $erase->();
        substr($t->[$m - 1], $c - 2, 4) = 'RRRR';
        substr($t->[$m], $c - 3, 6) = 'RRBBRR';
        substr($t->[$m + 1], $c - 2, 4) = 'RRRR';
    } elsif ($s eq 'o') {
        $erase->();
        substr($t->[$m - 1], $c - 1, 2) = 'BB';
        substr($t->[$m], $c - 2, 4) = 'BIIB';
        substr($t->[$m + 1], $c - 1, 2) = 'BB';
    }
}

# Fantoche (boca da R6 v3) com opções: k, eL/eR, dy, mouth, blush, brows, gasp (boca aberta sem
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
    if (my $b = $o{brows}) {
        my ($l, $r) = @{ $BROW{$b} };
        put($x + $p->{eyeL}[0], $top - 2, @$l);
        put($x + $p->{eyeR}[0], $top - 2, @$r);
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
    cover     => [[11, 15, $UP], [22, 15, $UP]],
    coverpeek => [[7, 19, $HAND], [22, 15, $UP]],
    cheeks    => [[6, 12, $UP], [27, 12, $UP]],
    scratch   => [[7, 19, $HAND], [28, 6, $UP]],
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

# Respirar (pedido do usuário): ciclo de 2,4 s (solta 1,3 s, enche 1,1 s) por cima da sequência do humor.
my ($EXH, $BREATH) = (1300, 2400);
sub breathe {
    my @fr = @_;
    my $sum = 0;
    $sum += $_->[0] for @fr;
    my $period = $BREATH * (int(($sum - 1) / $BREATH) + 1);
    my ($t, $i, $left, @out) = (0, 0, $fr[0][0]);
    while ($t < $period) {
        my $ph = $t % $BREATH;
        my $b = $ph >= $EXH ? 1 : 0;
        my $nb = $t - $ph + ($b ? $BREATH : $EXH);
        my $seg = $left;
        $seg = $nb - $t if $nb - $t < $seg;
        $seg = $period - $t if $period - $t < $seg;
        if (@out && $out[-1][1] == $i && $out[-1][2] == $b) { $out[-1][0] += $seg } else { push @out, [$seg, $i, $b] }
        $t += $seg;
        $left -= $seg;
        if ($left == 0) { $i = ($i + 1) % @fr; $left = $fr[$i][0] }
    }
    @out;
}

my $VEIN = ['.F.F.', 'FF.FF', '.....', 'FF.FF', '.F.F.'];
my $SPARK = ['.F.', 'FFF', '.F.'];
my $HEART = ['C.C', 'CCC', '.C.'];
my $Q = ['FFF.', '...F', '.FF.', '....', '.F..'];
my %bravo = (eL => 'flatL', eR => 'flatR', brows => 'angry', mouth => 'frown');
my %indig = (eL => 'flatleft', eR => 'flatleft', brows => 'ind', mouth => 'pout', hands => 'clasp');
my %rindo = (eL => 'laughL', eR => 'laughR', blush => 1);
my %preoc = (brows => 'worried', mouth => 'wavy', hands => 'cheeks');
my %trist = (eL => 'down', brows => 'worried', mouth => 'frown', dy => 1, hands => 'base');
my %orgul = (eL => 'smug', mouth => 'smirk', dy => -1, hands => 'raise');
my %confu = (eL => 'wide', eR => 'smug', brows => 'quizz', mouth => 'o', hands => 'scratch');
my %cunt = (eL => 'smug', eR => 'happy', mouth => 'kiss', dy => -1, hands => 'nails', rel => [[5, 0, 'K..', '.KK'], [30, 1, '.KK', 'K..']]);
my @MOODS = (
    [neutro => [1000, {}]],
    [feliz => [700, { k => 2, eL => 'happy', blush => 1 }], [160, { k => 1, eL => 'happy', blush => 1, dy => 1 }]],
    [rindo => [160, { %rindo, k => 4, hands => 'pressup' }], [140, { %rindo, k => 2, dy => 1, hands => 'uppress' }],
        [160, { %rindo, k => 5, hands => 'pressup' }], [140, { %rindo, k => 2, dy => 1, hands => 'uppress' }]],
    [bravinho => [260, { %bravo, hands => 'fistL', fx => [[33, 3, @$VEIN]] }], [260, { %bravo, hands => 'fistR', fx => [[33, 3, @$VEIN]] }],
        [220, { %bravo, hands => 'fistL' }], [220, { %bravo, hands => 'fistR' }]],
    [indignado => [300, { %indig, fx => [[1, 14, '..FF', 'FFF.']] }], [300, { %indig, fx => [[0, 12, '..FF', 'FFF.']] }], [500, { %indig }]],
    [surpreso => [500, { k => 3, gasp => 1, eL => 'wide', brows => 'raised', hands => 'up', fx => [[36, 2, '.F.', '.F.', '.F.', '...', '.F.']] }],
        [300, { k => 3, gasp => 1, eL => 'wide', brows => 'raised', hands => 'up' }]],
    [envergonhado => [900, { eL => 'down', blush => 1, mouth => 'wavy', hands => 'cover' }], [700, { eL => 'down', blush => 1, mouth => 'wavy', hands => 'coverpeek' }]],
    [preocupado => [500, { %preoc, fx => [[34, 8, '.F', 'FF', 'FF']] }], [500, { %preoc, fx => [[34, 9, '.F', 'FF', 'FF']] }]],
    [triste => [400, { %trist, fx => [[26, 14, 'F', 'F']] }], [300, { %trist, fx => [[26, 16, 'F', 'F']] }], [300, { %trist, fx => [[26, 18, 'F', 'F']] }]],
    [orgulhoso => [420, { %orgul, fx => [[34, 3, @$SPARK], [3, 6, 'F']] }], [420, { %orgul, fx => [[37, 6, @$SPARK], [2, 3, 'F']] }]],
    [confuso => [600, { %confu, fx => [[36, 1, @$Q]] }], [600, { %confu, fx => [[36, 2, @$Q]] }]],
    [apaixonado => [500, { k => 1, eL => 'heart', blush => 1, hands => 'clasp', fx => [[35, 9, @$HEART]] }],
        [500, { k => 1, eL => 'heart', blush => 1, hands => 'clasp', fx => [[37, 5, @$HEART], [34, 11, 'C']] }]],
    [cunt => [600, { %cunt, fx => [[36, 2, '..C..', '..C..', 'CC.CC', '..C..', '..C..']] }], [300, { %cunt, fx => [[16, 13, 'C.C', 'CCC', '.C.']] }],
        [400, { %cunt, fx => [[13, 9, 'C.C', 'CCC', '.C.']] }], [400, { %cunt, fx => [[10, 4, 'C.C', 'CCC', '.C.']] }]],
);

my $dir = dirname(__FILE__ =~ s{\\}{/}gr);
my $out = "sprite r7-wooglet-v1\nname Wooglet · humores\n";
$out .= "note Os 13 humores no Palco, revistos pelo teste às cegas e pelo crítico visual; todos respiram (a cabeça enche 1 px a cada 2,4 s).\n";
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
        my ($ms, $i, $b) = @$s;
        my $g = "$name$i" . ($b ? 'b' : '');
        unless ($done{$g}++) { scene(%{ $fr[$i][1] }, breath => $b); $out .= grid($g) }
        $anims .= "frame dur=$ms grid=$g\n";
    }
}
# Ocioso que respira: 4 respirações; piscar (3 tempos) na 2ª, olhar de lado na 4ª, sempre no "soltar".
my @IDLE = (
    [1300, {}], [1100, { breath => 1 }],
    [300, {}], [40, { eL => 'half' }], [110, { eL => 'closed' }], [40, { eL => 'half' }], [810, {}], [1100, { breath => 1 }],
    [1300, {}], [1100, { breath => 1 }],
    [100, {}], [1100, { eL => 'left' }], [100, {}], [1100, { breath => 1 }],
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
