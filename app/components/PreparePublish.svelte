<script lang="ts">
	import { createEventDispatcher, onDestroy, onMount, tick } from 'svelte';
	import type { Writable } from 'svelte/store';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import * as dialog from '@tauri-apps/plugin-dialog';
	import LinkOut from '@lucide/svelte/icons/external-link';
	import AddonIcon from './AddonIcon.svelte';
	import AddonTags from './AddonTags.svelte';
	import ChangelogDefaults from './ChangelogDefaults.svelte';
	import ChangelogEditor from './ChangelogEditor.svelte';
	import { starAfterPublish } from './GitHubStar.svelte';
	import IgnoredPatterns from './IgnoredPatterns.svelte';
	import Modal from './Modal.svelte';
	import PublishActions from './PublishActions.svelte';
	import PublishDescription from './PublishDescription.svelte';
	import PublishFiles from './PublishFiles.svelte';
	import PublishTabs from './PublishTabs.svelte';
	import type { PublishTab } from './PublishTabs.svelte';
	import WorkshopDetails from './WorkshopDetails.svelte';
	import WorkshopSettings from './WorkshopSettings.svelte';
	import { ADDON_TYPES, NO_TYPE, descriptionProblem, gmaNameFromTitle, readWorkshopTags, tagKey, titleProblem } from '../addon-details';
	import type { ChosenTags } from '../addon-details';
	import { createAddonFolder } from '../addon-folder';
	import { showInBrowse } from '../browse';
	import { publisherPresence } from '../discord';
	import { translateError } from '../i18n';
	import { changeFolderIgnored, changeIgnored } from '../ignored-patterns';
	import { showPrompt } from '../modals';
	import { isPublishing, remountAddonScroller, runPublishJob } from '../publish-jobs';
	import { saveSettings, settings } from '../settings';
	import { playSound } from '../sounds';
	import { Steam } from '../steam';
	import { tippy } from '../tippy';
	import { taskError, taskMessage } from '../transactions';
	import type { AddonJson, OptimizedIcon, PublishResult, TranslationFailure, Translations, WorkshopItem, WorkshopUpdateMode } from '../types';
	import { hasFileChanges, updateMode } from '../update-mode';
	import type { PublishAction } from '../update-mode';
	import { createUploadCheck } from '../upload-check';

	export let updatingAddon: Writable<WorkshopItem | null>;
	export let preparePublish: Writable<boolean>;
	const dispatch = createEventDispatcher<{ deleted: number }>();

	$: publisherPresence.set($preparePublish ? ($updatingAddon ? 'editing_addon' : 'preparing_addon') : null);
	onDestroy(() => publisherPresence.set(null));

	let activeTab: PublishTab = 'files';
	let ignoreOpen = false;
	// Counts the addons opened, so finished work is not applied to the next one.
	let addonSession = 0;

	let addonIcon: AddonIcon;
	let filesTab: PublishFiles;
	let descriptionTab: PublishDescription;
	let changelogEditor: ChangelogEditor;
	let workshopSettings: WorkshopSettings;

	let settingsBusy = false;
	let settingsDirty = false;
	$: if (!$updatingAddon) settingsDirty = false;
	let settingsLoading = false;
	let changelogSettingsBusy = false;
	let workshopInfo: WorkshopItem | null = null;

	let title = '';
	let savedTitle = '';
	let addonType = NO_TYPE;
	let tags: ChosenTags = [null, null, null];
	let originalTags: string | null = null;
	let gmaName = '';
	let gmaNameTouched = false;
	const noDetails = { title: '', addonType: NO_TYPE, tags: '' };
	let filledDetails = noDetails;

	let icon: OptimizedIcon | null = null;
	let iconBusy = false;
	let publishedIcon: OptimizedIcon | null = null;

	let description = '';
	let descriptionTouched = false;
	let descriptionError: string | null = null;
	let descriptionKey = 0;
	let translationDrafts: Translations = {};
	let translationsBusy = false;
	let translationsInvalid: string | null = null;

	let changes = '';
	let changelogBusy = false;
	let changelogInvalid: string | null = null;
	let changelogEdited = false;

	let ignoreGlobs = AppSettings.ignore_globs;
	let readyForPublish = false;
	const folder = createAddonFolder({
		checking() {
			readyForPublish = false;
			uploadCheck.clearFiles(!!$updatingAddon);
		},
		details: fillDetails,
		accepted(path) {
			rememberPath(path);
			checkChanges();
		},
		rejected: () => uploadCheck.clearFiles(),
		checked: () => checkForm(),
	});
	const uploadCheck = createUploadCheck();
	onDestroy(() => {
		addonSession++;
		folder.reset();
	});
	$: patternCount = ignoreGlobs.length + $folder.folderIgnore.length + $folder.addonIgnore.length;

	let publishMode = AppSettings.workshop_update_mode;
	$: if ($preparePublish) publishMode = AppSettings.workshop_update_mode;
	let savingPublishMode = false;
	let packageOnly = false;
	let packageResult: string | null = null;
	// A mode picked from the menu lasts until the addon closes when there is an upload record to compare with.
	let manualMode: WorkshopUpdateMode | null = null;
	$: if (!$preparePublish) manualMode = null;

	$: titleError = titleProblem(title, !!$updatingAddon);
	$: canUpdateTitle = !!$updatingAddon && titleError === null && title.trim() !== savedTitle.trim();
	$: canUpdateDescription = !!$updatingAddon && descriptionTouched && descriptionError === null
		&& description !== ($updatingAddon.description ?? '');
	$: hasTranslations = Object.keys(translationDrafts).length > 0;
	$: mode = updateMode({
		chosen: manualMode,
		saved: publishMode,
		fileChanges: $uploadCheck.updatedOnSteam ? null : $uploadCheck.changes,
		hasFolder: !!$folder.path && !$folder.missing,
		packageChanged: iconBusy || (!!icon && icon !== publishedIcon) || (changelogEdited && changes.trim().length > 0) || tagKey(addonType, tags) !== originalTags,
		detailsChanged: canUpdateTitle || canUpdateDescription || hasTranslations || titleError !== null || descriptionError !== null || translationsInvalid !== null,
	});
	let action: PublishAction | 'none';
	$: action = packageOnly ? 'local' : $updatingAddon ? mode : 'package';
	$: waitingForChanges = !packageOnly && !!$updatingAddon && $uploadCheck.checking && !manualMode;
	$: canSubmit = !savingPublishMode && !changelogSettingsBusy && !waitingForChanges && action !== 'none' && (action === 'description'
		? titleError === null && descriptionError === null && !translationsBusy && (canUpdateTitle || canUpdateDescription || hasTranslations)
		: readyForPublish && (packageOnly || (titleError === null && !iconBusy && !changelogBusy && descriptionError === null && !translationsBusy)));
	$: publishEnabled = canSubmit && !$isPublishing && !settingsBusy;
	$: publishLabel = action === 'local' ? $_('package_only')
		: action === 'none' ? $_('no_changes')
		: action === 'package' ? $_($updatingAddon ? 'package_update' : 'package_publish')
		: $_(!canUpdateTitle && titleError === null ? 'update_description' : canUpdateDescription || hasTranslations ? 'update_addon_title_description' : 'update_addon_title');
	$: publishNotice = !packageOnly && $updatingAddon && $uploadCheck.updatedOnSteam ? $_('updated_on_steam') : null;
	$: publishReason = packageOnly || !$updatingAddon || publishNotice ? null
		: waitingForChanges ? $_('checking_changes')
		: !$uploadCheck.changes ? null
		: hasFileChanges($uploadCheck.changes) ? $_('files_changed', { values: { ...$uploadCheck.changes } })
		: $_('files_unchanged');
	$: publishHelp = action === 'local' ? $_('package_only_help')
		: action === 'none' ? $_('no_changes_help')
		: action === 'description' ? $_('update_details_help')
		: $_($updatingAddon ? 'package_update_help' : 'package_publish_help');
	let invalidTabs: PublishTab[];
	$: invalidTabs = [
		...(descriptionError !== null || translationsInvalid !== null ? ['description' as const] : []),
		...(changelogInvalid !== null ? ['changelog' as const] : []),
	];

	// Opening and closing //

	async function togglePreparePublish() {
		if (settingsBusy || changelogSettingsBusy) return false;
		if ($preparePublish && settingsDirty && !await showPrompt({ title: $_('workshop_settings'), message: $_('workshop_discard_unsaved'), confirmLabel: $_('workshop_discard'), danger: true })) return false;
		try {
			await changelogEditor.flush();
			await descriptionTab.flush();
		} catch (error) {
			taskError(String(error));
			return false;
		}
		$preparePublish = !$preparePublish;
		return true;
	}

	async function leaveForBrowse(event: CustomEvent<() => void>) {
		if ($isPublishing || settingsBusy || changelogSettingsBusy) return;
		event.preventDefault();
		if (await togglePreparePublish()) event.detail();
	}

	onMount(() => updatingAddon.subscribe(async addon => {
		const session = ++addonSession;
		folder.reset();
		uploadCheck.reset();
		filledDetails = noDetails;
		readyForPublish = false;
		workshopInfo = addon;
		descriptionKey += 1;
		activeTab = 'files';
		packageOnly = false;
		packageResult = null;
		manualMode = null;
		publishedIcon = null;
		ignoreOpen = false;
		description = addon?.description ?? '';
		descriptionTouched = false;
		descriptionError = null;
		addonIcon.remove();

		title = savedTitle = addon?.title ?? '';
		gmaName = gmaNameFromTitle(title);
		gmaNameTouched = false;
		({ type: addonType, tags } = readWorkshopTags(addon?.tags ?? []));
		if (!addon) {
			filesTab.resetPath();
			return;
		}
		originalTags = tagKey(addonType, tags);

		if (addon.id in AppSettings.my_workshop_local_paths) {
			await changePath(AppSettings.my_workshop_local_paths[addon.id]);
			if (session !== addonSession) return;
		}
		checkForm(false);
	}));

	function reloadMyWorkshop() {
		$remountAddonScroller = true;
		Steam.MyWorkshop = [];
	}

	function workshopSettingsSaved() {
		reloadMyWorkshop();
		checkSteam();
	}

	// Drafts still being written would otherwise be saved again after the cleanup.
	const settleDrafts = () => Promise.allSettled([changelogEditor.flush(), descriptionTab.flush()]);

	async function addonDeleted(event: CustomEvent<number>) {
		$preparePublish = false;
		await tick();
		$updatingAddon = null;
		dispatch('deleted', event.detail);
	}

	// Files are often edited in another program while the publisher is open.
	function onWindowFocus() {
		if (!$preparePublish || $isPublishing) return;
		folder.recheckMissing();
		if (!settingsBusy) checkSteam();
		checkChanges(true);
		changelogEditor?.refreshHistory();
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || !$preparePublish) return;
		// Only while the publisher is on top, not the full-screen editor or a dialog opened from it.
		if (document.querySelectorAll('dialog:modal').length !== 1) return;
		event.preventDefault();
		event.stopPropagation();
		if (event.repeat) return;
		// A folder typed but not left yet has to be checked before it can be published.
		if (!filesTab.commitPath() && publishEnabled) publish();
	}

	// Details //

	function checkForm(sound = true) {
		const { path, validated, pending, error } = $folder;
		const isValid = !pending && path.length > 0 && validated === path && error === null && title.trim().length > 0 && addonType !== NO_TYPE;
		if (isValid === readyForPublish) return;
		readyForPublish = isValid;
		if (sound) playSound(isValid ? 'btn-on' : 'btn-off');
	}

	function onTitleChanged(event: Event & { currentTarget: HTMLInputElement }) {
		title = event.currentTarget.value;
		if (!gmaNameTouched) gmaName = gmaNameFromTitle(title);
		checkForm();
	}

	function onGmaNameInput(event: Event & { currentTarget: HTMLInputElement }) {
		// Stop following the title once the user has typed their own name.
		// Clearing the field falls back to "publishedaddon.gma".
		gmaNameTouched = true;
		gmaName = event.currentTarget.value;
	}

	function onTypeChanged(event: Event & { currentTarget: HTMLSelectElement }) {
		addonType = event.currentTarget.value;
		checkForm();
	}

	function onDescriptionInput(event: CustomEvent<string>) {
		description = event.detail;
		descriptionTouched = true;
		descriptionError = descriptionProblem(description);
		checkForm();
	}

	// Details filled in from another folder count as empty, so they never end up on the wrong addon.
	function fillDetails(json: AddonJson | null) {
		if ($updatingAddon) return;
		const details = { title: json?.title ?? '', addonType: json?.type ?? NO_TYPE, tags: (json?.tags ?? []).join() };
		if ([noDetails.title, filledDetails.title].includes(title.trim())) {
			title = details.title;
			if (!gmaNameTouched) gmaName = gmaNameFromTitle(title);
		}
		if ([noDetails.addonType, filledDetails.addonType].includes(addonType)) addonType = details.addonType;
		if ([noDetails.tags, filledDetails.tags].includes(tags.filter(Boolean).join())) {
			tags = [0, 1, 2].map(index => json?.tags[index] ?? null);
		}
		filledDetails = details;
	}

	// Files //

	async function changePath(path: string, sound = false) {
		if (path.length > 0) {
			await folder.check(path, { sound, reread: true });
		} else {
			folder.reset();
			uploadCheck.clearFiles();
			rememberPath('');
			checkForm(false);
		}
	}

	// Loads a missing folder once it is back, for example after connecting its drive.
	$: if ($preparePublish) folder.recheckMissing();

	// The folder is kept as soon as it is chosen, not only after an upload.
	function rememberPath(path: string) {
		if (!$updatingAddon) return;
		const { id } = $updatingAddon;
		const paths = AppSettings.my_workshop_local_paths;
		if ((paths[id] ?? '') === path) return;
		if (path) paths[id] = path;
		else delete paths[id];
		invoke('remember_addon_path', { addonId: id, path: path || null }).catch(error => taskError($_('settings_save_failed') + ': ' + translateError(String(error))));
	}

	function checkChanges(quiet = false) {
		if ($updatingAddon && $folder.validated) uploadCheck.checkFiles($updatingAddon.id, $folder.validated, $folder.addonIgnore, quiet);
		else uploadCheck.clearFiles();
	}

	function checkSteam() {
		if ($updatingAddon) uploadCheck.checkSteam($updatingAddon.id);
	}

	$: if ($preparePublish && $updatingAddon) checkSteam();

	function ignoredChanged() {
		ignoreGlobs = AppSettings.ignore_globs;
		if ($folder.path) folder.check($folder.path);
		changelogEditor?.refreshHistory();
	}

	async function changeFromList(path: string, pattern: string, allAddons: boolean, ignored: boolean) {
		let changed: boolean;
		try {
			if (allAddons) {
				changed = await changeIgnored(pattern, ignored);
			} else {
				let patterns: string[];
				[patterns, changed] = await changeFolderIgnored(path, pattern, ignored);
				if (path === $folder.path) $folder.folderIgnore = patterns;
			}
		} catch {
			return false; // The error is already shown.
		}
		if (changed) ignoredChanged();
		return changed;
	}

	// Files and folders belong to this addon, but a file type is usually unwanted everywhere.
	async function ignoreFromList(pattern: string, allAddons = false) {
		const { path } = $folder;
		if (!await changeFromList(path, pattern, allAddons, true)) return;
		taskMessage($_(allAddons ? 'ignored_patterns.added_all' : 'ignored_patterns.added', { values: { pattern } }), {
			label: $_('undo'),
			run: () => changeFromList(path, pattern, allAddons, false)
		});
	}

	// The file list is checked once here rather than after every change in the dialog.
	function closeIgnored(event: CustomEvent<boolean>) {
		ignoreOpen = false;
		if (event.detail) ignoredChanged();
	}

	// Publishing //

	async function selectAction(next: PublishAction) {
		if ($isPublishing || savingPublishMode) return;
		packageOnly = next === 'local';
		if (next === 'local') return;
		if ($updatingAddon) manualMode = next;
		if ($uploadCheck.changes || $uploadCheck.checking || $uploadCheck.updatedOnSteam) return;
		publishMode = next;
		if (!$updatingAddon || next === AppSettings.workshop_update_mode) return;
		savingPublishMode = true;
		try {
			await saveSettings({ workshop_update_mode: next });
			AppSettings.workshop_update_mode = next;
		} catch {
			return;
		} finally {
			savingPublishMode = false;
		}
	}

	function publish() {
		if (!canSubmit || $isPublishing || settingsBusy) return;
		if (action === 'local') packageAddon();
		else if (action === 'description') publishDetails();
		else publishAddon();
	}

	function publishAddon() {
		const publishingAddon = $updatingAddon;
		const titleUpdate = canUpdateTitle ? title.trim() : null;
		const descriptionUpdate = descriptionTouched ? description : null;
		const translations = translationDrafts;
		const uploadedIcon = icon;
		const uploadedTags = tagKey(addonType, tags);
		const request = {
			contentPathSrc: $folder.path,
			title: title.trim(),
			rename: titleUpdate !== null,
			description: descriptionUpdate,
			tags: tags.filter(Boolean),
			addonType,
			gmaName: gmaName.trim(),
			iconPath: uploadedIcon ? { data: uploadedIcon.dataUrl } : null,
			upscale: false,
			updateId: publishingAddon?.id,
			changes: changes || null,
			translations,
			ignore: $folder.addonIgnore,
		};
		runPublishJob<PublishResult>({
			async start() {
				await Promise.all([changelogEditor.flush(), descriptionTab.flush()]);
				playSound('success');
				return invoke<number>('publish', { request });
			},
			status: 'PUBLISH_PACKING',
			size: $folder.size,
			completionAction: starAfterPublish,
			finished(result) {
				detailsPublished(publishingAddon, titleUpdate, descriptionUpdate);
				if (publishingAddon && $updatingAddon?.id === publishingAddon.id) {
					workshopSettings?.refresh();
					originalTags = uploadedTags;
					publishedIcon = uploadedIcon;
					changelogEdited = false;
					manualMode = null;
					uploadCheck.reset();
					checkSteam();
					checkChanges();
					changelogEditor.refreshHistory();
				}
				translationsPublished(publishingAddon, translations, result.translationFailures);
				if (AppSettings.open_workshop_after_publish && AppSettings.open_workshop_pages_in_app && result.workshopId) {
					showInBrowse(result.workshopId);
					if ($preparePublish) togglePreparePublish();
				}
				if (result.cleanupWarnings.length) showPrompt({ title: $_('job_cleanup_warning'), message: $_('publish_cleanup_warning') + '\n\n' + result.cleanupWarnings.join('\n') });
				reportSettingsError(result);
			},
		});
	}

	function packageAddon() {
		const session = addonSession;
		const name = gmaName;
		const request = {
			contentPath: $folder.path,
			title: title.trim(),
			addonType,
			tags: tags.filter(Boolean),
			ignore: $folder.addonIgnore,
		};
		packageResult = null;
		runPublishJob<{ path: string }>({
			async start() {
				const destination = await dialog.save({
					title: $_('package_only'),
					defaultPath: await invoke<string>('resolve_gma_file_name', { gmaName: name }),
					filters: [{ name: $_('gma_archive'), extensions: ['gma'] }],
				});
				if (!destination || session !== addonSession) return null;
				return invoke<number>('package_addon', { request: { ...request, destination } });
			},
			status: 'PUBLISH_PACKING',
			size: $folder.size,
			finished({ path }) {
				if (session !== addonSession) return;
				packageResult = path;
				playSound('success');
			},
		});
	}

	function publishDetails() {
		const publishingAddon = $updatingAddon;
		if (!publishingAddon) return;
		const titleUpdate = canUpdateTitle ? title.trim() : null;
		const descriptionUpdate = canUpdateDescription ? description : null;
		const translations = translationDrafts;
		runPublishJob<PublishResult>({
			async start() {
				await descriptionTab.flush();
				return invoke<number>('publish_details', {
					addonId: publishingAddon.id,
					title: titleUpdate,
					description: descriptionUpdate,
					translations,
				});
			},
			status: descriptionUpdate !== null ? 'PUBLISH_UPDATING_DESCRIPTION' : titleUpdate !== null ? 'PUBLISH_UPDATING_TITLE' : 'PUBLISH_UPDATING_TRANSLATIONS',
			finished(result) {
				detailsPublished(publishingAddon, titleUpdate, descriptionUpdate);
				playSound('success');
				if ($updatingAddon?.id === publishingAddon.id) workshopSettings?.refresh();
				translationsPublished(publishingAddon, translations, result.translationFailures);
				reportSettingsError(result);
			},
		});
	}

	function publishIcon() {
		if ($isPublishing || settingsBusy || changelogSettingsBusy || iconBusy || !icon || !$updatingAddon) return;
		const addonId = $updatingAddon.id;
		const uploadedIcon = icon;
		playSound('success');
		runPublishJob<PublishResult>({
			start: () => invoke<number>('publish_icon', { iconPath: { data: uploadedIcon.dataUrl }, upscale: false, addonId }),
			status: 'PUBLISH_PROCESSING_ICON',
			size: $folder.size,
			finished() {
				reloadMyWorkshop();
				if ($updatingAddon?.id !== addonId) return;
				workshopSettings?.refresh();
				publishedIcon = uploadedIcon;
			},
		});
	}

	function detailsPublished(addon: WorkshopItem | null, newTitle: string | null, newDescription: string | null) {
		if (addon && newTitle !== null) {
			addon.title = newTitle;
			if ($updatingAddon === addon) savedTitle = newTitle;
		}
		if (addon && newDescription !== null) {
			addon.description = newDescription;
			if ($updatingAddon === addon && description === newDescription) descriptionTouched = false;
		}
		reloadMyWorkshop();
	}

	function translationsPublished(addon: WorkshopItem | null, sent: Translations, failures: TranslationFailure[] = []) {
		if ($updatingAddon === addon) descriptionTab.published(sent, failures);
		if (!failures.length) return;
		const list = failures.map(({ language, error }) => $_('translation_failure', { values: { language: descriptionTab.languageNameOf(language), error: translateError(error) } })).join('\n');
		showPrompt({ title: $_('translation_results_title'), message: $_('translation_failures', { values: { failures: list } }) });
	}

	function reportSettingsError({ settingsError }: PublishResult) {
		if (settingsError) taskError($_('changelog_defaults.published_save_error', { values: { error: settingsError } }));
	}

	async function openChangeNotes(event: MouseEvent & { currentTarget: HTMLAnchorElement }) {
		try {
			await invoke('open_url', { url: event.currentTarget.href });
		} catch (error) {
			taskError(String(error));
		}
	}
</script>

<svelte:window on:focus={onWindowFocus} on:keydown|capture={onKeydown}/>

<Modal id="prepare-publish" active={$preparePublish} cancel={togglePreparePublish}>
	<div id="details-container" class="hide-scroll">
		{#if $updatingAddon}
			<div id="ws-link" on:workshoplink={leaveForBrowse}><a class="color" href="https://steamcommunity.com/sharedfiles/filedetails/?id={$updatingAddon.id}" target="_blank">{$_('workshop_page')}{#if !$settings.open_workshop_pages_in_app || $isPublishing}<LinkOut class="icon" size=".8rem"/>{/if}</a></div>
		{/if}

		<AddonIcon bind:this={addonIcon} publishedUrl={$updatingAddon?.previewUrl} published={!!$updatingAddon} active={$preparePublish} disabled={$isPublishing} bind:icon bind:busy={iconBusy} on:publish={publishIcon}/>

		<div>
			<input type="text" id="title" aria-label={$_('addon_title')} placeholder={$_('addon_title')} disabled={$isPublishing} class:error={titleError} aria-invalid={!!titleError} aria-describedby={titleError ? 'title-error' : null} value={title} on:input={onTitleChanged} on:change={onTitleChanged}/>
			{#if titleError}<p id="title-error" role="alert">{$_(titleError)}</p>{/if}
		</div>

		<select id="addon-type" value={addonType} on:change={onTypeChanged}>
			<option value={NO_TYPE} selected hidden disabled>{$_('addon_type')}</option>
			{#each ADDON_TYPES as type}
				<option value={type}>{$_('addon_types.' + type)}</option>
			{/each}
		</select>

		<AddonTags bind:tags/>

		<PublishActions {action} published={!!$updatingAddon} active={$preparePublish} enabled={publishEnabled} publishing={$isPublishing} saving={savingPublishMode} label={publishLabel} notice={publishNotice} reason={publishReason} help={publishHelp} packagePath={packageResult} on:publish={publish} on:select={event => selectAction(event.detail)}/>
		<div class="file-options">
			<div id="gma-name-container" use:tippy={$_('gma_file_name_tip')}>
				<input type="text" id="gma-name" aria-label={$_('gma_file_name_placeholder')} placeholder={$_('gma_file_name_placeholder')} value={gmaName} on:input={onGmaNameInput}/>
				<div class="extension">.gma</div>
			</div>
			<button type="button" id="ignore" aria-haspopup="dialog" on:click={() => ignoreOpen = true}>
				<span>{$_('ignored_file_patterns')}</span>
				{#if patternCount}<span class="ignore-count">{patternCount}</span>{/if}
			</button>
			{#if ignoreOpen}<IgnoredPatterns bind:addonIgnore={$folder.addonIgnore} bind:folderIgnore={$folder.folderIgnore} contentPath={$folder.path || null} on:close={closeIgnored}/>{/if}
			{#if $updatingAddon && workshopInfo}<WorkshopDetails item={workshopInfo} estimatedSize={$folder.size} refresh={() => workshopSettings.refresh()} refreshing={settingsLoading} disabled={$isPublishing || settingsBusy || changelogSettingsBusy}/>{/if}
		</div>
	</div>

	<div id="publish-workspace">
		<PublishTabs bind:active={activeTab} invalid={invalidTabs} unsaved={settingsDirty}/>
		<div id="publish-panel-files" class="workspace-panel files-panel" role="tabpanel" aria-labelledby="publish-tab-files" tabindex="0" hidden={activeTab !== 'files'}>
			<PublishFiles bind:this={filesTab} {folder} active={$preparePublish} visible={activeTab === 'files'} disabled={$isPublishing} ignore={ignoreFromList} editIgnored={() => ignoreOpen = true} on:change={({ detail }) => changePath(detail.path, detail.sound)}/>
		</div>
		<div id="publish-panel-description" class="workspace-panel" role="tabpanel" aria-labelledby="publish-tab-description" tabindex="0" hidden={activeTab !== 'description'}>
			<PublishDescription bind:this={descriptionTab} addonId={$updatingAddon?.id ?? null} contentPath={$folder.path || null} {description} error={descriptionError} active={$preparePublish} visible={activeTab === 'description'} disabled={$isPublishing} historyKey={descriptionKey} bind:drafts={translationDrafts} bind:translationsBusy bind:translationsInvalid on:input={onDescriptionInput}/>
		</div>
		<div id="publish-panel-changelog" class="workspace-panel" role="tabpanel" aria-labelledby="publish-tab-changelog" tabindex="0" hidden={activeTab !== 'changelog'}>
			<ChangelogEditor bind:this={changelogEditor} addonIgnore={$folder.addonIgnore} addonId={$updatingAddon?.id ?? null} contentPath={$folder.path || null} bind:value={changes} bind:busy={changelogBusy} bind:invalid={changelogInvalid} bind:edited={changelogEdited} disabled={$isPublishing} active={$preparePublish} editorActive={activeTab === 'changelog'}/>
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
					<ChangelogDefaults id="new-addon-changelog" contentPath={$folder.path || null} active={$preparePublish} disabled={$isPublishing} bind:busy={changelogSettingsBusy} currentChangelog={changes} beforeSave={() => changelogEditor.flush()} on:saved={event => changelogEditor.applyDefaults(event.detail)}/>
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
	#publish-workspace {
		flex: 1;
		margin-inline-start: 1.5rem;
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
		gap: 1rem;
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
	#gma-name-container {
		display: flex;
	}
	#gma-name-container > input {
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
	.workspace-panel.workshop-panel { overflow: hidden; gap: .75rem; }
	#title-error {
		margin: .4rem 0 0;
		color: var(--text-error);
		font-size: .8em;
		line-height: 1.4;
		text-align: left;
	}
	#ws-link {
		text-align: center;
	}
	#ws-link :global(.icon) {
		margin-left: .2rem;
	}
	.workspace-panel:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
</style>
