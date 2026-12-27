# SpecVerdict

Portable Windows tool for checking a used laptop before you buy it. It reads the hardware, guides you through hands-on tests and gives a verdict: Recommended, Negotiate or Avoid.

## Use it

1. Copy `SpecVerdict.exe` to a USB drive.
2. Run it on the laptop. The scan starts by itself.
3. For drive wear, hours and temperature, choose **Restart as Administrator** before you start the tests. Restarting clears test results.
4. Work through **Interactive Tests**, then read **Overview & Verdict**.
5. Save an HTML or JSON report, or print to PDF, under **Reports & Export**. Reports go beside the program unless you pick another folder.

Needs 64-bit Windows 10 or 11 and the Microsoft Edge WebView2 Runtime. Windows 11 includes it. If it is missing, SpecVerdict says so and stops.

The program is not code-signed, so Windows SmartScreen may show a warning on first start.

## How the verdict works

- Any critical result means **Avoid**: a failing drive, battery health under 60%, SSD wear of 90% or more, or a laptop still controlled by a company.
- Any warning means **Negotiate**: for example battery health from 60 to 79%, a hard disk as system drive, under 8 GB of memory, or a fault you found in a test.
- Otherwise the laptop is **Recommended**.
- A reading that Windows does not provide counts as not checked, never as a pass. The verdict is marked provisional until every check has an answer, and until then a laptop without faults shows "No faults found so far".
- The score covers only the checks that have an answer. It is capped at 79 for Negotiate and 39 for Avoid.

The rules are in `src-tauri/src/verdict.rs`.

## What it cannot tell you

- A BIOS password. Restart the laptop and open the BIOS setup to check.
- Whether the laptop is reported stolen. Check the serial number with the seller and the manufacturer.
- Company registration on a laptop that was just reset. Windows Autopilot can stay hidden until setup runs online, so go through setup with internet access if you can.
- Exact battery wear. The laptop reports these numbers itself, and some batteries report them badly.

## What it leaves behind

SpecVerdict installs nothing and writes no settings of its own. WebView2 needs a working folder, so the program creates `SpecVerdict-<number>` in the Windows temp folder and deletes it on exit. After a crash, the next start on the same laptop removes it. Windows keeps its own normal records of programs that ran.

## Build

Needs Node.js, Rust (MSVC toolchain) and the Visual Studio C++ Build Tools.

```
npm install
npm run release
```

If the linker is not found, run these in the "x64 Native Tools Command Prompt for VS 2022".

The result is `src-tauri/target/release/SpecVerdict.exe`. Run the Rust tests with `cargo test` in `src-tauri`, and use `npm run tauri dev` while developing.
