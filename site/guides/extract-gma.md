---
title: How to extract a Garry's Mod GMA file
description: Extract a .gma file with gmad.exe, which comes with Garry's Mod, or with a free app for Windows, macOS and Linux. Covers Workshop folders and _legacy.bin files.
authors: DeisDev
published: 2026-12-30
updated: 2026-12-30
---

On Windows, drag the .gma file onto `gmad.exe`, which comes with Garry's Mod. It puts the addon's files in a folder beside the .gma. To look through the files first, or if you use macOS or Linux, use nwmpublisher, a free app.

## With gmad.exe on Windows

A .gma file is a Garry's Mod addon packed into one file. If you have Garry's Mod, you already have the tool that unpacks it.

1. Open this folder in your Steam library: `steamapps\common\GarrysMod\bin`
2. Drag your .gma file onto `gmad.exe`.
3. Open the new folder beside your .gma file. It has the same name.

To choose where the files go, open Command Prompt in that folder and run this with your own paths:

```bat
gmad.exe extract -file "C:\path\addon.gma" -out "C:\path\output"
```

When it works, the output ends with "Done!":

```text
Garry's Mod Addon Creator 1.1
Opening "C:\path\addon.gma"
Extracting Files:
	lua/autorun/example.lua [12 B]
Done!
```

## With nwmpublisher on Windows, macOS or Linux

nwmpublisher shows what's in an addon before you extract it, and can download Workshop addons for you.

1. [Install nwmpublisher](../../#downloads) and open it with Steam running.
2. Open the **Downloader** page. Click **Set Destination** to choose where files go.
3. Drag one or more .gma files onto the page, or paste a Workshop link to download and extract that addon.

![The Downloader page, with a box for Workshop links and an Extracting list that accepts dropped GMA files.](../screenshots/extract-drop.webp)

To take just one file from an addon you have, open the addon in **Installed Addons** and go to **Files**. Click a file to preview it, then click **Extract** above the preview.

![An addon's file list beside a texture preview, with one Extract button for the whole addon and one for the open file.](../screenshots/extract-preview.webp)

## Where Garry's Mod keeps Workshop addons

Look in these folders in your Steam library:

| Folder | What's in it |
| --- | --- |
| `steamapps\workshop\content\4000` | Addons you subscribe to. Each folder is named after an addon's Workshop ID. |
| `steamapps\common\GarrysMod\garrysmod\cache\workshop` | Other Workshop files the game has downloaded. |
| `steamapps\common\GarrysMod\garrysmod\addons` | Addons you added yourself. |

The Workshop ID is the number after `id=` in the addon's Workshop link.

## If the file ends in _legacy.bin

Some older Workshop addons are stored as compressed `_legacy.bin` files. `gmad.exe` can't open these and says "There was a problem parsing the file". Do one of these instead:

- Paste the addon's Workshop link into nwmpublisher's **Downloader**, which unpacks it for you.
- Extract the .bin with 7-Zip, add `.gma` to the end of the new file's name, and extract that with `gmad.exe`. If 7-Zip warns about data after the end of the file, try the .gma anyway.

## Before you reuse the files

Extracting an addon doesn't give you permission to upload its files again. Ask the author first, and credit them.
