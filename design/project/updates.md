# Setup and updates

## Setup

- One small `Zakki-Setup.exe` that installs, updates and removes. It installs for the current account without an administrator.
- Two clicks: Install, then Open Zakki. The animation is described in `Installer`.
- Zakki does not take the place of notepad.exe. It did up to 1.6.0, with the “Image File Execution Options” setting, and Bitdefender removed it for that. Settings and the uninstaller still give the place back where an older version took it.
- Windows only lets a person choose the default app for `.txt`, so setup registers Zakki and opens that page of Windows Settings when asked.
- Removing Zakki never touches the notes.
- `--silent` installs or updates without a window, so the Seikatsu hub can do it.

## Updates

- **Every start looks for a new version,** a moment after the window can be typed in, so it costs the start nothing. While Zakki stays open it looks again twice a day.
- **If there is one,** `UpdateOffer` rises in the corner: Update now, or Later. Later leaves a dot on Settings.
- **“Install updates by itself” is on at first.** The update downloads in the background and goes in when Zakki closes, so even Later leads to the new version.
- **Settings › Updates** always shows this version, when it last looked, “Check for updates”, what is new and both switches.
- **Nothing is lost.** All tabs are kept before the restart, and they come back with their caret, scroll position and undo.
- **Only a genuine update runs.** The setup must match both GitHub's SHA-256 and Zakki's own signing key, or it is deleted.
- **If the new version does not start,** the old one comes back by itself.
- The only network traffic is to GitHub, and it sends nothing about the PC or the files. Offline, Zakki stays quiet; only “Check for updates” reports a failure.
