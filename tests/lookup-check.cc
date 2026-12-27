#define main bench_main
#include "bench.cc"
#undef main
int main(int argc,char**argv){
    auto q=read_queries(argv[2]);rime::GramDb db{rime::path(argv[1])};if(!db.Load())return 1;
    std::ofstream f(argv[3],std::ios::binary);
    for(auto& v:q){
        // Original encoder has a fixed 32-byte buffer; stay inside its documented 8-character window.
        if(v.context.size()>12||v.word.size()>12||v.context.empty()||v.word.empty())continue;
        auto c=rime::grammar::encode(v.context),w=rime::grammar::encode(v.word);
        auto l=rime::grammar::unicode_length(w,w.size());
        f.write((char*)&l,sizeof(l));
        rime::GramDb::Match m[8];int n=db.Lookup(c,w,m);f.write((char*)&n,sizeof(n));
        for(int i=0;i<std::min(8,n);i++){f.write((char*)&m[i].value,sizeof(m[i].value));f.write((char*)&m[i].length,sizeof(m[i].length));}
    }
}
