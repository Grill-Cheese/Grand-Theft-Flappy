#include <string_view>
#define NOMINMAX
#include "dualsense.hpp"
#include "game_ui.hpp"
#include <algorithm>
#include <mutex>
#include <windows.h>
#include <xaudio2.h>
#include <xinput.h>
static ds::Reader dualSense;
static unsigned controllers(bool phone);
extern "C" {
void *app_new();
void app_free(void *);
const uint8_t *app_icon(void *, uint32_t *, uint32_t *);
const uint8_t *app_step(void *, uint32_t, int);
}
static IXAudio2 *audio;
static IXAudio2MasteringVoice *master;
static IXAudio2SourceVoice *voices[12];
static void mute_all() {
  for (auto &v : voices)
    if (v) {
      v->DestroyVoice();
      v = nullptr;
    }
}
static void audio_close() {
  mute_all();
  if (master) {
    master->DestroyVoice();
    master = nullptr;
  }
  if (audio) {
    audio->Release();
    audio = nullptr;
  }
}
extern "C" void gain(float g) {
  if (master)
    master->SetVolume(g);
}
extern "C" void sound(int, const uint8_t *pcm, uint32_t size, float volume) {
  if (!audio) {
    if (FAILED(XAudio2Create(&audio)))
      return;
    if (FAILED(audio->CreateMasteringVoice(&master))) {
      audio_close();
      return;
    }
  }
  gain(volume);
  for (auto &v : voices) {
    if (v) {
      XAUDIO2_VOICE_STATE st{};
      v->GetState(&st, XAUDIO2_VOICE_NOSAMPLESPLAYED);
      if (st.BuffersQueued)
        continue;
    } else {
      WAVEFORMATEX f{WAVE_FORMAT_PCM, 1, 44100, 88200, 2, 16, 0};
      if (FAILED(audio->CreateSourceVoice(&v, &f)))
        return;
    }
    XAUDIO2_BUFFER buf{};
    buf.AudioBytes = size;
    buf.pAudioData = pcm;
    buf.Flags = XAUDIO2_END_OF_STREAM;
    if (SUCCEEDED(v->SubmitSourceBuffer(&buf)))
      v->Start();
    return;
  }
}
// Optional input sources for launchers with a separate presentation window.
static BOOL (*inView)();
static BOOL (*liveKey)(int);
static BOOL (*livePad)(XINPUT_GAMEPAD *);
static DWORD(WINAPI *rawState)(DWORD, XINPUT_STATE *);
static void *(*sdlFocus)();
static const bool *(*sdlKeyboard)(int *);
static bool focused() {
  DWORD pid = 0;
  GetWindowThreadProcessId(GetForegroundWindow(), &pid);
  return pid == GetCurrentProcessId();
}
extern "C" uint64_t app_bindings(void *);
static unsigned click;
static uint64_t layout;
static constexpr WORD pads[] = {XINPUT_GAMEPAD_X,
                                XINPUT_GAMEPAD_RIGHT_SHOULDER,
                                XINPUT_GAMEPAD_LEFT_SHOULDER,
                                XINPUT_GAMEPAD_Y,
                                XINPUT_GAMEPAD_A,
                                ds::Touch};
static WORD boundPad(bool ps = false) {
  return pads[(layout >> (ps ? 40 : 32)) & 7];
}
static unsigned padKeys(WORD b, bool ps = false) {
  unsigned mask = (b & XINPUT_GAMEPAD_B) ? 16 : 0;
  if (ps)
    mask |= 8; // device indicator, never an action
  if (b & boundPad(ps))
    mask |= 1;
  if (b & (ps ? XINPUT_GAMEPAD_A : XINPUT_GAMEPAD_X))
    mask |= 128;
  if (((layout >> 8) & 255) == 2)
    for (int i = 0; i < (ps ? 6 : 5); i++)
      if (b & pads[i])
        mask |= 1u << (10 + i);
  if (b & XINPUT_GAMEPAD_DPAD_LEFT)
    mask |= 32;
  if (b & XINPUT_GAMEPAD_DPAD_RIGHT)
    mask |= 64;
  if (b & XINPUT_GAMEPAD_DPAD_UP)
    mask |= 256;
  if (b & XINPUT_GAMEPAD_DPAD_DOWN)
    mask |= 512;
  return mask;
}
// Read the stick only in settings. Do not consume steering or throttle.
static unsigned menuStick(int x, int up) {
  if (!((layout >> 48) & 1))
    return 0;
  if (std::abs(x) > std::abs(up))
    return x > 22000 ? 64 : x < -22000 ? 32 : 0;
  return up > 22000 ? 256 : up < -22000 ? 512 : 0;
}
static unsigned xboxKeys() {
  static DWORD pad = 4;
  static ULONGLONG nextSearch = 0;
  XINPUT_STATE st{};
  if (pad < 4 && XInputGetState(pad, &st) != ERROR_SUCCESS)
    pad = 4;
  if (pad == 4 && GetTickCount64() >= nextSearch) {
    nextSearch = GetTickCount64() + 1000;
    for (DWORD i = 0; i < 4; ++i)
      if (XInputGetState(i, &st) == ERROR_SUCCESS) {
        pad = i;
        break;
      }
  }
  if (pad == 4)
    st = {};
  auto b = st.Gamepad.wButtons;
  return padKeys(b) | menuStick(st.Gamepad.sThumbLX, st.Gamepad.sThumbLY);
}
static bool phoneFocused() {
  return focused() || (sdlFocus && sdlFocus()) || (inView && inView());
}
static int scan(int vk) {
  if (vk >= 'A' && vk <= 'Z')
    return 4 + vk - 'A';
  if (vk >= '1' && vk <= '9')
    return 30 + vk - '1';
  switch (vk) {
  case '0':
    return 39;
  case VK_RETURN:
    return 40;
  case VK_BACK:
    return 42;
  case VK_SPACE:
    return 44;
  case VK_RIGHT:
    return 79;
  case VK_LEFT:
    return 80;
  case VK_DOWN:
    return 81;
  case VK_UP:
    return 82;
  default:
    return -1;
  }
}
static unsigned keys(bool phone = false) {
  int count = 0;
  const bool *state = phone && sdlKeyboard && sdlFocus && sdlFocus()
                          ? sdlKeyboard(&count)
                          : nullptr;
  auto k = [=](int code) {
    int i = scan(code);
    return (GetAsyncKeyState(code) & 0x8000) != 0 ||
           (phone && liveKey && liveKey(code)) ||
           (state && i >= 0 && i < count && state[i]);
  };
  unsigned m = controllers(phone);
  if (k(layout & 255))
    m |= 1;
  if (k(VK_SPACE))
    m |= 128;
  if (((layout >> 8) & 255) == 1) {
    for (char key : std::string_view(" BCEFGHIJKLMNOPQRTUVXYZ0123456789"))
      if (k(key)) {
        m |= unsigned(key) << 25;
        break;
      }
  }
  if (k(VK_BACK) || (!phone && k(VK_ESCAPE)))
    m |= 16;
  if (k(VK_LEFT))
    m |= 32;
  if (k(VK_RIGHT))
    m |= 64;
  if (k(VK_RETURN))
    m |= 128;
  if (k(VK_UP))
    m |= 256;
  if (k(VK_DOWN))
    m |= 512;
  return m;
}
#include <atomic>
#include <cstdio>
#include <initializer_list>
#include <vector>
struct Quad {
  float pos[4], angle, uv[4];
  uint8_t color[4];
};
static_assert(sizeof(Quad) == 40);
extern "C" const uint8_t *phone_atlas(void *);
extern "C" const Quad *phone_draws(void *, uint32_t *);
static vise_gameui_api_v1 ui{};
static vise_handle_t tick_id{};
static const vise_host_api_v1 *api;
static void *app;
static uint64_t icon, atlas;

static constexpr auto atlasName = "flappy_r9_color";

static uint32_t tile;
static bool active;
static unsigned tail;
static std::mutex guard;
static uint8_t pixels[288 * 512 * 4]; // desktop only
static constexpr uint64_t allocRT = 0x1C97BB4B57671734ULL,
                          bindRT = 0x8322B5196D98C143ULL,
                          freeRT = 0xB349B42239365CDFULL;
static constexpr uint64_t setRT = 0xD72A98A81AAF321EULL,
                          sprite = 0x9F47B86CD5A28148ULL,
                          order = 0xE374C7EB303387C6ULL;
static constexpr uint64_t disable = 0xF863094301664992ULL;
static unsigned releaseTicks;

static void note(const char *s) {
  if (api && api->log)
    api->log(api->ctx, VISE_LOG_INFO, {s, strlen(s)});
}
template <class T> static T sym(HMODULE m, const char *n) {
  return m ? reinterpret_cast<T>(GetProcAddress(m, n)) : nullptr;
}
static uint32_t joaat(const char *s) {
  uint32_t h = 0;
  while (*s) {
    h += uint8_t(*s++);
    h += h << 10;
    h ^= h >> 6;
  }
  h += h << 3;
  h ^= h >> 11;
  return h + (h << 15);
}
static uint32_t bits(float v) {
  uint32_t n;
  memcpy(&n, &v, 4);
  return n;
}
static bool call(uint64_t hash, std::initializer_list<uint64_t> args) {
  vise_native_ctx_v1 c{};
  c.size = sizeof c;
  c.arg_count = uint32_t(args.size());
  std::copy(args.begin(), args.end(), c.args);
  return api->invoke_native(api->ctx, hash, &c) == VISE_OK;
}
static bool query(uint64_t hash, std::initializer_list<uint64_t> args,
                  uint32_t &out) {
  vise_native_ctx_v1 c{};
  c.size = sizeof c;
  c.arg_count = uint32_t(args.size());
  std::copy(args.begin(), args.end(), c.args);
  if (api->invoke_native(api->ctx, hash, &c) != VISE_OK || !c.return_count)
    return false;
  out = uint32_t(c.returns[0]);
  return true;
}
static constexpr uint64_t getRT = 0x05DB53CE80F94EE6ULL,
                          hasSprite = 0x42128CC45D5AE796ULL;
// 16-byte VISE native handles occupy two argument and result cells.
struct Entity {
  uint64_t lo = 0, hi = 0;
  explicit operator bool() const { return lo || hi; }
  bool operator==(Entity b) const { return lo == b.lo && hi == b.hi; }
};
static Entity entity(uint64_t hash, Entity parent = {}) {
  vise_native_ctx_v1 c{};
  c.size = sizeof c;
  if (parent) {
    c.arg_count = 2;
    c.args[0] = parent.lo;
    c.args[1] = parent.hi;
  }
  if (api->invoke_native(api->ctx, hash, &c) != VISE_OK || c.return_count < 2)
    return {};
  return {c.returns[0], c.returns[1]};
}
static Entity handset() {
  Entity p = entity(0x6471F11FF69D8A77ULL);
  uint32_t model = 0;
  if (!p || !query(0xC9C4698B309482AEULL, {p.lo, p.hi}, model) || !model)
    return {};
  for (auto hash : {0x562E4C2A72A20A2FULL, 0xECDA45FE2912BC38ULL}) {
    Entity e = entity(hash, p);
    uint32_t m = 0;
    if (e && query(0x6DEF2C9A2589560CULL, {e.lo, e.hi}, m) && m == model)
      return e;
  }
  return {};
}
// Lifecycle informed by Palmshift/docs/renderer.md and dazacode/phone-kit.
// The Rust renderer supplies its own native atlas quads directly.
struct Display {
  Entity phone{};
  uint32_t original = 0, own = 0, frames = 0;
  bool sent = false, confirmed = false, restoring = false;
  ULONGLONG settle = 0, retryAt = 0;
  bool read(uint32_t &v) const {
    return query(getRT, {phone.lo, phone.hi, 0}, v);
  }
  bool bind(uint32_t v) const {
    return call(bindRT, {phone.lo, phone.hi, 0, v});
  }
  void report(const char *event, uint32_t v) const {
    char buf[220];
    std::snprintf(
        buf, sizeof buf,
        "[Flappy R15] %s home=%u private=%u slot=%u frames=%u confirmed=%d",
        event, original, own, v, frames, int(confirmed));
    note(buf);
  }
  bool prepare(Entity e) {
    phone = e;
    uint32_t ready = 0;
    if (!query(hasSprite, {atlas, joaat(atlasName)}, ready) || !ready) {
      note("[Flappy R15] atlas unavailable");
      return false;
    }
    if (!read(original) || int32_t(original) <= 0) {
      report("missing phone display", original);
      return false;
    }
    for (int i = 0; i < 2; ++i) {
      uint32_t id = 0;
      if (!query(allocRT, {690, 1206, 28, 0}, id) || int32_t(id) <= 0) {
        report("allocation failed", id);
        return false;
      }
      if (id == original) {
        report("Home ID returned; no ownership taken", id);
        continue;
      }
      own = id;
      report("handset found, warming display", original);
      return true;
    }
    return false;
  }
  bool advance() {
    uint32_t v = 0;
    if (!read(v))
      return false;

    if (frames <= 3 && v != original) {
      report("display changed during warmup", v);
      return false;
    }
    if (frames == 3) {
      sent = true;
      if (!bind(own))
        return false;
      report("swap queued", v);
    } else if (sent) {
      if (v == own) {
        if (!confirmed) {
          confirmed = true;
          report("display confirmed", v);
        }
      } else if (confirmed || (int32_t(v) > 0 && v != original)) {
        report("display taken over", v);
        return false;
      } else if (frames == 4 || frames == 33 || frames == 184 || frames == 600)
        // GTA can keep reporting Home for the entire visible session.
        report("unconfirmed display, continuing", v);
    }
    return true;
  }
  void release(bool shutdown = false) {
    if (!own) {
      *this = {};
      return;
    }
    uint32_t v = 0;
    if (sent) {
      uint32_t exists = 1;
      const bool gone =
          query(0xD1F0E9882BD42914ULL, {phone.lo, phone.hi}, exists) && !exists;
      const bool readable = !gone && read(v);
      if (gone || ((!readable || int32_t(v) <= 0) && !(handset() == phone))) {
        // A forced put-away can destroy the old phone during the settle delay.
        // Never request Home on a destroyed or replacement handset.
        report("handset removed, retiring display", v);
        sent = false;
        settle = 0;
      } else if (!readable || int32_t(v) <= 0) {
        return;
      } else if (v == original || v == own) {
        if (!restoring || (v == own && GetTickCount64() >= retryAt)) {
          if (!bind(original))
            return;
          retryAt = GetTickCount64() + 250;
          restoring = true;
          settle = 0;
          report("restore queued", v);
          if (!read(v))
            return;
        }
        if (v != original) {
          settle = 0;
          return;
        }
      } else {
        report("other display preserved", v);
        sent = false;
      }
    }
    if (!settle)
      settle = GetTickCount64() + 500;
    if (!shutdown && GetTickCount64() < settle)
      return;
    if (call(freeRT, {own})) {
      report("released private display", v);
      *this = {};
    }
  }
};
static Display display;
// Cleanup is independent of the next launch. A busy slot on an older
// handset must never block a different phone or be freed while bound.
static Display retiring[4];
static void reap(bool shutdown = false) {
  for (auto &old : retiring)
    if (old.own)
      old.release(shutdown);
}
static void retire() {
  display.release();
  if (display.own)
    for (auto &old : retiring)
      if (!old.own) {
        old = display;
        display = {};
        break;
      }
}
static ULONGLONG deadline;
static bool pendingLaunch;
static bool draw(uint32_t id) {
  uint32_t count = 0;
  const Quad *batch = phone_draws(app, &count);
  const auto texture = atlas;
  const auto name = joaat(atlasName);
  uint32_t previous = 0;
  if (!id || !atlas || !count || count > 220 ||
      !query(0x92C93F43E72CA7D7ULL, {}, previous) || previous == id ||
      int32_t(previous) < 0 || !call(setRT, {id}))
    return false;
  bool ok = true;
  for (unsigned i = 0; i < count && ok; ++i) {
    const auto &q = batch[i];
    ok =
        call(sprite, {texture, name, bits(q.pos[0]), bits(q.pos[1]),
                      bits(q.pos[2]), bits(q.pos[3]), bits(q.angle), q.color[0],
                      q.color[1], q.color[2], q.color[3], bits(q.uv[0]),
                      bits(q.uv[1]), bits(q.uv[2]), bits(q.uv[3])});
  }
  return call(setRT, {previous}) && ok;
}
static unsigned sdlKeys() {
  auto m = GetModuleHandleW(L"SDL3.dll");
  auto list = sym<uint32_t *(*)(int *)>(m, "SDL_GetGamepads");
  auto get = sym<void *(*)(uint32_t)>(m, "SDL_GetGamepadFromID");
  auto axis = sym<short (*)(void *, int)>(m, "SDL_GetGamepadAxis");
  auto button = sym<bool (*)(void *, int)>(m, "SDL_GetGamepadButton");
  auto type = sym<int (*)(void *)>(m, "SDL_GetGamepadType");
  auto finger =
      sym<bool (*)(void *, int, int, bool *, float *, float *, float *)>(
          m, "SDL_GetGamepadTouchpadFinger");
  auto release = sym<void (*)(void *)>(m, "SDL_free");
  if (!list || !get || !button || !release)
    return 0;
  unsigned mask = 0;
  int n = 0;
  auto ids = list(&n);
  if (ids) {
    for (int i = 0; i < n; ++i)
      if (auto p = get(ids[i])) {
        WORD buttons = 0;
        const WORD map[] = {0x1000, 0x2000, 0x4000, 0x8000, 0, 0, 0, 0,
                            0,      0x100,  0x200,  1,      2, 4, 8};
        for (int i = 0; i < 15; ++i)
          if (map[i] && button(p, i))
            buttons |= map[i];
        if (type && type(p) == 6) {
          bool down = button(p, 20);
          if (finger)
            for (int f = 0; f < 2; f++) {
              bool touch = false;
              float x, y, pressure;
              if (finger(p, 0, f, &touch, &x, &y, &pressure) && touch)
                down = true;
            }
          if (down)
            buttons |= ds::Touch;
          release(ids);
          return padKeys(buttons, true) |
                 (axis ? menuStick(axis(p, 0), -int(axis(p, 1))) : 0);
        }
        mask |= padKeys(buttons);
        if (axis && ((layout >> 48) & 1))
          mask |= menuStick(axis(p, 0), -int(axis(p, 1)));
      }
    release(ids);
  }
  return mask;
}
static unsigned controllers(bool phone) {
  auto s =
      dualSense.poll(boundPad(true) == ds::Touch || ((layout >> 8) & 255) == 2);
  static ds::Transport previous = ds::None;
  if (phone && previous != s.mode) {
    previous = s.mode;
    const char *messages[] = {"[Flappy R15] DualSense HID disconnected",
                              "[Flappy R15] DualSense Bluetooth basic",
                              "[Flappy R15] DualSense USB",
                              "[Flappy R15] DualSense Bluetooth enhanced"};
    note(messages[s.mode]);
  }
  // Prefer the physical controller over duplicate virtual Xbox reports.
  if (s.mode)
    return padKeys(s.buttons, true) | menuStick(s.x, s.up);
  unsigned other = phone ? sdlKeys() : 0;
  if (other & 8)
    return other;
  unsigned result = other | xboxKeys();
  if (phone) {
    XINPUT_GAMEPAD pad{};
    if (livePad && livePad(&pad))
      result |= padKeys(pad.wButtons) | menuStick(pad.sThumbLX, pad.sThumbLY);
    XINPUT_STATE raw{};
    if (rawState && rawState(0, &raw) == ERROR_SUCCESS)
      result |= padKeys(raw.Gamepad.wButtons) |
                menuStick(raw.Gamepad.sThumbLX, raw.Gamepad.sThumbLY);
  }
  return result;
}
// Read GAME_MENU, SCRIPT_PAD and FRONTEND before filtering GTA actions.
// Blocking the underlying device here can also silence the plugin.
static constexpr uint32_t actions[] = {
    0x911CB09E, 0x0DC15ADD, 0x6319DB71, 0x4403F97F, 0xB1DA5574, 0x05CA7C52,
    0xAD7FCC5B, 0x1AF81D9E, 0xA65EBAB4, 0x65F9EC5B, 0x82A9B758, 0xDEB34313,
    0x43DBF61F, 0x37933367, 0xC7B5340A, 0x308588E6, 0x22A3B800, 0x156F7119,
    0xFBD7B3E6, 0xA4DB0458, 0x6DB8C62F, 0xD596CFB0, 0x771D6E13, 0x7C0162C0,
    0xCBD5B26E, 0xE624C062, 0xE885EF16, 0x110AD1D2, 0x91E9231C, 0x17BEC168,
    0x4CF871D0, // phone
    0xD9D0E1C0, // jump (Space)
    0x65D24C98, // vehicle handbrake (Space)

};
static unsigned phoneActions() {
  constexpr unsigned bitsByRow[] = {256, 512, 32, 64, 128, 16};
  unsigned result = 0;
  for (unsigned row = 0; row < 6; row++) {
    for (unsigned family = 0; family < 3; family++) {
      uint32_t down = 0;
      if (query(0x6A8DA5B50C5DE432ULL, {0, actions[row * 3 + family]}, down) &&
          down) {
        result |= bitsByRow[row];
        break;
      }
    }
  }
  return result;
}
static void shield(unsigned input = 0) {
  for (auto h : actions)
    call(disable, {0, h, 0});
  if ((layout & 255) == 'V' || (input >> 25) == 'V')
    call(disable, {0, 0x7F8D09B8, 0});
  if ((input & (1u << 13)) ||
      ((input & 1) && boundPad(input & 8) == XINPUT_GAMEPAD_Y)) {
    call(disable, {0, 0xFEFAB9B4, 0});
    call(disable, {0, 0xCEFD9220, 0});
  }
}
static void close_app() {
  if (!active)
    return;
  active = false;
  pendingLaunch = false;

  retire();
  tail = 3;
  releaseTicks = 0;
  ui.phone_overlay_set(ui.ctx, tile, 0, nullptr);

  mute_all();
  note("[Flappy R15] returned phone controls");
}

static void tick(void *, double) {
  std::lock_guard<std::mutex> lock(guard);
  if (!app)
    return;
  reap();
  if (!active && display.own)
    display.release();
  if (!icon) {
    uint32_t w, h;
    auto p = app_icon(app, &w, &h);
    if (ui.picture_rgba(ui.ctx, "flappy_bird_icon", w, h, p, size_t(w) * h * 4,
                        &icon) != VISE_OK ||
        !icon) {
      icon = 0;
      return;
    }
  }
  if (!tile) {
    uint32_t id = 0;
    auto r = ui.phone_app_add(ui.ctx, "flappy_bird", "Flappy Bird", icon, &id);
    if ((r == VISE_OK || r == VISE_ERR_UNAVAILABLE) && id)
      tile = id;
    if (!tile)
      return;
  }
  int32_t open = 0;
  if (ui.phone_is_open(ui.ctx, &open) != VISE_OK || !open) {
    close_app();
    pendingLaunch = false;
    tail = 0;
    return;
  }
  uint32_t id = 0;
  ui.phone_app_poll(ui.ctx, tile, &id);
  layout = app_bindings(app);
  if (tail) {
    shield();
    if (++releaseTicks > 60) {
      tail = 0;
      return;
    }
    if (!phoneFocused() || !(keys(true) & ~8u))
      --tail;
    return;
  }
  bool restart = false;
  if (!active && id == tile) {
    pendingLaunch = true;
    deadline = GetTickCount64() + 1500;
  }
  if (!active && pendingLaunch) {
    if (GetTickCount64() >= deadline) {
      pendingLaunch = false;
      note("[Flappy R15] no ready handset before launch deadline");
      return;
    }
    if (display.own)
      return;
    Entity e = handset();
    if (!e)
      return;
    for (const auto &old : retiring)
      if (old.own &&
          ((old.phone == e && old.sent) || old.settle > GetTickCount64()))
        return;
    pendingLaunch = false;
    if (!atlas &&
        ui.picture_rgba(ui.ctx, atlasName, 2048, 2048, phone_atlas(app),
                        16777216, &atlas) != VISE_OK) {
      atlas = 0;
      note("[Flappy R15] atlas upload refused");
      return;
    }
    if (!display.prepare(e))
      return;
    if (ui.phone_overlay_set(ui.ctx, tile, 1, "Flappy Bird") != VISE_OK) {
      display.release();
      return;
    }
    active = true;
    restart = true;
  }
  if (!active)
    return;
  if (ui.phone_screen_state) {
    vise_gameui_phone_state_v1 s{};
    s.size = sizeof s;
    if (ui.phone_screen_state(ui.ctx, &s) == VISE_OK &&
        s.overlay_token != tile) {
      close_app();
      return;
    }
  }
  if ((!restart && !(handset() == display.phone)) || !display.advance()) {
    close_app();
    return;
  }
  layout = app_bindings(app);
  const bool focus = phoneFocused();
  const unsigned device = focus ? keys(true) : 0;
  const unsigned game = focus ? phoneActions() : 0;
  unsigned input = device | game;
  // If the runner reports only its native accept action, use it for flap too.
  if ((game & 128) && !(device & 128) && !(device & 8) && !(layout >> 48))
    input |= 1;
  static unsigned seen = 0, prev = 0;
  if (restart) {
    seen = 0;
    prev = input;
  }
  const unsigned edge = input & ~prev & 0x3f1;
  prev = input;
  if (restart || display.frames == 60 || display.frames == 300 ||
      (edge && seen < 8)) {
    char msg[192];
    std::snprintf(msg, sizeof msg,
                  "[Flappy R15] frame=%u foreground=%d view=%d SDL=%d "
                  "select=%d flap=%d back=%d nav=%d device=%u game=%u",
                  display.frames, focused(), inView && inView(),
                  sdlFocus && sdlFocus(), !!(input & 128), !!(input & 1),
                  !!(input & 16), !!(input & 0x360), device & 0x3ff, game);
    note(msg);
    if (edge)
      ++seen;
  }
  shield(input);
  if (!app_step(app, input, restart)) {
    close_app();
    return;
  }
  if (!draw(display.own)) {
    note("[Flappy R15] drawing failed");
    close_app();
    return;
  }
  if (display.frames < UINT32_MAX)
    ++display.frames;
}
extern "C" int bridge_init(const vise_host_api_v1 *host,
                           vise_plugin_info_v1 *info) {
  if (!info || !vise_host_compatible(host) || !host->register_tick ||
      !host->unregister_tick || !host->invoke_native)
    return VISE_ERR_ABI_MISMATCH;
  *info = {sizeof(*info),       VISE_ABI_MAJOR, VISE_ABI_MINOR,
           {"Flappy Bird", 11}, {"0.15.0", 6},  {"Private port", 12}};
  auto core = GetModuleHandleW(L"vise_core.dll");
  auto vh = GetModuleHandleW(L"ViceHook.dll");
  auto get = sym<int (*)(void *, uint32_t)>(core, "vise_core_get_gameui_api");
  liveKey = sym<decltype(liveKey)>(vh, "keyIsDown");
  livePad = sym<decltype(livePad)>(vh, "getPadState");
  inView = sym<decltype(inView)>(vh, "gameInView");
  rawState = sym<decltype(rawState)>(GetModuleHandleW(L"xinput1_4.dll"),
                                     "vise_xinput_get_raw_state");
  auto sdl = GetModuleHandleW(L"SDL3.dll");
  sdlKeyboard = sym<decltype(sdlKeyboard)>(sdl, "SDL_GetKeyboardState");
  sdlFocus = sym<decltype(sdlFocus)>(sdl, "SDL_GetKeyboardFocus");
  ui = {};
  if (!get || !get(&ui, sizeof ui) || ui.version != 1 || !ui.phone_app_add ||
      !ui.phone_app_poll || !ui.phone_is_open || !ui.picture_rgba ||
      !ui.phone_overlay_set)
    return VISE_ERR_UNAVAILABLE;
  api = host;
  app = app_new();
  if (!app)
    return VISE_ERR_UNAVAILABLE;
  pendingLaunch = false;
  tail = 0;

  auto r = host->register_tick(host->ctx, tick, nullptr, &tick_id);
  if (r != VISE_OK) {
    app_free(app);
    app = nullptr;
    return r;
  }
  note("[Flappy R15] phone renderer initialized");
  return VISE_OK;
}
extern "C" void bridge_stop(const vise_host_api_v1 *host) {

  host->unregister_tick(host->ctx, tick_id);
  std::lock_guard<std::mutex> lock(guard);
  dualSense.stop();
  if (!app)
    return;
  close_app();
  reap(true);
  if (display.own)
    display.release(true);
  if (tile && ui.phone_app_remove)
    ui.phone_app_remove(ui.ctx, tile);
  if (ui.picture_release) {
    if (icon)
      ui.picture_release(ui.ctx, icon);

    if (atlas)
      ui.picture_release(ui.ctx, atlas);
  }
  tile = 0;
  icon = atlas = 0;

  audio_close();
  app_free(app);
  app = nullptr;
}

static LRESULT CALLBACK wnd(HWND w, UINT m, WPARAM a, LPARAM b) {
  if (m == WM_LBUTTONDOWN) {
    RECT r{};
    GetClientRect(w, &r);
    if (r.right && r.bottom) {
      int x = LOWORD(b) * 288 / r.right, y = HIWORD(b) * 512 / r.bottom;
      if ((layout >> 48) & 1) {
        if (x >= 30 && x < 258 && y >= 94 && y < 386)
          click = ((y - 90) << 16) | (x < 193 ? 1 << 24 : 0);
      } else if (y >= 340 && y <= 404)
        click = (x >= 144 ? 1 : 10) << 16;
    }
  }
  if (m == WM_DESTROY) {
    PostQuitMessage(0);
    return 0;
  }
  return DefWindowProcW(w, m, a, b);
}
extern "C" void desktop() {
  SetProcessDPIAware();
  auto inst = GetModuleHandleW(nullptr);
  WNDCLASSW wc{};
  wc.lpfnWndProc = wnd;
  wc.hInstance = inst;
  wc.lpszClassName = L"FlappyBirdPrivate";
  wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
  RegisterClassW(&wc);
  RECT work{};
  SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
  int h = std::min(1024, int(work.bottom - work.top) - 90);
  h -= h % 16;
  int w = h * 9 / 16;
  RECT box{0, 0, w, h};
  DWORD style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
  AdjustWindowRect(&box, style, FALSE);
  auto window =
      CreateWindowW(wc.lpszClassName, L"Flappy Bird", style | WS_VISIBLE,
                    CW_USEDEFAULT, CW_USEDEFAULT, box.right - box.left,
                    box.bottom - box.top, nullptr, nullptr, inst, nullptr);
  if (!window)
    return;
  auto co = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
  timeBeginPeriod(1);
  auto a = app_new();
  if (!a) {
    DestroyWindow(window);
    MessageBoxW(nullptr, L"Run BuildLocal with your APK first.",
                L"Local assets missing", MB_OK);
    timeEndPeriod(1);
    if (SUCCEEDED(co))
      CoUninitialize();
    return;
  }
  BITMAPINFO bmi{};
  auto &b = bmi.bmiHeader;
  b.biSize = sizeof b;
  b.biWidth = 288;
  b.biHeight = -512;
  b.biPlanes = 1;
  b.biBitCount = 32;
  auto dc = GetDC(window);
  MSG msg{};
  bool done = false;
  LARGE_INTEGER freq{}, prev{}, now{};
  QueryPerformanceFrequency(&freq);
  while (!done) {
    while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
      if (msg.message == WM_QUIT)
        done = true;
      TranslateMessage(&msg);
      DispatchMessageW(&msg);
    }
    if (done)
      break;
    QueryPerformanceCounter(&now);
    if (now.QuadPart - prev.QuadPart < freq.QuadPart / 120) {
      Sleep(1);
      continue;
    }
    prev = now;
    layout = app_bindings(a);
    auto p = app_step(a, focused() ? (keys() | click) : 0, 0);
    click = 0;
    if (!p)
      break;
    if (IsIconic(window)) {
      Sleep(25);
      continue;
    }
    for (size_t i = 0; i < sizeof pixels; i += 4) {
      pixels[i] = p[i + 2];
      pixels[i + 1] = p[i + 1];
      pixels[i + 2] = p[i];
      pixels[i + 3] = 255;
    }
    StretchDIBits(dc, 0, 0, w, h, 0, 0, 288, 512, pixels, &bmi, DIB_RGB_COLORS,
                  SRCCOPY);
  }
  ReleaseDC(window, dc);
  if (IsWindow(window))
    DestroyWindow(window);
  dualSense.stop();
  app_free(a);
  audio_close();
  timeEndPeriod(1);
  if (SUCCEEDED(co))
    CoUninitialize();
}

extern "C" const uint8_t *local_resource(uint16_t id, uint32_t *size) {
  HMODULE module = nullptr;
  if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                              GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                          reinterpret_cast<LPCWSTR>(&local_resource), &module))
    return nullptr;
  auto info = FindResourceW(module, MAKEINTRESOURCEW(id), MAKEINTRESOURCEW(10));
  if (!info)
    return nullptr;
  *size = SizeofResource(module, info);
  return static_cast<const uint8_t *>(LockResource(LoadResource(module, info)));
}
