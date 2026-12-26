#!/usr/bin/env perl
use strict;
use warnings;

my $fixes_only = (@ARGV && $ARGV[0] eq '--fixes-only') ? shift : 0;
my $file = shift or die "usage: $0 [--fixes-only] layer_shims.cpp\n";
open(my $in, '<', $file) or die "$file: $!\n";
local $/;
my $s = <$in>;
close $in;

if ($s =~ /yc_log\(/) { print "skip all (already patched)\n"; exit 0; }

my @report;
sub mark { my ($name, $n, $already) = @_;
    push @report, ($n ? "ok" : ($already ? "skip" : "miss")) . " $name"; }

my $n = ($s =~ s/(countActiveActionSets)\s*\+\s*(sizeof\s*\(\s*XrActiveActionSet\s*\))/$1 * $2/g);
mark("syncfix", $n, $s =~ /countActiveActionSets\s*\*\s*sizeof\s*\(\s*XrActiveActionSet\s*\)/);

$n = ($s =~ s/mLayerActionsFloat(\[i\]\.typedState\[hand\]\.type\s*=\s*XR_TYPE_ACTION_STATE_VECTOR2F)/mLayerActionsVec2$1/g);
mark("vec2fix", $n, $s !~ /mLayerActionsFloat\[i\]\.typedState\[hand\]\.type\s*=\s*XR_TYPE_ACTION_STATE_VECTOR2F/);

if ($fixes_only) {
    open(my $out, '>', $file) or die "$file: $!\n";
    print $out $s;
    close $out;
    print "$_\n" for @report;
    print "off log\n";
    exit 0;
}

my $helper = <<'CPP';
#include <stdio.h>
#include <stdarg.h>
#include <unistd.h>
#include <stdlib.h>
static int yc_log_lines = 0;
static void yc_log(const char *fmt, ...)
{
	static FILE *f = nullptr;
	if(yc_log_lines > 4000) return;
	if(!f)
	{
		char p[1024];
		const char *x = getenv("XDG_CONFIG_HOME");
		const char *h = getenv("HOME");
		if(x && *x) snprintf(p, sizeof(p), "%s/xrBinder/yakuda-debug.log", x);
		else snprintf(p, sizeof(p), "%s/.config/xrBinder/yakuda-debug.log", h ? h : "/tmp");
		f = fopen(p, "a");
		if(!f) { yc_log_lines = 1 << 30; return; }
		setvbuf(f, nullptr, _IOLBF, 0);
		fprintf(f, "=== yakuda xrBinder log, pid %d ===\n", (int)getpid());
	}
	va_list ap;
	va_start(ap, fmt);
	vfprintf(f, fmt, ap);
	va_end(ap);
	if(++yc_log_lines > 4000) fprintf(f, "(log limit reached)\n");
}
CPP
$n = ($s =~ s/^(#include\s*"layer_shims\.hpp"[^\n]*\n)/$1$helper/m);
if (!$n) { $n = ($s =~ s/^(#include[^\n]*\n)/$1$helper/m); }
mark("loghelper", $n, 0);
my $have_log = $n;

my $sug_merged = <<'CPP';
{
			XrResult yc_r = nextLayer_xrSuggestInteractionProfileBindings(instance, &newSuggestedBindings);
			char yc_p[256] = "?"; uint32_t yc_len = 0;
			nextLayer_xrPathToString(instance, suggestedBindings->interactionProfile, sizeof(yc_p), &yc_len, yc_p);
			yc_log("suggest %s: game=%u layer=%u -> %d\n", yc_p, (unsigned)suggestedBindings->countSuggestedBindings,
				(unsigned)(newSuggestedBindings.countSuggestedBindings - suggestedBindings->countSuggestedBindings), (int)yc_r);
			if(yc_r != XR_SUCCESS)
			{
				for(uint32_t yc_i = suggestedBindings->countSuggestedBindings; yc_i < newSuggestedBindings.countSuggestedBindings; yc_i++)
				{
					char yc_b[256] = "?"; uint32_t yc_bl = 0;
					nextLayer_xrPathToString(instance, bindings[yc_i].binding, sizeof(yc_b), &yc_bl, yc_b);
					yc_log("  layer binding %s\n", yc_b);
				}
				XrResult yc_r2 = nextLayer_xrSuggestInteractionProfileBindings(instance, suggestedBindings);
				yc_log("  retry without layer bindings -> %d\n", (int)yc_r2);
			}
		}
CPP
chomp $sug_merged;
$n = $have_log && ($s =~ s/nextLayer_xrSuggestInteractionProfileBindings\(\s*instance\s*,\s*&newSuggestedBindings\s*\)\s*;/$sug_merged/);
mark("log-suggest", $n, 0);

my $sug_plain = <<'CPP';
{
			XrResult yc_r = nextLayer_xrSuggestInteractionProfileBindings(instance, suggestedBindings);
			char yc_p[256] = "?"; uint32_t yc_len = 0;
			nextLayer_xrPathToString(instance, suggestedBindings->interactionProfile, sizeof(yc_p), &yc_len, yc_p);
			yc_log("suggest %s: game=%u layer=0 -> %d\n", yc_p, (unsigned)suggestedBindings->countSuggestedBindings, (int)yc_r);
		}
CPP
chomp $sug_plain;
$n = $have_log && ($s =~ s/(\belse\s*\n?\s*)nextLayer_xrSuggestInteractionProfileBindings\(\s*instance\s*,\s*suggestedBindings\s*\)\s*;/$1$sug_plain/);
mark("log-suggest-plain", $n, 0);

$n = $have_log && ($s =~ s/(XrResult\s+(\w+)\s*=\s*nextLayer_xrAttachSessionActionSets\(\s*session\s*,\s*&newInfo\s*\)\s*;)/$1\n\t\tyc_log("attach session=%llx sets=%u (incl. layer) -> %d\\n", (unsigned long long)session, (unsigned)newInfo.countActionSets, (int)$2);/);
mark("log-attach", $n, 0);

$n = $have_log && ($s =~ s/(XrResult\s+(\w+)\s*=\s*nextLayer_xrSyncActions\(\s*session\s*,\s*&nsyncInfo\s*\)\s*;)/$1\n\t\t{ static int yc_sn = 0; static int yc_last = 1; if(yc_sn < 3 || (int)$2 != yc_last) yc_log("sync #%d sets=%u+layer -> %d\\n", yc_sn, (unsigned)syncInfo->countActiveActionSets, (int)$2); yc_last = (int)$2; yc_sn++; }/);
mark("log-sync", $n, 0);

my $bool_log = <<'CPP';
XrResult yc_g = $1;
				{
					static int yc_prev[512][2];
					XrActionStateBoolean &yc_s = mpActiveSession->mLayerActionsBoolean[i].typedState[hand];
					int yc_v = 1 + (yc_g != XR_SUCCESS ? 4 : 0) + (yc_s.isActive ? 2 : 0) + (yc_s.currentState ? 1 : 0);
					if(i < 512 && yc_prev[i][hand] != yc_v)
					{
						const char *yc_name = "?";
						for(int yc_k = 0; yc_k < (int)mLayerActionSet.mActions.count; yc_k++)
							if(mLayerActionSet.mActions[yc_k].action == mpActiveSession->mLayerActionsBoolean[i].action)
								yc_name = mLayerActionSet.mActions[yc_k].info.actionName;
						yc_log("source %s.%s: result=%d active=%d state=%d\n", yc_name, hand ? "right" : "left",
							(int)yc_g, (int)yc_s.isActive, (int)yc_s.currentState);
						yc_prev[i][hand] = yc_v;
					}
				}
CPP
chomp $bool_log;
$n = $have_log && ($s =~ s/(nextLayer_xrGetActionStateBoolean\(\s*session\s*,\s*&getInfo\s*,\s*&mpActiveSession->mLayerActionsBoolean\[i\]\.typedState\[hand\]\s*\))\s*;/my $x = $bool_log; my $c = $1; $x =~ s|\$1|$c|; $x . ";"/e);
mark("log-sources", $n, 0);

my $axis_log = <<'CPP';
{
					static int yc_pf[512][2][2];
					auto &yc_st = mpActiveSession->__ARR__[i].typedState[hand];
					int yc_q0 = 9 + (int)lrintf(__X__ * 4.0f), yc_q1 = 9 + (int)lrintf(__Y__ * 4.0f) + (yc_st.isActive ? 100 : 0);
					if(i < 512 && (yc_pf[i][hand][0] != yc_q0 || yc_pf[i][hand][1] != yc_q1))
					{
						const char *yc_name = "?";
						for(int yc_k = 0; yc_k < (int)mLayerActionSet.mActions.count; yc_k++)
							if(mLayerActionSet.mActions[yc_k].action == mpActiveSession->__ARR__[i].action)
								yc_name = mLayerActionSet.mActions[yc_k].info.actionName;
						yc_log("source %s.%s: active=%d x=%.2f y=%.2f\n", yc_name, hand ? "right" : "left",
							(int)yc_st.isActive, (double)(__X__), (double)(__Y__));
						yc_pf[i][hand][0] = yc_q0; yc_pf[i][hand][1] = yc_q1;
					}
				}
CPP
chomp $axis_log;
for my $spec (["Float", "yc_st.currentState", "0.0f"], ["Vector2f", "yc_st.currentState.x", "yc_st.currentState.y"]) {
    my ($fn, $x, $y) = @$spec;
    my $arr = $fn eq "Float" ? "mLayerActionsFloat" : "mLayerActionsVec2";
    my $blk = $axis_log; $blk =~ s/__ARR__/$arr/g; $blk =~ s/__X__/$x/g; $blk =~ s/__Y__/$y/g;
    $n = $have_log && ($s =~ s/(nextLayer_xrGetActionState$fn\(\s*session\s*,\s*&getInfo\s*,\s*&mpActiveSession->$arr\[i\]\.typedState\[hand\]\s*\)\s*;)/$1\n\t\t\t\t$blk/);
    mark("log-axis-" . lc($fn), $n, 0);
}

my $app_vec = <<'CPP';
*state = a->typedState[handPath];
					{
						static const void *yc_ka[64]; static int yc_kv[64];
						int yc_slot = (int)((((unsigned long long)(size_t)a) >> 4) + handPath) & 63;
						int yc_v = 1 + (state->isActive ? 1000000 : 0) + (9 + (int)lrintf(state->currentState.x * 4.0f)) * 100 + (9 + (int)lrintf(state->currentState.y * 4.0f));
						if(yc_ka[yc_slot] != (const void *)a || yc_kv[yc_slot] != yc_v)
						{
							yc_log("game %s.%d: active=%d x=%.2f y=%.2f\n", a->info.actionName, handPath,
								(int)state->isActive, (double)state->currentState.x, (double)state->currentState.y);
							yc_ka[yc_slot] = a; yc_kv[yc_slot] = yc_v;
						}
					}
CPP
chomp $app_vec;
$n = $have_log && ($s =~ s/(ActionVec2\s*\*a\s*=\s*mpActiveSession->mActionsVec2\.GetPtr\(getInfo->action\);.*?)\*state\s*=\s*a->typedState\[handPath\];/$1$app_vec/s);
mark("log-game-vec2", $n, 0);

open(my $out, '>', $file) or die "$file: $!\n";
print $out $s;
close $out;
print "$_\n" for @report;
