#include <rime_api.h>
#include <rime/config.h>
#include <rime/gear/exact_collocation.h>
#include "octagram.h"
#include "gram_db.h"
#include "gram_encoding.h"
#include <iostream>
#include <cassert>
int main(int argc,char**argv){
 using namespace rime;
 auto* api=rime_get_api();RIME_STRUCT(RimeTraits,traits);const char*mods[]={"default","octagram",nullptr};
 traits.app_name="rime.evo-fixture";traits.shared_data_dir=argv[1];traits.user_data_dir=argv[1];traits.modules=mods;traits.min_log_level=3;api->setup(&traits);api->initialize(&traits);
 GramDb::Builder builder;
 GramDb::Source a;a.name="weighted";a.weighted_entries={{grammar::encode("你好"),1000000.},{grammar::encode("你好啊"),1000000.},{grammar::encode("你好$"),10000.}};
 GramDb::Source b;b.name="context";b.constant_weight=100.; b.constant_keys={grammar::encode("你好"),grammar::encode("你好啊")};
 if(!builder.Add(std::move(a))||!builder.Add(std::move(b)))return 1;
 {GramDb db{path(argv[1])/"fixture.dlm"};if(!db.Build(builder)||!db.Save())return 2;}
 auto* comp=Grammar::Require("grammar");Config cfg;cfg.SetString("grammar/language","fixture");cfg.SetInt("grammar/collocation_max_length",6);cfg.SetInt("grammar/collocation_min_length",2);cfg.SetDouble("grammar/non_collocation_penalty",-100);
 auto check=[&](Grammar* raw,const char* view){std::unique_ptr<Grammar>g(raw);if(!g)return false;auto*x=dynamic_cast<ExactCollocationGrammar*>(g.get());if(!x)return false;auto score=x->LookupExactCollocation("你","好");if(!score)return false;std::cout<<view<<" "<<*score<<" "<<g->Query("你","好啊",false)<<" "<<g->Query("前文","你好",true)<<"\n";return true;};
 if(!check(comp->Create(&cfg),"all"))return 3;
 auto list=New<ConfigList>();list->Append(New<ConfigValue>("weighted"));cfg.SetItem("grammar/contextual_sections",list);if(!check(comp->CreateContextual(&cfg),"weighted"))return 4;
 list=New<ConfigList>();list->Append(New<ConfigValue>("context"));cfg.SetItem("grammar/contextual_sections",list);if(!check(comp->CreateContextual(&cfg),"context"))return 5;
 list=New<ConfigList>();list->Append(New<ConfigValue>("unknown"));cfg.SetItem("grammar/contextual_sections",list);std::unique_ptr<Grammar>bad(comp->CreateContextual(&cfg));if(bad)return 6;
 api->finalize();
}
