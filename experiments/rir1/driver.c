#include <inttypes.h>
#include <stdio.h>
void forward(uint64_t *);
void inverse(uint64_t *);

int main(void) {
    uint64_t r[4];
    int n;
    while ((n=scanf("%" SCNu64 " %" SCNu64 " %" SCNu64 " %" SCNu64,r,r+1,r+2,r+3))==4) {
        for (int k=0;k<4;k++) {
            if (k==0 || k==3) forward(r);
            else inverse(r);
            for (int i=0;i<4;i++) printf("%" PRIu64 "%c",r[i],i==3?'\n':' ');
        }
    }
    return n!=EOF || ferror(stdin) || fflush(stdout)!=0;
}
