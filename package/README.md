# Pear Karaoke v0.1.0 — Windows player files

**Pear Music is required.** Install and test [Pear Music](https://github.com/weskerhelper/pear-music-radio) before installing this companion. Pear Karaoke also requires [VISE](https://github.com/letilav0/VISE), [Pear Desktop](https://github.com/pear-devs/pear-desktop) playing YouTube Music, Windows 11 x64, and internet access for lyric lookup. Pear Desktop's Synced Lyrics plugin is not required.

Tested with Pear Music v0.3.0, Vodka Continued, and game build 1.0.2.1. Other game builds and runners are unverified.

## Install

1. Close the game and launcher. Locate your **main mod folder**: `plugins` and `scripts` are directly inside it, with `mods` if your setup uses one. `vise_core.dll` sits at the same level. With Vodka Continued, this is usually its launcher folder; another setup may use a different main folder.
2. In File Explorer, choose **Extract All** on the Pear Karaoke ZIP. Copy **every file and folder inside the extracted ZIP** into that main folder. Merge `plugins` and `scripts`, replacing Karaoke files if prompted. Do not copy only the two plugins, and do not leave the ZIP or an extra enclosing folder there. Keep all existing Pear Music files. No installer or Rust executable is needed.
3. Start a song in Pear Desktop. Select Pear Music on the in-game car radio or use in-game headphones. Synchronized lyrics appear near the top of the screen when available.

The extracted layout, relative to the main folder, is:

```text
Pear Karaoke Update.cmd
pear-karaoke-updater.ps1
Pear Karaoke Uninstall.cmd
pear-karaoke-uninstall.ps1
pear-karaoke-version.txt
Pear Karaoke README.md
plugins/pear_karaoke_hud.asi
plugins/pear_karaoke_prototype.dll
scripts/pear_karaoke_controls.luau
pear-karaoke/LICENSE
pear-karaoke/VISE-LICENSE.txt
```

Keep `Pear Karaoke Update.cmd` and `pear-karaoke-updater.ps1` together in the main folder. The CMD runs the PS1 next to it.

With the car radio wheel open, hold D-pad Left and press Start to turn karaoke on or off. The setting is saved. Lyrics hide during pauses, menus, and cutscenes.

Better Lyrics' cached word or syllable timing is tried first. LRCLIB is used when the first result is missing or incomplete. Some songs have only line timing or no synchronized lyrics.

## Updates

The mod checks the latest `weskerhelper/pear-karaoke` GitHub release once in the background when the game starts. A newer version shows a notice on the radio wheel below Pear Music's notice.

**Automatic download and install:** close the game and launcher, then double-click **Pear Karaoke Update.cmd** in the main folder, alongside `plugins` and `scripts`. Leave **pear-karaoke-updater.ps1** beside it. The command downloads the newer Karaoke ZIP, verifies its published SHA-256 digest and contents, backs up existing Karaoke files, and restores them if installation fails. You do not need to extract the newer ZIP for this method. It never changes Pear Music.

**Manual update:** download the newer Windows ZIP from [Pear Karaoke releases](https://github.com/weskerhelper/pear-karaoke/releases/latest). Close the game and launcher, then repeat the full extraction steps above. Copy everything, including the updated CMD, PS1, version file, plugins, and script, into the same main folder.

## Uninstall

Close the game and launcher, then double-click **Pear Karaoke Uninstall.cmd** in the main folder, alongside `plugins` and `scripts`. Keep **pear-karaoke-uninstall.ps1** beside the CMD file. It backs up and removes Karaoke's plugins, control script, updater, documents, and saved toggle. It leaves Pear Music and VISE installed. The backup remains under `pear-karaoke-backups` for recovery.

This ZIP contains no music, lyrics, game assets, or Rust build executables. Source and license notices are in the project repository and the `pear-karaoke` document folder.
