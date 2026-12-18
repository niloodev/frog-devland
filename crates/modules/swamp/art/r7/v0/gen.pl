#!/usr/bin/env perl
# R7 v0: os 13 humores do Wooglet fantoche (conceito Palco, boca da R6 v3).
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
# 2×: variações à mão; a cúpula da logo fica, muda a pupila ou a pálpebra (D/P).
my %EYE2 = (
    closed => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGPG', 'GGPPPPPPGG', 'GGGGGGGGGG'],
    happy  => ['..GGGGGG..', '..GGGGGG..', 'GGGPPPPGGG', 'GGPGGGGPGG', 'GGGGGGGGGG', 'GGGGGGGGGG'],
    wide   => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGPPGGG', 'GGGGGPPGGG', 'GGGGGGGGGG'],
    flat   => ['..........', '..........', 'DDDDDDDDDD', 'GGGGPPPPGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    flatleft => ['..........', '..........', 'DDDDDDDDDD', 'GGPPPPGGGG', 'GGPPPPGGGG', 'GGGGGGGGGG'],
    smug   => ['..GGGGGG..', '..DDDDDD..', 'DDDDDDDDDD', 'GGGGPPPPGG', 'GGGGPPPPGG', 'GGGGGGGGGG'],
    down   => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGGG', 'GGGGPPPPGG', 'GGGGPPPPGG'],
    heart  => ['..GGGGGG..', '..GGGGGG..', 'GGCCGGCCGG', 'GGCCCCCCGG', 'GGGCCCCGGG', 'GGGGCCGGGG'],
);
sub eye {
    my ($s, $v) = @_;
    return @{ $EYE2{$v} } if $s == 2 && $EYE2{$v};
    my @out;
    for my $r (@{ $EYE{$v} }) { my $w = join '', map { $_ x $s } split //, $r; push @out, ($w) x $s }
    @out;
}
# Sobrancelhas de feltro: 3 linhas acima da cúpula, por olho (esquerdo, direito).
my %BROW = (
    angry   => [['..........', '.DDD......', '....DDDDD.'], ['..........', '......DDD.', '.DDDDD....']],
    worried => [['..........', '.....DDDD.', '.DDDD.....'], ['..........', '.DDDD.....', '.....DDDD.']],
    raised  => [['..DDDDDD..', '..........', '..........'], ['..DDDDDD..', '..........', '..........']],
    ind     => [['..........', '.DDD......', '....DDDDD.'], ['..DDDDDD..', '..........', '..........']],
    quizz   => [['..DDDDDD..', '..........', '..........'], ['..........', '..........', '.DDDDDDDD.']],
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

# Linha da boca fechada: muda as linhas m-1, m e m+1 do molde.
sub mouth_shape {
    my ($t, $m, $s) = @_;
    my $set = sub { my ($r, $i, $c) = @_; substr($t->[$r], $i, 1) = $c };
    my $w = length $t->[$m];
    return if !$s || $s eq 'smile';
    $set->($m - 1, 0, 'D'), $set->($m - 1, $w - 1, 'D') unless $s eq 'smirk';
    if ($s eq 'frown') { $set->($m + 1, 0, 'B'); $set->($m + 1, $w - 1, 'B') }
    if ($s eq 'wavy') {
        for my $i (2 .. $w - 3) {
            my $up = int($i / 2) % 2 == 0;
            $set->($m, $i, $up ? 'B' : 'G');
            $set->($m + 1, $i, 'B') unless $up;
        }
    }
    if ($s eq 'pout') {
        $set->($m, $_, 'G') for 1 .. 7, $w - 8 .. $w - 2;
        $set->($m + 1, 7, 'B'); $set->($m + 1, $w - 8, 'B');
    }
    if ($s eq 'smirk') { $set->($m - 1, 0, 'D'); $set->($m, $_, 'G') for 1 .. 6; $set->($m - 1, 7, 'B') }
    if ($s eq 'kiss') {
        my $c = int($w / 2);
        substr($t->[$m - 1], $c - 2, 4) = 'RRRR';
        substr($t->[$m], $c - 3, 6) = 'RRBBRR';
        substr($t->[$m + 1], $c - 2, 4) = 'RRRR';
    }
}

# Fantoche (boca da R6 v3) com opções: k, olhos por lado, dy, boca fechada, blush, sobrancelhas.
# Devolve a linha de cima da parte de cima (para as sobrancelhas e os efeitos).
sub frog {
    my ($p, %o) = @_;
    my ($k, $dy) = ($o{k} // 0, $o{dy} // 0);
    my @t = @{ $p->{tpl} };
    my $w0 = length $t[0];
    my $m = $p->{mouth};
    mouth_shape(\@t, $m, $o{mouth}) if $k <= 0;
    if ($o{blush}) { for my $i (1 .. 4, $w0 - 5 .. $w0 - 2) { substr($t[7], $i, 1) = 'C' } }
    my @U = map { [split //, $_] } @t[0 .. $m - 1];
    for my $side (['eyeL', $o{eL} // 'open'], ['eyeR', $o{eR} // $o{eL} // 'open']) {
        my ($ex, $ey) = @{ $p->{ $side->[0] } };
        my @rows = eye($p->{scale}, $side->[1]);
        for my $r (0 .. $#rows) {
            my @ch = split //, $rows[$r];
            for my $c (0 .. $#ch) {
                next if $ch[$c] eq '.';
                $U[$ey + $r][$ex + $c] = $ch[$c];
            }
        }
    }
    my @up = map { join '', @$_ } @U;
    if (($o{eL} // '') =~ /^flat/ || ($o{eR} // '') =~ /^flat/) {
        # cúpulas abaixadas: as linhas 0 e 1 só têm a cúpula; com a pálpebra baixa, ficam vazias
        for my $side (['eyeL', $o{eL} // 'open'], ['eyeR', $o{eR} // $o{eL} // 'open']) {
            next unless $side->[1] =~ /^flat/;
            my ($ex) = @{ $p->{ $side->[0] } };
            substr($up[$_], $ex, 10) = '.' x 10 for 0, 1;
        }
    }
    my ($x, $y) = @{ $p->{at} };
    $y += $dy;
    my $top;
    if ($k == 0) {
        put($x, $y + $m, @t[$m .. $#t]);
        put($x, $y, @up);
        $top = $y;
    } elsif ($k < 0) {
        splice(@up, $p->{squash}[0], 1);
        put($x, $y + $m, @t[$m .. $#t]);
        put($x, $y + 1, @up);
        $top = $y + 1;
    } else {
        my $cut = $k >= 4 ? 2 : $k >= 2 ? 1 : 0;
        $cut = @{ $p->{squash} } if $cut > @{ $p->{squash} };
        splice(@up, $_, 1) for @{ $p->{squash} }[0 .. $cut - 1];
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
                $span->(\$mid, $w, $th - 2, 'T') if $j == $n - 1 && $n >= 3;
            } elsif ($n >= 3) {
                my $tw = $span->(\$mid, $w, $w * 0.6, 'T');
                substr($mid, ($w - $tw) / 2 + 2, 2) = 'JJ';
            } else {
                $span->(\$mid, $w, 8, 'T');
            }
            put($x, $y + $m - $k + $j, ('.' x $a) . 'D' . ($in == 1 ? 'B' : ('G' x ($in - 1)) . 'D') . $mid . ($in == 1 ? 'B' : 'D' . ('G' x ($in - 1))) . 'D');
        }
        $top = $y - $k + $cut;
        put($x, $top, @up);
    }
    if (my $b = $o{brows}) {
        my ($l, $r) = @{ $BROW{$b} };
        # com a pálpebra baixa (flat) a cúpula some: a sobrancelha desce junto e encosta na pálpebra
        my $low = sub { ($_[0] // '') =~ /^flat/ ? 2 : 0 };
        put($x + $p->{eyeL}[0], $top - 3 + $low->($o{eL}), @$l);
        put($x + $p->{eyeR}[0], $top - 3 + $low->($o{eR} // $o{eL}), @$r);
    }
    $top;
}

# Mãos na borda do palco (posição e desenho); sobem na ênfase, apertam no "m".
my $HAND = ['.HGG.', 'HGGGD', 'GDGDG'];
# Sobre o rosto a mão leva contorno D, para não sumir no verde (dedos para baixo ou para cima).
my $DOWN = ['.DDD.', 'DHGGD', 'DGGGD', 'DGDGD'];
my $UP = ['DGDGD', 'DGGGD', 'DHGGD', '.DDD.'];
my %HANDS = (
    base    => [[7, 19, $HAND], [27, 19, $HAND]],
    up      => [[7, 18, $HAND], [27, 18, $HAND]],
    press   => [[7, 19, ['.HGG.', 'HGGGD', 'DGDGD']], [27, 19, ['.HGG.', 'HGGGD', 'DGDGD']]],
    fist    => [[7, 19, ['.DDD.', 'HGGGD', 'GGGGD']], [27, 19, ['.DDD.', 'HGGGD', 'GGGGD']]],
    cover   => [[12, 14, $DOWN], [21, 14, $DOWN]],
    cheeks  => [[4, 12, $UP], [29, 12, $UP]],
    scratch => [[7, 19, $HAND], [29, 6, $UP]],
    clasp   => [[14, 19, $HAND], [18, 19, $HAND]],
    nails   => [[7, 19, $HAND], [30, 11, ['R.R.R', 'DGDGD', 'DGGGD', 'DHGGD', '.DDD.']]],
);

# Um quadro: água, sapo, palco, mãos e efeitos ([x, y, linhas...]).
sub scene {
    my (%o) = @_;
    blank();
    water();
    my $top = frog(\%PALCO, %o);
    pad(3);
    my $h = $o{hands} // ((($o{k} // 0) >= 4 || ($o{dy} // 0) > 0) ? 'up' : ($o{k} // 0) < 0 ? 'press' : 'base');
    put(@$_[0, 1], @{ $_->[2] }) for @{ $HANDS{$h} };
    put(@$_) for @{ $o{fx} // [] };
    $top;
}

my $VEIN = ['F.F', '...', 'F.F'];
my $SPARK = ['.F.', 'FFF', '.F.'];
my $HEART = ['C.C', 'CCC', '.C.'];
my @MOODS = (
    [neutro => 0, [1000, {}]],
    [feliz => 1, [800, { k => 2, eL => 'happy', blush => 1 }], [160, { k => 1, eL => 'happy', blush => 1, dy => 1 }]],
    [rindo => 1,
        [170, { k => 4, eL => 'happy', blush => 1 }], [140, { k => 2, eL => 'happy', blush => 1, dy => 1 }],
        [170, { k => 5, eL => 'happy', blush => 1 }], [140, { k => 2, eL => 'happy', blush => 1, dy => 1 }]],
    [bravinho => 1,
        [420, { eL => 'flat', brows => 'angry', mouth => 'frown', hands => 'fist', fx => [[33, 4, @$VEIN]] }],
        [260, { eL => 'flat', brows => 'angry', mouth => 'frown', hands => 'fist' }]],
    [indignado => 1,
        [300, { eL => 'flatleft', eR => 'flatleft', brows => 'ind', mouth => 'pout', fx => [[34, 14, 'FF..', '.FFF']] }],
        [300, { eL => 'flatleft', eR => 'flatleft', brows => 'ind', mouth => 'pout', fx => [[37, 13, 'FF..', '.FFF']] }],
        [400, { eL => 'flatleft', eR => 'flatleft', brows => 'ind', mouth => 'pout' }]],
    [surpreso => 1,
        [500, { k => 4, eL => 'wide', brows => 'raised', fx => [[36, 2, '.F.', '.F.', '.F.', '...', '.F.']] }],
        [300, { k => 4, eL => 'wide', brows => 'raised' }]],
    [envergonhado => 0, [1000, { eL => 'down', blush => 1, mouth => 'wavy', hands => 'cover' }]],
    [preocupado => 1,
        [500, { brows => 'worried', mouth => 'wavy', hands => 'cheeks', fx => [[33, 8, '.F', 'FF', 'FF']] }],
        [500, { brows => 'worried', mouth => 'wavy', hands => 'cheeks', fx => [[33, 9, '.F', 'FF', 'FF']] }]],
    [triste => 1,
        [400, { eL => 'down', brows => 'worried', mouth => 'frown', dy => 1, hands => 'base', fx => [[26, 14, 'F']] }],
        [300, { eL => 'down', brows => 'worried', mouth => 'frown', dy => 1, hands => 'base', fx => [[26, 15, 'F', 'F']] }],
        [300, { eL => 'down', brows => 'worried', mouth => 'frown', dy => 1, hands => 'base', fx => [[26, 17, 'F']] }]],
    [orgulhoso => 1,
        [420, { eL => 'smug', dy => -1, fx => [[34, 3, @$SPARK], [3, 6, 'F']] }],
        [420, { eL => 'smug', dy => -1, fx => [[37, 6, @$SPARK], [2, 3, 'F']] }]],
    [confuso => 0, [1000, { eL => 'wide', eR => 'smug', brows => 'quizz', mouth => 'smirk', hands => 'scratch', fx => [[36, 1, 'FFF.', '...F', '.FF.', '....', '.F..']] }]],
    [apaixonado => 1,
        [500, { k => 1, eL => 'heart', blush => 1, hands => 'clasp', fx => [[35, 9, @$HEART]] }],
        [500, { k => 1, eL => 'heart', blush => 1, hands => 'clasp', fx => [[37, 5, @$HEART], [34, 11, 'C']] }]],
    [cunt => 0, [1000, { eL => 'smug', eR => 'happy', mouth => 'kiss', hands => 'nails',
        fx => [[7, 9, 'K', '.K'], [30, 9, '.K', 'K'], [36, 2, '..C..', '..C..', 'CC.CC', '..C..', '..C..']] }]],
);

my $dir = dirname(__FILE__ =~ s{\\}{/}gr);
my $out = "sprite r7-wooglet-v0\nname Wooglet · humores\n";
$out .= "note Os 13 humores no Palco: olhos da logo com variações à mão, sobrancelhas de feltro, linha da boca, dobradiça, mãos na borda e efeitos.\n";
$out .= "eye open\n.....\n.....\n.....\n";
scene();                    $out .= grid('base');
scene(eL => 'closed');      $out .= grid('fechado');
scene(eL => 'left');        $out .= grid('lado');
my $anims = '';
for my $md (@MOODS) {
    my ($name, $loop, @fr) = @$md;
    $anims .= "anim $name" . ($loop ? ' loop' : '') . "\n";
    for my $i (0 .. $#fr) {
        my ($ms, $o) = @{ $fr[$i] };
        scene(%$o);
        $out .= grid("$name$i");
        $anims .= "frame dur=$ms grid=$name$i\n";
    }
}
$out .= $anims . "anim eye-closed\nframe grid=fechado\nanim eye-left\nframe grid=lado\n";
open my $fh, '>', "$dir/wooglet.px" or die $!;
print $fh $out;
close $fh;
print "$dir/wooglet.px\n";
