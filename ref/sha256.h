#pragma once

// Minimal SHA-256 (FIPS 180-4), harness-only.
// Used to fingerprint golden dumps in verify/golden/manifest.json.

#include <cstddef>
#include <cstdint>

// out receives the 32-byte digest of data.
void sha256(const void *data, size_t len, uint8_t out[32]);

// Convenience: writes 64 lowercase hex digits + NUL into out (size >= 65).
void sha256_hex(const void *data, size_t len, char out[65]);
