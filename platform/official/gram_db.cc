#include "gram_db.h"
#include <boost/algorithm/string.hpp>
#include <cmath>
#include <darts.h>
#include <rime/resource.h>
#include <rime/dict/mapped_file.h>

namespace rime {

const string kGrammarFormat = "Rime::Grammar/1.0";
const string kGrammarFormatPrefix = "Rime::Grammar/";

// ABI-neutral C bridge: Rust validates the original mapped file header.
struct RustModelView { size_t offset; size_t units; };
extern "C" uint8_t rime_octagram_yada_validate(const char*,size_t);
extern "C" uint8_t rime_octagram_rust_model(const char*, size_t, RustModelView*);
extern "C" int32_t rime_octagram_rust_lookup(const uint32_t*, size_t,
    const char*, size_t, const char*, size_t, GramDb::Match*);
static_assert(sizeof(GramDb::Match::value) == sizeof(int32_t));
static_assert(offsetof(GramDb::Match, length) == sizeof(size_t));
static_assert(sizeof(grammar::Metadata) == 44);
static_assert(offsetof(grammar::Metadata, double_array) == 40);

bool GramDb::Load() {
  LOG(INFO) << "loading gram db: " << file_path();

  trie_->clear();
  metadata_ = nullptr;
  if (IsOpen())
    Close();
  if (!OpenReadOnly()) {
    LOG(ERROR) << "error opening gram db '" << file_path() << "'.";
    return false;
  }
  RustModelView view{};
  if (!rime_octagram_rust_model(address(), file_size(), &view)) {
    LOG(ERROR) << "invalid grammar metadata or array bounds.";
    Close();
    return false;
  }
  if (!rime_octagram_yada_validate(address()+view.offset,view.units*4)) {
    LOG(ERROR) << "invalid Yada trie";
    Close();
    return false;
  }
  metadata_ = Find<grammar::Metadata>(0);
  LOG(INFO) << "found double array image of size " << view.units << ".";
  trie_->set_array(address() + view.offset, view.units);

  return true;
}

bool GramDb::Save() {
  LOG(INFO) << "saving gram db: " << file_path();
  if (!trie_->total_size()) {
    LOG(ERROR) << "the trie has not been constructed!";
    return false;
  }
  return ShrinkToFit();
}

bool GramDb::Build(const vector<pair<string, double>>& data) {
  // build trie
  auto data_size = data.size();
  vector<const char*> keys;
  vector<int> values;
  keys.reserve(data_size);
  values.reserve(data_size);
  for (const auto& kv : data) {
    keys.push_back(kv.first.c_str());
    values.push_back((std::max)(0, int(log(kv.second) * kValueScale)));
  }
  if (0 != trie_->build(int(data_size), &keys[0], NULL, &values[0])) {
    LOG(ERROR) << "Error building double-array trie.";
    return false;
  }
  // creating gram db
  size_t array_size = trie_->size();
  size_t image_size = trie_->total_size();
  const size_t kReservedSize = 1024;
  if (!Create(image_size + kReservedSize)) {
    LOG(ERROR) << "Error creating gram db file '" << file_path() << "'.";
    return false;
  }
  // creating metadata
  auto metadata = Allocate<grammar::Metadata>();
  if (!metadata) {
    LOG(ERROR) << "Error creating metadata in file '" << file_path() << "'.";
    return false;
  }
  metadata_ = metadata;
  // saving double-array image
  char* array = Allocate<char>(image_size);
  if (!array) {
    LOG(ERROR) << "Error creating double-array image.";
    return false;
  }
  std::memcpy(array, trie_->array(), image_size);
  metadata->double_array = array;
  metadata->double_array_size = array_size;
  // at last, complete the metadata
  std::strncpy(metadata->format,
               kGrammarFormat.c_str(),
               kGrammarFormat.length());
  return true;
}

int GramDb::Lookup(const string& context,
                   const string& word,
                   Match results[kMaxResults]) {
  if (!IsOpen()) return 0;
  return rime_octagram_rust_lookup(
      static_cast<const uint32_t*>(trie_->array()), trie_->size(),
      context.data(), context.size(), word.data(), word.size(), results);
}

}  // namespace rime
