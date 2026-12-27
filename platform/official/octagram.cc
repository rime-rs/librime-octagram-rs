#include "gram_db.h"
#include "gram_encoding.h"
#include "octagram.h"
#include <algorithm>
#include <rime/config.h>
#include <rime/resource.h>
#include <rime/service.h>
#include <utf8.h>

namespace rime {

struct GrammarConfig {
  int collocation_max_length = 4;
  int collocation_min_length = 3;
  double collocation_penalty = -12;
  double non_collocation_penalty = -12;
  double weak_collocation_penalty = -24;
  double rear_penalty = -18;
};

const ResourceType kGramDbType = {"gram_db", "", ".gram"};
const string kGrammarDefaultLanguage = "zh-hant";

Octagram::Octagram(Config* config, OctagramComponent* component)
    : config_(std::make_unique<GrammarConfig>()) {
  string language;
  if (config) {
    if (config->GetString("grammar/language", &language)) {
      LOG(INFO) << "use grammar: " << language;
    } else {
      return;
    }
    config->GetInt("grammar/collocation_max_length",
                  &config_->collocation_max_length);
    config->GetInt("grammar/collocation_min_length",
                  &config_->collocation_min_length);
    config->GetDouble("grammar/collocation_penalty",
                     &config_->collocation_penalty);
    config->GetDouble("grammar/non_collocation_penalty",
                     &config_->non_collocation_penalty);
    config->GetDouble("grammar/weak_collocation_penalty",
                     &config_->weak_collocation_penalty);
    config->GetDouble("grammar/rear_penalty",
                     &config_->rear_penalty);
  }
  if (!language.empty()) {
    db_ = component->GetDb(language);
  }
}

Octagram::~Octagram() {}

// Keep the original C++ interface, object layout, ownership and vtable.
// The read-only mapped trie is borrowed for one FFI call; no copy or allocation.
extern "C" double rime_octagram_rust_query(const uint32_t*, size_t,
    const char*, size_t, const char*, size_t, uint8_t, const GrammarConfig*);
static_assert(sizeof(int) == sizeof(int32_t));
static_assert(sizeof(GrammarConfig) == 40 && offsetof(GrammarConfig, collocation_penalty) == 8);

double Octagram::Query(const string& context, const string& word, bool is_rear) {
  if (!db_ || context.empty() || !db_->IsOpen())
    return config_->non_collocation_penalty;
  static_assert(sizeof(uint32_t) == 4);
  return rime_octagram_rust_query(
      static_cast<const uint32_t*>(db_->trie_->array()), db_->trie_->size(),
      context.data(), context.size(), word.data(), word.size(),
      static_cast<uint8_t>(is_rear), config_.get());
}

OctagramComponent::OctagramComponent() {}

OctagramComponent::~OctagramComponent() {}

Octagram* OctagramComponent::Create(Config* config) {
  return new Octagram(config, this);
}

GramDb* OctagramComponent::GetDb(const string& language) {
  auto& loaded = db_by_language_[language];
  if (!loaded) {
    the<ResourceResolver> resolver(
        Service::instance().CreateResourceResolver(kGramDbType));
    the<GramDb> db =
        std::make_unique<GramDb>(resolver->ResolvePath(language));
    if (!db->Load()) {
      LOG(ERROR) << "failed to load grammar database: " << language;
      return nullptr;
    }
    loaded = std::move(db);
  }
  return loaded.get();
}

}  // namespace rime
