#define _GNU_SOURCE
#include <sys/ipc.h>
#include <sys/msg.h>
#include <sys/sem.h>
#include <sys/shm.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

_Static_assert(sizeof(struct ipc_perm)==48 && _Alignof(struct ipc_perm)==8,"IPC permission LP64");
_Static_assert(sizeof(struct msqid_ds)==120 && offsetof(struct msqid_ds,msg_qnum)==80,"queue LP64");
_Static_assert(sizeof(struct semid_ds)==104 && offsetof(struct semid_ds,sem_nsems)==80,"semaphore LP64");
_Static_assert(sizeof(struct shmid_ds)==112 && offsetof(struct shmid_ds,shm_nattch)==88,"shmem LP64");
_Static_assert(sizeof(struct sembuf)==6 && _Alignof(struct sembuf)==2,"semop ABI");
union semun {int val;struct semid_ds *buf;unsigned short *array;};
#define C(x,n) do{if(!(x)){result=n;goto done;}}while(0)
static void journal(FILE *j,char action,char kind,int id){fprintf(j,"%c %c %d\n",action,kind,id);fflush(j);}
int main(void){
 int result=58,q=-1,s=-1,h=-1;
 void *p=(void *)-1,*readable=(void *)-1;
 FILE *j=fopen("ipc-journal","wx");
 if(!j)return 59;
 q=msgget(IPC_PRIVATE,0600);
 C(q>=0,101);journal(j,'+','q',q);
 s=semget(IPC_PRIVATE,2,0600);
 C(s>=0,102);journal(j,'+','s',s);
 h=shmget(IPC_PRIVATE,256,0600);
 C(h>=0,103);journal(j,'+','h',h);
 struct msqid_ds qs;
 C(msgctl(q,IPC_STAT,&qs)==0 && (qs.msg_perm.mode&0777)==0600 && qs.msg_qnum==0,104);
 struct {long type;char data[8];} m={4,"large"},v={2,"small"},r;
 C(msgsnd(q,&m,sizeof(m.data),IPC_NOWAIT)==0 && msgsnd(q,&v,sizeof(v.data),IPC_NOWAIT)==0,105);
 C(msgctl(q,IPC_STAT,&qs)==0 && qs.msg_cbytes==16 && qs.msg_qnum==2 && qs.msg_lspid==getpid(),106);
 C(msgrcv(q,&r,1,-4,IPC_NOWAIT)==-1 && errno==E2BIG,107);
 C(msgrcv(q,&r,sizeof(r.data),-4,IPC_NOWAIT)==8 && r.type==2 && !strcmp(r.data,"small"),108);
 C(msgrcv(q,&r,2,4,IPC_NOWAIT|MSG_NOERROR)==2 && r.type==4 && !memcmp(r.data,"la",2),109);
 C(msgrcv(q,&r,8,0,IPC_NOWAIT)==-1 && errno==ENOMSG,110);
 struct semid_ds ss;union semun u={.buf=&ss};
 C(semctl(s,0,IPC_STAT,u)==0 && ss.sem_nsems==2 && (ss.sem_perm.mode&0777)==0600,111);
 unsigned short a[2]={3,9},b[2]={0,0};
 u.array=a;C(semctl(s,0,SETALL,u)==0,112);
 u.array=b;C(semctl(s,0,GETALL,u)==0 && b[0]==3 && b[1]==9,113);
 u.val=7;C(semctl(s,0,SETVAL,u)==0 && semctl(s,0,GETVAL)==7 && semctl(s,0,GETPID)==getpid(),114);
 struct sembuf op[2]={{0,-2,IPC_NOWAIT},{1,1,IPC_NOWAIT}};
 C(semop(s,op,2)==0 && semctl(s,0,GETVAL)==5 && semctl(s,1,GETVAL)==10,115);
 op[0].sem_op=-7;op[0].sem_flg=0;
 struct timespec zero={0};
 C(semtimedop(s,op,1,&zero)==-1 && errno==EAGAIN && semctl(s,0,GETVAL)==5,116);
 C(semctl(s,9,GETVAL)==-1 && errno==EINVAL,117);
 struct shmid_ds hs;
 C(shmctl(h,IPC_STAT,&hs)==0 && hs.shm_segsz==256 && hs.shm_nattch==0 && (hs.shm_perm.mode&0777)==0600,118);
 p=shmat(h,0,0);C(p!=(void *)-1,119);
 readable=shmat(h,0,SHM_RDONLY);C(readable!=(void *)-1,120);
 strcpy(p,"private");
 C(!strcmp(readable,"private") && shmctl(h,IPC_STAT,&hs)==0 && hs.shm_nattch==2,121);
 int owned=open("owned-key",O_CREAT|O_EXCL|O_WRONLY,0600);
 C(owned>=0 && close(owned)==0,122);
 struct stat st;C(stat("owned-key",&st)==0,123);
 uint32_t expected=(st.st_ino&0xffff)|((st.st_dev&0xff)<<16)|(0x9bu<<24);
 C((uint32_t)ftok("owned-key",0x12349b)==expected && ftok("absent",1)==-1 && errno==ENOENT,124);
 done:
 if(readable!=(void *)-1 && shmdt(readable)) result=125;
 if(p!=(void *)-1 && shmdt(p)) result=126;
 if(h>=0){if(shmctl(h,IPC_RMID,0)) result=127;else journal(j,'-','h',h);}
 if(s>=0){if(semctl(s,0,IPC_RMID)) result=128;else journal(j,'-','s',s);}
 if(q>=0){if(msgctl(q,IPC_RMID,0)) result=129;else journal(j,'-','q',q);}
 fclose(j);return result;
}
