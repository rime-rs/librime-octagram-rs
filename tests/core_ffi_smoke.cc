#include <array>
#include <cstddef>
#include <cstdint>
#include <limits>

extern "C" std::uint8_t rime_octagram_yada_validate(const std::uint8_t*, std::size_t);
extern "C" std::size_t rime_octagram_rust_encode(const std::uint8_t*, std::size_t,
                                               std::uint8_t*, std::size_t);
extern "C" std::size_t rime_octagram_rust_next_len(std::uint8_t);
extern "C" std::size_t rime_octagram_rust_unicode_length(const std::uint8_t*,
                                                       std::size_t, std::size_t);

int main() {
    const std::array<std::uint8_t, 3> input{'a', 0, 'b'};
    std::array<std::uint8_t, 16> encoded{};
    const auto size = rime_octagram_rust_encode(input.data(), input.size(),
                                               encoded.data(), encoded.size());
    if (size != 3 || encoded[0] != 'a' || encoded[1] != 0xe0 || encoded[2] != 'b')
        return 1;
    if (rime_octagram_rust_next_len(encoded[1]) != 1)
        return 2;
    if (rime_octagram_rust_unicode_length(encoded.data(), size, size) != 3)
        return 3;
    if (rime_octagram_yada_validate(encoded.data(), size) != 0)
        return 4;
    const std::array<std::uint8_t, 1> malformed{0xff};
    if (rime_octagram_rust_encode(malformed.data(), malformed.size(),
                                  encoded.data(), encoded.size()) !=
        std::numeric_limits<std::size_t>::max())
        return 5;
    return 0;
}
