// SPDX-License-Identifier: LicenseRef-AGPL-3.0-only-OpenSSL
#define SDL_MAIN_HANDLED
#include <SDL.h>
#include <chiaki/ffmpegdecoder.h>
#include <chiaki/opusdecoder.h>
#include <chiaki/session.h>
#include <libavutil/hwcontext.h>
#include <stdio.h>
#include <string.h>

extern const char *yao_text(const char *zh);
#define TITLE yao_text("遥映 YaoPlay")
enum { VIDEO, BLOCKED, UNBLOCKED, PIN, CONNECTED, AUDIO_ERROR, FINISHED };

typedef struct {
    ChiakiSession session;
    ChiakiFfmpegDecoder decoder;
    SDL_atomic_t pending;
    SDL_AudioDeviceID audio;
    Uint32 channels, audio_limit;
    SDL_Window *window;
    SDL_Renderer *renderer;
    SDL_Texture *texture;
    SDL_GameController *pad;
} Player;

static void notify(int code)
{
    SDL_Event e = { .user = { .type = SDL_USEREVENT, .code = code } };
    SDL_PushEvent(&e);
}

static void session_event(ChiakiEvent *e, void *user)
{
    (void)user;
    if (e->type == CHIAKI_EVENT_QUIT)
        notify(FINISHED + e->quit.reason);
    else if (e->type == CHIAKI_EVENT_LOGIN_PIN_REQUEST)
        notify(PIN);
    else if (e->type == CHIAKI_EVENT_CONNECTED)
        notify(CONNECTED);
}

static void display_event(void *user, bool blocked)
{
    (void)user;
    notify(blocked ? BLOCKED : UNBLOCKED);
}

static void audio_settings(uint32_t channels, uint32_t rate, void *user)
{
    Player *p = user;
    if (p->audio)
        SDL_CloseAudioDevice(p->audio);
    SDL_AudioSpec spec = { .freq = (int)rate, .channels = channels, .format = AUDIO_S16SYS, .samples = 512 };
    p->channels = channels;
    p->audio_limit = rate * channels * sizeof(int16_t) / 20; // 50 ms
    p->audio = SDL_OpenAudioDevice(NULL, 0, &spec, NULL, 0);
    if (p->audio)
        SDL_PauseAudioDevice(p->audio, 0);
    else
        notify(AUDIO_ERROR);
}

static void audio_frame(int16_t *samples, size_t count, void *user)
{
    Player *p = user;
    if (!p->audio)
        return;
    Uint32 size = count * p->channels * sizeof(int16_t);
    if (size > p->audio_limit) {
        samples += (size - p->audio_limit) / sizeof(*samples);
        size = p->audio_limit;
    }
    if (SDL_GetQueuedAudioSize(p->audio) + size > p->audio_limit)
        SDL_ClearQueuedAudio(p->audio);
    if (SDL_QueueAudio(p->audio, samples, size) < 0)
        notify(AUDIO_ERROR);
}

static void frame_ready(ChiakiFfmpegDecoder *decoder, void *user)
{
    (void)decoder;
    Player *p = user;
    // One outstanding wakeup suffices. Chiaki drains the decoder up to its latest frame.
    if (!SDL_AtomicSet(&p->pending, 1))
        notify(VIDEO);
}

static int draw(Player *p, AVFrame *f)
{
    Uint32 format = f->format == AV_PIX_FMT_NV12 ? SDL_PIXELFORMAT_NV12 : SDL_PIXELFORMAT_IYUV;
    if (f->format != AV_PIX_FMT_NV12 && f->format != AV_PIX_FMT_YUV420P && f->format != AV_PIX_FMT_YUVJ420P)
        return -1;
    Uint32 old;
    int w, h;
    if (!p->texture || SDL_QueryTexture(p->texture, &old, NULL, &w, &h) < 0 ||
        old != format || w != f->width || h != f->height) {
        if (p->texture)
            SDL_DestroyTexture(p->texture);
        p->texture = SDL_CreateTexture(p->renderer, format, SDL_TEXTUREACCESS_STREAMING, f->width, f->height);
        if (!p->texture || SDL_RenderSetLogicalSize(p->renderer, f->width, f->height) < 0)
            return -1;
    }
    int result = format == SDL_PIXELFORMAT_NV12
        ? SDL_UpdateNVTexture(p->texture, NULL, f->data[0], f->linesize[0], f->data[1], f->linesize[1])
        : SDL_UpdateYUVTexture(p->texture, NULL, f->data[0], f->linesize[0], f->data[1], f->linesize[1],
                               f->data[2], f->linesize[2]);
    if (result < 0 || SDL_RenderClear(p->renderer) < 0 || SDL_RenderCopy(p->renderer, p->texture, NULL, NULL) < 0)
        return -1;
    SDL_RenderPresent(p->renderer);
    return 0;
}

static int present(Player *p, bool blocked)
{
    SDL_AtomicSet(&p->pending, 0);
    int32_t lost;
    AVFrame *f = chiaki_ffmpeg_decoder_pull_frame(&p->decoder, &lost).frame;
    int result = 0;
    if (f && !blocked) {
        if (f->hw_frames_ctx) {
            AVFrame *mapped = av_frame_alloc();
            if (!mapped || (av_hwframe_map(mapped, f, AV_HWFRAME_MAP_READ) < 0 &&
                            av_hwframe_transfer_data(mapped, f, 0) < 0))
                result = -1;
            else
                result = draw(p, mapped);
            av_frame_free(&mapped);
        } else
            result = draw(p, f);
    }
    av_frame_free(&f);
    return result;
}

static void controller(Player *p)
{
    // Same order as the button bits in chiaki/controller.h.
    static const SDL_GameControllerButton buttons[] = {
        SDL_CONTROLLER_BUTTON_A, SDL_CONTROLLER_BUTTON_B, SDL_CONTROLLER_BUTTON_X, SDL_CONTROLLER_BUTTON_Y,
        SDL_CONTROLLER_BUTTON_DPAD_LEFT, SDL_CONTROLLER_BUTTON_DPAD_RIGHT, SDL_CONTROLLER_BUTTON_DPAD_UP,
        SDL_CONTROLLER_BUTTON_DPAD_DOWN, SDL_CONTROLLER_BUTTON_LEFTSHOULDER, SDL_CONTROLLER_BUTTON_RIGHTSHOULDER,
        SDL_CONTROLLER_BUTTON_LEFTSTICK, SDL_CONTROLLER_BUTTON_RIGHTSTICK, SDL_CONTROLLER_BUTTON_START,
        SDL_CONTROLLER_BUTTON_BACK, SDL_CONTROLLER_BUTTON_TOUCHPAD, SDL_CONTROLLER_BUTTON_GUIDE
    };
    static const SDL_Scancode keys[] = {
        SDL_SCANCODE_RETURN, SDL_SCANCODE_BACKSPACE, SDL_SCANCODE_X, SDL_SCANCODE_C,
        SDL_SCANCODE_LEFT, SDL_SCANCODE_RIGHT, SDL_SCANCODE_UP, SDL_SCANCODE_DOWN,
        SDL_SCANCODE_Q, SDL_SCANCODE_E, SDL_SCANCODE_Z, SDL_SCANCODE_V,
        SDL_SCANCODE_O, SDL_SCANCODE_F, SDL_SCANCODE_T, SDL_SCANCODE_P
    };
    _Static_assert(SDL_arraysize(keys) == CHIAKI_CONTROLLER_BUTTONS_COUNT && SDL_arraysize(buttons) == SDL_arraysize(keys),
                   "Update controller mapping");
    ChiakiControllerState s;
    chiaki_controller_state_set_idle(&s);
    const Uint8 *k = SDL_GetKeyboardState(NULL);
    for (unsigned i = 0; i < SDL_arraysize(keys); ++i)
        if (k[keys[i]] || (p->pad && SDL_GameControllerGetButton(p->pad, buttons[i])))
            s.buttons |= 1u << i;
    if (k[SDL_SCANCODE_SPACE])
        s.buttons |= CHIAKI_CONTROLLER_BUTTON_CROSS;
    if (p->pad) {
        s.left_x = SDL_GameControllerGetAxis(p->pad, SDL_CONTROLLER_AXIS_LEFTX);
        s.left_y = SDL_GameControllerGetAxis(p->pad, SDL_CONTROLLER_AXIS_LEFTY);
        s.right_x = SDL_GameControllerGetAxis(p->pad, SDL_CONTROLLER_AXIS_RIGHTX);
        s.right_y = SDL_GameControllerGetAxis(p->pad, SDL_CONTROLLER_AXIS_RIGHTY);
        s.l2_state = SDL_GameControllerGetAxis(p->pad, SDL_CONTROLLER_AXIS_TRIGGERLEFT) >> 7;
        s.r2_state = SDL_GameControllerGetAxis(p->pad, SDL_CONTROLLER_AXIS_TRIGGERRIGHT) >> 7;
    }
    if (k[SDL_SCANCODE_1]) s.l2_state = 255;
    if (k[SDL_SCANCODE_3]) s.r2_state = 255;
    if (k[SDL_SCANCODE_A] || k[SDL_SCANCODE_D]) s.left_x = 32767 * (k[SDL_SCANCODE_D] - k[SDL_SCANCODE_A]);
    if (k[SDL_SCANCODE_W] || k[SDL_SCANCODE_S]) s.left_y = 32767 * (k[SDL_SCANCODE_S] - k[SDL_SCANCODE_W]);
    if (k[SDL_SCANCODE_J] || k[SDL_SCANCODE_L]) s.right_x = 32767 * (k[SDL_SCANCODE_L] - k[SDL_SCANCODE_J]);
    if (k[SDL_SCANCODE_I] || k[SDL_SCANCODE_K]) s.right_y = 32767 * (k[SDL_SCANCODE_K] - k[SDL_SCANCODE_I]);
    chiaki_session_set_controller_state(&p->session, &s);
}

static void set_title(SDL_Window *window, const char *status, int digits)
{
    char title[256];
    if (digits > 0)
        snprintf(title, sizeof(title), "%s · %s (%d/4)", TITLE, status, digits);
    else
        snprintf(title, sizeof(title), "%s · %s", TITLE, status);
    SDL_SetWindowTitle(window, title);
}

static const char *run(Player *p, int fullscreen)
{
    bool blocked = false, connected = false, focused = true;
    uint8_t pin[4];
    int digits = -1;
    SDL_Event e;
    while (SDL_WaitEvent(&e)) {
        if (e.type == SDL_QUIT || (e.type == SDL_WINDOWEVENT && e.window.event == SDL_WINDOWEVENT_CLOSE))
            return NULL;
        if (e.type == SDL_WINDOWEVENT && e.window.event == SDL_WINDOWEVENT_FOCUS_LOST) {
            // A gamepad button released while another app is focused may never send its key-up.
            focused = false;
            ChiakiControllerState idle;
            chiaki_controller_state_set_idle(&idle);
            if (connected) chiaki_session_set_controller_state(&p->session, &idle);
        }
        if (e.type == SDL_WINDOWEVENT && e.window.event == SDL_WINDOWEVENT_FOCUS_GAINED)
            focused = true;
        if (e.type == SDL_USEREVENT) {
            int code = e.user.code;
            if (code >= FINISHED) {
                ChiakiQuitReason reason = code - FINISHED;
                if (!chiaki_quit_reason_is_error(reason)) return NULL;
                if (reason == CHIAKI_QUIT_REASON_SESSION_REQUEST_CONNECTION_REFUSED ||
                    reason == CHIAKI_QUIT_REASON_CTRL_CONNECTION_REFUSED)
                    return yao_text("主机拒绝了连接，请检查主机是否已开机并启用遥控游玩。");
                if (reason == CHIAKI_QUIT_REASON_SESSION_REQUEST_RP_IN_USE)
                    return yao_text("主机正在进行其他遥控游玩。");
                if (reason == CHIAKI_QUIT_REASON_SESSION_REQUEST_RP_VERSION_MISMATCH)
                    return yao_text("主机的遥控游玩协议版本不兼容。");
                return yao_text("串流已中断，请检查主机电源、网络连接和配对状态。");
            }
            if (code == AUDIO_ERROR)
                return yao_text("无法播放音频，请检查系统输出设备。");
            if (code == VIDEO && present(p, blocked) < 0)
                return yao_text("无法显示视频帧，请检查解码器和显示设备。");
            if (code == PIN) {
                SDL_SetWindowFullscreen(p->window, 0);
                set_title(p->window, digits < 0 ? yao_text("请输入主机的 4 位登录密码") :
                                                 yao_text("登录密码错误，请重新输入 4 位数字"), 0);
                digits = 0;
            }
            if (code == BLOCKED || code == UNBLOCKED || code == CONNECTED) {
                if (code == CONNECTED) connected = true;
                else blocked = code == BLOCKED;
                if (connected && fullscreen)
                    SDL_SetWindowFullscreen(p->window, blocked ? 0 : SDL_WINDOW_FULLSCREEN_DESKTOP);
                if (blocked) {
                    set_title(p->window, yao_text("主机当前画面不支持串流"), 0);
                    SDL_RenderClear(p->renderer);
                    SDL_RenderPresent(p->renderer);
                } else
                    SDL_SetWindowTitle(p->window, TITLE);
            }
            continue;
        }
        if (e.type == SDL_KEYDOWN && !e.key.repeat) {
            SDL_Keycode key = e.key.keysym.sym;
            if (key == SDLK_ESCAPE) return NULL;
            if (key == SDLK_F11 && connected && !blocked) {
                fullscreen = !fullscreen;
                SDL_SetWindowFullscreen(p->window, fullscreen ? SDL_WINDOW_FULLSCREEN_DESKTOP : 0);
            }
            if (!connected && digits >= 0 && digits < 4) {
                if (key >= SDLK_KP_1 && key <= SDLK_KP_9) key = SDLK_1 + key - SDLK_KP_1;
                if (key == SDLK_KP_0) key = SDLK_0;
                if (key == SDLK_BACKSPACE && digits) --digits;
                if (key >= SDLK_0 && key <= SDLK_9) pin[digits++] = (uint8_t)key;
                if (digits == 4) {
                    if (chiaki_session_set_login_pin(&p->session, pin, sizeof(pin)) != CHIAKI_ERR_SUCCESS)
                        return yao_text("无法提交主机登录密码。");
                    set_title(p->window, yao_text("正在验证"), 0);
                } else {
                    set_title(p->window, yao_text("请输入主机的 4 位登录密码"), digits);
                }
            }
        }
        if (e.type == SDL_CONTROLLERDEVICEADDED || e.type == SDL_CONTROLLERDEVICEREMOVED) {
            if (p->pad && !SDL_GameControllerGetAttached(p->pad)) {
                SDL_GameControllerClose(p->pad);
                p->pad = NULL;
            }
            for (int i = 0; !p->pad && i < SDL_NumJoysticks(); ++i)
                if (SDL_IsGameController(i)) p->pad = SDL_GameControllerOpen(i);
        }
        if (connected && focused && (e.type == SDL_KEYDOWN || e.type == SDL_KEYUP ||
            (e.type >= SDL_CONTROLLERAXISMOTION && e.type <= SDL_CONTROLLERDEVICEREMOVED)))
            controller(p);
    }
    return yao_text("播放器事件处理失败。");
}

int yao_play(const char *ip, int ps5, const unsigned char *regist_key, const unsigned char *rp_key,
             int height, int fps, int bitrate_kbps, int fullscreen, char *error, size_t error_size)
{
    Player p = {0};
    ChiakiConnectInfo info = { .host = ip, .ps5 = ps5, .video_profile_auto_downgrade = true,
                               .enable_idr_on_fec_failure = true, .packet_loss_max = 0.05 };
    ChiakiVideoResolutionPreset preset = height == 360 ? CHIAKI_VIDEO_RESOLUTION_PRESET_360p :
        height == 540 ? CHIAKI_VIDEO_RESOLUTION_PRESET_540p :
        height == 720 ? CHIAKI_VIDEO_RESOLUTION_PRESET_720p :
        height == 1080 ? CHIAKI_VIDEO_RESOLUTION_PRESET_1080p : 0;
    const char *failure = yao_text("串流参数无效。");
    if (!preset || (fps != 30 && fps != 60) || bitrate_kbps < 0 || !ip || !*ip || !regist_key || !rp_key)
        goto end;
    chiaki_connect_video_profile_preset(&info.video_profile, preset, fps);
    if (bitrate_kbps) info.video_profile.bitrate = bitrate_kbps;
    memcpy(info.regist_key, regist_key, sizeof(info.regist_key));
    memcpy(info.morning, rp_key, sizeof(info.morning));
    ChiakiLog log;
    chiaki_log_init(&log, 0, NULL, NULL);
    failure = yao_text("无法初始化串流协议。");
    if (chiaki_lib_init() != CHIAKI_ERR_SUCCESS) goto end;
    failure = yao_text("无法初始化播放器窗口或音频设备。");
    SDL_SetMainReady();
    if (SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO | SDL_INIT_GAMECONTROLLER) < 0) goto close_sdl;
    p.window = SDL_CreateWindow(TITLE, SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED,
                                960, 540, SDL_WINDOW_RESIZABLE | SDL_WINDOW_ALLOW_HIGHDPI);
    if (!p.window) goto close_sdl;
    set_title(p.window, yao_text("正在连接"), 0);
    p.renderer = SDL_CreateRenderer(p.window, -1, 0);
    if (!p.renderer) goto close_sdl;
    SDL_RenderClear(p.renderer);
    SDL_RenderPresent(p.renderer);
    failure = yao_text("无法初始化 H.264 解码器。");
    if (
#ifdef __APPLE__
        chiaki_ffmpeg_decoder_init(&p.decoder, &log, info.video_profile.codec, fps, "videotoolbox",
                                   NULL, frame_ready, &p) != CHIAKI_ERR_SUCCESS &&
#endif
        chiaki_ffmpeg_decoder_init(&p.decoder, &log, info.video_profile.codec, fps, NULL,
                                   NULL, frame_ready, &p) != CHIAKI_ERR_SUCCESS)
        goto close_sdl;
    failure = yao_text("无法初始化串流会话。");
    if (chiaki_session_init(&p.session, &info, &log) != CHIAKI_ERR_SUCCESS) goto close_decoder;
    ChiakiOpusDecoder opus;
    ChiakiAudioSink sink;
    chiaki_opus_decoder_init(&opus, &log);
    chiaki_opus_decoder_set_cb(&opus, audio_settings, audio_frame, &p);
    chiaki_opus_decoder_get_sink(&opus, &sink);
    chiaki_session_set_audio_sink(&p.session, &sink);
    ChiakiCtrlDisplaySink display = { .user = &p, .cantdisplay_cb = display_event };
    chiaki_session_ctrl_set_display_sink(&p.session, &display);
    chiaki_session_set_event_cb(&p.session, session_event, &p);
    chiaki_session_set_video_sample_cb(&p.session, chiaki_ffmpeg_decoder_video_sample_cb, &p.decoder);
    failure = yao_text("无法启动串流会话。");
    if (chiaki_session_start(&p.session) == CHIAKI_ERR_SUCCESS) {
        failure = run(&p, fullscreen);
        chiaki_session_stop(&p.session);
        chiaki_session_join(&p.session);
    }
    chiaki_session_fini(&p.session);
    chiaki_opus_decoder_fini(&opus);
close_decoder:
    chiaki_ffmpeg_decoder_fini(&p.decoder);
close_sdl:
    if (p.pad) SDL_GameControllerClose(p.pad);
    if (p.audio) SDL_CloseAudioDevice(p.audio);
    if (p.texture) SDL_DestroyTexture(p.texture);
    if (p.renderer) SDL_DestroyRenderer(p.renderer);
    if (p.window) SDL_DestroyWindow(p.window);
    SDL_Quit();
end:
    if (error && error_size)
        snprintf(error, error_size, "%s", failure ? failure : "");
    return failure ? 1 : 0;
}
