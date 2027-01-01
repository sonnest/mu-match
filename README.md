# MU Match

A tiny pill on your Windows desktop that tells you when Manchester United play next: who, home or away, which competition, the date and time, and how long is left. During the match it shows the score.

![The pill before a match: Brighton – MU, with a countdown](docs/pill.png)

When the match kicks off, the two teams slide apart, the score appears between them and each side fills with its team's colour. When someone scores, that team's colour sweeps across the score.

![The pill during a match: each half in the team's colour, 0 – 1 in the middle](docs/live.png)

Hover over it to see the next five matches.

![The panel with the next five matches](docs/panel.png)

## Why it exists

Most football apps want an account, a browser tab or a few hundred megabytes of memory to answer one question: *when is the next match?* MU Match answers only that one and then stays out of the way.

- **Very light.** One executable under 0.5 MB, with no runtime to install. It uses about 3 MB of private memory and wakes up once a minute to redraw the countdown, or every 30 seconds while a match is on.
- **Out of the way.** It sits on the desktop, behind every other window. It has no taskbar button and is not in Alt+Tab; there is only a small icon next to the clock.
- **Keeps itself up to date.** Fixtures refresh every three hours, and every 30 minutes on the day before a match. The last fixtures are saved, so it still works when you are offline.
- **No account, no key, no tracking.** The only requests it makes are for fixtures, scores, team colours and logos.

## Install

You need 64-bit Windows 10 or 11.

1. Download `MU-Match.msi` from the [latest release](https://github.com/sonnest/mu-match/releases/latest).
2. Open it. It is a standard Windows Installer package: it installs for your user only, does not ask for administrator rights, and starts the app when it is done.

It adds a Start Menu entry and starts with Windows; you can turn that off from the tray icon.

The package is not code-signed, so Windows SmartScreen may warn you the first time. Choose **More info**, then **Run anyway**. If you would rather not trust a download, [build it yourself](#build-from-source).

To update, open a newer `MU-Match.msi`. Your settings stay, including "start with Windows" if you turned it off. To remove the app, go to **Settings > Apps > Installed apps > MU Match**.

To choose the folder, install from a terminal:

```powershell
msiexec /i MU-Match.msi INSTALLDIR="D:\Apps\MU Match"
```

## Use

The app's own text is in Vietnamese, and all times are Vietnam time (GMT+7).

| On the pill | Meaning |
|---|---|
| `MU – Newcastle` | The home team comes first, so this is a home match |
| `Brighton – MU` | An away match |
| `còn 5 ngày 3 giờ` | 5 days and 3 hours left |
| `còn 22 giờ 40 phút` | 22 hours and 40 minutes left, shown in the last day |
| `Ngoại hạng Anh`, `Cúp FA`, `Cúp Liên đoàn` | Premier League, FA Cup, League Cup. Other competitions keep their English name |
| `sắp lăn bóng` | It is kick-off time, but the match has not started yet |
| `đang đá` | The match should be on, but there is no score to show yet |
| `0 – 1` and `23'` | The score, home team first, and the minute |
| `nghỉ giữa hiệp`, `hết giờ` | Half-time, full time. The final score stays for 30 minutes |
| `hết hiệp phụ`, `luân lưu 5 – 4` | After extra time, penalty shoot-out |
| `mất kết nối` | The score has not been updated for over 5 minutes |
| `chưa chốt giờ` | The kick-off time is not confirmed yet |

Drag the pill to move it; it remembers where you left it. Right-click the icon next to the clock for the menu:

| Menu item | What it does |
|---|---|
| Hiện thanh | Shows or hides the pill. Left-clicking the icon does the same |
| Mở cùng Windows | Starts MU Match when you sign in. On by default |
| Đưa về góc phải trên | Moves the pill back to the top right of the main screen |
| Xem thử lúc vào trận | Plays a 13-second trial: kick-off, a goal and full time |
| Tắt MU Match | Quits |

The movement is skipped if animation effects are turned off in Windows settings.

## Where the data comes from

Fixtures, scores, team colours, team logos and competition logos come from ESPN's public web data. That is not a documented API, so it can change or stop without notice. If it does, the pill keeps showing the last fixtures it saved.

Settings, fixtures and logos are kept in a `data` folder next to the installed app, by default `%LOCALAPPDATA%\Programs\MU Match\data`. Uninstalling removes them.

## Build from source

You need [Rust](https://rustup.rs) 1.88 or newer, and a resource compiler for the icon: `windres` with the GNU toolchain, or the Windows SDK with the MSVC one.

```powershell
.\dung.ps1
```

This runs the tests, builds the app and writes `dist\MU-Match.msi`. The package is made with the tools that come with Windows, so there is nothing else to install.

| Command | What it does |
|---|---|
| `mu-match.exe --tat` | Closes the running copy. The installer uses it before an update or removal |
| `mu-match.exe --thu` | Plays the trial on the running copy |
| `mu-match.exe --anh <unix-time> <folder>` | Draws the pill, the panel and every frame of the movement to PNG files |
| `mu-match.exe --icon <size> <file>` | Draws the app icon to a PNG file |

### How it is put together

| File | Role |
|---|---|
| `src/words.rs` | Matches, Vietnam time and the countdown text. No Windows calls, so it is easy to test |
| `src/live.rs` | When to follow a match, and when to show its score. Also free of Windows calls |
| `src/pill.rs` | How the pill looks, and the timeline of each movement |
| `src/fetch.rs` | Downloads fixtures, scores and logos. Runs as a short-lived second process, so the memory it needs is given back |
| `src/draw.rs` | Drawing with GDI+, which ships with Windows |
| `src/main.rs` | The desktop window, the hover panel and the tray icon |
| `dung.ps1` | Builds the Windows Installer package |

It calls the Windows API directly through `windows-sys`; the only other dependency is `serde_json`. Code comments are in Vietnamese.

To follow another club, change `TEAM` in `src/fetch.rs` to its ESPN team number, and the `MU` label and shirt colour in `src/words.rs` and `src/main.rs`.

## Disclaimer

This is an unofficial fan project. It is not affiliated with or endorsed by Manchester United, the Premier League, UEFA, The FA or ESPN. Club and competition names and logos belong to their owners. The app downloads the logos when it runs and does not ship with them.
