// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-Python regression test for `gen_umc1_music_crops`.
// Verifies:
//   1. UMC1 32-byte header magic, version, shape (64x48x2), and 32 classes
//   2. Exact shard byte size (32 + count * 6148)
//   3. Exact round-robin class balance (count / 32 per class across all 32 IDs)
//   4. Non-empty ink & staff planes for every class (covers all 13 previously 0-real classes)
//   5. Byte-for-byte determinism for identical --seed and divergence for different --seed

#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

#define UMC1_MAGIC 0x31434D55u
#define H 64
#define W 48
#define C 2
#define NUM_CLASSES 32
#define PIX_BYTES (H * W * C)
#define REC_BYTES (4 + PIX_BYTES)

static uint8_t *read_all(const char *path, size_t *out_len) {
    FILE *f = fopen(path, "rb");
    if (!f) { fprintf(stderr, "FAIL: cannot open %s\n", path); return NULL; }
    fseek(f, 0, SEEK_END);
    long sz = ftell(f);
    fseek(f, 0, SEEK_SET);
    if (sz <= 0) { fclose(f); return NULL; }
    uint8_t *buf = (uint8_t *)malloc((size_t)sz);
    if (!buf) { fclose(f); return NULL; }
    size_t got = fread(buf, 1, (size_t)sz, f);
    fclose(f);
    if (got != (size_t)sz) { free(buf); return NULL; }
    *out_len = got;
    return buf;
}

static int verify_shard(const uint8_t *buf, size_t len, uint32_t expected_count) {
    size_t expected_bytes = 32u + (size_t)expected_count * REC_BYTES;
    if (len != expected_bytes) {
        fprintf(stderr, "FAIL: size %zu != expected %zu\n", len, expected_bytes);
        return 1;
    }
    uint32_t hdr[8];
    memcpy(hdr, buf, 32);
    if (hdr[0] != UMC1_MAGIC || hdr[1] != 1u || hdr[2] != expected_count ||
        hdr[3] != H || hdr[4] != W || hdr[5] != C || hdr[6] != NUM_CLASSES || hdr[7] != 0u) {
        fprintf(stderr, "FAIL: bad header magic=0x%x ver=%u cnt=%u h=%u w=%u c=%u cls=%u res=%u\n",
                hdr[0], hdr[1], hdr[2], hdr[3], hdr[4], hdr[5], hdr[6], hdr[7]);
        return 1;
    }

    uint32_t hist[NUM_CLASSES] = {0};
    uint64_t ink_sum[NUM_CLASSES] = {0};
    uint64_t staff_sum[NUM_CLASSES] = {0};
    for (uint32_t i = 0; i < expected_count; i++) {
        const uint8_t *rec = buf + 32u + (size_t)i * REC_BYTES;
        uint8_t cls = rec[0];
        if (cls >= NUM_CLASSES) {
            fprintf(stderr, "FAIL: out-of-range class %u at record %u\n", cls, i);
            return 1;
        }
        hist[cls]++;
        const uint8_t *pix = rec + 4;
        for (int p = 0; p < H * W; p++) {
            ink_sum[cls] += pix[p * 2];
            staff_sum[cls] += pix[p * 2 + 1];
        }
    }

    uint32_t per_cls = expected_count / NUM_CLASSES;
    for (uint32_t c = 0; c < NUM_CLASSES; c++) {
        if (hist[c] != per_cls) {
            fprintf(stderr, "FAIL: class %u count %u != %u\n", c, hist[c], per_cls);
            return 1;
        }
        if (ink_sum[c] == 0 || staff_sum[c] == 0) {
            fprintf(stderr, "FAIL: class %u blank plane (ink=%llu staff=%llu)\n",
                    c, (unsigned long long)ink_sum[c], (unsigned long long)staff_sum[c]);
            return 1;
        }
    }
    return 0;
}

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "Usage: %s <run_a_seed1337.umc1> <run_b_seed1337.umc1> <run_c_seed1338.umc1>\n", argv[0]);
        return 2;
    }
    const uint32_t expected_count = 1024u;
    size_t la = 0, lb = 0, lc = 0;
    uint8_t *a = read_all(argv[1], &la);
    uint8_t *b = read_all(argv[2], &lb);
    uint8_t *c = read_all(argv[3], &lc);
    int rc = 0;
    if (!a || !b || !c) { rc = 1; goto done; }
    if (verify_shard(a, la, expected_count) != 0) { rc = 1; goto done; }
    if (verify_shard(b, lb, expected_count) != 0) { rc = 1; goto done; }
    if (verify_shard(c, lc, expected_count) != 0) { rc = 1; goto done; }
    if (la != lb || memcmp(a, b, la) != 0) {
        fprintf(stderr, "FAIL: same-seed runs differ (non-deterministic PRNG)\n");
        rc = 1;
        goto done;
    }
    if (la == lc && memcmp(a, c, la) == 0) {
        fprintf(stderr, "FAIL: different-seed runs are identical\n");
        rc = 1;
        goto done;
    }
    printf("UMC1_REGRESSION_OK count=%u bytes=%zu classes=%d per_class=%u deterministic=yes seed_divergence=yes\n",
           expected_count, la, NUM_CLASSES, expected_count / NUM_CLASSES);
done:
    free(a);
    free(b);
    free(c);
    return rc;
}
