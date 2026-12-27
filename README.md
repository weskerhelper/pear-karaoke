# Pear Karaoke

Pear Karaoke adds synchronized lyrics near the top of the screen while Pear Music plays through a car radio or in-game headphones. It is a separate companion mod. It does not replace Pear Music or change Pear Desktop.

## Requirements

- [Pear Music](https://github.com/weskerhelper/pear-music-radio) installed and working. This release was tested alongside Pear Music v0.3.0.
- [Pear Desktop](https://github.com/pear-devs/pear-desktop) running YouTube Music. Start a song once so Windows exposes its media session.
- [VISE](https://github.com/letilav0/VISE) and its `plugins` and `scripts` folders. Tested on Windows 11 x64 with game build 1.0.2.1 and Vodka Continued. Other game builds and runners are unverified.
- Internet access for synchronized lyric lookups. Pear Desktop's Synced Lyrics plugin is not required for this companion.

## Install

1. Close the game and launcher. Find the folder containing `vise_core.dll`, `plugins`, and `scripts`. Depending on your setup, it may be a separate runner folder rather than the game folder.
2. Install and test Pear Music first. Keep its radio and phone files in place.
3. Extract the Pear Karaoke Windows release ZIP into that VISE folder. Allow the `plugins` and `scripts` folders to merge. The ZIP adds two plugin files and one control script; it does not include Pear Music or VISE.
4. Open Pear Desktop and start a song. In game, select the Pear Music radio station in a vehicle or use in-game headphones. Lyrics appear when synchronized timing is available.

## Controls and behavior

While the car radio wheel is open, hold D-pad Left and press Start to toggle karaoke. The setting persists across launches. The hint appears only with the radio wheel.

Lyrics hide when playback is paused, the game or VISE menu is open, or a cutscene is playing. The companion tries Better Lyrics' cached word or syllable timing first, then LRCLIB if the first result is missing or incomplete. Some songs have only line timing or no synchronized lyrics. A line without enough word timestamps appears highlighted together rather than sweeping across words at a guessed pace.

To uninstall, close the game and launcher and run `Pear Karaoke Uninstall.cmd` in the VISE folder. It backs up and removes Karaoke's installed files and saved toggle while leaving Pear Music and VISE in place.

## Updates

Pear Karaoke checks its own latest GitHub release once in the background when the game starts. If a newer version exists, a notice appears while the radio wheel is open. It sits below Pear Music's update notice. The check never installs files during gameplay.

To update, close the game and launcher, then run `Pear Karaoke Update.cmd` in the VISE folder. The updater downloads the official Karaoke ZIP from `weskerhelper/pear-karaoke`, verifies the SHA-256 digest published with the GitHub release, validates every ZIP entry and version, backs up existing Karaoke files, and restores them if installation fails. It does not update Pear Music. The Karaoke repository must be published under that name for the check to work.

## Build from source

The player ZIP contains compiled plugins and the control script. Rust, Visual Studio, and the source tree are needed only to build the project.

From an x64 Native Tools Command Prompt for Visual Studio, run `build-hud.cmd`. This builds `build/plugins/pear_karaoke_hud.asi` and `build/plugins/pear_karaoke_prototype.dll`. The `pear_karaoke_prototype` internal filename is retained for compatibility with existing installations. Run `cargo test --offline` for parser and timing tests. `src/main.rs` is an optional console diagnostic; its executable is not part of the player ZIP.

Run `powershell -ExecutionPolicy Bypass -File .\prepare-release.ps1` to create the clean GitHub source snapshot and allowlisted Windows player ZIP. The packaging scripts reject Rust build executables, debug symbols, and unexpected files. Run `powershell -ExecutionPolicy Bypass -File .\tests\test-updater.ps1` and `powershell -ExecutionPolicy Bypass -File .\tests\test-uninstall.ps1` to exercise the commands against temporary fake VISE folders. Increment the Cargo, HUD, package, and updater versions together for each future release.

Source layout: `src/lyrics.rs` reads the Windows media session and selects lyric timing; `src/lib.rs` exposes the state to the HUD; `hud/pear_karaoke_hud.cpp` draws lyrics and reads game radio state; `scripts/pear_karaoke_controls.luau` handles the wheel hint and toggle.

## Credits and limits

Pear Karaoke uses the VISE public C header under its MIT license; see [third-party notices](THIRD_PARTY_NOTICES.md). The repository and player ZIP contain no game assets, music files, album artwork, or lyrics. Lyric text is retrieved at runtime and is not stored by the companion.

This is an independent community mod. It is not affiliated with Pear Music, Pear Desktop, YouTube, Rockstar Games, or Take-Two Interactive. Game build and VISE compatibility beyond the tested setup has not been verified.
