<script context="module">
	export const isPublishing = writable(false);
	export const remountAddonScroller = writable(false);
</script>

<script>
	import { _ } from 'svelte-i18n';
	import IconOptimizer from './IconOptimizer.svelte';
	import IgnoredPatterns from './IgnoredPatterns.svelte';
	import Modal from '../components/Modal.svelte';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import CloudUpload from '@lucide/svelte/icons/cloud-upload';
	import Package from '@lucide/svelte/icons/package';
	import Cross from '@lucide/svelte/icons/x';
	import Folder from '@lucide/svelte/icons/folder';
	import LinkOut from '@lucide/svelte/icons/external-link';
	import { tippyFollow, tippy, tippySticky } from '../tippy';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { saveSettings, settings } from '../settings.js';
	import { playSound } from '../sounds';
	import FileBrowser from './FileBrowser.svelte';
	import FilePreview from './FilePreview.svelte';
	import BBCodeEditor from './BBCodeEditor.svelte';
	import ChangelogEditor from './ChangelogEditor.svelte';
	import TranslationPicker from './TranslationPicker.svelte';
	import { markdownPasteToBBCode, markdownToBBCode } from '../bbcode';
	import { readAddonDocument } from '../addon-documents';
	import ChangelogDefaults from './ChangelogDefaults.svelte';
	import { writable } from 'svelte/store';
	import { Transaction, taskError, taskMessage } from '../transactions';
	import { showPrompt } from '../modals.js';
	import { changeFolderIgnored, changeIgnored } from '../ignored-patterns.js';
	import { starAfterPublish } from './GitHubStar.svelte';
	import { showInBrowse } from '../browse.js';
	import { formatSize } from '../format.js';
	import Loading from './Loading.svelte';
	import WorkshopDetails from './WorkshopDetails.svelte';
	import WorkshopSettings from './WorkshopSettings.svelte';
	import { translateError } from '../i18n';
	import { Steam } from '../steam';
	import { createEventDispatcher, onMount, onDestroy, tick } from 'svelte';
	import { publisherPresence } from '../discord.js';

	$: publisherPresence.set($preparePublish ? ($updatingAddon ? 'editing_addon' : 'preparing_addon') : null);
	onDestroy(() => publisherPresence.set(null));

	/** @type {import('svelte/store').Writable<import('../types').WorkshopItem | null>} */
	export let updatingAddon = null;
	export let preparePublish;
	const dispatch = createEventDispatcher();

	let settingsBusy = false;
	let settingsDirty = false;
	$: if (!$updatingAddon) settingsDirty = false;
	let settingsLoading = false;
	let workshopInfo = null;
	let workshopSettings;
	let changelogEditor;
	let changelogBusy = false;
	let changelogInvalid = null;
	let descriptionEditor;
	let importingReadme = false;
	let changelogSettingsBusy = false;
	let translationPicker;
	let translationLanguage = '';
	let translationDrafts = {};
	let translation = null;
	let translationName = '';
	let translationDescriptionError = null;
	let translationsBusy = false;
	let translationsInvalid = null;

	async function togglePreparePublish() {
		if (settingsBusy || changelogSettingsBusy) return false;
		if ($preparePublish && settingsDirty && !await showPrompt({ title: $_('workshop_settings'), message: $_('workshop_discard_unsaved'), confirmLabel: $_('workshop_discard'), danger: true })) return false;
		try {
			await changelogEditor.flush();
			await translationPicker.flush();
		} catch (error) {
			taskError(String(error));
			return false;
		}
		$preparePublish = !$preparePublish;
		return true;
	}

	async function leaveForBrowse(event) {
		if ($isPublishing || settingsBusy || changelogSettingsBusy) return;
		event.preventDefault();
		if (await togglePreparePublish()) event.detail();
	}

	function workshopSettingsSaved() {
		Steam.MyWorkshop = [];
		$remountAddonScroller = true;
	}

	// Drafts still being written would otherwise be saved again after the cleanup.
	const settleDrafts = () => Promise.allSettled([changelogEditor.flush(), translationPicker.flush()]);

	async function addonDeleted(event) {
		$preparePublish = false;
		await tick();
		$updatingAddon = null;
		dispatch('deleted', event.detail);
	}

	let picker;
	let selectedIcon = null;
	let iconBusy = false;
	$: gmaIconBase64 = selectedIcon?.dataUrl ?? $updatingAddon?.previewUrl;
	$: if (!$preparePublish) picker?.cancel();
	let gmaEntries = writable([]);
	let selectedEntry = null;
	let gmaSize;
	let readyForPublish = false;
	let ignoreGlobs = AppSettings.ignore_globs;
	// Patterns from the folder's addon.json, kept out of Settings because they belong to this addon only.
	let addonIgnore = [];
	// Saved patterns for this folder. The backend applies them itself.
	let folderIgnore = [];
	let ignoredCount = 0;
	let addonJsonPath = null;
	const noDetails = { title: '', addonType: 'default', tags: '' };
	let filledDetails = noDetails;

	let titleInput;
	let title = '';
	let savedTitle = '';
	let addonTypeInput;
	let changes = '';
	let gmaNameInput;
	let gmaNameTouched = false;
	let description = '';
	let descriptionTouched = false;
	let descriptionError = null;
	let publishMode = AppSettings.workshop_update_mode;
	let packageOnly = false;
	let packageResult = null;
	let savingPublishMode = false;
	let publishModeOpen = false;
	let publishActions;
	let publishModeButton;
	const titleMaxBytes = 128;
	const descriptionMaxBytes = 7999;
	const descriptionEncoder = new TextEncoder();
	let activeTab = 'files';
	let editorHistoryKey = 0;
	let ignoreOpen = false;
	$: patternCount = ignoreGlobs.length + folderIgnore.length + addonIgnore.length;
	const tabs = ['files', 'description', 'changelog', 'settings'];
	$: editorText = translationLanguage ? translation?.description ?? '' : description;
	$: descriptionBytes = descriptionEncoder.encode(editorText).length;
	$: titleError = descriptionEncoder.encode(title.trim()).length > titleMaxBytes ? 'ERR_TITLE_TOO_LONG'
		: title.includes('\0') ? 'ERR_TITLE_CONTAINS_NUL'
		: $updatingAddon && !title.trim() ? 'ERR_TITLE_EMPTY' : null;
	$: canUpdateTitle = !!$updatingAddon && titleError === null && title.trim() !== savedTitle.trim();
	$: canUpdateDescription = !!$updatingAddon && descriptionTouched && descriptionError === null
		&& description !== ($updatingAddon.description ?? '');
	$: hasTranslations = Object.keys(translationDrafts).length > 0;
	// A mode picked from the menu lasts until the addon closes when there is an upload record to compare with.
	let manualMode = null;
	let uploadChanges = null;
	let checkingChanges = false;
	let changesRequest = 0;
	let addonType = 'default';
	let originalTags = null;
	let publishedIcon = null;
	let changelogEdited = false;
	const tagKey = (type, tags) => [type, ...tags.filter(Boolean).sort()].join();
	$: if (!$preparePublish) manualMode = null;
	$: filesChanged = !!uploadChanges && uploadChanges.changed + uploadChanges.added + uploadChanges.removed > 0;
	$: needsPackage = filesChanged || iconBusy || (selectedIcon && selectedIcon !== publishedIcon)
		|| (changelogEdited && changes.trim().length > 0) || tagKey(addonType, chosenAddonTags) !== originalTags;
	$: detailsChanged = canUpdateTitle || canUpdateDescription || hasTranslations || titleError !== null || descriptionError !== null || translationsInvalid !== null;
	// Without a folder there are no files to upload, so changed details are sent by themselves.
	$: smartMode = !uploadChanges ? ((!pathValue || pathMissing) && detailsChanged ? 'description' : null) : needsPackage ? 'package'
		: detailsChanged ? 'description' : 'none';
	$: updateMode = manualMode ?? smartMode ?? publishMode;
	$: waitingForChanges = !packageOnly && !!$updatingAddon && checkingChanges && !manualMode;
	$: nothingToUpdate = !packageOnly && !!$updatingAddon && updateMode === 'none';
	$: descriptionOnly = !packageOnly && !!$updatingAddon && updateMode === 'description';
	$: canSubmit = !savingPublishMode && !changelogSettingsBusy && !waitingForChanges && !nothingToUpdate && (descriptionOnly
		? titleError === null && descriptionError === null && !translationsBusy && (canUpdateTitle || canUpdateDescription || hasTranslations)
		: readyForPublish && (packageOnly || (titleError === null && !iconBusy && !changelogBusy && descriptionError === null && !translationsBusy)));
	$: publishEnabled = canSubmit && !$isPublishing && !settingsBusy;
	$: publishLabel = packageOnly ? $_('package_only') : nothingToUpdate ? $_('no_changes') : descriptionOnly ? $_(!canUpdateTitle && titleError === null ? 'update_description' : canUpdateDescription || hasTranslations ? 'update_addon_title_description' : 'update_addon_title') : $_($updatingAddon ? 'package_update' : 'package_publish');
	$: publishReason = packageOnly || !$updatingAddon ? null
		: waitingForChanges ? $_('checking_changes')
		: !uploadChanges ? null
		: filesChanged ? $_('files_changed', { values: uploadChanges })
		: $_('files_unchanged');
	$: publishHelp = packageOnly ? $_('package_only_help') : nothingToUpdate ? $_('no_changes_help') : descriptionOnly ? $_('update_details_help') : $_($updatingAddon ? 'package_update_help' : 'package_publish_help');
	$: if (!$preparePublish || $isPublishing) publishModeOpen = false;
	$: if ($preparePublish) publishMode = AppSettings.workshop_update_mode;

	async function selectPublishMode(mode) {
		if ($isPublishing || savingPublishMode) return;
		packageOnly = mode === 'local';
		publishModeOpen = false;
		publishModeButton.focus();
		if (packageOnly) return;
		if ($updatingAddon) manualMode = mode;
		if (uploadChanges || checkingChanges) return;
		publishMode = mode;
		if (!$updatingAddon || mode === AppSettings.workshop_update_mode) return;
		savingPublishMode = true;
		try {
			await saveSettings({ workshop_update_mode: mode });
			AppSettings.workshop_update_mode = mode;
		} catch {
			return;
		} finally {
			savingPublishMode = false;
		}
	}

	async function checkChanges(quiet = false) {
		const request = ++changesRequest;
		if (!quiet) uploadChanges = null;
		if (!$updatingAddon || !validatedPath) {
			checkingChanges = false;
			return;
		}
		checkingChanges = !quiet || checkingChanges;
		let next = null;
		try {
			next = await invoke('upload_changes', { addonId: $updatingAddon.id, contentPath: validatedPath, addonIgnore });
		} catch (error) {
			if (request === changesRequest) console.warn('Could not compare the addon with its last upload:', error);
		}
		if (request !== changesRequest) return;
		uploadChanges = next;
		checkingChanges = false;
	}

	// Files are often edited in another program while the publisher is open.
	function onWindowFocus() {
		if (!$preparePublish || $isPublishing) return;
		findMissingFolder();
		checkChanges(true);
		changelogEditor?.refreshHistory();
	}

	function dismissPublishMode(event) {
		if (publishModeOpen && !publishActions.contains(event.target)) publishModeOpen = false;
	}

	function onKeydown(event) {
		if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && $preparePublish) {
			// Only while the publisher is on top, not the full-screen editor or a dialog opened from it.
			if (document.querySelectorAll('dialog:modal').length !== 1) return;
			event.preventDefault();
			event.stopPropagation();
			if (event.repeat) return;
			// A folder typed but not left yet has to be checked before it can be published.
			if (pathInput.value !== pathValue) onPathChanged(pathInput.value, true);
			else if (publishEnabled) publish();
			return;
		}
		if (publishModeOpen && event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			publishModeOpen = false;
			publishModeButton.focus();
		}
	}

	function convertDescriptionPaste(text) {
		return AppSettings.bbcode_convert_pasted_markdown ? markdownPasteToBBCode(text) : null;
	}

	async function importReadme() {
		importingReadme = true;
		try {
			const text = await readAddonDocument(pathValue, 'readme', 'README.md');
			if (text !== null) descriptionEditor.insert(markdownToBBCode(text));
		} finally {
			importingReadme = false;
		}
	}

	function onDescriptionInput(event) {
		description = event.detail;
		descriptionTouched = true;
		descriptionError = descriptionEncoder.encode(description).length > descriptionMaxBytes
			? 'ERR_DESCRIPTION_TOO_LONG'
			: description.includes('\0') ? 'ERR_DESCRIPTION_CONTAINS_NUL' : null;
		checkForm();
	}

	function onEditorInput(event) {
		if (translationLanguage) translationPicker.setDescription(event.detail);
		else onDescriptionInput(event);
	}

	function translationsPublished(publishingAddon, sent, failures = []) {
		if ($updatingAddon === publishingAddon) translationPicker.published(sent, failures);
		if (!failures.length) return;
		const list = failures.map(failure => $_('translation_failure', { values: { language: translationPicker.nameOf(failure.language), error: translateError(failure.error) } })).join('\n');
		showPrompt({ title: $_('translation_results_title'), message: $_('translation_failures', { values: { failures: list } }) });
	}

	function onTabKeydown(event, index) {
		let next;
		if (event.key === 'ArrowRight') next = (index + 1) % tabs.length;
		else if (event.key === 'ArrowLeft') next = (index + tabs.length - 1) % tabs.length;
		else if (event.key === 'Home') next = 0;
		else if (event.key === 'End') next = tabs.length - 1;
		else return;
		event.preventDefault();
		activeTab = tabs[next];
		event.currentTarget.parentElement.children[next].focus();
	}

	let pathInput;
	let pathInputContainer;
	let pathValue = '';
	let pathFailMessage = null;
	let rejectedFiles = null;
	let pathMissing = false;
	let addonSession = 0;
	let pathRequest = 0;
	let pathPending = false;
	let validatedPath = null;
	$: if (!$preparePublish || pathPending || !$gmaEntries.some(entry => entry.path === selectedEntry)) selectedEntry = null;
	onDestroy(() => { addonSession++; pathRequest++; });

	// The preview image the backend uploads when no icon is chosen: the user's Steam avatar
	let defaultIconUrl = '/img/steam_anonymous.jpg';
	function refreshDefaultIcon() {
		invoke('default_workshop_icon').then(icon => {
			if (icon) defaultIconUrl = 'data:image/png;base64,' + icon;
		}).catch(error => {
			defaultIconUrl = null;
			taskError(translateError(String(error)));
		});
	}
	refreshDefaultIcon();
	$: if ($preparePublish) refreshDefaultIcon();
	function browseAddon() {
		const session = addonSession;
		const request = pathRequest;
		dialog.open({ directory: true }).then(path => {
			if (session === addonSession && request === pathRequest && path && path.length > 0) {
				onPathChanged(path);
			}
		});
	}

	function browseIcon() {
		picker.browse();
	}
	function removeIcon() {
		picker?.cancel();
		selectedIcon = null;
	}

	function forgetAddonJson() {
		addonIgnore = [];
		folderIgnore = [];
		addonJsonPath = null;
	}

	// Details filled in from another folder count as empty, so they never end up on the wrong addon.
	async function loadAddonJson(path, current) {
		let json = null;
		let failure = null;
		if (AppSettings.read_addon_json) {
			try {
				json = await invoke('read_addon_json', { contentPath: path });
			} catch (error) {
				failure = error;
			}
		}
		// A folder that can't be read is reported by the file check.
		const folderPatterns = await invoke('get_folder_ignore', { contentPath: path }).catch(() => []);
		if (!current()) return;
		if (failure !== null) taskError($_('addon_json_failed', { values: { error: String(failure) } }));
		addonJsonPath = path;
		addonIgnore = [...new Set(json?.ignore)];
		folderIgnore = folderPatterns;
		if ($updatingAddon) return;

		const details = { title: json?.title ?? '', addonType: json?.type ?? 'default', tags: (json?.tags ?? []).join() };
		if ([noDetails.title, filledDetails.title].includes(titleInput.value.trim())) {
			titleInput.value = title = details.title;
			if (!gmaNameTouched) gmaNameInput.value = gmaNameFromTitle(details.title);
		}
		if ([noDetails.addonType, filledDetails.addonType].includes(addonTypeInput.value)) addonTypeInput.value = details.addonType;
		if ([noDetails.tags, filledDetails.tags].includes(chosenAddonTags.filter(Boolean).join())) {
			chosenAddonTags = [0, 1, 2].map(index => json?.tags[index] ?? null);
		}
		filledDetails = details;
	}

	// The folder is kept as soon as it is chosen, not only after an upload.
	function rememberPath(path) {
		if (!$updatingAddon) return;
		const { id } = $updatingAddon;
		const paths = AppSettings.my_workshop_local_paths;
		if ((paths[id] ?? '') === path) return;
		if (path) paths[id] = path;
		else delete paths[id];
		invoke('remember_addon_path', { addonId: id, path: path || null }).catch(error => taskError($_('settings_save_failed') + ': ' + translateError(String(error))));
	}

	async function checkPath(path, successSound, reread = false) {
		const session = addonSession;
		const request = ++pathRequest;
		const current = () => session === addonSession && request === pathRequest && pathValue === path;
		pathValue = path;
		pathPending = true;
		pathMissing = false;
		validatedPath = null;
		pathFailMessage = null;
		rejectedFiles = null;
		$gmaEntries = [];
		gmaSize = null;
		readyForPublish = false;
		checkChanges();
		checkingChanges = !!$updatingAddon;
		tippyFollow(pathInputContainer, null);
		if (reread || addonJsonPath !== path) {
			ignoredCount = 0;
			await loadAddonJson(path, current);
			if (!current()) return;
		}
		return invoke('verify_whitelist', { path, addonIgnore }).then(([entries, size]) => {
			if (!current()) return;
			pathPending = false;
			validatedPath = path;
			rememberPath(path);
			checkChanges();

			$gmaEntries = entries;
			gmaSize = size;
			invoke('total_ignored_files', { path, addonIgnore }).then(count => {
				if (current()) ignoredCount = count;
			}, error => {
				console.warn('Could not count the ignored files:', error);
				if (current()) ignoredCount = 0;
			});

			pathFailMessage = null;
			rejectedFiles = null;
			tippyFollow(pathInputContainer, pathFailMessage);

			pathValue = path;

			if (successSound) playSound('success');

			checkForm();

		}, (err) => {
			if (!current()) return;
			pathPending = false;
			checkingChanges = false;

			$gmaEntries = [];
			pathValue = pathInput.value;
			pathFailMessage = translateError(err);
			pathMissing = err === 'ERR_INVALID_CONTENT_PATH';
			rejectedFiles = String(err).match(/^ERR_WHITELIST:([\s\S]+)$/)?.[1].split('\n') ?? null;

			// The file browser shows rejected files and missing folders itself.
			tippyFollow(pathInputContainer, rejectedFiles || pathMissing ? null : pathFailMessage);
			playSound('error');

			pathValue = path;

			checkForm();

		});
	}

	$: if ($preparePublish) findMissingFolder();

	// Loads a missing folder once it is back, for example after connecting its drive.
	async function findMissingFolder() {
		const path = pathValue;
		if (!pathMissing || !await invoke('check_dir', { path })) return;
		if (pathMissing && path === pathValue) checkPath(path, false, true);
	}

	async function onPathChanged(path, playSound) {
		if (path.length > 0) {
			await checkPath(path, playSound, true);
		} else {
			pathRequest++;
			pathPending = false;
			validatedPath = null;
			forgetAddonJson();
			checkChanges();
			$gmaEntries = [];
			gmaSize = null;
			pathFailMessage = null;
			rejectedFiles = null;
			tippyFollow(pathInputContainer, pathFailMessage);
			pathValue = '';
			pathMissing = false;
			rememberPath('');
			checkForm(false);
		}
	}

	// Keeps the suggested .gma name in the same shape the backend accepts
	function gmaNameFromTitle(title) {
		return title
			.replace(/[/\\:*?"<>|]/g, '')
			.replace(/\s+/g, ' ')
			.trim()
			.replace(/\.+$/, '')
			.trim();
	}

	function onTitleChanged() {
		title = titleInput.value;
		if (!gmaNameTouched && gmaNameInput) {
			gmaNameInput.value = gmaNameFromTitle(titleInput.value);
		}
		checkForm();
	}

	function onGmaNameInput() {
		// Stop following the title once the user has typed their own name.
		// Clearing the field falls back to "publishedaddon.gma".
		gmaNameTouched = true;
	}

	function trackAddonTitle(title) {
		gmaNameTouched = false;
		if (gmaNameInput) gmaNameInput.value = gmaNameFromTitle(title ?? '');
	}

	let tagChoiceContainer;
	let chosenAddonTags = [null, null, null];
	const addonTags = ['fun', 'roleplay', 'scenic', 'movie', 'realism', 'cartoon', 'water', 'comic', 'build'];
	const addonTypes = ['ServerContent', 'gamemode', 'map', 'weapon', 'vehicle', 'npc', 'tool', 'effects', 'model', 'entity'];
	function tagChosen() {
		const chosen = [];
		tagChoiceContainer.querySelectorAll(':scope > .tag-choice').forEach((choice, i) => {
			if (choice.value !== 'default') {
				if (chosen.findIndex(choice => choice === choice.value) !== -1) {
					choice.value = 'default';
					chosen[i] = null;
				} else {
					chosen[i] = choice.value;
				}
			}
		});
		chosenAddonTags = chosen;
	}

	function openEntry(path) {
		invoke('open', { path: pathValue + PATH_SEPARATOR + path });
	}

	function openAddon() {
		invoke('open', { path: pathValue });
	}

	function ignoredChanged() {
		ignoreGlobs = AppSettings.ignore_globs;
		if (pathValue.length > 0) checkPath(pathValue);
		changelogEditor?.refreshHistory();
	}

	async function changeFromList(path, pattern, allAddons, ignored) {
		let changed;
		try {
			if (allAddons) {
				changed = await changeIgnored(pattern, ignored);
			} else {
				let patterns;
				[patterns, changed] = await changeFolderIgnored(path, pattern, ignored);
				if (path === pathValue) folderIgnore = patterns;
			}
		} catch {
			return false; // The error is already shown.
		}
		if (changed) ignoredChanged();
		return changed;
	}

	// Files and folders belong to this addon, but a file type is usually unwanted everywhere.
	async function ignoreFromList(pattern, allAddons = false) {
		const path = pathValue;
		if (!await changeFromList(path, pattern, allAddons, true)) return;
		taskMessage($_(allAddons ? 'ignored_patterns.added_all' : 'ignored_patterns.added', { values: { pattern } }), {
			label: $_('undo'),
			run: () => changeFromList(path, pattern, allAddons, false)
		});
	}

	// The file list is checked once here rather than after every change in the dialog.
	function closeIgnored(event) {
		ignoreOpen = false;
		if (event.detail) ignoredChanged();
	}

	async function publish() {
		if (savingPublishMode || settingsBusy || changelogSettingsBusy) return;
		if (packageOnly) return packageAddon();
		if (descriptionOnly) return publishDetails();
		if (iconBusy || !readyForPublish || titleError || descriptionError || $isPublishing || changelogBusy) return;
		const publishingAddon = $updatingAddon;
		const titleUpdate = canUpdateTitle ? title.trim() : null;
		const descriptionUpdate = descriptionTouched ? description : null;
		const translations = translationDrafts;
		const icon = selectedIcon;
		const publishedTags = tagKey(addonTypeInput.value, chosenAddonTags);
		$isPublishing = true;

		const request = {
			contentPathSrc: pathValue,
			title: titleInput.value.trim(),
			rename: titleUpdate !== null,
			description: descriptionUpdate,
			tags: chosenAddonTags.filter(tag => !!tag),
			addonType: addonTypeInput.value,
			gmaName: gmaNameInput.value.trim(),
			iconPath: selectedIcon ? { data: selectedIcon.dataUrl } : null,
			upscale: false,
			updateId: publishingAddon?.id,
			changes: changes || null,
			translations,
			ignore: addonIgnore,
		};
		Promise.all([changelogEditor.flush(), translationPicker.flush()]).then(() => {
			playSound('success');
			return invoke('publish', { request });
		}).then(transactionId => {
			const transaction = new Transaction(transactionId, transaction => {
				return $_(transaction.status ?? 'PUBLISH_PACKING', { values: {
					pct: transaction.progress,
					data: $formatSize((transaction.progress / 100) * gmaSize),
					dataTotal: $formatSize(gmaSize)
				}});
			}, true, starAfterPublish);

			transaction.listen(event => {
				if (event.finished) {
					if (titleUpdate !== null) titlePublished(publishingAddon, titleUpdate);
					if (descriptionUpdate !== null) {
						if (publishingAddon) publishingAddon.description = descriptionUpdate;
						if (publishingAddon && $updatingAddon === publishingAddon && description === descriptionUpdate) descriptionTouched = false;
					}
					$remountAddonScroller = true;
					Steam.MyWorkshop = [];
					if (publishingAddon && $updatingAddon?.id === publishingAddon.id) {
						workshopSettings?.refresh();
						originalTags = publishedTags;
						publishedIcon = icon;
						changelogEdited = false;
						manualMode = null;
						checkChanges();
						changelogEditor.refreshHistory();
					}
					translationsPublished(publishingAddon, translations, event.data?.translationFailures);
					if (AppSettings.open_workshop_after_publish && AppSettings.open_workshop_pages_in_app && event.data?.workshopId) {
						showInBrowse(event.data.workshopId);
						if ($preparePublish) togglePreparePublish();
					}
					if (event.data?.cleanupWarnings?.length) showPrompt({ title: $_('job_cleanup_warning'), message: $_('publish_cleanup_warning') + '\n\n' + event.data.cleanupWarnings.join('\n') });
					if (event.data?.settingsError) taskError($_('changelog_defaults.published_save_error', { values: { error: event.data.settingsError } }));
				}

				if (event.finished || event.error || event.cancelled || event.state === 'unknown') {
					$isPublishing = false;
				}
			});
		}).catch(error => {
			$isPublishing = false;
			taskError(translateError(String(error)));
		});
	}

	async function packageAddon() {
		if (!readyForPublish || $isPublishing) return;
		const session = addonSession;
		const size = gmaSize;
		const request = {
			contentPath: pathValue,
			title: titleInput.value.trim(),
			addonType: addonTypeInput.value,
			tags: chosenAddonTags.filter(Boolean),
			ignore: addonIgnore,
		};
		$isPublishing = true;
		packageResult = null;
		try {
			const destination = await dialog.save({
				title: $_('package_only'),
				defaultPath: await invoke('resolve_gma_file_name', { gmaName: gmaNameInput.value }),
				filters: [{ name: $_('gma_archive'), extensions: ['gma'] }],
			});
			if (!destination || session !== addonSession) {
				$isPublishing = false;
				return;
			}
			const id = await invoke('package_addon', { request: { ...request, destination } });
			new Transaction(id, transaction => $_(transaction.status ?? 'PUBLISH_PACKING', { values: {
				pct: transaction.progress,
				data: $formatSize((transaction.progress / 100) * size),
				dataTotal: $formatSize(size),
			} })).listen(event => {
				if (event.finished && session === addonSession) {
					packageResult = event.data.path;
					playSound('success');
				}
				if (event.finished || event.error || event.cancelled) $isPublishing = false;
			});
		} catch (error) {
			$isPublishing = false;
			taskError(translateError(String(error)));
		}
	}

	function titlePublished(addon, published) {
		addon.title = published;
		if ($updatingAddon === addon) savedTitle = published;
	}

	async function publishDetails() {
		if (!canSubmit || $isPublishing || settingsBusy || changelogSettingsBusy) return;
		const publishingAddon = $updatingAddon;
		const titleUpdate = canUpdateTitle ? title.trim() : null;
		const descriptionUpdate = canUpdateDescription ? description : null;
		const translations = translationDrafts;
		const historyKey = editorHistoryKey;
		$isPublishing = true;

		try {
			await translationPicker.flush();
			const transactionId = await invoke('publish_details', {
				addonId: publishingAddon.id,
				title: titleUpdate,
				description: descriptionUpdate,
				translations,
			});
			const transaction = new Transaction(transactionId, transaction => $_(transaction.status ?? (descriptionUpdate !== null ? 'PUBLISH_UPDATING_DESCRIPTION' : titleUpdate !== null ? 'PUBLISH_UPDATING_TITLE' : 'PUBLISH_UPDATING_TRANSLATIONS'), { values: { pct: transaction.progress } }));
			transaction.listen(event => {
				if (event.finished) {
					if (titleUpdate !== null) titlePublished(publishingAddon, titleUpdate);
					if (descriptionUpdate !== null) {
						publishingAddon.description = descriptionUpdate;
						if ($updatingAddon === publishingAddon && editorHistoryKey === historyKey && description === descriptionUpdate) descriptionTouched = false;
					}
					$remountAddonScroller = true;
					Steam.MyWorkshop = [];
					playSound('success');
					if ($updatingAddon?.id === publishingAddon.id) workshopSettings?.refresh();
					translationsPublished(publishingAddon, translations, event.data?.translationFailures);
					if (event.data?.settingsError) taskError($_('changelog_defaults.published_save_error', { values: { error: event.data.settingsError } }));
				}
				if (event.finished || event.error || event.cancelled || event.state === 'unknown') $isPublishing = false;
			});
		} catch (error) {
			$isPublishing = false;
			taskError(translateError(String(error)));
		}
	}

	async function openChangeNotes(event) {
		try {
			await invoke('open_url', { url: event.currentTarget.href });
		} catch (error) {
			taskError(String(error));
		}
	}

	function isFormValid() {
		if (pathPending || validatedPath !== pathValue) return false;
		if (pathValue.length === 0 || pathFailMessage !== null) return false;

		if (titleInput.value.trim().length === 0) return false;

		if (addonTypeInput.value === 'default') return false;

		return true;
	}

	function checkForm(sound) {
		addonType = addonTypeInput.value;
		const isValid = isFormValid();
		if (isValid !== readyForPublish) {
			readyForPublish = isValid;
			if (sound !== false) {
				if (readyForPublish) {
					playSound('btn-on');
				} else {
					playSound('btn-off');
				}
			}
		}
	}

	const tagSearchMax = Math.max(addonTypes.length, addonTags.length);
	onMount(() => updatingAddon.subscribe(async updatingAddon => {
		const session = ++addonSession;
		pathRequest++;
		pathPending = false;
		pathMissing = false;
		validatedPath = null;
		forgetAddonJson();
		filledDetails = noDetails;
		readyForPublish = false;
		$gmaEntries = [];
		gmaSize = null;
		workshopInfo = updatingAddon;
		editorHistoryKey += 1;
		activeTab = 'files';
		packageOnly = false;
		packageResult = null;
		manualMode = null;
		uploadChanges = null;
		checkingChanges = false;
		changesRequest++;
		publishedIcon = null;
		ignoreOpen = false;
		description = updatingAddon?.description ?? '';
		descriptionTouched = false;
		descriptionError = null;

		removeIcon();
		if (!updatingAddon) {
			$gmaEntries = [];
			gmaSize = null;
			readyForPublish = false;
			titleInput.value = title = savedTitle = '';
			addonTypeInput.value = 'default';
			pathInput.value = '';
			pathValue = '';
			pathFailMessage = null;
			rejectedFiles = null;
			chosenAddonTags = [null, null, null];
			trackAddonTitle('');
			return;
		}

		addonTypeInput.value = 'default';
		addonTypeInput = addonTypeInput;

		chosenAddonTags = [null, null, null];
		let chosen = 0;
		for (let i = 0; i < updatingAddon.tags.length; i++) {
			if (updatingAddon.tags[i] === 'ServerContent') {
				addonTypeInput.value = 'ServerContent';
				addonTypeInput = addonTypeInput;
				continue;
			}
			if (updatingAddon.tags[i] === 'Addon') continue;

			const tag = updatingAddon.tags[i].toLowerCase();
			let search = -1;
			while (++search < tagSearchMax) {
				if (addonTags[search] === tag) {
					chosenAddonTags[chosen++] = tag;
				} else if (addonTypes[search] === tag) {
					addonTypeInput.value = tag;
					addonTypeInput = addonTypeInput;
				}
			}
		}
		chosenAddonTags = chosenAddonTags;
		addonType = addonTypeInput.value;
		originalTags = tagKey(addonType, chosenAddonTags);

		titleInput.value = title = savedTitle = updatingAddon.title;
		titleInput = titleInput;

		trackAddonTitle(updatingAddon.title);

		if (updatingAddon.id in AppSettings.my_workshop_local_paths) {
			await onPathChanged(AppSettings.my_workshop_local_paths[updatingAddon.id]);
			if (session !== addonSession) return;
		} else {
			pathValue = '';
			pathFailMessage = null;
			rejectedFiles = null;
		}

		checkForm(false);
	}));

	async function publishIcon() {
		if ($isPublishing || settingsBusy || changelogSettingsBusy || iconBusy || !selectedIcon || !$updatingAddon) return;
		const publishingAddon = $updatingAddon;
		const icon = selectedIcon;
		$isPublishing = true;
		playSound('success');

		invoke('publish_icon', {

			iconPath: { data: icon.dataUrl },
			upscale: false,
			addonId: publishingAddon.id,

		}).then(transactionId => {
			const transaction = new Transaction(transactionId, transaction => {
				return $_(transaction.status ?? 'PUBLISH_PROCESSING_ICON', { values: {
					pct: transaction.progress,
					data: $formatSize((transaction.progress / 100) * gmaSize),
					dataTotal: $formatSize(gmaSize)
				}});
			});

			transaction.listen(event => {
				if (event.finished) {
					$remountAddonScroller = true;
					Steam.MyWorkshop = [];
					if ($updatingAddon?.id === publishingAddon.id) {
						workshopSettings?.refresh();
						publishedIcon = icon;
					}
				}

				if (event.finished || event.error || event.cancelled || event.state === 'unknown') {
					$isPublishing = false;
				}
			});
		}).catch(error => {
			$isPublishing = false;
			taskError(translateError(String(error)));
		});
	}
</script>

<svelte:window on:focus={onWindowFocus} on:click={dismissPublishMode} on:focusin={dismissPublishMode} on:keydown|capture={onKeydown}/>

<Modal id="prepare-publish" active={$preparePublish} cancel={togglePreparePublish}>
	<div id="details-container" class="hide-scroll">
		{#if $updatingAddon}
			<div id="ws-link" on:workshoplink={leaveForBrowse}><a class="color" href="https://steamcommunity.com/sharedfiles/filedetails/?id={$updatingAddon.id}" target="_blank">{$_('workshop_page')}{#if !$settings.open_workshop_pages_in_app || $isPublishing}<LinkOut class="icon" size=".8rem"/>{/if}</a></div>
		{/if}

		{#if gmaIconBase64}
			<button type="button" id="icon-container" aria-label={$_(selectedIcon ? 'icon_options' : 'choose_icon')} on:click={browseIcon}>
				<span id="addon-icon-background" style="background-image: url('{gmaIconBase64}')"></span>
				<span id="addon-icon"><img src={gmaIconBase64} alt=""/></span>
			</button>
		{:else}
			<button type="button" id="icon-container" aria-label={$_('choose_icon')} on:click={browseIcon} use:tippySticky={$_('default_icon_tip')}>
				<span id="addon-icon-background" style="background-image: url('{defaultIconUrl}')"></span>
				<span id="addon-icon"><img src={defaultIconUrl} alt=""/></span>
			</button>
		{/if}
		<div id="icon-browse-container">
			{#if selectedIcon}
				<button type="button" id="icon-browse" on:click={removeIcon}><Cross class="icon" size="1rem"/>{$_($updatingAddon ? 'workshop_undo' : 'remove_icon')}</button>
			{:else}
				<button type="button" id="icon-browse" on:click={browseIcon}><Folder class="icon" size="1rem"/>{$_('browse')}</button>
			{/if}
			{#if $updatingAddon && !$isPublishing}
				<button type="button" id="icon-publish" aria-label={$_('publish_icon')} aria-disabled={iconBusy || !selectedIcon} on:click={publishIcon} use:tippy={$_('publish_icon')} class:disabled={iconBusy || !selectedIcon}><CloudUpload class="icon" size="1rem"/></button>
			{/if}
		</div>
		<IconOptimizer bind:this={picker} bind:result={selectedIcon} bind:busy={iconBusy}
			upscale={AppSettings.upscale_addon_icon} disabled={$isPublishing}/>

		<div>
			<input type="text" id="title" aria-label={$_('addon_title')} placeholder={$_('addon_title')} disabled={$isPublishing} class:error={titleError} aria-invalid={!!titleError} aria-describedby={titleError ? 'title-error' : null} bind:this={titleInput} on:input={onTitleChanged} on:change={onTitleChanged}/>
			{#if titleError}<p id="title-error" role="alert">{$_(titleError)}</p>{/if}
		</div>

		<select id="addon-type" bind:this={addonTypeInput} on:blur={checkForm} on:change={checkForm}>
			<option value="default" selected hidden disabled>{$_('addon_type')}</option>
			{#each addonTypes as addonType}
				<option value={addonType}>{$_('addon_types.' + addonType)}</option>
			{/each}
		</select>

		<div id="addon-tags" bind:this={tagChoiceContainer}>
			<select on:change={tagChosen} class="tag-choice" value={chosenAddonTags[0] ?? 'default'}>
				<option value="default">{$_('tag_1')}</option>
				{#each addonTags as tag}
					{#if chosenAddonTags.findIndex(choice => choice === tag) === -1}
						<option value={tag}>{$_('addon_tags.' + tag)}</option>
					{:else}
						<option value={tag} disabled>{$_('addon_tags.' + tag)}</option>
					{/if}
				{/each}
			</select>
			<select on:change={tagChosen} class="tag-choice" value={chosenAddonTags[1] ?? 'default'}>
				<option value="default">{$_('tag_2')}</option>
				{#each addonTags as tag}
					{#if chosenAddonTags.findIndex(choice => choice === tag) === -1}
						<option value={tag}>{$_('addon_tags.' + tag)}</option>
					{:else}
						<option value={tag} disabled>{$_('addon_tags.' + tag)}</option>
					{/if}
				{/each}
			</select>
			<select on:change={tagChosen} class="tag-choice" value={chosenAddonTags[2] ?? 'default'}>
				<option value="default">{$_('tag_3')}</option>
				{#each addonTags as tag}
					{#if chosenAddonTags.findIndex(choice => choice === tag) === -1}
						<option value={tag}>{$_('addon_tags.' + tag)}</option>
					{:else}
						<option value={tag} disabled>{$_('addon_tags.' + tag)}</option>
					{/if}
				{/each}
			</select>
		</div>

		<div id="publish-actions" bind:this={publishActions}>
			<button type="button" id="publish-btn" on:click={publish} disabled={!publishEnabled} aria-keyshortcuts="Control+Enter Meta+Enter" use:tippy={`${$_('shortcuts.keys.ctrl')}+${$_('shortcuts.keys.enter')}`} aria-describedby={publishReason ? 'publish-reason publish-help' : 'publish-help'}>
				{#if $isPublishing}
					<Loading size="1.1rem"/>
				{:else if packageOnly}
					<Package class="icon" size="1.1rem"/>
				{:else}
					<CloudUpload class="icon" size="1.1rem"/>
				{/if}
				<span>{publishLabel}</span>
			</button>
			<button type="button" id="publish-mode-button" bind:this={publishModeButton} on:click={() => publishModeOpen = !publishModeOpen} disabled={$isPublishing || savingPublishMode} aria-label={$_('choose_publish_action')} aria-expanded={publishModeOpen} aria-controls="publish-modes">
				<ChevronDown class="icon" size="1rem"/>
			</button>
			<div id="publish-modes" role="group" aria-label={$_('choose_publish_action')} hidden={!publishModeOpen}>
				{#if $updatingAddon}
					<button type="button" aria-pressed={descriptionOnly} on:click={() => selectPublishMode('description')} disabled={$isPublishing || savingPublishMode}>{$_('details_only')}</button>
				{/if}
				<button type="button" aria-pressed={!packageOnly && !descriptionOnly && !nothingToUpdate} on:click={() => selectPublishMode('package')} disabled={$isPublishing || savingPublishMode}>{$_($updatingAddon ? 'package_update' : 'package_publish')}</button>
				<button type="button" aria-pressed={packageOnly} on:click={() => selectPublishMode('local')} disabled={$isPublishing || savingPublishMode}>{$_('package_only')}</button>
			</div>
		</div>
		{#if publishReason}<p id="publish-reason" role="status">{publishReason}</p>{/if}
		<p id="publish-help" aria-live="polite">{publishHelp}</p>
		{#if packageResult}
			<div class="package-result" role="status">
				<span>{$_('package_saved')}</span>
				<span class="select package-path">{packageResult}</span>
				<button type="button" on:click={() => invoke('open_file_location', { path: packageResult })}>{$_('open_folder')}</button>
			</div>
		{/if}
		<div class="file-options">
			<div class="path-container" id="gma-name-container" use:tippy={$_('gma_file_name_tip')}>
				<input type="text" id="gma-name" aria-label={$_('gma_file_name_placeholder')} placeholder={$_('gma_file_name_placeholder')} bind:this={gmaNameInput} on:input={onGmaNameInput}/>
				<div class="extension">.gma</div>
			</div>
			<button type="button" id="ignore" aria-haspopup="dialog" on:click={() => ignoreOpen = true}>
				<span>{$_('ignored_file_patterns')}</span>
				{#if patternCount}<span class="ignore-count">{patternCount}</span>{/if}
			</button>
			{#if ignoreOpen}<IgnoredPatterns bind:addonIgnore bind:folderIgnore contentPath={pathValue || null} on:close={closeIgnored}/>{/if}
			{#if $updatingAddon && workshopInfo}<WorkshopDetails item={workshopInfo} estimatedSize={pathValue ? gmaSize : null} refresh={() => workshopSettings.refresh()} refreshing={settingsLoading} disabled={$isPublishing || settingsBusy || changelogSettingsBusy}/>{/if}
		</div>
	</div>

	<div id="publish-workspace">
		<div class="workspace-tabs" role="tablist" aria-label={$_('publish_tabs.label')}>
			{#each tabs as tab, index}
				<button type="button" role="tab" id={`publish-tab-${tab}`} aria-controls={`publish-panel-${tab}`} aria-selected={activeTab === tab} tabindex={activeTab === tab ? 0 : -1} class:invalid={(tab === 'description' && (descriptionError !== null || translationsInvalid !== null)) || (tab === 'changelog' && changelogInvalid !== null)} on:click={() => activeTab = tab} on:keydown={event => onTabKeydown(event, index)}>{$_('publish_tabs.' + tab)}{#if tab === 'settings' && settingsDirty}<span class="pending-dot" aria-label={$_('workshop_unsaved')}> •</span>{/if}</button>
			{/each}
		</div>
		<div id="publish-panel-files" class="workspace-panel files-panel" role="tabpanel" aria-labelledby="publish-tab-files" tabindex="0" hidden={activeTab !== 'files'}>
			<div class="path-container" bind:this={pathInputContainer}>
				<input type="text" class:error={pathFailMessage?.length > 0} bind:this={pathInput} id="path" placeholder={$_('addon_path')} required on:change={() => onPathChanged(pathInput.value, true)} value={pathValue}/>
				<button type="button" class="browse icon-button" aria-label={$_('browse')} on:click={browseAddon}><Folder class="icon" size="1rem"/></button>
			</div>
			<div class="file-layout" class:has-preview={selectedEntry !== null}>
				<div class="file-list"><FileBrowser fileSelect={path => onPathChanged(path)} dropActive={$preparePublish && activeTab === 'files' && !$isPublishing} background={true} browsePath={pathValue.length > 0 ? pathValue : null} entriesList={gmaEntries} {rejectedFiles} folderMissing={pathMissing} ignore={ignoreFromList} ignoredCount={gmaSize === null ? 0 : ignoredCount} editIgnored={() => ignoreOpen = true} previewEntry={path => selectedEntry = path} selectedPath={selectedEntry} entryAction="open" {openEntry} open={openAddon}/></div>
				{#if $preparePublish && activeTab === 'files' && selectedEntry && validatedPath && !pathPending}
					<FilePreview contentPath={validatedPath} {addonIgnore} entryPath={selectedEntry} close={() => selectedEntry = null} {openEntry}/>
				{/if}
			</div>
		</div>
		<div id="publish-panel-description" class="workspace-panel" role="tabpanel" aria-labelledby="publish-tab-description" tabindex="0" hidden={activeTab !== 'description'}>
			<TranslationPicker bind:this={translationPicker} addonId={$updatingAddon?.id ?? null} contentPath={pathValue || null} active={$preparePublish} disabled={$isPublishing} bind:language={translationLanguage} bind:drafts={translationDrafts} bind:current={translation} bind:languageName={translationName} bind:descriptionError={translationDescriptionError} bind:busy={translationsBusy} bind:invalid={translationsInvalid}/>
			<BBCodeEditor bind:this={descriptionEditor} id="description" label={translationLanguage ? $_('translation_description', { values: { language: translationName } }) : $_('workshop_description')} value={editorText} on:input={onEditorInput} convertPaste={convertDescriptionPaste} importLabel={$_('addon_document.import', { values: { file: 'README.md' } })} importDisabled={!pathValue || importingReadme} on:import={importReadme} disabled={$isPublishing || (!!translationLanguage && !translation)} error={translationLanguage ? translationDescriptionError : descriptionError} help={translationLanguage ? '' : $_('workshop_description_help')} size={$_('workshop_description_size', { values: { bytes: descriptionBytes, max: descriptionMaxBytes } })} active={$preparePublish && activeTab === 'description'} historyKey={`${editorHistoryKey}:${translationLanguage}`}/>
		</div>
		<div id="publish-panel-changelog" class="workspace-panel" role="tabpanel" aria-labelledby="publish-tab-changelog" tabindex="0" hidden={activeTab !== 'changelog'}>
			<ChangelogEditor bind:this={changelogEditor} {addonIgnore} addonId={$updatingAddon?.id ?? null} contentPath={pathValue || null} bind:value={changes} bind:busy={changelogBusy} bind:invalid={changelogInvalid} bind:edited={changelogEdited} disabled={$isPublishing} active={$preparePublish} editorActive={activeTab === 'changelog'}/>
			{#if $updatingAddon}
				<div class="editor-footer">
					<a href={`https://steamcommunity.com/sharedfiles/filedetails/changelog/${$updatingAddon.id}`} on:click|preventDefault={openChangeNotes}>{$_('view_edit_change_notes')}<LinkOut class="icon" size=".85rem"/></a>
				</div>
			{/if}
		</div>
		<div id="publish-panel-settings" class="workspace-panel workshop-panel" role="tabpanel" aria-labelledby="publish-tab-settings" tabindex="0" hidden={activeTab !== 'settings'}>
			{#if $updatingAddon}
				<WorkshopSettings bind:this={workshopSettings} item={$updatingAddon} active={$preparePublish} visible={activeTab === 'settings'} beforeDelete={settleDrafts} disabled={$isPublishing || changelogSettingsBusy} bind:busy={settingsBusy} bind:dirty={settingsDirty} bind:loading={settingsLoading} on:details={event => workshopInfo = event.detail} on:saved={workshopSettingsSaved} on:deleted={addonDeleted}>
					<ChangelogDefaults id="addon-changelog" addonId={$updatingAddon.id} active={$preparePublish} disabled={$isPublishing || settingsBusy} bind:busy={changelogSettingsBusy} currentChangelog={changes} beforeSave={() => changelogEditor.flush()} on:saved={event => changelogEditor.applyDefaults(event.detail)}/>
				</WorkshopSettings>
			{:else}
				<div class="local-settings">
					<ChangelogDefaults id="new-addon-changelog" contentPath={pathValue || null} active={$preparePublish} disabled={$isPublishing} bind:busy={changelogSettingsBusy} currentChangelog={changes} beforeSave={() => changelogEditor.flush()} on:saved={event => changelogEditor.applyDefaults(event.detail)}/>
				</div>
			{/if}
		</div>
	</div>
</Modal>

<style>
	:global(#prepare-publish > .hide-scroll) {
		display: flex;
		width: 90rem;
		min-height: 0;
		height: 54rem;
		padding: 1.5rem;
	}
	@media (max-width: 90rem), (max-height: 60rem) {
		:global(#prepare-publish > .hide-scroll) {
			width: 100%;
			height: 100%;
			margin: 0;
			max-width: 100%;
			max-height: 100%;
		}
	}
	#details-container {
		width: clamp(14rem, 22vw, 18rem);
		flex-shrink: 0;
		min-height: 0;
		display: flex;
		flex-direction: column;
	}
	#details-container > * {
		flex-shrink: 0;
	}
	#details-container > #icon-container {
		flex: 0 1 18rem;
		min-height: 9rem;
	}
	#publish-workspace {
		flex: 1;
		margin-inline-start: 1.5rem;
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
		gap: 1rem;
	}
	.workspace-tabs {
		display: flex;
		flex-wrap: wrap;
		flex-shrink: 0;
		border-bottom: 1px solid var(--border);
	}
	.workspace-tabs button {
		flex: 1;
		padding: .7rem;
		font: inherit;
		color: var(--text-muted);
		border: 0;
		border-bottom: 2px solid transparent;
		background: transparent;
		cursor: pointer;
	}
	.workspace-tabs button[aria-selected='true'] {
		color: var(--text);
		background: var(--bg-raised);
		border-bottom-color: var(--text);
	}
	.workspace-tabs button:hover {
		background: var(--control);
	}
	.workspace-tabs button.invalid {
		color: var(--text-error);
	}
	.workspace-tabs button:focus-visible, .workspace-panel:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	.workspace-panel {
		flex: 1;
		min-height: 0;
		min-width: 0;
		display: flex;
		flex-direction: column;
		overflow: auto;
	}
	.workspace-panel[hidden] {
		display: none;
	}
	.local-settings { flex: 1; min-height: 0; overflow: auto; }
	.editor-footer {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		flex-wrap: wrap;
		gap: .5rem;
		padding-top: .75rem;
		flex-shrink: 0;
		font-size: .8em;
	}
	.editor-footer a {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: .5rem;
		padding: .6rem .75rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		font: inherit;
		text-decoration: none;
		cursor: pointer;
	}
	.editor-footer a:hover {
		background: var(--control-hover);
	}
	.editor-footer a:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 1px;
	}
	.file-options {
		display: flex;
		flex-direction: column;
		gap: .75rem;
		margin-top: .5rem;
		padding-top: 1rem;
		border-top: 1px solid var(--border);
	}
	.files-panel {
		gap: .75rem;
	}
	.file-layout {
		display: flex;
		min-width: 0;
		border-radius: .4rem;
		overflow: hidden;
		flex: 1;
		min-height: 10rem;
	}
	.file-list { display: flex; flex: 1; min-width: 0; min-height: 0; }
	.has-preview .file-list { flex: 0 0 42%; }
	@media (max-width: 900px) {
		.file-layout { flex-direction: column; }
		.has-preview .file-list { flex: 0 0 38%; min-height: 8rem; }
	}

	input[type='text'] {
		appearance: none;
		font: inherit;
		border-radius: 4px;
		border: none;
		background: var(--fill);
		box-shadow: 0px 0px 2px 0px rgba(0, 0, 0, .4);
		padding: .7rem;
		color: var(--text);
		font-size: .85em;
		width: 100%;
	}
	input[type='text'][disabled] {
		opacity: 0.5;
	}
	input[type='text']:focus {
		box-shadow: inset 0 0 0px 1.5px #127cff;
		outline: none;
	}
	input[type='text'].error {
		outline: none !important;
		box-shadow: inset 0 0 0px 1.5px var(--error) !important;
	}
	.path-container {
		display: flex;
	}
	.path-container > input {
		flex: 1;
		min-width: 0;
	}
	#gma-name-container > .extension {
		display: flex;
		align-items: center;
		flex-shrink: 0;
		margin-inline-start: .5rem;
		padding-block: .7rem;
		font-size: .85em;
		opacity: .6;
	}
	.browse {
		margin-left: .75rem;
		padding: .7rem;
		width: 2.4rem;
		height: 2.4rem;
		display: flex;
	}
	/* The scrolling panels cut off outlines drawn outside a control. */
	.browse:focus-visible {
		outline-offset: -2px;
	}
	#icon-container {
		position: relative;
		overflow: hidden;
		cursor: pointer;
		background-color: var(--bg-sunken-4);
		box-shadow: inset 0 0 6px 2px rgb(0 0 0 / 20%);
		border: 1px solid var(--border-sunken);
		border-radius: .4rem;
		display: block;
		width: 100%;
		padding: 0;
	}
	#icon-container:focus-visible, #icon-browse:focus-visible, #icon-publish:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	#icon-browse-container {
		display: flex;
	}
	#icon-browse {
		flex: 1;
	}
	#icon-browse, #icon-publish {
		cursor: pointer;
		background: var(--control);
		box-shadow: 0px 0px 2px 0px rgb(0 0 0 / 40%);
		border-radius: 4px;
		padding: .7rem;
		display: flex;
		align-items: center;
		justify-content: center;
		border: 0;
		font: inherit;
		color: inherit;
	}
	#icon-publish {
		margin-left: .5rem;
		background-color: var(--neutral);
		color: #fff;
		transition: background-color .5s;
	}
	#icon-publish.disabled {
		cursor: default;
		background-color: var(--control);
	}
	#icon-browse:active, #icon-publish:active {
		background: var(--bg-raised);
	}
	#icon-browse > :global(.icon) {
		margin-right: .5rem;
	}
	#addon-icon {
		display: block;
		width: 100%;
		height: 100%;
		position: relative;
		max-height: 100%;
	}
	#addon-icon img {
		position: absolute;
		background-image: url('/img/transparency.svg');
		margin: auto;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		max-width: 100%;
		max-height: 100%;
		display: block;
	}
	#addon-icon-background {
		position: absolute;
		width: calc(100% + 10px);
		height: calc(100% + 10px);
		background-size: cover;
		background-position: 50% 50%;
		filter: blur(5px);
		left: -5px;
		top: -5px;
		z-index: 0;
	}

	p {
		white-space: pre-line;
		line-height: 1.4;
		margin-top: 0;
		margin-bottom: 0;
		text-align: center;
	}

	#addon-type {
		display: block;
	}

	#addon-tags {
		display: flex;
	}
	#addon-tags select {
		flex: 1;
		flex-basis: 0;
		min-width: 0;
	}

	#details-container > *:not(:last-child) {
		margin-bottom: .6rem;
	}

	select {
		-webkit-appearance: none;
		-moz-appearance: none;
		appearance: none;
		font: inherit;
		border-radius: 4px;
		border: none;
		background: var(--fill);
		box-shadow: 0px 0px 2px 0px rgb(0 0 0 / 40%);
		padding: .7rem;
		color: var(--text);
		font-size: .85em;
		width: 100%;
		cursor: pointer;
		text-align: center;
		text-align-last: center;
	}
	select:focus {
		box-shadow: inset 0 0 0px 1.5px #127cff;
		outline: none;
	}
	option {
		background: var(--control);
		color: var(--text);
	}
	option:hover {
		background: var(--toggle-on);
		color: var(--toggle-on-text);
	}
	select:nth-child(2) {
		margin-left: 1rem;
		margin-right: 1rem;
	}

	#ignore {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: .5rem;
		padding: .7rem;
		border: 0;
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		font: inherit;
		font-size: .85em;
		text-align: start;
		cursor: pointer;
	}
	#ignore:hover {
		background: var(--control-hover);
	}
	.ignore-count {
		color: var(--text-muted);
	}

	#publish-actions {
		display: flex;
		position: relative;
	}
	.package-result {
		display: flex;
		flex-direction: column;
		gap: .5rem;
		padding: .75rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		font-size: .8em;
	}
	.package-path { overflow-wrap: anywhere; color: var(--text-muted); }
	.package-result button {
		font: inherit;
		padding: .5rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		cursor: pointer;
	}
	.package-result button:focus-visible { outline: 2px solid #127cff; }
	.pending-dot { color: var(--neutral); }
	.workspace-panel.workshop-panel { overflow: hidden; gap: .75rem; }
	#publish-actions button {
		font: inherit;
		color: var(--text);
		border: 0;
		cursor: pointer;
	}
	#publish-btn, #publish-mode-button {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: .4rem;
		padding: .7rem;
		text-align: center;
		background-color: var(--neutral);
		color: #fff;
		box-shadow: 0 0 5px rgba(0, 0, 0, .1);
		text-shadow: 0px 1px 0px rgba(0, 0, 0, .6);
		line-height: 1.2;
		border-radius: 4px;
		transition: background-color .5s;
	}
	#publish-btn {
		flex: 1;
		min-width: 0;
	}
	#publish-btn:not(:last-child) {
		border-radius: 4px 0 0 4px;
	}
	#publish-mode-button {
		flex-shrink: 0;
		border-radius: 0 4px 4px 0;
	}
	#publish-actions #publish-mode-button {
		border-left: 1px solid rgba(0, 0, 0, .3);
	}
	#publish-actions button:disabled {
		background-color: var(--control);
		color: var(--text-muted);
		cursor: default;
	}
	#publish-actions button:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	#publish-modes {
		position: absolute;
		bottom: calc(100% + .4rem);
		left: 0;
		right: 0;
		z-index: 4;
		padding: .25rem;
		border: 1px solid var(--border-stronger);
		border-radius: 4px;
		background: var(--bg-raised);
		box-shadow: 0 2px 10px rgba(0, 0, 0, .4);
	}
	#publish-modes button {
		display: block;
		width: 100%;
		padding: .7rem;
		text-align: left;
		border-radius: 2px;
		background: transparent;
	}
	#publish-modes button[aria-pressed='true'] {
		background: color-mix(in srgb, var(--neutral) 16%, var(--control-hover));
	}
	#publish-modes button:hover {
		background: var(--control-hover-strong);
	}
	#publish-reason {
		margin-bottom: 0;
		font-size: .8em;
		text-align: left;
	}
	#title-error {
		margin: .4rem 0 0;
		color: var(--text-error);
		font-size: .8em;
		line-height: 1.4;
		text-align: left;
	}
	#publish-help {
		font-size: .8em;
		color: var(--text-muted);
		text-align: left;
	}

	#ws-link {
		text-align: center;
	}
	#ws-link :global(.icon) {
		margin-left: .2rem;
	}
</style>
