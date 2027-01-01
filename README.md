# MU Match

A tiny pill on your Windows desktop that counts down to the next Manchester United match, and shows the live score while it is being played. Under 0.5 MB, no account, in English or Vietnamese.

![The pill: Brighton – MU, with a countdown](docs/pill.png)

Click it for the next five matches.

![The panel with the next five matches](docs/panel.png)

## Install

You need 64-bit Windows 10 or 11. Download `MU-Match.msi` from the [latest release](https://github.com/sonnest/mu-match/releases/latest) and open it.

The installer is not code-signed, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**.

To remove the app, go to **Settings > Apps > Installed apps**.

## Use

- **Click** the pill to open the next five matches. Click again, click elsewhere or press Esc to close them.
- **Drag** the pill to move it.
- **Right-click the icon next to the clock** for the menu: hide the pill, start with Windows, change the language, quit.

The app starts in Vietnamese; choose **English** in that menu to switch. All times are Vietnam time (GMT+7).

## Build from source

With [Rust](https://rustup.rs) 1.88 or newer and a resource compiler (`windres`, or the Windows SDK):

```powershell
.\dung.ps1
```

This runs the tests and writes `dist\MU-Match.msi`.

## Data and disclaimer

Fixtures, scores and logos come from ESPN's public web data, which can change or stop without notice.

This is an unofficial fan project, not affiliated with or endorsed by Manchester United, any competition or ESPN. Names and logos belong to their owners.
