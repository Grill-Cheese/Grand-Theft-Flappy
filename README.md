# Grand Theft Flappy

Play Flappy Bird on the **GTA VI phone** or as a **standalone Windows game**. Both run natively on PC. The offline builder uses your own Flappy Bird 1.3 APK.

**[Download the Windows builder](https://github.com/Grill-Cheese/Grand-Theft-Flappy/releases/latest/download/Grand-Theft-Flappy-Windows-x64.zip)** · Windows 10/11 x64 · R15

<p align="center">
  <img src="docs/screenshots/gta-title.png" height="290" alt="Flappy Bird on the GTA VI phone with Play selected">
  <img src="docs/screenshots/gta-settings.png" height="290" alt="Phone settings with volume at 20 and brightness at 55">
  <img src="docs/screenshots/gta-results.png" height="290" alt="GTA VI phone results screen with the settings gear beside Play">
</p>

**R15 fixes a phone input issue on VIctoryBogdy.** If the app opened but ignored Play, navigation or Back, rebuild the mod and replace the old plugin.

## Get started

1. Extract the ZIP and run `Start.cmd`.
2. Drag your APK into the prompt and press Enter, or put it beside `Start.cmd` before launching.
3. Choose **1** for GTA, **2** for Windows or **3** for both. Open the newest folder under `Private builds`.

**GTA VI** · Install [VISE](https://github.com/letilav0/VISE) with ViceHook. Close GTA, copy `FlappyBird.asi` into the game's `plugins` folder, then launch GTA and select Flappy Bird on the phone.

**Standalone Windows** · Run `FlappyBird.exe`. No GTA or VISE required.

**Updating?** Build again and replace your old ASI or EXE. Your best score, volume and flap bindings carry over.

## Settings and controls

**PS5 DualSense** · Connect over Bluetooth or USB. **Cross** plays and confirms. **Circle** goes back. For touchpad flaps, open **Settings → Gamepad → Flap** and press Right once from Cross to select **Touch**. Tap the surface to flap, or click it if taps are unavailable. DualSense takes priority when connected. Xbox and PlayStation bindings save separately.

Flap with **Space**, **Xbox X** or **PS5 Cross** by default. On the title or results screen, press **Right** to move the pulsing gold bar to the gear, then **Space / X / Cross** to open Settings. On Windows you can also click the gear.

- **Keyboard / Gamepad** · Select **Flap**, release the button, then press the new key or button. You can also cycle gamepad buttons with Left / Right. WASD stays free for GTA.
- **Bird Color** · Keep Random for the original colors, pick one of 24 hues with a live preview, or try Rainbow with Fade, Pulse or Flash.
- **Volume** · A quieter default of 20 and five-point steps give you finer control at low levels.
- **Bright** · Dim the GTA phone app from 100% to 30% while keeping the enhanced colors.

Use the arrow keys, D-pad or left stick to navigate and adjust. Select **Done** to return. **Backspace / B / Circle** cancels a rebind or exits the phone app.

### Standalone Windows

<p align="center">
  <img src="docs/screenshots/windows-settings.png" width="27%" alt="Standalone settings menu">
  <img src="docs/screenshots/windows-hue.png" width="27%" alt="Custom bird with a 24-color hue picker">
  <img src="docs/screenshots/windows-rainbow.png" width="27%" alt="Rainbow bird with Fade selected">
</p>

<details>
<summary>APK compatibility, saves and building from source</summary>

Use an unmodified APK you have permission to use. The builder checks **Flappy Bird 1.3 (version code 4, min API 8)**, 915,558 bytes, against this SHA-256 hash.

```text
a3e6958ce2100966f4e207778e4cdbe72788214148c7f4bfd042ba365498deb3
```

The download contains no APK or extracted game assets. The unsigned builder reads the artwork, sprite layout and five sounds locally. It never runs Android code or installs files for you. Keep generated builds private because they contain those assets.

- R15 was tested on VIctoryBogdy 3.2.0 with VISE 1.1.0 and ViceHook 0.34.0.
- Both versions save volume and high score in `%LOCALAPPDATA%\FlappyBirdVISE\settings.txt`. Other preferences are separate for each version.
- To uninstall the mod, close GTA and remove `FlappyBird.asi`.
- To compile the builder, install Rust stable (x64 MSVC) and Visual Studio C++ Build Tools with the Windows SDK. Run `Rebuild.cmd`. Cargo may download dependencies. No APK is needed for this step.

This unofficial port was developed by examining the original game. [Palmshift](https://github.com/Piixell/Palmshift/blob/main/docs/renderer.md) and [phone-kit](https://github.com/dazacode/phone-kit) informed the handset renderer. See [third-party notices](THIRD-PARTY.txt) and the [VISE SDK license](sdk/LICENSE).

</details>
