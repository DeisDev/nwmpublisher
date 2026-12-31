# Contributing

Thanks for helping with nwmpublisher. Bug reports, suggestions, and questions go in [Issues](https://github.com/DeisDev/nwmpublisher/issues/new/choose). Problems with the original gmpublisher belong in [its repository](https://github.com/WilliamVenner/gmpublisher/issues).

## Setup

You need:

- Node.js 26.9.0 (see `.node-version`) and npm
- Rust through [rustup](https://rustup.rs), which uses the toolchain pinned in `src-tauri/rust-toolchain.toml`
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform

Then install dependencies from the repository root:

```sh
npm ci
```

Before running Rust tests for the first time, copy the bundled Steam library into the build folder:

```sh
node src-tauri/copySharedLibs.js
```

## Run and test

| Task | Directory | Command |
| --- | --- | --- |
| Run the desktop app | root | `npm run tauri -- dev` |
| Check the frontend | root | `npm run check` |
| Build the frontend | root | `npm run build` |
| Run the website | root | `npm run dev:site` |
| Build the website | root | `npm run build:site` |
| Run Rust tests | `src-tauri/` | `cargo test --locked` |

Steam must be running to test publishing and downloads. `npm run dev` alone starts only the web frontend, which does not work without Tauri.

## Write a guide

[Guides on the website](https://nwmpublisher.catsniffer.com/guides/) are Markdown files in `site/guides/`. The file name becomes the address, so `shrink-an-icon.md` appears at `/guides/shrink-an-icon/`. Start the file with these details:

```md
---
title: How to shrink a Workshop icon
description: One or two sentences for the guide list, search results, and link previews.
authors: YourGitHubName
published: 2027-01-15
updated: 2027-01-15
---
```

- `authors` are GitHub usernames, and each is credited with a link. Separate several with commas. Add yourself when you make a large change to someone else's guide.
- Answer the question in the first two sentences, then use `##` headings for the details.
- Put WebP screenshots in `site/screenshots/` and describe each one: `![What the image shows](../screenshots/name.webp)`. Check that they don't show private names or folders.
- HTML isn't supported. Mark code that people shouldn't copy, such as example output, as `text`.
- Run `npm run dev:site` to see the guide.

## Pull requests

- Keep each pull request focused on one change.
- Follow `.editorconfig`: tabs, UTF-8, and a final newline.
- Put desktop app text in `i18n/en.json` and website text in `site/i18n/en.json`.
- Add a short line under `Unreleased` in `CHANGELOG.md` for changes users will notice.
- Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for commit messages, such as `fix(publish): Keep the icon after a failed upload`.
- Make sure the builds and Rust tests above pass, and say how you tested the change.
