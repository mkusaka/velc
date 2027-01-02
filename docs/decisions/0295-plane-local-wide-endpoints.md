# 0295: Keep the full-width wide-character endpoints

**2027-01-02 · Trial not adopted**

All 17 Unicode planes in the pinned musl oracle end at existing interval
boundaries. Store low u16 endpoints, u8 selectors and 18 plane offsets
instead of keeping 3,179 complete endpoint words in the runtime table.
This removes 3,143 value bytes before linking. The host model recovered
all original words and selected the same row for all 1,114,112 points;
a wrong start failed at U+10000. This is not an executing proof.

X86-64 pair 53290355537 saved 3,088 B per layout but failed 28 of 44
joint timing rows: tags, nested, backref and backref miss (2 each), and
UTF-8 class, alphabetic, lower, upper and fnmatch (4 each). Worst default
backref +53.81%/+60.261 ns, UTF-8 class +30.02%/+70.254 ns, and direct
alphabetic +39.63%/+3.226 ns. Comparing local bounds until a hit
(53291650765) saved 3,080 B and removed the unrelated tag and backref
losses, but 18/44 rows still failed: UTF-8 class, alphabetic, lower and
upper (4 each) plus fnmatch (2). Worst alphabetic +30.38%/+3.275 ns;
worst UTF-8 class +13.76%/+42.324 ns.

The 256-entry Latin-1 index restores the direct classification, case,
fnmatch and UTF-8 class x86-64 rows. A wrong index fails the host check
at U+0041. The same native runtime still has layout-sensitive losses:

| Pair | Default / alternate file-backed savings | Joint failures |
|---|---:|---:|
| x86-64 53292655237 | 2,704 / 2,704 B | 6/44 |
| AArch64 53292672655 | 2,764 / 2,764 B | 2/44 |

X86-64: default nested, backref and backref miss failed at both thread
counts, worst +16.29%/+32.657 ns, +52.94%/+61.277 ns, and
+37.87%/+44.596 ns respectively. Arm: default repeated tags failed at
both thread counts (+8.14%/+86.362 ns and +8.11%/+86.629 ns). The
alternate rows did not fail. No machine-code cause was established.
Read-only fell 2,864/2,880 B on x86-64/Arm; text grew 160/116 B.
X86-64 unwind grew 16 B within the read-only total; Arm unwind was
unchanged. Data, BSS and musl sizes did not change on either CPU. Pinned generator,
full Unicode C/C.UTF-8 static and owned PIE, and 449 shipped corpus
inputs per CPU passed with existing exclusions. Assembly passed on
x86-64 53292686000 and Arm 53292680582.

Verification initially stopped at an erased type alias (53289441994),
then a ghost index type error (53290347517), then unreduced `clip(u16)`
in the chunk evaluator (53291643385). The mask proof and wrong-version
runs 53292947618/53292954611 were not inspected. All 3,314 source-map
rows match the baseline; the full proof and control verdicts are not
claimed. No limits or trust were added. Earlier Arm pair 53290368235
failed and was not inspected. Keep the shipped table; reconsider only
with a layout-stable timing result. No runtime change ships.
