# Grand Theft Flappy

Play Flappy Bird on the **GTA VI phone** or as a **standalone Windows game**. The offline builder uses your own Flappy Bird 1.3 APK. No APK or game assets are included.

**[Download the Windows builder](https://github.com/Grill-Cheese/Grand-Theft-Flappy/releases/latest/download/Grand-Theft-Flappy-Windows-x64.zip)** Â· Windows 10/11 x64

## Get started

1. Extract the ZIP and run `Start.cmd`.
2. Drag your APK into the window and press Enter. For automatic detection, put it beside `Start.cmd` before launching.
3. Choose **1** for the GTA mod, **2** for PC or **3** for both. Open the new folder under `Private builds`.

**GTA VI** Â· Install [VISE](https://github.com/letilav0/VISE) with ViceHook. With GTA closed, copy only `FlappyBird.asi` into the game's `plugins` folder. Launch GTA and select Flappy Bird on the phone.

**Standalone PC** Â· Run `FlappyBird.exe`. No GTA or VISE required.

## Controls

| Action | Keyboard | Xbox controller |
| --- | --- | --- |
| Play / flap | Space | X |
| Open / close settings | V | Y |
| Volume up / down | â†‘ / â†“ | RB / LB |
| Back / exit | Backspace | B |

On the title or results screen, press **Right** and confirm with **Space / X** to open the gear. On PC you can also click it.

Use the arrows, D-pad or left stick to move up/down and adjust left/right. Confirm with Space / X. Choose **Done** to go back. Backspace / B exits the phone app.

- **Color** on the GTA phone defaults to boosted saturation and contrast. Choose **ORIG** for the original palette.
- **Keyboard** and **Gamepad** let you remap flap, volume and menu separately for PC and GTA. WASD stays available for driving. Controller remapping is still in testing.

<details>
<summary>APK compatibility, saves and building from source</summary>

Use an unmodified APK you have permission to use. The builder checks **Flappy Bird 1.3 (version code 4, min API 8)**, 915,558 bytes, against this SHA-256 hash.

```text
a3e6958ce2100966f4e207778e4cdbe72788214148c7f4bfd042ba365498deb3
```

The unsigned builder reads the artwork, sprite layout and five sounds locally. It never runs Android code or installs files for you. Keep generated builds private because they contain those assets.

- Target setup â€” GTA VI 1.0.2.1, VISE 0.9.1 and ViceHook 0.20.
- Both versions save volume and high score in `%LOCALAPPDATA%\FlappyBirdVISE\settings.txt`.
- To uninstall the mod, close GTA and remove `FlappyBird.asi`.
- To compile the builder, install Rust stable (x64 MSVC) and Visual Studio C++ Build Tools with the Windows SDK. Run `Rebuild.cmd`. Cargo may download dependencies. No APK is needed for this step.

This unofficial port was developed by examining the original game. [Palmshift](https://github.com/Piixell/Palmshift/blob/main/docs/renderer.md) and [phone-kit](https://github.com/dazacode/phone-kit) informed the handset renderer. See [third-party notices](THIRD-PARTY.txt) and the [VISE SDK license](sdk/LICENSE).

</details>
