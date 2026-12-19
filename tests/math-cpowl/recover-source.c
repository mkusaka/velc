/* Independently written C99 Annex G-style recovery. Compile to audited x87
 * only; the released object never references a compiler runtime. */
typedef long double L;
typedef __complex__ long double C;
static int nanq(L x){return __builtin_isunordered(x,x);}
static int infq(L x){return __builtin_fabsl(x)>__LDBL_MAX__;}
static L unit(L x){return __builtin_copysignl((L)infq(x),x);}
static L clean(L x){return nanq(x)?__builtin_copysignl(0.0L,x):x;}
C velc_mul80(L a,L b,L c,L d) {
    L ac=a*c, bd=b*d, ad=a*d, bc=b*c;
    L re=ac-bd, im=ad+bc;
    if (nanq(re)&&nanq(im)) {
        int repair=0;
        if (infq(a)||infq(b)) {
            a=unit(a); b=unit(b); c=clean(c); d=clean(d); repair=1;
        }
        if (infq(c)||infq(d)) {
            c=unit(c); d=unit(d); a=clean(a); b=clean(b); repair=1;
        }
        if (!repair && (infq(ac)||infq(bd)||infq(ad)||infq(bc))) {
            a=clean(a); b=clean(b); c=clean(c); d=clean(d); repair=1;
        }
        if (repair) {
            L inf=__builtin_infl();
            re=inf*(a*c-b*d); im=inf*(a*d+b*c);
        }
    }
    C z; __real__ z=re; __imag__ z=im; return z;
}
