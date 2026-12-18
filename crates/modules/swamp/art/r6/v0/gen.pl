#!/usr/bin/env perl
# R6 v0: três conceitos de fantoche (pedido de 2026-12-18): A Meia (sai por um furo da folha),
# B Feltro (sentado, barriga e bracinhos), C Palco (a folha é o palco; mãos na borda).
# Cena 44 × 30 px: 0-5 céu (a cabeça sobe ao falar), sapo, folha rosa 18-26, lago 18-29.
# Gera a.px, b.px e c.px nesta pasta; depois `cargo run -p swamp --example px -- X.px X.txt`.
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

# --- lago: traços de vários comprimentos (wallpaper "Noite no Nilo"); faixa clara de reflexo em x 32-41 ---
my @DASH = (
    [18, [34, 3], [39, 4]],
    [20, [32, 5], [40, 3]],
    [22, [35, 6]],
    [24, [33, 3], [38, 5]],
    [26, [0, 4], [29, 2], [34, 7]],
    [28, [2, 6], [11, 3], [16, 8], [27, 4], [34, 3], [39, 5]],
);
sub water {
    for my $row (@DASH) {
        my ($y, @d) = @$row;
        for my $s (@d) {
            my ($x, $n) = @$s;
            for my $xx ($x .. $x + $n - 1) {
                next if $xx >= $W;
                $C[$y][$xx] = ($xx >= 32 && $xx <= 41) ? 'Y' : 'W';
            }
        }
    }
}
# --- vitória-régia rosa com a borda virada (como a de verdade); nervuras em Q ---
my @PAD = (
    q(..........QQQQQQQQQQQQ..........),
    q(......QQQQOOOOOOOOOOOOQQQQ......),
    q(...QQQOOOOOOOOOOOOOOOOOOOOQQQ...),
    q(.QQOOOOQOOOOOOOOOOOOOOOOQOOOOQQ.),
    q(QOOOOOQOOOOOOOOOOOOOOOOOOQOOOOOQ),
    q(QOOOOQOOOOOOOQOOOOQOOOOOOOQOOOOQ),
    q(.QOOQOOOOOOOQOOOOOOQOOOOOOOQOOQ.),
    q(..QQQOOOOOOOOOOOOOOOOOOOOOOQQQ..),
    q(.....QQQQQQQQQQQQQQQQQQQQQQ.....),
);
length($_) == 32 or die "folha: $_" for @PAD;
sub pad { my ($from) = @_; $from //= 0; put(0, 18 + $from, @PAD[$from .. $#PAD]) }

# --- olhos da logo (cúpula 5 × 3, pupila à direita), em 1× ou 2× exatos ---
my %EYE = (
    open   => ['.GGG.', 'GGPPG', 'GGPPG'],
    left   => ['.GGG.', 'GPPGG', 'GPPGG'],
    closed => ['.....', '.GGG.', 'GGGGG'],
);
sub eye {
    my ($s, $v) = @_;
    my @out;
    for my $r (@{ $EYE{$v} }) { my $w = join '', map { $_ x $s } split //, $r; push @out, ($w) x $s }
    @out;
}

# Fantoche: cabeça (molde sem as cúpulas), olhos por cima, boca na linha `mouth`.
# k = abertura: a parte de cima sobe k px e o vão mostra a sombra do céu da boca (B), o interior (I) e a língua (T).
sub frog {
    my ($p, $k, $ev) = @_;
    my @t = @{ $p->{tpl} };
    my $m = $p->{mouth};
    my @up = @t[0 .. $m - 1];
    # olhos por cima do molde da parte de cima
    my @U = map { [split //, $_] } @up;
    for my $e ([$p->{eyeL}, $ev], [$p->{eyeR}, $ev]) {
        my ($ex, $ey) = @{ $e->[0] };
        my @rows = eye($p->{scale}, $e->[1]);
        for my $r (0 .. $#rows) {
            my @ch = split //, $rows[$r];
            for my $c (0 .. $#ch) { $U[$ey + $r][$ex + $c] = $ch[$c] if $ch[$c] ne '.' }
        }
    }
    @up = map { join '', @$_ } @U;
    my ($x, $y) = @{ $p->{at} };
    if ($k == 0) {
        put($x, $y, @up, @t[$m .. $#t]);
        return;
    }
    $up[-1] =~ tr/B/D/;
    put($x, $y + $m + 1, @t[$m + 1 .. $#t]);
    my ($a, $b) = (index($t[$m], 'B') - 1, rindex($t[$m], 'B') + 1);
    my $w = $b - $a - 1;
    my $tongue = sub { my ($row, $f) = @_; my $tw = int($w * $f); substr($$row, $a + 1 + int(($w - $tw) / 2), $tw) = 'T' x $tw };
    for my $j (0 .. $k) {
        my $row = ('.' x $a) . 'D' . (($j == 0 && $k >= 2 ? 'B' : 'I') x $w) . 'D';
        $tongue->(\$row, 0.5) if $j == $k;
        $tongue->(\$row, 0.25) if $j == $k - 1 && $k >= 3;
        if ($j == 0 || $j == $k) { substr($row, $a + 1, 1) = 'D'; substr($row, $b - 1, 1) = 'D' }
        put($x, $y + $m - $k + $j, $row);
    }
    put($x, $y - $k, @up);
}

my %P = (
    a => {
        id => 'r6-a-meia', name => 'A · Meia',
        note => ['Fantoche de meia que sai por um furo da folha: a mão fica embaixo d\'água.', 'Olhos da logo em 1× (como hoje); punho listrado; cabeça estreita e alta.'],
        scale => 1, eyeL => [4, 0], eyeR => [11, 0], at => [6, 7], mouth => 8,
        tpl => [
            '....................',
            '....................',
            '...HHHGGGGGGGGGGG...',
            '..HHGGGGGGGGGGGGGD..',
            '.HHGGGGGGGGGGGGGGDD.',
            '.HGGGGGGGGGGGGGGGGD.',
            '.GCCCGGGGGGGGGGCCCD.',
            '.BDGGGGGGGGGGGGGGDB.',
            '.DBBBBBBBBBBBBBBBBD.',
            '..DGGGGGGGGGGGGGGD..',
            '...DDGGGGGGGGGGDD...',
            '....DGGGGGGGGGGD....',
            '....DHGGGGGGGGDD....',
            '....DGGGGGGGGGDD....',
            '....DHHHHHHHHHHD....',
            '....DDDDDDDDDDDD....',
        ],
        scene => sub { my $f = shift; water(); pad(); $f->(); put(9, 23, 'QQQQQQQQQQQQQQ') },
    },
    b => {
        id => 'r6-b-feltro', name => 'B · Feltro',
        note => ['Boneco de feltro sentado na folha: barriga clara e bracinhos.', 'Olhos da logo em 2×; sombra à direita e embaixo, luz em cima à esquerda.'],
        scale => 2, eyeL => [1, 0], eyeR => [13, 0], at => [4, 6], mouth => 10,
        tpl => [
            '........................',
            '........................',
            '........................',
            '........................',
            'GGGGGGGGGGGGGGGGGGGGGGGD',
            'HGGGGGGGGGGGGGGGGGGGGGGD',
            'HHHGGGGGGGGGGGGGGGGGGGDD',
            'HHGGGGGGGGGGGGGGGGGGGGDD',
            'GGCCCGGGGGGGGGGGGGGCCCDD',
            'BDGGGGGGGGGGGGGGGGGGGGDB',
            'DBBBBBBBBBBBBBBBBBBBBBBD',
            '.DGGGGGGGGGGGGGGGGGGGGD.',
            '..DDGGGGGGGGGGGGGGGGDD..',
            '...DGUUUUUUUUUUUUUUGD...',
            '.HGDGUUUUUUUUUUUUUUGDGD.',
            '.GGDGUUUUUUUUUUUUUUGDDD.',
            '..DDDDDDDDDDDDDDDDDDDD..',
        ],
        scene => sub { my $f = shift; water(); pad(); $f->() },
    },
    c => {
        id => 'r6-c-palco', name => 'C · Palco',
        note => ['A folha vira o palco do teatrinho: a cabeça aparece por trás da borda e as mãos se apoiam nela.', 'Olhos da logo em 2×; queixo de feltro claro; o corpo fica escondido.'],
        scale => 2, eyeL => [2, 0], eyeR => [14, 0], at => [3, 7], mouth => 9,
        tpl => [
            '..........................',
            '..........................',
            '..........................',
            '..........................',
            '.HGGGGGGGGGGGGGGGGGGGGGGD.',
            'HHGGGGGGGGGGGGGGGGGGGGGGGD',
            'HHHGGGGGGGGGGGGGGGGGGGGGDD',
            'GGCCCGGGGGGGGGGGGGGGGCCCDD',
            'BDGGGGGGGGGGGGGGGGGGGGGGDB',
            'DBBBBBBBBBBBBBBBBBBBBBBBBD',
            'DUUUUUUUUUUUUUUUUUUUUUUUUD',
            '.DUUUUUUUUUUUUUUUUUUUUUUD.',
            '..DDUUUUUUUUUUUUUUUUUUDD..',
            '....DDDGGGGGGGGGGGGDDD....',
            '......DGGGGGGGGGGGGD......',
        ],
        scene => sub {
            my $f = shift;
            water();
            $f->();
            pad(2);
            put(3, 19, '.HGG.', 'HGGGD', 'GDGDG');
            put(23, 19, '.HGG.', 'HGGGD', 'GDGDG');
        },
    },
);

# Fala: uma abertura por sílaba, fecha entre as palavras (PESQUISA.md, Fantoche).
my @TALK = ([0, 140], [2, 110], [4, 170], [2, 90], [0, 120], [3, 150], [1, 90], [0, 200], [2, 120], [4, 200], [0, 260]);
my @HINGE = ([0, 500], [1, 120], [2, 120], [3, 120], [4, 120], [5, 700], [3, 120], [1, 120], [0, 600]);

my $dir = dirname(__FILE__ =~ s{\\}{/}gr);
for my $key (sort keys %P) {
    my $p = $P{$key};
    my $out = "sprite $p->{id}\nname $p->{name}\n" . join('', map { "note $_\n" } @{ $p->{note} });
    $out .= "eye open\n.....\n.....\n.....\n";
    my $draw = sub { my ($k, $ev) = @_; blank(); $p->{scene}->(sub { frog($p, $k, $ev) }) };
    $draw->(0, 'open');
    $out .= grid('base');
    my %seen;
    for my $k (0 .. 5) { $draw->($k, 'open'); $out .= grid("boca$k") }
    $draw->(0, 'closed'); $out .= grid('fechado');
    $draw->(0, 'left');   $out .= grid('lado');
    $out .= "anim neutro\nframe dur=1000 grid=base\n";
    $out .= "anim falando loop\n" . join('', map { "frame dur=$_->[1] grid=boca$_->[0]\n" } @TALK);
    $out .= "anim dobradica loop\n" . join('', map { "frame dur=$_->[1] grid=boca$_->[0]\n" } @HINGE);
    $out .= "anim eye-closed\nframe grid=fechado\nanim eye-left\nframe grid=lado\n";
    open my $fh, '>', "$dir/$key.px" or die $!;
    print $fh $out;
    close $fh;
    print "$dir/$key.px\n";
}
