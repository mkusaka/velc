/* dn_comp: every short name against one growing packet, all sizes of the output
   and all positions of the end of the table. */
#include "gaps.h"
#include <arpa/nameser.h>
#include <resolv.h>

static void dump(const unsigned char *p, int n) { for (int i = 0; i < n; i++) printf("%02x", p[i]); }
static void one(const char *name, const unsigned char *head, int used, int space, int count, int end)
{
	/* `count` places, the null pointer behind them, and `end` as the limit. */
	unsigned char m[700]; const unsigned char *t[12]; memset(m, 0xee, sizeof m); memcpy(m, head, used);
	static const int both[2][7] = {{0, 12, 15, 19, 21, 23, 25}, {0, 12, 17, 23, 24}}; const int *places = both[used == 30];
	for (int i = 0; i < 12; i++) t[i] = (void *)0x55;
	for (int i = 0; i < count; i++) t[i] = m + places[i];
	t[count] = 0; errno = 0;
	int r = dn_comp(name, m + used, space, (void *)t, end == 99 ? 0 : (void *)(t + end));
	printf("%s space %d count %d end %d = %d errno %d ", name, space, count, end, r, errno); dump(m + used, r > 0 ? r : 0);
	int touched = 0; for (int i = used + (r > 0 ? r : 0); i < 700; i++) touched += m[i] != 0xee;
	if (r > 0) printf(" beyond %d", touched);
	for (int i = 0; i < 12; i++) if (t[i] && t[i] != (void *)0x55) printf(" %d", (int)(t[i] - m)); else printf(t[i] ? " -" : " 0");
	puts("");
}
int main(void)
{
	/* 12 "a"; 17 "b"; 23 the root; 24 "ab" and a pointer to 12. */
	static const unsigned char head[40] = {0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 'a', 0, 0, 0, 1, 'b', 0, 0, 1, 'b', 0, 2, 'a', 'b', 0xc0, 12, 0};
	/* 12 "a"; 15 "b.a"; 19 its end; 21 "b" and a pointer to 12; 25 "a" and a pointer to 15. */
	static const unsigned char plain[40] = {0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 'a', 0, 1, 'b', 1, 'a', 0, 0, 1, 'b', 0xc0, 12, 1, 'a', 0xc0, 15};
	char name[8]; static const char alphabet[] = "abB.";
	for (int length = 0; length < 6; length++) {
		int total = 1; for (int i = 0; i < length; i++) total *= 4;
		for (int k = 0; k < total; k++) {
			int v = k; for (int i = 0; i < length; i++, v /= 4) name[i] = alphabet[v % 4]; name[length] = 0;
			one(name, plain, 29, 100, 7, 9); one(name, head, 30, 100, 5, 99);
			if (length < 4) for (int s = -1; s < 8; s++) one(name, plain, 29, s, 4, 8);
			if (length < 3) for (int c = 0; c < 8; c++) for (int e = 0; e < 12; e++) one(name, plain, 29, 50, c, e);
		}
	}
	/* The end before the table, and a name before the packet. */
	one("b.a", plain, 29, 50, 3, -1); one("b.a", plain, 29, 50, 0, -1);
	unsigned char m[100]; unsigned char *t[4] = {m + 50, 0, m, 0}; memset(m, 0, 100);
	R("before", dn_comp("a.bc", m, 40, t, t + 4)); dump(m, 8); printf(" %d %d\n", t[1] == m, !t[2]);
	memset(m, 0, 100); t[1] = 0; R("before without limit", dn_comp("a.bc", m, 40, t, 0)); dump(m, 8); puts("");
	R("no table", dn_comp("a.bc", m, 40, 0, t + 4)); R("no table or limit", dn_comp("a.bc", m, 40, 0, 0));
	/* Lengths of labels and names. */
	char big[300]; unsigned char out[300];
	for (int n = 60; n < 67; n++) { memset(big, 'x', n); strcpy(big + n, ".y"); R("label", dn_comp(big, out, 300, 0, 0)); }
	for (int n = 250; n < 258; n++) for (int dot = 0; dot < 2; dot++) for (int s = 250; s < 258; s++) {
		for (int i = 0; i < n; i++) big[i] = i % 50 == 49 ? '.' : 'z'; if (big[n - 1] == '.') big[n - 1] = 'z'; if (dot) big[n - 1] = '.'; big[n] = 0;
		memset(out, 0, 300); int r = dn_comp(big, out, s, 0, 0); unsigned sum = 0; for (int i = 0; i < 300; i++) sum = sum * 31 + out[i];
		printf("length %d dot %d space %d = %d sum %u\n", n, dot, s, r, r > 0 ? sum : 0);
	}
	/* A place that a reference cannot name. */
	static unsigned char far[17000]; unsigned char *f[8]; 
	for (int at = 16380; at < 16388; at++) { memset(far, 0, sizeof far); memcpy(far + at, "\1a\1b", 5); f[0] = far; f[1] = far + at; f[2] = 0; memset(out, 0, 8); R("far", dn_comp("a.b", far + 16900, 20, f, f + 8)); dump(far + 16900, 6); printf(" %d\n", f[2] == far + 16900); }
	return 0;
}
