#define _GNU_SOURCE 1
#include <stdio.h>
#include <string.h>
#include <errno.h>
extern int _IO_getc(FILE *),_IO_getc_unlocked(FILE *),_IO_feof_unlocked(FILE *),_IO_ferror_unlocked(FILE *);
extern int _IO_putc(int,FILE *),_IO_putc_unlocked(int,FILE *);
extern int __uflow(FILE *), __overflow(FILE *,int);

/* Volatile typed function-pointer loads make relocation identity observable.
 * The parentheses bypass SDK function-like macros (no FILE-layout access). */
static int (*volatile input_aliases[])(FILE *) = {(getc_unlocked),(fgetc_unlocked),_IO_getc_unlocked};
static int (*volatile output_aliases[])(int,FILE *) = {(putc_unlocked),(fputc_unlocked),_IO_putc_unlocked};
int main(void){
 for(int i=1;i<3;i++)if(input_aliases[0]!=input_aliases[i]||output_aliases[0]!=output_aliases[i])return 10;
 char backing[256]={0};
 FILE *f=fmemopen(backing,sizeof backing,"w+"); if(!f)return 1;
 if(_IO_putc('A',f)!='A')return 2;
 flockfile(f);
 if(_IO_putc_unlocked(0x142,f)!='B'||__overflow(f,0x143)!='C')return 3;
 funlockfile(f);
 if(putw(-1,f)||putw(0x12345678,f)||fseek(f,0,SEEK_SET))return 4;
 flockfile(f);
 if(__uflow(f)!='A'||_IO_getc_unlocked(f)!='B')return 5;
 funlockfile(f);
 if(_IO_getc(f)!='C'||getw(f)!=-1||_IO_feof_unlocked(f)||_IO_ferror_unlocked(f)||
    getw(f)!=0x12345678||getw(f)!=EOF||!_IO_feof_unlocked(f)||fclose(f))return 6;
 f=fmemopen(backing,sizeof backing,"w+");
 if(!f)return 7;
 if(fclose(f))return 7;
 memcpy(backing,"yz",2);
 f=fmemopen(backing,2,"r");
 if(!f||getw(f)!=EOF||!feof(f)||fclose(f))return 7;
 /* Recognise short items without treating a partial word as an integer. */
 for(size_t len=0;len<sizeof(int);len++) {
   char raw[8]={-1,-1,-1,-1,4,5,6,7};f=fmemopen(raw,len,"r");
   if(!f||getw(f)!=EOF||!feof(f)||ferror(f)||ftell(f)!=(long)len||fclose(f))return 8;
 }
 f=fmemopen(backing,sizeof backing,"r");if(!f||putw(19,f)!=EOF||!ferror(f)||fclose(f))return 9;
 puts("legacy FILE bytes, native words and EOF verified");
 return 0;
}
