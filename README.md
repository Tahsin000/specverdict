<p align="center">
  <img src="docs/images/cover.png" alt="SpecVerdict: check a used laptop before you pay. Scan the hardware, test it by hand and get a clear verdict, straight from a USB drive." width="100%">
</p>

# SpecVerdict

SpecVerdict is a portable Windows tool for checking a used or refurbished laptop before you buy it. It reads the hardware, guides you through hands-on tests and gives one verdict: **Recommended**, **Negotiate** or **Avoid**. There is nothing to install.

<p>
  <a href="https://github.com/Tahsin000/specverdict/raw/main/download/SpecVerdict.exe"><img src="docs/images/download.svg" alt="Download SpecVerdict.exe (beta)" height="38"></a>
</p>

Beta version. One file, about 4 MB, for 64-bit Windows 10 and 11.

[Features](#features) | [How to use it](#how-to-use-it) | [How the verdict works](#how-the-verdict-works) | [Limits](#what-it-cannot-tell-you) | [Privacy](#what-it-leaves-behind) | [Download](#download) | [Build](#build-from-source)

## Features

The screenshots show made-up readings for a sample laptop.

### Overview & Verdict

A score, a verdict and the reasons behind it. Problems come first, and **Raise with the seller** tells you what to bring up when you talk about the price.

![Overview page: score 79 of 100, verdict Negotiate the price, with warnings for battery health and the keyboard](docs/images/overview.png)

### Hardware Specs

Everything Windows can tell about the laptop, on one page:

- **System:** model, serial number, BIOS, processor, memory modules and slots
- **Battery:** original capacity, capacity now and charge cycles
- **Storage:** drive type, size, health, wear, powered-on hours and temperature
- **Screens and graphics:** size, resolution, graphics chip and driver
- **Security:** TPM, Secure Boot, Windows activation and BitLocker
- **Company control:** signs that an employer or school still manages the laptop and could lock it
- **Devices:** network, camera, audio, fingerprint reader and anything Windows reports as faulty

If a reading is missing, the page says why.

![Hardware Specs page with cards for system, processor, memory, battery, storage and graphics](docs/images/specs.png)

### Interactive Tests

Eleven tests for what a scan cannot see. Mark each one as **Pass** or **Issue found** and add a note. The verdict updates right away.

| Test | What you do |
| --- | --- |
| Screen | Look for dead pixels and patches on full-screen colors |
| Keyboard | Press every key and watch it light up |
| Touchpad | Cover the whole area, click and scroll |
| Speakers | Play left, right, both and a low to high sweep |
| Microphone | Record five seconds and play them back |
| Webcam | Check the live picture |
| Ports, charging, hinges, body, wireless | Follow a short checklist |

![Interactive Tests page: the keyboard test with 37 of 76 keys lit up](docs/images/tests.png)

### Reports & Export

Save the full inspection as an HTML or JSON file, or print it to PDF. Reports go beside the program on your USB drive, or into a folder you pick.

![Reports page with buttons to save HTML, save JSON and print, and a saved report](docs/images/reports.png)

<details>
<summary><b>See an exported report</b></summary>
<br>

![Exported HTML report with verdict, notes for the seller and the list of checks](docs/images/report.png)

</details>

<details>
<summary><b>See the light theme</b></summary>
<br>

The light theme is easier to read in a bright shop. This sample laptop has a worn-out battery and is still registered to a company, so the verdict is Avoid.

![Overview page in the light theme: score 39 of 100, verdict Avoid](docs/images/light.png)

</details>

## How to use it

1. [Download](#download) `SpecVerdict.exe` and copy it to a USB drive.
2. Run it on the laptop. The scan starts by itself.
3. For drive wear, hours and temperature, choose **Restart as Administrator** before you start the tests. Restarting clears test results.
4. Work through **Interactive Tests**, then read **Overview & Verdict**.
5. Save a report under **Reports & Export**.

## How the verdict works

| Verdict | When | Highest score |
| --- | --- | --- |
| **Recommended** | Every check has an answer, with no warnings | 100 |
| **Negotiate** | At least one warning, such as battery health from 60 to 79%, a hard disk as system drive, under 8 GB of memory, or a fault you found | 79 |
| **Avoid** | At least one critical result: a failing drive, battery health under 60%, SSD wear of 90% or more, or a laptop still controlled by a company | 39 |

A reading that Windows does not provide counts as not checked, never as a pass. The verdict stays provisional until every check has an answer. Until then, a laptop without faults shows "No faults found so far". The score covers only the checks that have an answer.

The rules are in [`src-tauri/src/verdict.rs`](src-tauri/src/verdict.rs).

## What it cannot tell you

- **A BIOS password.** Restart the laptop and open the BIOS setup to check.
- **Whether the laptop is reported stolen.** Check the serial number with the seller and the manufacturer.
- **Company registration on a laptop that was just reset.** Windows Autopilot can stay hidden until setup runs online, so go through setup with internet access if you can.
- **Exact battery wear.** The laptop reports these numbers itself, and some batteries report them badly.

## What it leaves behind

SpecVerdict installs nothing, writes no settings of its own and does not upload your readings. Reports are saved only when you ask for them.

WebView2 needs a working folder, so the program creates `SpecVerdict-<number>` in the Windows temp folder and deletes it on exit. After a crash, the next start on the same laptop removes it. Windows keeps its own normal records of programs that ran.

## Download

**[Download SpecVerdict.exe (beta)](https://github.com/Tahsin000/specverdict/raw/main/download/SpecVerdict.exe)**, about 4 MB

> **This is a beta version.** Battery readings and Administrator mode still need testing on real laptops. If a reading looks wrong, please [open an issue](https://github.com/Tahsin000/specverdict/issues) with the laptop model.

The file is also in the [`download`](download) folder of this repository.

- **Requirements:** 64-bit Windows 10 or 11 and the Microsoft Edge WebView2 Runtime. Windows 11 includes it. If it is missing, SpecVerdict says so and stops.
- **SmartScreen:** the program is not code-signed, so Windows may show a warning on first start. To continue, choose **More info**, then **Run anyway**.

## Build from source

Needs Node.js, Rust (MSVC toolchain) and the Visual Studio C++ Build Tools.

```
npm install
npm run release
```

The finished program is copied to `download/SpecVerdict.exe`. If the linker is not found, run the commands in the "x64 Native Tools Command Prompt for VS 2022".

For development, use `npm run tauri dev`. Run the Rust tests with `cargo test` in `src-tauri`.

Built with [Tauri 2](https://tauri.app), Rust, React and Tailwind CSS.
