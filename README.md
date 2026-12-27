# Pear Karaoke

Pear Karaoke adds synchronized lyrics near the top of the screen while Pear Music plays through a car radio or in-game headphones. It is a separate companion mod. It does not replace Pear Music or change Pear Desktop.

## Requirements

- [Pear Music](https://github.com/weskerhelper/pear-music-radio) installed and working. This release was tested alongside Pear Music v0.3.0.
- [Pear Desktop](https://github.com/pear-devs/pear-desktop) running YouTube Music. Start a song once so Windows exposes its media session.
- [VISE](https://github.com/letilav0/VISE) and its `plugins` and `scripts` folders. Tested on Windows 11 x64 with game build 1.0.2.1 and Vodka Continued. Other game builds and runners are unverified.
- Internet access for synchronized lyric lookups. Pear Desktop's Synced Lyrics plugin is not required for this companion.

## Install

1. Close the game and launcher. Find your **main mod folder**: `plugins` and `scripts` are directly inside it, with `mods` if your setup uses one. `vise_core.dll` sits at the same level. With Vodka Continued, this is usually its launcher folder; another setup may use a different main folder.
2. Install and test Pear Music first. Keep its radio and phone files in place.
3. Download `pear-karaoke-0.1.0-windows-x64.zip` from [Releases](https://github.com/weskerhelper/pear-karaoke/releases/latest). In File Explorer, choose **Extract All**, then copy **all files and folders inside the extracted ZIP** into that main folder. Merge `plugins` and `scripts` and allow Karaoke's files to be replaced if prompted. Do not put the ZIP itself, or an extra enclosing folder, inside the main folder. The ZIP adds two plugin files and one control script; it does not include Pear Music or VISE.
4. Open Pear Desktop and start a song. In game, select the Pear Music radio station in a vehicle or use in-game headphones. Lyrics appear when synchronized timing is available.

After extraction, these Karaoke files should appear in or under that main folder:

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

Keep `Pear Karaoke Update.cmd` and `pear-karaoke-updater.ps1` next to each other in that top-level folder. The CMD calls the PS1 by its neighboring path.

## Controls and behavior

While the car radio wheel is open, hold D-pad Left and press Start to toggle karaoke. The setting persists across launches. The hint appears only with the radio wheel.

Lyrics hide when playback is paused, the game or VISE menu is open, or a cutscene is playing. The companion tries Better Lyrics' cached word or syllable timing first, then LRCLIB if the first result is missing or incomplete. Some songs have only line timing or no synchronized lyrics. A line without enough word timestamps appears highlighted together rather than sweeping across words at a guessed pace.

To uninstall, close the game and launcher, then double-click `Pear Karaoke Uninstall.cmd` in the main folder, alongside `plugins` and `scripts`. Keep `pear-karaoke-uninstall.ps1` beside the CMD file. It backs up and removes Karaoke's installed files and saved toggle while leaving Pear Music and VISE in place.

## Updates

Pear Karaoke checks its own latest GitHub release once in the background when the game starts. If a newer version exists, a notice appears while the radio wheel is open. It sits below Pear Music's update notice. The check never installs files during gameplay.

**To update an existing installation:** close the game and launcher, then double-click `Pear Karaoke Update.cmd` in the main folder, alongside `plugins` and `scripts`. Leave `pear-karaoke-updater.ps1` next to it. The CMD runs the PS1, which checks this GitHub repository, downloads the newer ZIP, verifies its published SHA-256 digest and contents, backs up existing Karaoke files, and restores them if installation fails. You do not need to extract a new ZIP for this method. It does not update Pear Music.

**To update manually instead:** download the newer Windows ZIP from [Releases](https://github.com/weskerhelper/pear-karaoke/releases/latest), close the game and launcher, and repeat the full extraction steps above. Copy the entire ZIP contents, including the updated CMD, PS1, version file, plugins, and script, into the same main folder. Keep Pear Music's files in place.

## Build from source

The player ZIP contains compiled plugins and the control script. Rust, Visual Studio, and the source tree are needed only to build the project.

From an x64 Native Tools Command Prompt for Visual Studio, run `build-hud.cmd`. This builds `build/plugins/pear_karaoke_hud.asi` and `build/plugins/pear_karaoke_prototype.dll`. The `pear_karaoke_prototype` internal filename is retained for compatibility with existing installations. Run `cargo test --offline` for parser and timing tests. `src/main.rs` is an optional console diagnostic; its executable is not part of the player ZIP.

Run `powershell -ExecutionPolicy Bypass -File .\prepare-release.ps1` to create the clean GitHub source snapshot and allowlisted Windows player ZIP. The packaging scripts reject Rust build executables, debug symbols, and unexpected files. Run `powershell -ExecutionPolicy Bypass -File .\tests\test-updater.ps1` and `powershell -ExecutionPolicy Bypass -File .\tests\test-uninstall.ps1` to exercise the commands against temporary fake mod folders. Increment the Cargo, HUD, package, and updater versions together for each future release.

Source layout: `src/lyrics.rs` reads the Windows media session and selects lyric timing; `src/lib.rs` exposes the state to the HUD; `hud/pear_karaoke_hud.cpp` draws lyrics and reads game radio state; `scripts/pear_karaoke_controls.luau` handles the wheel hint and toggle.

## Credits and limits

Pear Karaoke uses the VISE public C header under its MIT license; see [third-party notices](THIRD_PARTY_NOTICES.md). The repository and player ZIP contain no game assets, music files, album artwork, or lyrics. Lyric text is retrieved at runtime and is not stored by the companion.

This is an independent community mod. It is not affiliated with Pear Music, Pear Desktop, YouTube, Rockstar Games, or Take-Two Interactive. Game build and VISE compatibility beyond the tested setup has not been verified.
