#include <rime_api.h>
#include <rime/config.h>
#include <rime/gear/grammar.h>
#include <rime/gear/exact_collocation.h>
#include "octagram.h"
#include "gram_db.h"
#include "gram_encoding.h"
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <memory>
#include <numeric>
#include <sstream>
#include <sys/resource.h>
using Clock=std::chrono::steady_clock;
struct Query { std::string context,word; bool rear; };
std::string unhex(const std::string& s) { std::string x; for(size_t i=0;i<s.size();i+=2)x.push_back(static_cast<char>(std::stoi(s.substr(i,2),nullptr,16))); return x; }
std::vector<Query> read_queries(const char* path) { std::ifstream f(path); std::string line; std::vector<Query> q; while(std::getline(f,line)){ auto a=line.find('\t'),b=line.find('\t',a+1);q.push_back({unhex(line.substr(0,a)),unhex(line.substr(a+1,b-a-1)),line.substr(b+1)=="1"}); } return q; }
long rss_kb(){std::ifstream f("/proc/self/status"); std::string l;while(std::getline(f,l)){if(l.rfind("VmRSS:",0)==0){std::istringstream ss(l.substr(6));long n;ss>>n;return n;}}return -1;}
static double ms(Clock::time_point t){return std::chrono::duration<double,std::milli>(Clock::now()-t).count();}
int main(int argc,char**argv){
 if(argc<7){std::cerr<<"bench model-dir language queries.tsv max-length min-length rounds [dump.bin] [custom-penalties]\n";return 2;}
 auto queries=read_queries(argv[3]); if(queries.empty())return 3;
 auto* api=rime_get_api(); RIME_STRUCT(RimeTraits,traits); const char* mods[]={"default","octagram",nullptr}; traits.app_name="rime.octagram-bench"; traits.shared_data_dir=argv[1]; traits.user_data_dir=argv[1]; traits.modules=mods; traits.min_log_level=3; traits.log_dir="";
 api->setup(&traits); api->initialize(&traits); if(!api->find_module("octagram")){std::cerr<<"module not registered\n";return 4;}
 auto* comp=rime::Grammar::Require("grammar");if(!comp){std::cerr<<"grammar not found\n";return 5;}
 rime::Config cfg;cfg.SetString("grammar/language",argv[2]);cfg.SetInt("grammar/collocation_max_length",std::atoi(argv[4]));cfg.SetInt("grammar/collocation_min_length",std::atoi(argv[5]));
 double non_penalty=-12;if(argc>8 && std::string(argv[8])=="wanxiang"){non_penalty=-6;cfg.SetDouble("grammar/collocation_penalty",-14);cfg.SetDouble("grammar/non_collocation_penalty",-6);cfg.SetDouble("grammar/weak_collocation_penalty",-100);cfg.SetDouble("grammar/rear_penalty",-18);}else if(argc>8 && std::string(argv[8])=="custom"){non_penalty=-19.2; cfg.SetDouble("grammar/collocation_penalty",-15.2);cfg.SetDouble("grammar/non_collocation_penalty",non_penalty);cfg.SetDouble("grammar/weak_collocation_penalty",-27.7);cfg.SetDouble("grammar/rear_penalty",-17.1);}
 std::string mode=argc>9?argv[9]:"all";
 if(mode!="all"){auto list=rime::New<rime::ConfigList>(); if(mode=="single")list->Append(rime::New<rime::ConfigValue>("weighted"));else for(auto name:{"collocations","long_phrases"})list->Append(rime::New<rime::ConfigValue>(name));cfg.SetItem("grammar/contextual_sections",list);}
 auto t0=Clock::now();std::unique_ptr<rime::Grammar> g(mode=="all"?comp->Create(&cfg):comp->CreateContextual(&cfg));double init=ms(t0); if(!g)return 6;
 auto* exact=dynamic_cast<rime::ExactCollocationGrammar*>(g.get());if(!exact||!exact->HasExactCollocationModel())return 8;
 auto eval=[&](const Query&q){if(mode=="exact"){auto score=exact->LookupExactCollocation(q.context,q.word);return score.value_or(-1000000.0);}return g->Query(q.context,q.word,q.rear);};
 std::vector<double> values;values.reserve(queries.size());size_t hits=0;
 for(auto&q:queries){double v=eval(q);values.push_back(v);hits+=mode=="exact"?v!=-1000000.0:v>non_penalty;}
 if(argc>7 && std::string(argv[7])!="-"){std::ofstream f(argv[7],std::ios::binary);f.write(reinterpret_cast<char*>(values.data()),static_cast<std::streamsize>(values.size()*sizeof(double)));}
 int rounds=std::atoi(argv[6]);
 if(hits==0 && rounds>0){std::cerr<<"no hits; not benchmarking empty model\n";return 7;}std::vector<double> sample;double check=0;
 for(int r=0;r<rounds;++r){auto start=Clock::now();double checksum=0;for(auto&q:queries)checksum+=eval(q);double ns=ms(start)*1e6/queries.size();sample.push_back(ns);check+=checksum;}
 long rss=rss_kb(); rusage ru{};getrusage(RUSAGE_SELF,&ru);
 std::sort(sample.begin(),sample.end());std::cout<<std::fixed<<std::setprecision(3)<<"N="<<queries.size()<<" hits="<<hits<<" load_ms="<<init<<" median_ns="<<(sample.empty()?0:sample[sample.size()/2])<<" min_ns="<<(sample.empty()?0:sample.front())<<" max_ns="<<(sample.empty()?0:sample.back())<<" rss_kib="<<rss<<" peak_kib="<<ru.ru_maxrss<<" checksum="<<check<<" sizeof_octagram="<<sizeof(rime::Octagram)<<" sizeof_component="<<sizeof(rime::OctagramComponent)<<" sizeof_gramdb="<<sizeof(rime::GramDb)<<"\n";
 g.reset();api->finalize();return 0;
}
