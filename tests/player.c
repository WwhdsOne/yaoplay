// SPDX-License-Identifier: LicenseRef-AGPL-3.0-only-OpenSSL
#include "../native/player.c"
#include <assert.h>
#include <libavutil/pixdesc.h>
#include <libavformat/avformat.h>
#include <time.h>

const char *yao_text(const char *zh)
{
    return zh;
}

static void check_video(Player *p, ChiakiLog *log)
{
    enum { warmup = 60, frames = 240 };
    AVFormatContext *input = NULL;
    AVPacket *packets[frames];
    assert(avformat_open_input(&input, "pipe:0", av_find_input_format("h264"), NULL) == 0);
    for (int j = 0; j < frames; ++j) {
        packets[j] = av_packet_alloc();
        assert(packets[j] && av_read_frame(input, packets[j]) == 0);
    }
    avformat_close_input(&input);
    const char *devices[] = {NULL, "videotoolbox"};
    for (size_t i = 0; i < SDL_arraysize(devices); ++i) {
        ChiakiErrorCode err = chiaki_ffmpeg_decoder_init(&p->decoder, log, CHIAKI_CODEC_H264, 60,
                                                        devices[i], NULL, frame_ready, p);
        if (devices[i] && err != CHIAKI_ERR_SUCCESS) {
            puts("VideoToolbox unavailable, skipped");
            continue;
        }
        assert(err == CHIAKI_ERR_SUCCESS);
        Uint64 start = 0;
        clock_t cpu = 0;
        for (int j = 0; j < frames; ++j) {
            if (j == warmup) {
                start = SDL_GetPerformanceCounter();
                cpu = clock();
            }
            assert(chiaki_ffmpeg_decoder_video_sample_cb(packets[j]->data, packets[j]->size, 0, false, &p->decoder));
            assert(p->decoder.codec_context->frame_num == j);
            assert(SDL_AtomicGet(&p->pending) && present(p, false) == 0);
            assert(p->decoder.codec_context->frame_num == j + 1);
            int w, h;
            assert(SDL_QueryTexture(p->texture, NULL, NULL, &w, &h) == 0 && w == 1920 && h == 1080);
        }
        double ms = 1000.0 / (frames - warmup);
        printf("1080p H.264 -> %s -> SDL dummy, %d frames: %.2f ms/frame wall, %.2f ms/frame CPU\n",
               av_get_pix_fmt_name(p->decoder.codec_context->pix_fmt), frames - warmup,
               (SDL_GetPerformanceCounter() - start) * ms / SDL_GetPerformanceFrequency(),
               (clock() - cpu) * ms / CLOCKS_PER_SEC);
        SDL_DestroyTexture(p->texture);
        p->texture = NULL;
        chiaki_ffmpeg_decoder_fini(&p->decoder);
    }
    for (int j = 0; j < frames; ++j) av_packet_free(&packets[j]);
}

static void check_controller(Player *p)
{
    int index = SDL_JoystickAttachVirtual(SDL_JOYSTICK_TYPE_GAMECONTROLLER, SDL_CONTROLLER_AXIS_MAX,
                                          SDL_CONTROLLER_BUTTON_MAX, 0);
    assert(index >= 0);
    p->pad = SDL_GameControllerOpen(index);
    assert(p->pad);
    SDL_Joystick *stick = SDL_GameControllerGetJoystick(p->pad);
    assert(!SDL_JoystickSetVirtualButton(stick, SDL_CONTROLLER_BUTTON_X, 1));
    assert(!SDL_JoystickSetVirtualAxis(stick, SDL_CONTROLLER_AXIS_LEFTX, 21014));
    assert(!SDL_JoystickSetVirtualAxis(stick, SDL_CONTROLLER_AXIS_TRIGGERLEFT, 32767));
    SDL_GameControllerUpdate();
    controller(p);
    ChiakiControllerState *s = &p->session.controller_state;
    assert(s->buttons == CHIAKI_CONTROLLER_BUTTON_BOX && s->left_x == 21014 && s->l2_state == 255);
    SDL_FlushEvents(SDL_FIRSTEVENT, SDL_LASTEVENT);
    notify(CONNECTED);
    SDL_Event lost = { .window = { .type = SDL_WINDOWEVENT, .event = SDL_WINDOWEVENT_FOCUS_LOST } };
    assert(SDL_PushEvent(&lost) == 1);
    notify(FINISHED + CHIAKI_QUIT_REASON_STOPPED);
    assert(!run(p, 0));
    assert(!s->buttons && !s->left_x && !s->l2_state);
    SDL_GameControllerClose(p->pad);
    p->pad = NULL;
    assert(!SDL_JoystickDetachVirtual(index));
    controller(p);
    assert(!s->buttons && !s->left_x && !s->l2_state);
}

int main(void)
{
    Player p = {0};
    ChiakiLog log;
    chiaki_log_init(&log, 0, NULL, NULL);
    assert(chiaki_lib_init() == CHIAKI_ERR_SUCCESS);
    ChiakiConnectInfo info = { .host = "127.0.0.1" };
    assert(chiaki_session_init(&p.session, &info, &log) == CHIAKI_ERR_SUCCESS);
    SDL_SetMainReady();
    assert(!SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO | SDL_INIT_GAMECONTROLLER));
    p.window = SDL_CreateWindow("test", 0, 0, 960, 540, SDL_WINDOW_HIDDEN);
    assert(p.window);
    p.renderer = SDL_CreateRenderer(p.window, -1, 0);
    assert(p.renderer);
    check_video(&p, &log);
    check_controller(&p);

    audio_settings(2, 48000, &p);
    assert(p.audio);
    SDL_PauseAudioDevice(p.audio, 1);
    int16_t samples[5760] = {0};
    for (int i = 0; i < 30; ++i) {
        audio_frame(samples, i ? 480 : 2880, &p);
        Uint32 queued = SDL_GetQueuedAudioSize(p.audio);
        assert(queued > 0 && queued <= 9600); // 50 ms of 48 kHz stereo S16
    }
    SDL_FlushEvents(SDL_FIRSTEVENT, SDL_LASTEVENT);
    notify(PIN);
    SDL_Keycode keys[] = { SDLK_KP_0, SDLK_4, SDLK_BACKSPACE, SDLK_1, SDLK_2, SDLK_3 };
    for (size_t i = 0; i < SDL_arraysize(keys); ++i) {
        SDL_Event e = { .key = { .type = SDL_KEYDOWN, .keysym.sym = keys[i] } };
        assert(SDL_PushEvent(&e) == 1);
    }
    notify(CONNECTED);
    ChiakiEvent stopped = { .type = CHIAKI_EVENT_QUIT, .quit.reason = CHIAKI_QUIT_REASON_STOPPED };
    session_event(&stopped, NULL);
    assert(!run(&p, 0));
    assert(p.session.login_pin_size == 4 && !memcmp(p.session.login_pin, "0123", 4));
    chiaki_session_fini(&p.session);
    SDL_CloseAudioDevice(p.audio);
    SDL_DestroyRenderer(p.renderer);
    SDL_DestroyWindow(p.window);
    SDL_Quit();
    puts("SDL virtual controller, audio bound, PIN and session exit OK");
}
