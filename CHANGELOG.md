# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [3.11.0] - 2026-12-31

### Added

- See important notices above an update's changes.
- Choose the warning color in Settings.
- See extraction progress and errors when you open a `.gma` file on Windows or Linux.
- Drop `.gma` files on the nwmpublisher program or its shortcut to extract them on Windows.
- Open a guide to the files Garry's Mod accepts when it rejects files in your addon.
- See what changed since your last upload, with the right update option chosen for you, and when the addon was updated on Steam since then.
- Add your Git commits since the last upload to the changelog.
- Fill in the title, type, tags, and ignored file patterns from `addon.json` when you publish. You can turn this off in Settings.
- Search the files inside an addon by name or path.
- Sort Installed Addons by name, size, or most recently installed.
- Press `?` to see the keyboard shortcuts.
- Press Ctrl+Enter to publish or update an addon.
- Change the title of a published addon.
- Add, replace, and remove a published addon's screenshots and videos.
- Set a published addon's content labels.
- Delete an addon from the Workshop.

### Changed

- Make the message that asks for a GitHub star after publishing easier to read.
- Improve ignored file patterns. Check yours before your next upload, because they may now match more files.
- Show an addon's files faster when you open it.
- Make the app start faster and respond better, especially on slower computers.
- Give the Addon Size Analyzer a cleaner look.
- Give the description and changelog editors a simpler toolbar, and let you hide the preview.
- Make an addon's Settings tab easier to use, and show its Workshop details on every tab.
- Give Browse, Collections, and addon details a cleaner layout.

### Fixed

- Fix `.gma` files not opening with nwmpublisher on Windows when the nightly app is also installed.
- Fix Space not opening the quick look for the addon under your mouse in Browse.
- Fix author names in Browse sometimes taking 10 seconds to appear.
- Fix the Addon Size Analyzer shifting and showing scrollbars when you hover over addons near the window edge.
- Fix the app freezing after you save an addon's Workshop settings.
- Fix the author link in an addon's details.
- Fix the sidebar pages not being reachable with the keyboard.
- Fix language names not being translated in Korean when you translate a description.
- Fix the publish window closing when you cancel choosing an icon.
- Fix the app forgetting a published addon's folder if you didn't upload or the folder was missing.
- Fix some images not showing in addon descriptions, and extra gaps after headings and lists.

## [3.10.1] - 2026-12-29

### Added

- Install updates from the app when you use the Linux AppImage.

### Changed

- On Windows, download this version manually if you have 3.10.0. Later updates install from the app again.

### Fixed

- Fix updates and other actions not responding until Steam connects.

## [3.10.0] - 2026-12-28

### Added

- See changes since your version, skip updates and install Windows updates from the app.
- Crop, preview and automatically fit GIF, JPG and PNG icons to the Workshop size limit.
- Choose decimal (GB) or binary (GiB) units for file sizes and download speeds.
- Download an installable Arch Linux package from GitHub Releases.
- See the latest Garry's Mod news in the sidebar, and choose in Settings > Appearance whether to show older posts or no news at all.
- Click a Workshop screenshot or description image to enlarge it, zoom in and browse the rest; right-click to copy or save it.
- Choose the page the app opens on, or reopen the last one you used, in Settings > General.
- Get a notification when long downloads, extractions or uploads finish while you use another app; click it to return to the app.
- Make the whole interface smaller or larger in Settings > Appearance.
- Set the sound volume, and check for updates yourself or turn off the check at startup.
- Ask before opening links to unknown sites in descriptions, with an option to trust a site or turn this off in Settings.

### Changed

- Settings are grouped into panels with explanations always shown instead of in tooltips.
- Search, sort and filter files in the Addon Cleaner, and keep cleaning without scanning again.

### Fixed

- Stop the window from growing a little each time the app opens.
- Open addons that have harmless extra data at the end of the file instead of calling them corrupted.
- Keep the Steam avatar tooltip next to the icon when the publisher opens.

### Security

- Extracting a single file no longer runs programs or scripts; it shows them in their folder instead. Choose more file types to open in Settings > Extraction.
- Update dependencies to fix security vulnerabilities. (Not that they would affect this app anyways)

## [3.9.2] - 2026-12-16

### Added

- Show linked images in descriptions.
- Copy Workshop IDs and jump to bulk add in Collections.
- Copy selected links in Browse.

### Changed

- Tags are optional when publishing or updating addons.
- Simplify problem reports and add feature suggestions.
- Show confirmations and warnings in the app.
- Keep toolbars on one row in small windows.
- Give the collection description editor and preview more space.
- Remove colored strips from warnings and selections.
- Ask for a GitHub star once after publishing.
- Align the sidebar footer actions with the navigation items.

### Fixed

- Select addons in a collection with Shift-click or Ctrl-click (Command-click on Mac).
- Show the full subscription mirror label in the collection header.
- Show a single focus outline on the Installed Addons search box.

## [3.9.1] - 2026-11-21

### Added

- Setting to play animated previews only when you point at them.

### Changed

- Nightly builds have their own logo, app icon, and installer banner.

### Fixed

- High CPU and graphics use while the app is idle or minimized.
- The star link in the sidebar opened a GitHub page that may no longer load.
- Escape now closes dialogs from any control inside them, and Tab stays inside an open dialog.
- Installed Addons search now finds addons by their Workshop title.
- Newly subscribed addons now appear in Installed Addons once Steam installs them, without restarting the app.

## [3.9.0] - 2026-11-14

### Added

- Browse page to search the whole Workshop, filter by tags, find items that require an addon, and subscribe, download, or add items to collections.
- Workshop links open in Browse. A setting opens them in your web browser instead.
- Subscribing offers to add missing required items, unsubscribing warns when other addons need the item, and both can be undone.
- Missing requirements filter in Installed Addons.
- Item counts in the sidebar.
- Card size slider for addon grids.

### Changed

- My Workshop, Installed Addons, and the Addon Size Analyzer keep your place when you switch pages.
- Messages now appear at the bottom of the window. Errors stay until you close them.
- Add items to or remove them from several collections at once.
- Arrow keys, Page Up, Page Down, Home, and End work in lists without clicking an item first.
- Refreshed the sidebar, tooltips, and Downloader.

## [3.8.1] - 2026-11-10

### Added

- Remove the items that need a missing required addon from a collection's Problems tab.
- Subscribe to missing required addons when you add them to a collection. They are subscribed when you save, and the choice is remembered.

### Fixed

- Fixed some older addons failing to download or extract with "Corrupted GMA file".
- Fixed Reload from Steam not updating a collection's item details and missing required addons.

## [3.8.0] - 2026-11-09

### Added

- Drop GMA files onto the Downloader to extract them. Other files are skipped with a message.
- Add a light theme to the website. It follows your system setting, or pick one with the button in the header.
- Links to the website now show a preview with a title, description and image in Discord and other apps.
- Add a Sync tab to collections that compares a collection with your subscriptions, so you can add what you subscribe to and remove what you don't. Mark a collection as mirroring your subscriptions to see the differences as soon as you open it.
- Change your subscriptions to match a collection from its Sync tab.
- Remove unsubscribed items from several collections at once from the Collections selection bar.
- Delete Steam's copies of unsubscribed addons from Installed Addons.
- Translate all new interface text into every supported language.

### Changed

- Saving a collection shows progress and can be stopped. Large changes are sent to Steam at a steady pace and wait when Steam asks to slow down.
- On Linux, temporary files now go in `~/.cache/nwmpublisher` instead of `/tmp`, so Steam installed through Nix can read uploads.
- Temporary files left over for more than a day, such as after a crash, are deleted when nwmpublisher starts.

### Fixed

- The addon cleaner no longer keeps unsubscribed files with the message that Steam could not mark them as unused.
- The addon cleaner and collection sync no longer fail when one of your subscriptions was deleted or made private.
- Extracting an addon no longer fails with a checksum error when its files are intact but the archive's trailing checksum is wrong.
- Opening nwmpublisher while it is already running now switches to the open window instead of starting a second copy.
- On Windows, nwmpublisher now shows a message when an error closes it.
- On Linux, uploads that Steam cannot read now explain how to fix it instead of showing "a file was not found".
- The Linux packages no longer require libxdo, which they never used. The Fedora package installs again on Fedora 45.
- The Linux AppImage uses your system's WebKitGTK when it is installed, which fixes it crashing on Fedora 45 and other recent distributions. Set `NWMPUBLISHER_BUNDLED_WEBKIT=1` to use the copy inside the AppImage.

## [3.7.0] - 2026-10-23

### Added

- Drag to resize the description and changelog previews, and swap them to the other side.
- Add a Logs Path setting and an Open Logs Folder button in Settings > Paths.
- Add a Report a problem button at the bottom of the sidebar to copy your log and open a GitHub report.
- Delete or unsubscribe from installed addons from their right-click menu or preview. Choose Trash or permanent deletion each time, or set a default in Settings > Installed Addons, where you can also make Unsubscribe delete Garry's Mod's copies of the addon.
- Select many installed addons with Ctrl-click, Shift-click, the Select button, or the keyboard, then extract, unsubscribe, delete, copy links, or open folders for all of them at once.
- Move through installed addons with the arrow keys, Page Up, Page Down, Home, and End. Right-click menus open with Shift+F10 or the Menu key and work with the keyboard.
- Translate an addon's title and description into any Steam language. Pick a language above the description to edit it, and changed translations are sent when you publish.
- Show the original file name of older Workshop addons in their details and in the saved workshop.txt.
- Download nightly development builds from the website to try new changes early. They install alongside the stable app, keep their own settings, and tell you when a newer nightly is out.
- Add a Collections page to create, edit, compare, and delete your Workshop collections, subscribe to or download everything in one, and find missing, removed, or duplicate items.
- Add addons to your collections from their right-click menu or from the Installed Addons selection bar.
- Search Installed Addons and My Workshop by name as you type. Press Ctrl+F to jump to the search box.
- The addon size analyzer shows the total size, addon count, and each type's share. Click a type to zoom in, search to highlight addons, and press Ctrl+F to jump to the search box.
- Move through the addon size analyzer with the arrow keys, open an addon with Enter, and open its menu with Shift+F10 or the Menu key.
- Tiny addons in the size analyzer are grouped into one tile. Hovering shows the share of disk space, Workshop ID, and file path.
- Add a Refresh button to the addon size analyzer and an option to include unpacked addon folders.
- Entity and Other addon types now have their own tag colours.
- Add an Advanced section in Settings for thread counts, memory use, a packing job limit, and syncing extracted files to disk.

### Changed

- Save logs in the user data folder, named by start date and time, with separate logs for the app and the command line. The last four of each are kept, so a crash log survives a restart.
- Logs now show the OS and app version, timestamps, warning and error levels, and more detail about jobs, settings, and the addon cleaner.
- Installed Addons and My Workshop now show a scrollbar.
- The addon cleaner now lists unsubscribed addons that Steam still keeps in its cache, and tells Steam it no longer needs them when you remove them.
- Update to Steamworks SDK 1.64.
- The addon size analyzer now resizes instantly, places the largest addon types first, follows the light theme, and uses less memory with many addons. It reopens instantly and only recomputes when addons change.
- Extraction now writes several files at once.

### Removed

- Remove the search bar from the top of the window. Use the search box on Installed Addons or My Workshop instead.

### Fixed

- Fix extracting addons with thousands of files failing with "Too many open files".
- Fix extraction progress staying at 0% and then jumping ahead. It now shows "Verifying" while the addon is checked.
- Fix addons with tall icons making their card taller than the rest. Icons now fit in a square.
- Fix the Create folder option being ignored when extracting an addon to a folder you choose.
- Fix files in symlinked or junctioned folders being left out of uploads. A broken link now shows an error instead.
- Fix the addon size analyzer never finishing when an addon's details cannot be read, and fix it breaking on addons with an empty or unusual type.
- Fix the addon size analyzer showing "No Addons Found" for every error.
- Fix the addon size analyzer tooltip flickering, lagging behind the mouse, and drifting from the tile near the edges.

## [3.6.0] - 2026-10-16

### Added

- Show the speed while a download is being decompressed.
- Pack, list, inspect, and publish addons from the command line.

### Changed

- Translate the remaining interface and command line text.
- Complete the German, Spanish, French, Korean, Dutch, Polish, Portuguese, Russian, Turkish, Ukrainian, and Chinese translations.

### Fixed

- Stop retrying the Steam connection twenty times a second while Steam is not running.
- Log unhandled errors from the interface instead of dropping them.
- Retry a failed update check once, then show an icon you can click to try again.
- Fix task bars hiding Done and error messages, which pushed the checkmark off-center.
- Fix the Steam status icon sometimes saying you are offline while Steam is connected.
- Make every button and switch reachable and usable with the keyboard.

## [3.5.0] - 2026-10-13

### Added

- Sort installed addons by type and filter them by type, such as maps or weapons.
- Optionally save an addon's Workshop icon when extracting it.

### Changed

- Description and changelog previews now look like Steam, with an option to use the app theme instead.
- Turn on accelerated rendering by default on Linux for smoother animations.

### Fixed

- Fix pasting a link after using the Link button adding a second link tag.
- Fix the Linux AppImage opening a blank window on Arch, Fedora and other newer distributions.
- Fix progress bar icons sitting off-center.
- Fix links not opening in the browser on Linux.

## [3.4.0] - 2026-10-09

### Added

- Optionally name extracted folders after the Workshop title and ID, and save Workshop details to a text file.
- Open `.gma` files from Linux file managers to extract them with nwmpublisher.

### Changed

- Require macOS 13.3 or newer.
- Show description and changelog previews side by side by default, keeping saved layouts.
- On Linux, setting `WEBKIT_DISABLE_COMPOSITING_MODE=0` now turns accelerated rendering back on.

### Fixed

- Include missing audio and video libraries in the Linux AppImage.
- Read the correct Workshop ID from GMA file names that end in the ID.
- Install missing Linux dependencies for media previews and opening files.
- On Linux, showing a file in the file manager no longer closes the app or fails for deleted files and names with special characters.

## [3.3.0] - 2026-10-08

### Added

- Add Discord Rich Presence support for the current screen and active jobs.
- Keep matching text in view when scrolling description and changelog previews, with a saved sync toggle.
- Add optional syntax highlighting, tag suggestions, and indentation to the BBCode editors.
- Preview images, GIFs, audio, video, and read-only Lua and text files inside addons.
- Preview VTF textures inside addons, showing the first frame of animated textures.
- Show YouTube, Steam store, and Workshop widgets in live BBCode previews.
- Switch description and changelog previews between stacked and side-by-side layouts.
- Save addons as GMA packages without publishing them.

### Changed

- Make addon details easier to read with a compact header and clearer metadata.
- Organize editor, changelog, and appearance settings into their own sections.
- Give addon descriptions a full-width Details tab and give the publisher more editing space.
- Keep the GMA filename and ignored file patterns in the publisher sidebar on every tab.

### Fixed

- Sanitize local GMA package names and reject unsafe filenames.
- Render BBCode in addon descriptions and make links clickable throughout previews.
- Open file previews inside the publisher instead of launching another app.

### Removed

- Remove the browser's right-click menu outside text boxes, and turn off developer tools.

## [3.2.0] - 2026-10-05

### Added

- Convert a Keep a Changelog section to BBCode when pasting it into the changelog editor. Undo once to keep the original text, or turn this off in Settings.
- Add a light theme. The app follows your system setting by default, and you can pick Dark or Light in Settings.
- Import the newest changes from the addon folder's CHANGELOG.md into the changelog editor.
- Convert pasted Markdown to BBCode in the description editor, or import the addon folder's README.md.
- Show the changelog's size and block changelogs that are too long for Steam before uploading.

### Changed

- Install alongside gmpublisher on Windows instead of replacing it.
- Block installing an older version of nwmpublisher over a newer one on Windows.
- Skip Markdown and CHANGELOG files, AI and editor folders such as .claude, .codex, .agents and .idea, .gitkeep files, and model source files when packing addons.

### Fixed

- Fix a checksum error when extracting or downloading addons made with older versions of gmpublisher.

## [3.1.3] - 2026-10-03

### Added

- Continue BBCode lists when pressing Enter in the description and changelog editors. Press Enter on an empty item to end the list, or Shift+Enter for a plain new line.
- Remove formatting by using the same button or shortcut again, and turn selected text into a link by pasting a URL over it.
- Add optional settings to close BBCode tags as you type and to wrap selected text when typing [.

### Changed

- Find old-format Workshop files and empty Workshop folders in the addon cleaner.

### Fixed

- Fix the addon cleaner listing addons that Steam downloads again after they are deleted.

## [3.1.2] - 2026-09-28

### Added

- Add a portable Windows ZIP that runs without the installer.
- Add a website with app screenshots and downloads for Windows, macOS and Linux.

### Changed

- Offer the portable Windows ZIP alongside the installer on the website.
- Use Windows, Apple and Linux logos for the website downloads.

## [3.1.1] - 2026-09-24

### Added

- Add an addon cleaner with live scan progress, Workshop names and icons, and a choice of Trash or permanent deletion.
- Add a checked-by-default option to launch nwmpublisher when the Windows installer finishes.
- Pre-fill changelogs with a reusable template or the last entered draft. Set the app default in Settings > Changelog and per-addon overrides in the publisher's Settings tab. Remember drafts even when an upload is cancelled, and keep folder-specific defaults after the first publish.
- Manage required addons by searching Garry's Mod Workshop items or pasting an item link or ID. Review additions and removals, then save separately from uploads, with conflict detection and partial-save feedback.
- Change published addons between Public, Friends only, Private, and Unlisted visibility from Workshop settings.
- Show creation and update dates, ban status, published and estimated archive sizes, subscribers, favourites, unique page views, comments, and vote counts in expandable Workshop details.

### Fixed

- Fix search and installed addon previews showing a previously selected addon.
- Fix the draft hint and publish button flickering while typing a changelog.
- Fix release builds failing to install frontend dependencies.
- Fix macOS builds failing when compiling archive extraction.
- Make extraction safer and improve cancellation.
- Reduce memory use and fix archive checksums.
- Improve publishing recovery and cleanup.
- Fix stalled downloads and collection errors.
- Restore job progress after reconnecting and tighten app security.
- Save settings reliably and recover damaged settings.
- Prevent outdated addon previews from enabling publishing.
- Give the addon's Settings tab more space around controls, option cards, and sections.
- Keep BBCode editor toolbars, previews, and footers from overlapping in smaller windows with formatting expanded.
- Fix the file browser showing "No files found" or a previous addon's files after loading an addon.
- Fix macOS release verification failing after disk image creation because the architecture check passed arguments in the wrong order.
- Match Workshop details and settings to the publisher's existing controls, neutral colours, and configured action colours.

## [3.1.0] - 2026-09-21

### Added

- Add `--no-open` to CLI extraction to suppress opening the output folder for that invocation.
- Filter My Workshop by Public, Friends only, Private, or Unlisted visibility, and sort the full collection by current subscribers, last updated, publication date, or title in either direction. Remember both choices across sessions.
- Show recursive file counts and sizes beside folders in the file browser, with footer totals for the current directory.
- Choose separately whether to open Workshop pages after publishing and folders after single-addon extraction. Existing behavior is preserved by default; required Steam agreement prompts and explicit Open actions remain available.
- Copy per-job diagnostics from failed publishing, downloading, and extraction jobs.
- Update an existing addon's description without selecting or uploading addon files, and open its previous change notes on Steam from the Changelog tab.
- Undo and redo typing, pasting, and BBCode formatting in both editors, using buttons or Ctrl/Cmd+Z, Ctrl+Y, and Ctrl/Cmd+Shift+Z. Each editor keeps its history across tab and fullscreen changes.
- Edit Workshop descriptions as plain text or BBCode when publishing or updating addons, with buttons for common Steam formatting. Untouched descriptions remain unchanged; invalid or oversized descriptions are rejected before upload.
- Include an optional changelog on an addon's initial Workshop upload, with Steam BBCode formatting buttons available for both initial uploads and updates.
- Preview description and changelog formatting as you type, with an Image BBCode button and images scaled to fit without cropping or stretching.
- Expand description and changelog editors to fill the app window with their live previews. Return with Back or Escape, and use Ctrl/Cmd shortcuts for every formatting button (shown in tooltips).
- Add buttons and shortcuts for horizontal rules, attributed quotes, literal BBCode, and tables in both editors, with table previews supporting borderless and equal-width columns.

### Changed

- Format file sizes and transfer rates using the selected application language and consistent IEC binary units (KiB, MiB, and KiB/s) throughout the interface.
- Replace the Linux ZIP with AppImage, DEB and RPM packages, and the macOS ZIP with a universal drag-to-Applications DMG. Bundle Steam's library with working launch paths, support optional Mac signing and notarization, and publish all platforms together with checksums after package checks pass.
- Upgrade to Tauri 2, Svelte 5, Vite 8, Rust 1.98.1, Node.js 26.9.0, and npm 12.0.2. Linux builds now use WebKitGTK 4.1.
- Replace the interface icons with Lucide icons.
- Use one main upload button with a dropdown for description-only updates or packaging and updating an addon. Remember the selected mode, and show exactly what the button will send.
- Keep the default Workshop preview image square, without circular cropping, borders, or shadows.
- Give the publishing file browser its own full-height tab, alongside Description and Changelog. Formatting toolbars and ignored-file patterns start collapsed.
- Use the new logo throughout the app, favicon, and packaged application icons.

### Fixed

- Document only supported CLI commands, report archive and extraction failures with their paths, and return nonzero exit codes for failed operations or invalid arguments. Show command-line output in the parent Windows console.
- Enable dropping one addon folder into the publishing File Browser using the same validation as browsing. Reject multiple paths and ignore drops when the browser is hidden or publishing is in progress.
- Clear Steam launch variables after connecting on Windows so browsers and folder windows opened by nwmpublisher do not inherit Garry's Mod's Steam identity and keep it marked as running after closing the publisher.
- Use the same normalized file manifest for publishing previews and packing, reject duplicate archive paths, and revalidate content and exclusions when publishing starts. Report traversal and whitelist errors instead of silently omitting files.
- Cancel publishing during preparation and packing, acknowledge cancellation before unlocking the publisher, and disable cancellation once Steam submission starts. Keep active uploads visible and release the publishing lock when a publishing command is rejected.
- Isolate each publishing job's archive and generated icons in its own temporary directory, upload only its GMA, and clean up after success, failure, or cancellation. Sanitize archive names consistently across platforms, including reserved names and uppercase extensions.
- Fix inconsistent addon ordering in the size analyzer and Rust compiler compatibility warnings.
- Preserve the operation, path, and underlying error when publishing or extracting files fails. Report extraction completion only after files and metadata are written and flushed, reject truncated archive reads, and return icon-generation errors instead of crashing or silently using another image.
- Show Steam error details in downloader tooltips for both separate error data and combined `KEY:details` messages.
- Keep the publishing details and upload button visible at the default window size by adapting the image preview height and tightening spacing.
- Replaced the old logo in the Windows installer's header banner.

## [3.0.0] - 2026-09-17

### Added

- Added an optional desktop shortcut to the Windows installer's feature selection.
- On first launch, nwmpublisher detects the settings left behind by an older gmpublisher install
  and offers to import them (destinations, local addon paths and preferences). Declining writes out
  fresh settings so the offer isn't repeated.

### Changed

- Reworded the support popup to credit Billy for GLua Enhanced and use a neutral dismissal label.
- **Renamed the app to `nwmpublisher`.** This covers the executable and installer, the window title,
  the CLI name, the `.gma` file association and MSI registry entries, the config, temp and log
  folders, and the WebSocket subprotocol.
- The update checker and the GitHub links now point at
  [DeisDev/nwmpublisher](https://github.com/DeisDev/nwmpublisher) instead of upstream gmpublisher.
- The Windows installer shares gmpublisher's upgrade code, so installing it replaces an existing
  gmpublisher installation. Settings are left in place and offered for import on first launch.
- Started an independent version line at 3.0.0.
- The installer matches every version of the shared product family and removes what it finds, so it
  can always be installed over an existing gmpublisher build, newer versions included.
- Set DeisDev as the MSI publisher and retained William Venner in the author credits.
- Published GMA files are no longer always named `gmpublisher.gma`. The file name now follows the
  addon title entered in the publish window, and can be overridden with any name you like.
- If no name is given, the packed file is named `publishedaddon.gma`.
- The default Workshop preview icon is now your Steam avatar with a white outline around it, instead
  of the gmpublisher logo.

### Removed

- Newly published Workshop items no longer get "Uploaded with gmpublisher" written into their
  description.
- The Steam status shown while the app is running no longer reads "In gmpublisher"; it now reads
  "In the Workshop".

### Fixed

- Fixed the support popup's links to open in the default browser.
- Fixed remaining Rust build warnings and updated Steam discovery and WebSocket dependencies to remove future-compatibility warnings.
- Fixed MSI linking for the `.gma` icon, validation of optional features, and installer registry paths.
- Load current settings before mounting the interface after an import, and show migration
  read or save failures without treating the migration as completed.
- The gmpublisher settings prompt no longer comes back after importing. It used to reappear on the
  restart that follows the import and only went away once the app was closed and opened again.
- Fixed MSI metadata, optional file associations, and shortcut registration.
- Embedded the WebView2 bootstrapper for checked, silent runtime installation.
- Fixed failed update checks and notification cleanup.
- Fixed MSI icon linking and unused-result warnings in release builds.
- Updated panic hooks and removed unnecessary mutable-static and unused bindings.
