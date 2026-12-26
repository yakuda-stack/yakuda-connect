#!/usr/bin/env perl
use strict;
use warnings;

my $file = shift or die "usage: $0 layer_shims.cpp\n";
open(my $in, '<', $file) or die "$file: $!\n";
local $/;
my $s = <$in>;
close $in;

exit 0 if $s =~ /yakudaLast/;

my $no_hand = ($s =~ s/^(\s*)if\(a\.subactionMask == 0\)$/$1if(1)/m);
$no_hand &&= ($s =~ s/^(\s*)a\.subactionMask = 1U << USER_INVALID;$/$1a.subactionMask |= 1U << USER_INVALID;/m);

my $axis = ($s =~ s/(\n\t\tbool hasAxisMapping = false;)/$1 float yakudaLast[2] = {0.0f, 0.0f};/);
$axis &&= ($s =~ s{// todo: detect change\n(\t+)state\.changedSinceLastSync = true;\n\t+state\.lastChangeTime = mPredictedTime;}{float yx = a.Get(handPath, 0), yy = a.Get(handPath, 1);\n$1state.changedSinceLastSync = (yx != hand.yakudaLast[0] || yy != hand.yakudaLast[1]);\n$1if(state.changedSinceLastSync) state.lastChangeTime = mPredictedTime;\n$1hand.yakudaLast[0] = yx; hand.yakudaLast[1] = yy;});

print $no_hand ? "ok no-hand\n" : "miss no-hand\n";
print $axis ? "ok axis\n" : "miss axis\n";
exit 1 unless $no_hand && $axis;

open(my $out, '>', $file) or die "$file: $!\n";
print $out $s;
close $out;
