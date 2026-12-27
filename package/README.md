# Pear Karaoke v0.1.0 — Windows player files

**Pear Music is required.** Install and test [Pear Music](https://github.com/weskerhelper/pear-music-radio) before installing this companion. Pear Karaoke also requires [VISE](https://github.com/letilav0/VISE), [Pear Desktop](https://github.com/pear-devs/pear-desktop) playing YouTube Music, Windows 11 x64, and internet access for lyric lookup. Pear Desktop's Synced Lyrics plugin is not required.

Tested with Pear Music v0.3.0, Vodka Continued, and game build 1.0.2.1. Other game builds and runners are unverified.

## Install

1. Close the game and launcher. Locate the folder containing `vise_core.dll`, `plugins`, and `scripts`. It may be a separate runner folder.
2. Extract this ZIP into that folder, allowing its `plugins` and `scripts` folders to merge. Keep all existing Pear Music files. No installer or Rust executable is needed. **Pear Karaoke README.md** is at the top level; license notices are in the `pear-karaoke` folder.
3. Start a song in Pear Desktop. Select Pear Music on the in-game car radio or use in-game headphones. Synchronized lyrics appear near the top of the screen when available.

With the car radio wheel open, hold D-pad Left and press Start to turn karaoke on or off. The setting is saved. Lyrics hide during pauses, menus, and cutscenes.

Better Lyrics' cached word or syllable timing is tried first. LRCLIB is used when the first result is missing or incomplete. Some songs have only line timing or no synchronized lyrics.

## Updates

The mod checks the latest `weskerhelper/pear-karaoke` GitHub release once in the background when the game starts. A newer version shows a notice on the radio wheel below Pear Music's notice. To install it, close the game and launcher, then run **Pear Karaoke Update.cmd** in this VISE folder. The command verifies the published ZIP checksum, backs up existing Karaoke files, and restores them if installation fails. It never changes Pear Music. Before the Karaoke repository has a public release, the check quietly finds no update.

## Uninstall

Close the game and launcher, then run **Pear Karaoke Uninstall.cmd** in this VISE folder. It backs up and removes Karaoke's plugins, control script, updater, documents, and saved toggle. It leaves Pear Music and VISE installed. The backup remains under `pear-karaoke-backups` for recovery.

This ZIP contains no music, lyrics, game assets, or Rust build executables. Source and license notices are in the project repository and the `pear-karaoke` document folder.
