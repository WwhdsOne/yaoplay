// SPDX-License-Identifier: LicenseRef-AGPL-3.0-only-OpenSSL
#include <chiaki/regist.h>
#include <string.h>

static void on_register(ChiakiRegistEvent *event, void *user)
{
    if (event->type == CHIAKI_REGIST_EVENT_TYPE_FINISHED_SUCCESS)
        *(ChiakiRegisteredHost *)user = *event->registered_host;
}

int yao_pair(const char *ip, int ps5, const uint8_t account[8], uint32_t pin,
             uint8_t mac[6], uint8_t name[32], uint8_t keys[32])
{
    ChiakiRegistInfo info = {
        .target = ps5 ? CHIAKI_TARGET_PS5_1 : CHIAKI_TARGET_PS4_10,
        .host = ip,
        .pin = pin,
    };
    memcpy(info.psn_account_id, account, sizeof(info.psn_account_id));
    ChiakiRegist regist;
    ChiakiRegisteredHost host = {0};
    ChiakiLog log;
    chiaki_log_init(&log, 0, NULL, NULL);
    if (chiaki_regist_start(&regist, &log, &info, on_register, &host) != CHIAKI_ERR_SUCCESS)
        return -1;
    // fini joins the registration thread before we access its output.
    chiaki_regist_fini(&regist);
    if (host.target != info.target || !host.rp_regist_key[0])
        return -1;
    memcpy(mac, host.server_mac, 6);
    memcpy(name, host.server_nickname, 32);
    memcpy(keys, host.rp_regist_key, 16);
    memcpy(keys + 16, host.rp_key, 16);
    return 0;
}
