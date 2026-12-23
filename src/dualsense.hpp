#pragma once
#include <windows.h>

#include <atomic>
#include <cfgmgr32.h>
#include <cwchar>
extern "C" {
#include <hidsdi.h>
}
#include <vector>
#include <xinput.h>

namespace ds {
constexpr WORD Touch = 0x400; // unused XInput bit, internal only
enum Transport { None, Simple, USB, Bluetooth };
struct State {
  WORD buttons = 0;
  int x = 0, up = 0;
  Transport mode = None;
};
// DualSense HID input layouts. ID 1 is padded to 78 bytes by Windows
// on Bluetooth. Only USB ID 1 and enhanced BT ID 49 contain contacts.
inline State decode(const BYTE *r, DWORD n) {
  State s;
  if (!n)
    return s;
  if (r[0] == 1 && (n == 10 || n == 78))
    s.mode = Simple;
  else if (r[0] == 1 && n == 64)
    s.mode = USB;
  else if (r[0] == 0x31 && n == 78)
    s.mode = Bluetooth;
  else
    return s;
  auto p = r + (s.mode == Bluetooth ? 2 : 1);
  s.x = (int(p[0]) - 128) * 256;
  s.up = (128 - int(p[1])) * 256;
  auto b = p + (s.mode == Simple ? 4 : 7);
  static constexpr WORD hat[] = {1, 9, 8, 10, 2, 6, 4, 5};
  if ((b[0] & 15) < 8)
    s.buttons = hat[b[0] & 15];
  if (b[0] & 16)
    s.buttons |= XINPUT_GAMEPAD_X;
  if (b[0] & 32)
    s.buttons |= XINPUT_GAMEPAD_A;
  if (b[0] & 64)
    s.buttons |= XINPUT_GAMEPAD_B;
  if (b[0] & 128)
    s.buttons |= XINPUT_GAMEPAD_Y;
  if (b[1] & 1)
    s.buttons |= XINPUT_GAMEPAD_LEFT_SHOULDER;
  if (b[1] & 2)
    s.buttons |= XINPUT_GAMEPAD_RIGHT_SHOULDER;
  if ((b[2] & 2) || (s.mode != Simple && (!(p[32] & 128) || !(p[36] & 128))))
    s.buttons |= Touch;
  return s;
}
inline HANDLE connect(USHORT &featureSize) {
  GUID g;
  HidD_GetHidGuid(&g);
  ULONG size = 0;
  if (CM_Get_Device_Interface_List_SizeW(
          &size, &g, nullptr, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) !=
          CR_SUCCESS ||
      size < 2)
    return INVALID_HANDLE_VALUE;
  std::vector<wchar_t> paths(size);
  if (CM_Get_Device_Interface_ListW(&g, nullptr, paths.data(), size,
                                    CM_GET_DEVICE_INTERFACE_LIST_PRESENT) !=
      CR_SUCCESS)
    return INVALID_HANDLE_VALUE;
  for (auto path = paths.data(); *path; path += wcslen(path) + 1) {
    // Sony's Bluetooth interface can use VID&0002054C instead of VID_054C.
    if (!wcsstr(path, L"054") ||
        (!wcsstr(path, L"0ce6") && !wcsstr(path, L"0CE6") &&
         !wcsstr(path, L"0df2") && !wcsstr(path, L"0DF2")))
      continue;
    HANDLE h =
        CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
                    nullptr, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, nullptr);
    if (h == INVALID_HANDLE_VALUE)
      continue;
    HIDD_ATTRIBUTES a{};
    a.Size = sizeof a;
    PHIDP_PREPARSED_DATA data = nullptr;
    if (HidD_GetAttributes(h, &a) && a.VendorID == 0x054c &&
        (a.ProductID == 0x0ce6 || a.ProductID == 0x0df2) &&
        HidD_GetPreparsedData(h, &data)) {
      HIDP_CAPS caps{};
      auto ok = HidP_GetCaps(data, &caps) == HIDP_STATUS_SUCCESS;
      HidD_FreePreparsedData(data);
      if (ok && caps.UsagePage == 1 && caps.Usage == 5) {
        featureSize = caps.FeatureReportByteLength;
        return h;
      }
    }
    CloseHandle(h);
  }
  return INVALID_HANDLE_VALUE;
}
// The game thread only snapshots state. Never open exclusively, register
// raw input over GTA's window, or send rumble/LED/trigger output.
class Reader {
  HANDLE quit = nullptr, thread = nullptr;
  std::atomic<ULONGLONG> last{0};
  std::atomic<bool> wantTouch{false};
  SRWLOCK lock = SRWLOCK_INIT;
  State current{};
  WORD pressed = 0;
  void publish(State s) {
    AcquireSRWLockExclusive(&lock);
    if (!s.mode)
      pressed = 0;
    else
      pressed |= s.buttons & ~current.buttons;
    current = s;
    ReleaseSRWLockExclusive(&lock);
  }
  bool wanted() {
    const auto tick = last.load();
    return GetTickCount64() - tick < 750;
  }
  void stream(HANDLE h, HANDLE ready, USHORT featureSize) {
    BYTE report[78]{};
    bool requested = false;
    while (wanted() && WaitForSingleObject(quit, 0) == WAIT_TIMEOUT) {
      OVERLAPPED ov{};
      ov.hEvent = ready;
      ResetEvent(ready);
      DWORD n = 0;
      if (!ReadFile(h, report, sizeof report, &n, &ov)) {
        if (GetLastError() != ERROR_IO_PENDING)
          break;
        HANDLE events[] = {quit, ready};
        if (WaitForMultipleObjects(2, events, FALSE, 1000) !=
            WAIT_OBJECT_0 + 1) {
          CancelIoEx(h, &ov);
          GetOverlappedResult(h, &ov, &n, TRUE);
          break;
        }
        if (!GetOverlappedResult(h, &ov, &n, FALSE))
          break;
      }
      auto s = decode(report, n);
      if (!s.mode)
        break;
      publish(s);
      if (s.mode == Simple && wantTouch.load() && !requested) {
        // Reading the calibration feature requests enhanced Bluetooth input.
        // Mechanical clicks remain usable even in simple mode.
        requested = true;
        std::vector<BYTE> calibration(featureSize < 41 ? 41 : featureSize);
        calibration[0] = 5;
        HidD_GetFeature(h, calibration.data(),
                        static_cast<ULONG>(calibration.size()));
      }
    }
    publish({});
  }
  static DWORD WINAPI work(void *p) {
    auto self = static_cast<Reader *>(p);
    auto ready = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    if (!ready)
      return 0;
    do {
      if (self->wanted()) {
        USHORT featureSize = 0;
        HANDLE h = connect(featureSize);
        if (h != INVALID_HANDLE_VALUE) {
          self->stream(h, ready, featureSize);
          CloseHandle(h);
        }
      }
    } while (WaitForSingleObject(self->quit, 600) == WAIT_TIMEOUT);
    CloseHandle(ready);
    return 0;
  }

public:
  State poll(bool touch) {
    last.store(GetTickCount64());
    wantTouch.store(touch);
    if (!thread) {
      if (!quit)
        quit = CreateEventW(nullptr, TRUE, FALSE, nullptr);
      if (quit)
        thread = CreateThread(nullptr, 0, work, this, 0, nullptr);
    }
    AcquireSRWLockExclusive(&lock);
    State s = current;
    s.buttons |= pressed;
    pressed = 0;
    ReleaseSRWLockExclusive(&lock);
    return s;
  }
  void stop() {
    if (quit)
      SetEvent(quit);
    if (thread) {
      WaitForSingleObject(thread, INFINITE);
      CloseHandle(thread);
      thread = nullptr;
    }
    if (quit) {
      CloseHandle(quit);
      quit = nullptr;
    }
    publish({});
  }
};
} // namespace ds
