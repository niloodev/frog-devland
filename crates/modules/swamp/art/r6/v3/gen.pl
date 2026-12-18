#!/usr/bin/env perl
# R6 v3: o C Palco com a boca revista pelo crítico (dobradiça presa, céu da boca, garganta, língua, aperto, mãos). v2: a boca com profundidade. (v1: depois do crítico visual e do de movimento.)
# A Meia (agora a mistura sugerida: manga pelo furo da folha + olhos da logo em 2×), B Feltro, C Palco.
# v1: boca em arco com os cantos presos (dobradiça), rosto que comprime ao abrir, aperto ("m") e aceno;
# pálpebra no olho fechado e piscar em 3 tempos; cabeça com cantos cortados e mais larga na linha da boca;
# lago na largura toda (traços curtos em cima, longos embaixo) com uma faixa de reflexo estreita;
# vitória-régia centrada, com a parede da borda e nervuras de 1 px num rosa claro (J).
# Cena 44 × 30 px. Gera a.px, b.px, c.px nesta pasta; depois `cargo run -p swamp --example px -- X.px X.txt`.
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
# 2×: a pálpebra é desenhada à mão (dobrar daria uma linha de 2 px); o canto de fora sobe 1 px.
my %EYE2 = (closed => ['..GGGGGG..', '..GGGGGG..', 'GGGGGGGGGG', 'GGGGGGGGPG', 'GGPPPPPPGG', 'GGGGGGGGGG']);
sub eye {
    my ($s, $v) = @_;
    return @{ $EYE2{$v} } if $s == 2 && $EYE2{$v};
    my @out;
    for my $r (@{ $EYE{$v} }) { my $w = join '', map { $_ x $s } split //, $r; push @out, ($w) x $s }
    @out;
}

# Fantoche: cabeça (molde sem as cúpulas), olhos por cima, boca na linha `mouth`.
# k = abertura: a boca abre em arco e os cantos (B) ficam presos na última linha (o pino da dobradiça);
# o rosto comprime (some até 2 linhas lisas de `squash`), então os olhos sobem menos que o lábio.
# Profundidade (v2, revista na v3): sombra só sobre a abertura, na parte de baixo da mandíbula de cima;
# céu da boca (I) entre o lábio e a garganta; garganta (B) que alarga até 10 px; forro rosa (T) só nas
# aberturas grandes; língua de 8 px na fala e em arco com brilho (J) nas grandes; o queixo (o polegar)
# desce 1 px só na ênfase (k>=4). k = -1: aperto (a cabeça baixa 1 px e a linha da boca fica).
# dy: aceno de pulso (desce 1 px). As mãos reagem pelo estado em $HANDS (ver a cena).
our $HANDS = 0;
sub frog {
    my ($p, $k, $ev, $dy) = @_;
    $dy //= 0;
    my @t = @{ $p->{tpl} };
    my $w0 = length $t[0];
    length($_) == $w0 or die "$p->{id}: molde com largura diferente: $_" for @t;
    my $m = $p->{mouth};
    my @U = map { [split //, $_] } @t[0 .. $m - 1];
    for my $e ($p->{eyeL}, $p->{eyeR}) {
        my ($ex, $ey) = @$e;
        my @rows = eye($p->{scale}, $ev);
        for my $r (0 .. $#rows) {
            my @ch = split //, $rows[$r];
            for my $c (0 .. $#ch) { $U[$ey + $r][$ex + $c] = $ch[$c] if $ch[$c] ne '.' }
        }
    }
    my @up = map { join '', @$_ } @U;
    my ($x, $y) = @{ $p->{at} };
    $y += $dy;
    $HANDS = $dy ? 1 : 0;
    if ($k == 0) {
        put($x, $y + $m, @t[$m .. $#t]);
        put($x, $y, @up);
        return;
    }
    if ($k < 0) {
        $HANDS = 2;
        splice(@up, $p->{squash}[0], 1);
        put($x, $y + $m, @t[$m .. $#t]);
        put($x, $y + 1, @up);
        return;
    }
    $HANDS = 1 if $k >= 4;
    my $cut = $k >= 4 ? 2 : $k >= 2 ? 1 : 0;
    $cut = @{ $p->{squash} } if $cut > @{ $p->{squash} };
    splice(@up, $_, 1) for @{ $p->{squash} }[0 .. $cut - 1];
    my $drop = $k >= 4 ? 1 : 0;
    my $n = $k + $drop;
    my ($a, $b) = (index($t[$m], 'B') - 1, rindex($t[$m], 'B') + 1);
    my $inset = sub { 1 + int(($n - $_[0] + 1) / 2) };
    # parte de baixo da mandíbula de cima: cantos D e sombra só sobre a abertura
    {
        my @r = split //, $up[-1];
        my ($l, $h) = ($a + $inset->(0), $b - $inset->(0));
        for my $i (0 .. $#r) {
            $r[$i] = 'D' if $r[$i] eq 'B';
            $r[$i] = 'D' if $k >= 2 && $i >= $l && $i <= $h && $r[$i] =~ /[GHC]/;
        }
        $up[-1] = join '', @r;
        # lábio de cima mais grosso no meio (a cabeça vai para trás)
        if ($k >= 4) { my $c = int($w0 / 2); substr($up[-2], $c - 4, 8) =~ s/[GHC]/D/g }
    }
    put($x, $y + $m + 1 + $drop, @t[$m + 1 .. $#t]);
    # faixa centrada com a paridade de w (nada de 1 px torto)
    my $span = sub {
        my ($s, $w, $tw, $ch) = @_;
        $tw = int($tw + 0.5);
        $tw++ if ($w - $tw) % 2;
        $tw = $w if $tw > $w;
        substr($$s, ($w - $tw) / 2, $tw) = $ch x $tw if $tw > 0;
        $tw;
    };
    my $throat = 0;
    for my $j (0 .. $n) {
        my $in = $inset->($j);
        my $w = $b - $a - 1 - 2 * $in;
        my $mid = 'I' x $w;
        if ($j == 0) {
            $span->(\$mid, $w, $w * 0.75, 'T') if $n >= 4;   # forro
        } elsif ($j < $n) {
            my $f = $n >= 4 ? ($j == 1 ? 0.25 : $j == 2 ? 0.5 : 0.55) : 0.4;
            my $tw = $w * $f;
            $tw = 10 if $tw > 10;
            $throat = $span->(\$mid, $w, $tw, 'B');           # garganta
            $span->(\$mid, $w, $throat - 2, 'T') if $j == $n - 1 && $n >= 3;   # o arco da língua
        } else {
            if ($n >= 3) {
                my $tw = $span->(\$mid, $w, $w * 0.6, 'T');    # língua
                substr($mid, ($w - $tw) / 2 + 2, 2) = 'JJ';    # brilho
            } else {
                $span->(\$mid, $w, 8, 'T');
            }
        }
        my $row = ('.' x $a) . 'D' . ($in == 1 ? 'B' : ('G' x ($in - 1)) . 'D') . $mid . ($in == 1 ? 'B' : 'D' . ('G' x ($in - 1))) . 'D';
        put($x, $y + $m - $k + $j, $row);
    }
    put($x, $y - $k + $cut, @up);
}

my %P = (
    c => {
        id => 'r6-c-palco', name => 'C · Palco', nod => 1,
        note => ['v3: cantos presos na dobradiça, céu da boca antes da garganta, língua pequena na fala, mãos que reagem.', 'A folha vira o palco do teatrinho: a cabeça aparece por trás da borda e as mãos se apoiam nela.', 'v1: queixo claro oval e recuado (antes parecia um lábio enorme), cantos cortados.'],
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
        scene => sub {
            my $f = shift;
            water();
            $f->();
            pad(3);
            # mãos: sobem 1 px na ênfase e no aceno, apertam a borda no aperto
            my @h = ('.HGG.', 'HGGGD', $HANDS == 2 ? 'DGDGD' : 'GDGDG');
            my $hy = 19 - ($HANDS == 1 ? 1 : 0);
            put(7, $hy, @h);
            put(27, $hy, @h);
        },
    },
);

# Fala (crítico de movimento): frases com ataque rápido, abertura segura 120-200 ms, fechamento curto e
# pausa de frase; k<=3, o 4 só na ênfase. M = aperto (o "m" e a antecipação), N = aceno de pulso.
# Quatro frases em sequência, para o loop não virar metrônomo (no app, sorteadas).
my @TALK = (
    [2, 90], [3, 150], [0, 70], [1, 60], [2, 140], [0, 90], [3, 160], [1, 70], [0, 380],
    [1, 70], [3, 170], [1, 60], [2, 130], [0, 420],
    ['M', 60], [4, 200], ['N', 80], [0, 90], [2, 130], [1, 60], [0, 460],
    [2, 120], ['M', 70], [3, 150], [1, 70], [2, 120], [0, 350],
);
# A dobradiça devagar, com ease: abre 60/80/120, segura, fecha 120/80/60.
my @HINGE = ([0, 500], [2, 60], [4, 80], [5, 120], [5, 700], [3, 120], [1, 80], [0, 60], [0, 600]);
my @BLINK = (['meio', 40], ['fechado', 110], ['meio', 40], ['base', 1500]);

my $dir = dirname(__FILE__ =~ s{\\}{/}gr);
for my $key (sort keys %P) {
    my $p = $P{$key};
    my $out = "sprite $p->{id}\nname $p->{name}\n" . join('', map { "note $_\n" } @{ $p->{note} });
    $out .= "eye open\n.....\n.....\n.....\n";
    my $draw = sub { my ($k, $ev, $dy) = @_; blank(); $p->{scene}->(sub { frog($p, $k, $ev, $dy) }) };
    $draw->(0, 'open');
    $out .= grid('base');
    for my $k (0 .. 5) { $draw->($k, 'open'); $out .= grid("boca$k") }
    $draw->(-1, 'open');   $out .= grid('aperto');
    $draw->(0, 'open', 1); $out .= grid('aceno');
    $draw->(0, 'closed');  $out .= grid('fechado');
    $draw->(0, 'half');    $out .= grid('meio');
    $draw->(0, 'left');    $out .= grid('lado');
    # No B (sentado) o aceno não some na folha: vira aperto.
    my $g = sub { my $s = shift; $s eq 'M' ? 'aperto' : $s eq 'N' ? ($p->{nod} ? 'aceno' : 'aperto') : "boca$s" };
    $out .= "anim neutro\nframe dur=1000 grid=base\n";
    $out .= "anim falando loop\n" . join('', map { "frame dur=$_->[1] grid=" . $g->($_->[0]) . "\n" } @TALK);
    $out .= "anim dobradica loop\n" . join('', map { "frame dur=$_->[1] grid=boca$_->[0]\n" } @HINGE);
    $out .= "anim piscar loop\n" . join('', map { "frame dur=$_->[1] grid=$_->[0]\n" } @BLINK);
    $out .= "anim eye-closed\nframe grid=fechado\nanim eye-left\nframe grid=lado\n";
    open my $fh, '>', "$dir/$key.px" or die $!;
    print $fh $out;
    close $fh;
    print "$dir/$key.px\n";
}
