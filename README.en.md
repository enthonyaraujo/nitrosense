# NitroSense

[Português do Brasil](README.md) · **English**

NitroSense is an independent project for Acer Nitro laptops running Windows x64. Monitor temperatures, adjust fan speeds, and select a performance mode using the graphical interface (GUI), interactive terminal dashboard (TUI), or command line (CLI).

Available controls depend on the laptop model and BIOS. The Rust backend uses WMI/ACPI and works without Acer’s official NitroSense app or services.

![NitroSense charcoal and orange dashboard with simulated data](docs/screenshots/gui-en.png)

[Download 0.5.0](https://github.com/enthonyaraujo/nitrosense/releases/tag/v0.5.0). In the development build, choose English or Brazilian Portuguese in the graphical installer. Both the GUI and TUI use this setting. To change it, run setup again and select **Update or reinstall**.

The **NitroSense** shortcut opens the GUI. Setup migrates the previous TUI shortcut on upgrade. Run `nitrosense` to open the terminal interface. `nitrosense tui` also works.

For portable use, extract the entire ZIP and open `NitroSense-GUI\bin\nitrosense-gui.exe`. See the [GUI guide in Portuguese](docs/gui.md).

## Terminal interface

![ANV15-51 dashboard in Windows Terminal showing temperatures, fan speeds and Balanced mode](docs/screenshots/dashboard.png)

<details>
<summary>View battery, keyboard backlight and USB charging settings</summary>

Press <kbd>Tab</kbd> to switch between the performance dashboard and device settings.

![Device settings with an 80% charge limit, a 30-second backlight timeout and power-off USB charging disabled](docs/screenshots/devices.png)

</details>

## Compatibility and setup

### Supported models and hardware tests

Version 0.5.0 for Windows x64 offers hardware controls on four Nitro V 15 models. Each feature depends on hardware and firmware checks.

| Model | Board and BIOS | Support | Tested on hardware |
|---|---|---|---|
| **ANV15-51** | Sportage_RTH, V1.60 | Full | ✅ [RTX 3050 Laptop 6 GB](docs/testes-fisicos-0.4.0.md) |
| ANV15-51 | Sportage_RTH, other V1.xx and V2.xx revisions | Experimental | Pending |
| ANV15-41 | V1.xx or V2.xx | Experimental | Pending |
| ANV15-42 | V1.xx or V2.xx | Experimental | Pending |
| ANV15-52 | V1.xx or V2.xx | Experimental | Pending |
| Other 56 [catalog models](docs/nitrosense-models.csv) | — | Inventory only | — |

### Check compatibility and install

- Use `nitrosense detect --json` to inspect hardware identity, PCI IDs, WMI instances and signatures. A `match` in `interfaceEvidence` confirms expected methods only. Firmware command semantics require independent testing. If `issues` reports restricted access, retry in an elevated terminal. See the [model investigation (Portuguese)](docs/compatibilidade-nitrosense.md).
- Performance requires AC, an NVIDIA driver with NVML and one of the 12 documented PCI combinations. Only the RTX 3050 Laptop 6 GB (25AC/171E1025) has been tested on hardware. Other combinations are experimental.
- Run `dist\NitroSense-Setup.exe` or use `dist\nitrosense.exe` directly. Use an administrator terminal for hardware commands. The dashboard and login shortcut may request Windows administrator approval.
- Per-user installation keeps the existing `%APPDATA%\npm\nitrosense.exe` path for compatibility. Close the dashboard before upgrading or uninstalling. Setup stops the power monitor automatically and restarts it after an upgrade if it was running. Removal keeps saved preferences.
- When available, a summary of the Acer scenarios is imported once into `%LOCALAPPDATA%\NitroSense-CLI\preferences\profiles.json`. Portable users should run `nitrosense profiles` before removing the Acer app. The active scenario is a snapshot. Use `status` for live settings.

## Experimental Nitro V 15 controls

In an administrator terminal run `nitrosense detect --json` for metadata and `nitrosense v15-check --json` for a read-only firmware check. The latter reports the control profile, mode mask, temperatures, RPM and basic options for the current power source.

With `v15-basic`, use `status`, `rpm`, `hardware`, `mode quiet` or `mode performance` (AC), `mode balanced`, `mode eco` (battery), `fan auto`, `fan max` or `fan custom`. Every operation repeats the checks. Avoid running multiple controllers concurrently.

In the GUI's **Manual** mode, CPU and GPU have independent **Auto** buttons. Turning one off applies that slider's target. In the CLI, `nitrosense fan custom 4000 auto` adjusts only the CPU and `nitrosense fan custom auto 5000` adjusts only the GPU. Firmware controls the automatic channel. Mixed modes were tested on the ANV15-51 with BIOS V1.60.

When both fans report positive RPM, `basicFans` includes `custom` and the dashboard enables **7** (CPU) and **8** (GPU). Press **A** to toggle Auto for the selected fan. In Manual, **←/→** apply each change. Use `nitrosense fan custom 4000 5000` for 4,000 CPU and 5,000 GPU RPM or `nitrosense fan custom 4000` for both. Targets are approximate, from 1,000 to 8,000 in steps of 1,000. Check `rpm`, `percent` and `withinTolerance` with `--json`. There is no continuous regulation. Run `nitrosense fan auto` to exit manual mode.

V15 saves mode and fans separately for **AC and battery**, scoped to the model and BIOS revision. On source changes and resume, the monitor checks the hardware and restores the active source's preferences. Manual fans use the confirmed percentages. Configure both sources again after a BIOS update.

For example, run `nitrosense mode performance` on AC and `nitrosense mode eco` on battery. Check both profiles with `nitrosense persist status`. Unplugging clears managed GPU offsets. Reconnecting restores Performance only if saved for AC and the GPU checks pass.

Press **Tab** in the dashboard or run `nitrosense settings --json` to check each setting. Use `battery-limit` for the 80% charge cap, `backlight-timeout` for the 30-second keyboard timeout and `usb-charging` for power-off USB charging. Append `on` or `off` to change a setting, for example `nitrosense battery-limit on`.

Each option depends on its firmware interfaces and readings. The timeout requires a recognized single-zone keyboard. The CLI preserves brightness and the USB cutoff. In `v15-check --json`, see `deviceSettings`. An `error` indicates an unavailable setting and `writable: false` means read only. Other options remain independent. Additional variants still need physical testing.

In `v15-check --json`, compare `performanceTarget` (Acer target) with `gpuOffsetMHz` and `gpuMemoryOffsetMHz` (P0 readings). Check the driver and limits if `gpuError` appears. Use Setup to upgrade if an older power monitor is running.

## Full profile usage

~~~powershell
nitrosense models
nitrosense detect
nitrosense detect --json
nitrosense
nitrosense status --json
nitrosense hardware
nitrosense rpm
nitrosense profiles
nitrosense settings
nitrosense mode quiet|balanced|performance|eco
nitrosense fan auto|max
nitrosense fan custom 4000 5000
nitrosense battery-limit [on|off]
nitrosense backlight-timeout [on|off]
nitrosense usb-charging [on|off]
nitrosense power status|start|stop
nitrosense persist status|enable|disable|save|apply
nitrosense startup status|disable|restore
nitrosense --help
~~~

Choose one alternative at each `|`. Omit `on` or `off` to read a setting. All hardware commands use the native backend. The compatibility form `mode performance --wmi` applies a profile without saving a preference.

In the dashboard, press **Tab** to switch pages, **↑/↓** or **J/K** to select and **Enter** to apply. **R** refreshes, **W** checks the firmware and **Q** or **Esc** quits. Minimum terminal size is 60 × 20.

For custom fan control, select **7** (CPU) or **8** (GPU) and press **A** to switch between Auto and Manual. Manual applies the displayed target immediately. **←/→** adjust it in 1,000 RPM steps without changing the other fan. One command-line value sets both. The 1,000–8,000 RPM targets are approximate. Firmware accepts percentages. The CLI requires two positive RPM readings, uses a 30% floor and makes up to three adjustments. Confirmed percentages stay active even if the error exceeds 250 RPM. There is no continuous regulation.

## Power and performance

Use quiet, balanced or performance on AC, and balanced or eco on battery. **Performance sets the P0 graphics offset to +100 MHz**. It leaves VRAM untouched on zero-memory profiles or applies +200 MHz according to model and PCI subsystem. Leaving Performance clears managed offsets. Avoid running a second overclock or fan controller concurrently.

Applying a mode, fans or saved preferences starts one background instance of `nitrosense.exe` in the interactive session. It waits for Windows power and resume notifications. It restores separate AC and battery preferences and removes the managed GPU adjustment when unplugged. An incompatible profile falls back to balanced if no alternative is saved. `power status` shows the last event result. Use `power stop` to exit and clear the managed offset. Avoid force-stopping the worker.

Use `persist save` to snapshot the current mode and fans and `persist apply` to restore the active source. Login restore is selected by default for new installations. Updates preserve your previous choice. To enable it later, run `persist enable`. Windows may request administrator approval. `persist disable` removes the shortcut and keeps preferences. The legacy `startup` commands manage only Acer GUI startup tasks.

Setup uses `nitrosense-login.exe` to restore preferences without opening a console. The launcher exits after the call. The `nitrosense.exe --power-worker` process stays in the background waiting for Windows events. For portable use, keep both executables together and run `nitrosense persist enable` to update the shortcut. Without the launcher, the original shortcut may briefly display a window.

## Build and verify

For a clean build with Rust targeting `x86_64-pc-windows-gnu`, check that the MinGW-w64 tools, including `dlltool.exe` and the assembler `as.exe`, are on `PATH`. The prebuilt installer does not require them. See the [0.4.0 audit results in Portuguese](docs/auditoria-0.4.0.md).

To build the installer, prepare the [GTK4 UCRT64 environment](docs/gui.md).

~~~powershell
cargo test --locked
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\install.ps1 -BuildSetup -GtkRoot C:\msys64\ucrt64
~~~

The build verifies the installer in a temporary profile. See the [0.4.0 hardware tests](docs/testes-fisicos-0.4.0.md) and the [original ANV15-51 investigation](docs/investigacao-anv15-51.md), both in Portuguese.
