#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static char s[4120];
static wchar_t ws[4120];
static const unsigned pcs[]={0,2,3};
static const int rcs[]={FE_TONEAREST,FE_UPWARD,FE_DOWNWARD,FE_TOWARDZERO};
static const char *const locales[]={"C","C.UTF-8"};
static uint32_t random_state;
static uint32_t next(void) {
    random_state^=random_state<<13;random_state^=random_state>>17;random_state^=random_state<<5;
    return random_state;
}
static uint16_t control(void) {
    uint16_t c;
    __asm__ volatile("fnstcw %0":"=m"(c)::"memory");
    return c;
}
static void restore(uint16_t c) {
    __asm__ volatile("fldcw %0"::"m"(c):"memory");
}
static void generate(unsigned type,unsigned neg) {
    char *p=s;
    if(neg) *p++='-';
    switch(type) {
    case 0: strcpy(p,"1.68e-4932"); return;
    case 1: {
        static const char *const edge[]={"8.4e-4933","4.2e-4933","2.1e-4933","9e-4933"};
        strcpy(p,edge[next()%4]); return;
    }
    case 2:
    case 9: {
        static const char *const lead[]={"1.3","6.1","3.1","1.6"};
        unsigned band=next()%4;
        unsigned n=type==9 ? 321 : 15+next()%306;
        memcpy(p,lead[band],3);
        p+=3;n-=2;
        while(n--) *p++=(char)('0'+next()%10);
        strcpy(p,band?"e-4933":"e-4932"); return;
    }
    case 3:
    case 10: {
        unsigned target=type==3 ? 4096:4097;
        while((unsigned)(p-s)<target-9) *p++='0';
        strcpy(p,"2.1e-4933"); return;
    }
    case 4: strcpy(p,"0.00012e-4929"); return;
    case 5: strcpy(p,"3.362103143112093506262677817321752602e-4932"); return;
    case 6: strcpy(p,"3.362103143112093506262677817321752603e-4932"); return;
    case 7: strcpy(p,"2.348401916524460660011515359386163253289237160826896717847902721126151294021910731943621793551176942090388787911848E-4941"); return;
    case 8: strcpy(p,"0x1.fffffp-16385"); return;
    case 11: strcpy(p,"1e-4952"); return;
    case 12: strcpy(p,"1e8222"); return;
    case 13: strcpy(p,"8e-4932"); return;
    }
    abort();
}
int main(int argc,char **argv) {
    uint32_t seed=argc>1?(uint32_t)strtoul(argv[1],NULL,10):0xd7f6d977u;
    uint16_t saved=control();
    unsigned rows=0;
    for(unsigned loc=0;loc<2;loc++) {
        if(!setlocale(LC_ALL,locales[loc])) return 1;
        for(unsigned pi=0;pi<3;pi++) for(unsigned rc=0;rc<4;rc++) {
            if(fesetround(rcs[rc])) return 2;
            unsigned pc=pcs[pi];
            uint16_t cw=(uint16_t)((control()&~0x300u)|(pc<<8));
            random_state=seed;
            for(unsigned i=0;i<112;i++) {
                unsigned cat=i%56,neg=(i%56)>=25,preset=(i/28)&1;
                uint16_t active=(uint16_t)(i<56?cw:cw&~1u);
                if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                restore(active);
                if (i%56<50) {
                  static const char *const values[]={"4.69680383304892132002303071877232650657847432165379343569580544225230258804382146388724358710235388418077757582369745693E-4941","9.39360766609784264004606143754465301315694864330758687139161088450460517608764292777448717420470776836155515164739491389E-4941","1.87872153321956852800921228750893060263138972866151737427832217690092103521752858555489743484094155367231103032947898278E-4940","3.75744306643913705601842457501786120526277945732303474855664435380184207043505717110979486968188310734462206065895796555E-4940","7.51488613287827411203684915003572241052555891464606949711328870760368414087011434221958973936376621468924412131791593110E-4940","1.50297722657565482240736983000714448210511178292921389942265774152073682817402286844391794787275324293784882426358318622E-4939","3.00595445315130964481473966001428896421022356585842779884531548304147365634804573688783589574550648587569764852716637244E-4939","6.01190890630261928962947932002857792842044713171685559769063096608294731269609147377567179149101297175139529705433274488E-4939","1.20238178126052385792589586400571558568408942634337111953812619321658946253921829475513435829820259435027905941086654898E-4938","2.40476356252104771585179172801143117136817885268674223907625238643317892507843658951026871659640518870055811882173309796E-4938","4.80952712504209543170358345602286234273635770537348447815250477286635785015687317902053743319281037740111623764346619591E-4938","9.61905425008419086340716691204572468547271541074696895630500954573271570031374635804107486638562075480223247528693239182E-4938","1.92381085001683817268143338240914493709454308214939379126100190914654314006274927160821497327712415096044649505738647836E-4937","3.84762170003367634536286676481828987418908616429878758252200381829308628012549854321642994655424830192089299011477295674E-4937","7.69524340006735269072573352963657974837817232859757516504400763658617256025099708643285989310849660384178598022954591345E-4937","1.53904868001347053814514670592731594967563446571951503300880152731723451205019941728657197862169932076835719604590918269E-4936","3.07809736002694107629029341185463189935126893143903006601760305463446902410039883457314395724339864153671439209181836538E-4936","6.15619472005388215258058682370926379870253786287806013203520610926893804820079766914628791448679728307342878418363673076E-4936","1.23123894401077643051611736474185275974050757257561202640704122185378760964015953382925758289735945661468575683672734615E-4935","2.46247788802155286103223472948370551948101514515122405281408244370757521928031906765851516579471891322937151367345469230E-4935","4.92495577604310572206446945896741103896203029030244810562816488741515043856063813531703033158943782645874302734690938462E-4935","9.84991155208621144412893891793482207792406058060489621125632977483030087712127627063406066317887565291748605469381876921E-4935","1.96998231041724228882578778358696441558481211612097924225126595496606017542425525412681213263577513058349721093876375384E-4934","3.93996462083448457765157556717392883116962423224195848450253190993212035084851050825362426527155026116699442187752750769E-4934","7.87992924166896915530315113434785766233924846448391696900506381986424070169702101650724853054310052233398884375505501538E-4934"};
                  if(neg) s[0]='-';
                  strcpy(s+neg,values[(i%56)%25]);
                } else generate(5+(i%56)%3,neg);
                size_t n=strlen(s);
                for(size_t j=0;j<=n;j++) ws[j]=(unsigned char)s[j];
                char fmt[20];
                wchar_t wfmt[20];
                if(snprintf(fmt,sizeof(fmt),"%%%zuLf%%n",n)<0) return 3;
                for(unsigned j=0;j<sizeof(fmt)&&j<=strlen(fmt);j++) wfmt[j]=(unsigned char)fmt[j];
                for(unsigned op=0;op<4;op++) {
                    long double result;
                    int ok=1,count=-1;
                    char *e;
                    wchar_t *we;
                    if(feclearexcept(FE_ALL_EXCEPT)) return 4;
                    if(preset && feraiseexcept(FE_DIVBYZERO)) return 5;
                    // Check independently whether flags reside in x87 or
                    // SSE; do not infer hardware effects from result bits.
                    uint32_t mx_before;
                    __asm__ volatile("stmxcsr %0":"=m"(mx_before)::"memory");
                    errno=91;
                    switch(op) {
                    case 0: result=strtold(s,&e);count=(int)(e-s);break;
                    case 1: result=wcstold(ws,&we);count=(int)(we-ws);break;
                    case 2: ok=sscanf(s,fmt,&result,&count);break;
                    default: ok=swscanf(ws,wfmt,&result,&count);break;
                    }
                    int err=errno, flags=fetestexcept(FE_ALL_EXCEPT);
                    uint32_t mx;
                    uint16_t sw;
                    __asm__ volatile("stmxcsr %0":"=m"(mx)::"memory");
                    __asm__ volatile("fnstsw %0":"=a"(sw)::"memory");
                    if(ok!=1 || count!=(int)n || control()!=active
                       || ((mx^mx_before)&~0x3fu) || (preset&&!(flags&FE_DIVBYZERO))) return 6;
                    unsigned char bits[10];
                    memcpy(bits,&result,10);
                    printf("%u:%u:%u:%u:%u:%u:%u:%d:%d:%02x:%02x:%02x:",loc,pc,rc,cat,i,op,neg,count,err,flags,sw&63u,mx&63u);
                    for(unsigned j=0;j<10;j++) printf("%02x",bits[j]);
                    puts("");
                    rows++;
                }
                restore(cw);
            }
        }
    }
    restore(saved);
    printf("rows=%u\n",rows);
    return 0;
}
