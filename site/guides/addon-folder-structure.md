---
title: Garry's Mod addon folder structure and allowed files
description: Which folders and file types Garry's Mod accepts in a Workshop addon, and how to fix files that gmad or nwmpublisher rejects.
authors: DeisDev
published: 2026-12-30
updated: 2026-12-30
---

Your addon's folder must contain folders such as `lua`, `materials` and `models` directly inside it, and each one accepts only certain file types. If a file is rejected, move it to the right folder, convert it, or leave it out.

## What the folder should look like

```text
my_addon/
	addon.json
	lua/
	materials/
	models/
	sound/
```

You only need the folders you use. `gmad.exe` needs `addon.json`, but nwmpublisher doesn't: you choose the title, type and tags in the app.

## Files Garry's Mod accepts

| Folder | File types |
| --- | --- |
| `lua` | .lua |
| `materials` | .vmt, .vtf, .png, .jpg, .jpeg |
| `materials/colorcorrection` | .raw |
| `models` | .mdl, .phy, .ani, .vvd, .vtx |
| `sound` | .wav, .mp3, .ogg |
| `maps` | .bsp, .nav, .ain, .lmp |
| `maps/thumb` | .png |
| `particles` | .pcf |
| `scenes` | .vcd |
| `resource/fonts` | .ttf |
| `resource/localization/<language>` | .properties |
| `scripts/vehicles` | .txt |
| `data_static` | .txt, .dat, .json, .xml, .csv |
| `shaders/fxc` | .vcs |

Subfolders are fine in most of these, such as `materials/models/my_model`. Gamemodes go in `gamemodes/<name>` and have their own layout. Facepunch keeps the [full list of allowed files](https://github.com/Facepunch/gmad/blob/master/include/AddonWhiteList.h).

## Fix rejected files

`gmad.exe` marks these files "Not allowed by whitelist". nwmpublisher lists them when you choose your addon's folder.

**Every file is rejected.** You probably chose the wrong folder. Choose the one that directly contains `lua` or `materials`, not the folder above it or `lua` itself.

**A model file ending in .sw.vtx, .360.vtx or .xbox.vtx is rejected.** Garry's Mod doesn't use these, so leave them out.

**A .tga or .psd texture is rejected.** Convert it to .vtf, or save it as .png if your addon loads it as an image.

**A .txt or .json file is rejected.** Move data files your Lua code reads to `data_static`.

**A project file is rejected.** Leave out files such as .blend, .vmf and .zip. Players don't need them.

## Leave files out without deleting them

nwmpublisher skips common project files, such as .psd, .blend and .vmf, on its own. To skip others, open **Ignored File Patterns** when you publish and add a pattern such as `*.zip`, for all your addons or only this one. You can also right-click a file or folder in the list and choose what to ignore.

![The publishing window, with Ignored File Patterns at the bottom left and the addon's files on the right.](../screenshots/publish-files.webp)

In a pattern, `*` stands for any text and `?` for any one character. To leave out a whole folder, add `/*` after its name, such as `source/*`.

![The Ignored File Patterns window, with example patterns, a box to add your own, and the patterns in use with the number of files each one matches.](../screenshots/ignored-patterns.webp)

If you use `gmad.exe`, add the patterns to `ignore` in `addon.json`:

```json
{
	"title": "My Addon",
	"type": "tool",
	"tags": ["fun", "build"],
	"ignore": ["*.psd", "*.blend", "*.zip"]
}
```
