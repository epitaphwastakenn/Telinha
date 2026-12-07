# Windows 10 screen-capture compatibility

## Problem

SealScreen currently starts both monitor and window capture with
`DrawBorderSettings::WithoutBorder` in `crates/engine/src/capture.rs`.

That setting calls `GraphicsCaptureSession.IsBorderRequired`. Microsoft only
provides this property on Windows build 20348 and newer. Windows 10 22H2 is
build 19045, so `windows-capture` rejects the session before the first frame
with:

> Toggling the capture border is not supported by the Graphics Capture API on this platform.

This failure happens before encoding or WebRTC starts. The receiving client and
Cloudflare path are not involved.

## Required change

In both capture constructors in `crates/engine/src/capture.rs`, replace:

```rust
DrawBorderSettings::WithoutBorder,
```

with:

```rust
DrawBorderSettings::Default,
```

The two change points are:

- `start(...)` for full-monitor sharing.
- `start_window(...)` for individual-window sharing.

`Default` tells Windows to use its normal capture indicator instead of asking
for the unsupported borderless option. This is the smallest compatible change
and requires no runtime version detection or fallback branch.

## Supported Windows 10 baseline

Target Windows 10 version 2004, build 19041, or newer. SealScreen explicitly
configures cursor capture, and that Windows API was introduced in build 19041.
Windows 10 22H2 build 19045 therefore meets the requirement.

Supporting Windows 10 builds 17134 through 18363 would additionally require
changing both `CursorCaptureSettings` values to `Default`. Those releases are
end-of-life and should not be part of the supported baseline.

## Expected result

- Windows 10 senders can start monitor and window capture.
- Windows may show its standard colored capture border locally.
- Frame processing, H.264 encoding, Cloudflare Realtime, audio, and viewer
  playback remain unchanged.
- Windows 11 continues using the same capture path, with the system-default
  border behavior.

## Verification

1. Build the client:

   ```powershell
   cargo fmt --all
   cargo check -p sealscreen-app
   cargo build --release -p sealscreen-app
   ```

2. On Windows 10 22H2 build 19045:
   - Start and stop full-monitor sharing twice.
   - Start and stop individual-window sharing twice.
   - Confirm frames and audio reach a second client.
   - Confirm reconnecting or changing groups does not leave a stale stream.

3. Repeat monitor and window sharing on Windows 11 to check for regressions.

4. Distribute the rebuilt `target/release/SealScreen.exe`; changing the Worker
   or Cloudflare configuration is not required.

## Acceptance criteria

- The border-toggle error no longer appears on Windows 10 build 19041+.
- A Windows 10 sender is visible and audible to another group member.
- Windows 11 sharing still starts and stops normally.

## Microsoft API references

- [`GraphicsCaptureSession.IsBorderRequired`](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired)
- [`GraphicsCaptureSession.IsCursorCaptureEnabled`](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.iscursorcaptureenabled)
