---
title: How to publish your first Garry's Mod addon
description: Put your first addon on the Garry's Mod Steam Workshop without the command line. Covers the folder, icon, tags, description, visibility and later updates.
authors: DeisDev
published: 2026-12-30
updated: 2026-12-31
---

[Download nwmpublisher](../../#downloads), click **Publish New**, choose your addon's folder, fill in the details and click **Package & publish**. Only you can see the addon at first, so set it to Public when it's ready.

![The publishing window filled in for an addon, with its icon, title, type and tags on the left and its files on the right.](../screenshots/publish-new.webp)

## Before you start

- Test the addon in your game. Put its folder in `steamapps\common\GarrysMod\garrysmod\addons`, then restart the game.
- Check that `lua`, `materials`, `models` or similar folders are directly inside your addon's folder. If you're not sure, see [addon folder structure and allowed files](../addon-folder-structure/).
- Make a square icon, ideally 512 by 512 pixels. It can be a JPG, PNG or GIF.
- If you used someone else's work, get their permission and credit them.

You don't need `addon.json`, `gmad.exe` or `gmpublish.exe`.

## 1. Choose your addon's folder

1. Open nwmpublisher with Steam running. Your addon will be published from the Steam account you're signed in to.
2. On the **My Workshop** page, click **Publish New**.
3. On the **Files** tab, click the folder button and choose your addon's folder.
4. Check the list of files. This is what players will download.

If the app lists rejected files instead, [fix or leave out those files](../addon-folder-structure/#fix-rejected-files) first.

## 2. Add an icon

Click **Browse** under the picture and choose your image. If it isn't square, turn on **Square crop**. Then click **Apply**.

![Icon options, with a preview of the icon and settings for cropping, size limit and JPEG quality.](../screenshots/publish-icon.webp)

If you skip this, your Steam avatar becomes the icon.

## 3. Add a title, type and tags

- **Title:** Use the name people would search for. You can change it later.
- **Type:** Pick the closest match, such as Weapon, Map or Tool. This is required.
- **Tags:** Pick up to three. These are optional.

The box ending in `.gma` names the file your addon is packed into. It fills in from the title, so you can leave it alone.

## 4. Write a description

Open the **Description** tab. Say what the addon does, how to use it and what else it needs. You can also add this later.

![The Description tab, with formatted text being written on the left and a preview of it on the right.](../screenshots/publish-description.webp)

Steam uses BBCode for formatting. Here's one to start from:

```bbcode
[h1]My Addon[/h1]
What it does, in a sentence or two.

[h2]How to use it[/h2]
[list]
[*]Find it in the spawn menu under [b]Weapons[/b].
[*]Left-click to fire.
[/list]
```

## 5. Publish it

Click **Package & publish** and keep the app and Steam open until it finishes. The button stays grey until you've chosen a valid folder, a title and a type.

If Steam's Workshop legal agreement opens in your browser, accept it. Steam hides your addon from other people until you do.

## 6. Make it public

Check how your addon looks on its Workshop page. When you're happy with it:

1. On the **My Workshop** page, click your addon.
2. Open the **Settings** tab.
3. Set **Visibility** to **Public**.
4. If players need other addons, add them under **Required addons**.
5. Click **Save Workshop settings**.

![The Settings tab of a published addon, with Visibility set to Public and the addon's screenshots below it.](../screenshots/publish-visibility.webp)

If you want testers to try it first, choose **Unlisted** and send them the link. It won't appear in searches.

## Update it later

1. On the **My Workshop** page, click your addon and check its folder on the **Files** tab.
2. Say what changed on the **Changelog** tab.
3. Click the arrow beside the blue button and choose **Package & update**. **Title and description only** doesn't upload your files.
4. Click **Package & update**.

To change only the title or description, edit it, choose **Title and description only** from the same arrow, then click the blue button.

Don't use **Publish New** for an update. It creates a second addon, and your subscribers won't get the new files.
