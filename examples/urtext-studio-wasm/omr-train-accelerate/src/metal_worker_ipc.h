// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Wire-exact C11 header matching `omr-tools/metal_worker_ipc.rs`
// (fixed 32-byte UMW1 command / UAK1 ack frames, TrainBatch + FLAG_NO_ACK).

#ifndef UMW_METAL_WORKER_IPC_H
#define UMW_METAL_WORKER_IPC_H

#include <stdint.h>

#define UMW_FRAME_BYTES 32u
#define UMW_CMD_MAGIC   0x31574D55u /* "UMW1" LE */
#define UMW_ACK_MAGIC   0x314B4155u /* "UAK1" LE */
#define UMW_FLAG_NO_ACK 1u

enum {
    UMW_OP_PING         = 0u,
    UMW_OP_TRAIN_STEP   = 1u,
    UMW_OP_SAVE_TEACHER = 2u,
    UMW_OP_EXPORT_MPBD  = 3u,
    UMW_OP_SHUTDOWN     = 4u,
    UMW_OP_TRAIN_BATCH  = 5u
};

typedef struct {
    uint32_t magic;
    uint16_t op;
    uint16_t flags;      /* bit 0 = UMW_FLAG_NO_ACK; bits 8..15 = batch_steps */
    uint32_t step;
    float    lr;
    uint32_t batch_size;
    uint32_t planes;
    uint64_t seed;
} umw_cmd_t;

typedef struct {
    uint32_t magic;
    uint32_t status;
    uint32_t step;
    float    loss;
    float    step_ms;
    uint8_t  reserved[12];
} umw_ack_t;

_Static_assert(sizeof(umw_cmd_t) == UMW_FRAME_BYTES, "umw_cmd_t must be 32 bytes");
_Static_assert(sizeof(umw_ack_t) == UMW_FRAME_BYTES, "umw_ack_t must be 32 bytes");

static inline uint32_t umw_cmd_step_count(const umw_cmd_t *cmd) {
    if (cmd->op == UMW_OP_TRAIN_STEP) return 1u;
    if (cmd->op == UMW_OP_TRAIN_BATCH) return (uint32_t)((cmd->flags >> 8) & 0xFFu);
    return 0u;
}

static inline int umw_cmd_is_no_ack(const umw_cmd_t *cmd) {
    return (cmd->flags & UMW_FLAG_NO_ACK) != 0u;
}

#endif /* UMW_METAL_WORKER_IPC_H */
