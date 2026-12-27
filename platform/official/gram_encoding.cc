#include "gram_encoding.h"
#include <limits>
namespace rime {
namespace grammar {
extern "C" size_t rime_octagram_rust_encode(const char*, size_t, char*, size_t);
extern "C" size_t rime_octagram_rust_next_len(uint8_t);
extern "C" size_t rime_octagram_rust_unicode_length(const char*, size_t, size_t);
string encode(const char* begin, const char* end) {
  size_t length = end - begin;
  if (!length) return {};
  string output;
  if (length > output.max_size() / 2) return {};
  output.resize(length * 2);
  size_t written = rime_octagram_rust_encode(begin, length, output.data(), output.size());
  if (written == std::numeric_limits<size_t>::max()) return {};
  output.resize(written);
  return output;
}
const char* next_unicode(const char* p) {
  return p + rime_octagram_rust_next_len(static_cast<uint8_t>(*p));
}
size_t unicode_length(const string& encoded, size_t length) {
  return rime_octagram_rust_unicode_length(encoded.data(), encoded.size(), length);
}
}  // namespace grammar
}  // namespace rime
