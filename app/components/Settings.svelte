<script>
	import { tippy } from '../tippy';
	import { getLocaleFromNavigator, locale, _ } from 'svelte-i18n';
	import Gear from '@lucide/svelte/icons/settings';
	import FolderOpen from '@lucide/svelte/icons/folder-open';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import X from '@lucide/svelte/icons/x';
	import { taskError, taskMessage } from '../transactions.js';
	import Modal from './Modal.svelte';
	import Sidebar from './Sidebar.svelte';
	import Setting from './Setting.svelte';
	import ChangelogDefaults from './ChangelogDefaults.svelte';
	import { playSound } from '../sounds';
	import { invoke } from '@tauri-apps/api/core';
	import { switchLanguage, translateError } from '../i18n';
	import { applyTheme } from '../theme';
	import { applyInterfaceScale, saveSettings, settingsSave, settings } from '../settings.js';
	import { formatPercent } from '../format.js';
	import { checkForUpdate } from '../update-check.js';
	import { activeItem as currentPage, pages } from './NavSidebar.svelte';
	import { settingsPresence } from '../discord.js';
	import { forgetLinkHost } from '../links.js';
	import { onDestroy } from 'svelte';

	let discordConfigured = null;
	invoke('discord_configured').then(value => discordConfigured = value).catch(error => console.error('Discord presence:', error));
	$: settingsPresence.set(active);
	onDestroy(() => settingsPresence.set(false));

	let active = false;
	function toggle() {
		active = !active;
	}

	let activeItem = 'general';
	const sections = [
		['general', 'settings.general.general'],
		['extraction', 'settings.extraction.title'],
		['installed', 'settings.installed.title'],
		['editors', 'settings.editors.title'],
		['changelog', 'changelog_defaults.nav'],
		['paths', 'settings.paths.paths'],
		['appearance', 'settings.appearance'],
		['advanced', 'settings.advanced.title'],
	];
	const layouts = [['vertical', ['bbcode.vertical']], ['horizontal', ['bbcode.horizontal']]];

	function preventSubmit(e) {
		e.preventDefault();
		// Field changes are saved individually by their controls.
	}

	async function validateGmod(before, after) {
		if (after.trim().length > 0) {
			if (!(await invoke('validate_gmod', { path: after }))) {
				return before.trim().length > 0 ? before : null;
			} else {
				playSound('success');
			}
		}
		return after;
	}

	function openLogs() {
		invoke('open_logs').catch(error => taskError(translateError(error)));
	}

	function afterChange() {
		if (this.type === 'checkbox') {
			AppSettings[this.id] = this.checked;
		} else if (this.type === 'number') {
			AppSettings[this.id] = this.value === '' ? null : this.valueAsNumber;
		} else if (typeof this.value === 'string') {
			const trimmed = this.value.trim();
			AppSettings[this.id] = trimmed.length > 0 ? trimmed : null;
		} else {
			AppSettings[this.id] = this.value;
		}
		settings.set(AppSettings);
		saveSettings({ [this.id]: AppSettings[this.id] }).catch(() => {});
	}

	function afterChangeColor() {
		AppSettings[this.id] = parseInt(this.value.substr(1), 16);
		saveSettings({ [this.id]: AppSettings[this.id] }).catch(() => {});
	}

	function changeCustomColor() {
		afterChangeColor.call(this);
		updateCustomColor(this.id.substr('color_'.length), AppSettings[this.id]);
	}

	const languages = [
		['default', 'Automatic'],
		['en', 'English'],
	];
	for (let lang in window.APP_LANGUAGES) {
		if (lang === 'en') continue;
		languages.push([lang, window.APP_LANGUAGES[lang]]);
	}
	function chooseLanguage() {
		if (this.value === 'default') {
			AppSettings.language = null;
			switchLanguage(getLocaleFromNavigator());
		} else {
			AppSettings.language = this.value;
			switchLanguage(this.value);
		}
		saveSettings({ language: AppSettings.language }).catch(() => {});
	}

	const sizeUnits = [['iec', ['settings.size_unit.iec']], ['si', ['settings.size_unit.si']]];
	const themes = [
		['system', ['settings.theme.system']],
		['dark', ['settings.theme.dark']],
		['light', ['settings.theme.light']],
	];
	function chooseTheme() {
		afterChange.call(this);
		applyTheme(AppSettings.theme);
	}

	$: interfaceScales = [90, 100, 110, 125, 150].map(percent => [percent, formatPercent(percent / 100, $locale)]);
	function chooseInterfaceScale() {
		AppSettings.interface_scale = Number(this.value);
		applyInterfaceScale(AppSettings.interface_scale);
		saveSettings({ interface_scale: AppSettings.interface_scale }).catch(() => {});
	}

	const startPages = [['last', ['settings.general.start_page_last']], ...$pages.map(page => [page.name, [page.name]])];
	function chooseStartPage() {
		AppSettings.start_page = /** @type {import('../types').StartPage} */ (this.value);
		AppSettings.last_page = $pages[$currentPage].name;
		saveSettings({ start_page: AppSettings.start_page, last_page: AppSettings.last_page }).catch(() => {});
	}

	function changeVolume() {
		AppSettings.sound_volume = this.valueAsNumber;
		playSound('success');
		saveSettings({ sound_volume: AppSettings.sound_volume }).catch(() => {});
	}

	let checkingUpdate = false;
	async function checkNow() {
		checkingUpdate = true;
		try {
			const update = await checkForUpdate({ retry: false });
			if (!update) return taskMessage($_('update_none'));
			if ($settings.ignored_update_version === update.version) await saveSettings({ ignored_update_version: null });
			taskMessage($_('update_found', { values: { version: update.version } }));
		} catch (error) {
			taskError($_('update_check_error', { values: { error: String(error) } }));
		} finally {
			checkingUpdate = false;
		}
	}

	let saveMetadata = AppSettings.extract_workshop_metadata;
	$: if (activeItem === 'extraction') saveMetadata = AppSettings.extract_workshop_metadata;
	function changeSaveMetadata() {
		afterChange.call(this);
		saveMetadata = this.checked;
	}
	function changeMetadataName() {
		const name = this.value;
		saveSettings({ extract_metadata_filename: name }).then(() => AppSettings.extract_metadata_filename = name, () => {});
	}

	/** @this {HTMLInputElement} */
	function changeOpenedExtensions() {
		const extensions = this.value.toLowerCase().split(/[\s,;]+/).map(extension => extension.replace(/^\*?\./, '')).filter(Boolean);
		AppSettings.open_extracted_extensions = [...new Set(extensions)];
		this.value = AppSettings.open_extracted_extensions.join(', ');
		saveSettings({ open_extracted_extensions: AppSettings.open_extracted_extensions }).catch(() => {});
	}

	const commitStyles = [
		['subjects', ['git_changelog.style_subjects']],
		['hashes', ['git_changelog.style_hashes']],
		['messages', ['git_changelog.style_messages']],
	];

	const addonDeleteModes = [
		['ask', ['settings.installed.delete_ask']],
		['trash', ['cleaner_trash']],
		['permanent', ['cleaner_permanent']],
	];

	const extractOverwriteModes = [
		['Overwrite', ['settings.extract_overwrite_mode.overwrite']],
		['Recycle', ['settings.extract_overwrite_mode.recycle']],
		['Delete', ['settings.extract_overwrite_mode.delete']]
	];
</script>

<Modal id="settings" active={active} cancel={toggle} labelledby="settings-title">
	<Sidebar id="settings-sidebar">

		<h2>{$_('settings.settings')}</h2>
		<nav aria-label={$_('settings.settings')}>
			{#each sections as [section, label]}
				<button type="button" class:active={activeItem === section} aria-current={activeItem === section ? 'page' : undefined} on:click={() => activeItem = section}>{$_(label)}</button>
			{/each}
		</nav>
		<p slot="footer" class="open-count">{$_('open_count', { values: { count: AppData.open_count } })}</p>

	</Sidebar>

	<form id="content" on:submit={preventSubmit}>
		<header>
			<h2 id="settings-title">{$_(sections.find(([section]) => section === activeItem)[1])}</h2>
			<span class="save-status" role="status">{$_('settings_save_' + $settingsSave.state)}</span>
			<button type="button" class="close" aria-label={$_('close')} use:tippy={$_('close')} on:click={toggle}><X size="1.1rem"/></button>
		</header>
		{#key activeItem}
		<div class="page scrollbar">
			{#if $settingsSave.error}<p class="save-error" role="alert">{translateError($settingsSave.error)}</p>{/if}
			{#if activeItem === 'general'}
				<section>
					<div class="group">
						<Setting id="language" type="select" value={AppSettings.language ?? 'default'} choices={languages} afterChange={chooseLanguage}>{$_('settings.language')}</Setting>
						<Setting id="start_page" type="select" value={AppSettings.start_page} choices={startPages} afterChange={chooseStartPage}>{$_('settings.general.start_page')}</Setting>
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.links')}</h3>
					<div class="group">
						<Setting {afterChange} id="open_workshop_pages_in_app" type="bool" value={AppSettings.open_workshop_pages_in_app} help={$_('settings.general.open_workshop_pages_in_app_tooltip')}>{$_('settings.general.open_workshop_pages_in_app')}</Setting>
						<Setting {afterChange} id="open_workshop_after_publish" type="bool" value={AppSettings.open_workshop_after_publish}>{$_('settings.general.open_workshop_after_publish')}</Setting>
						<Setting {afterChange} id="confirm_external_links" type="bool" value={AppSettings.confirm_external_links} help={$_('settings.general.confirm_external_links_tooltip')}>{$_('settings.general.confirm_external_links')}</Setting>
						{#if $settings.trusted_link_hosts.length}
							<div class="trusted-links">
								<h4 id="trusted-links">{$_('settings.general.trusted_link_hosts')}</h4>
								<ul class="scrollbar" aria-labelledby="trusted-links">
									{#each $settings.trusted_link_hosts as host (host)}
										<li><span>{host}</span><button type="button" aria-label={$_('external_link_forget', { values: { host } })} use:tippy={$_('external_link_forget', { values: { host } })} on:click={() => forgetLinkHost(host)}><X size="1rem"/></button></li>
									{/each}
								</ul>
							</div>
						{/if}
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.publishing')}</h3>
					<div class="group">
						<Setting {afterChange} id="read_addon_json" type="bool" value={AppSettings.read_addon_json} help={$_('settings.general.read_addon_json_help')}>{$_('settings.general.read_addon_json')}</Setting>
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.notifications')}</h3>
					<div class="group">
						<Setting {afterChange} id="notify_jobs" type="bool" value={AppSettings.notify_jobs} help={$_('settings.general.notify_jobs_help')}>{$_('settings.general.notify_jobs')}</Setting>
						<Setting {afterChange} id="sounds" type="bool" value={AppSettings.sounds}>{$_('settings.general.sounds')}</Setting>
						<Setting afterChange={changeVolume} id="sound_volume" type="range" value={AppSettings.sound_volume} min={0} max={100} step={5} format={volume => formatPercent(volume / 100, $locale)} disabled={!$settings.sounds}>{$_('settings.general.sound_volume')}</Setting>
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.online')}</h3>
					<div class="group">
						<Setting {afterChange} id="check_updates" type="bool" value={AppSettings.check_updates}>{$_('settings.general.check_updates')}</Setting>
						<div class="group-action"><button type="button" class="action" disabled={checkingUpdate} on:click={checkNow}><RefreshCw size="1rem"/>{$_(checkingUpdate ? 'settings.general.checking_updates' : 'settings.general.check_updates_now')}</button></div>
						<Setting {afterChange} id="discord_rich_presence" type="bool" value={AppSettings.discord_rich_presence} help={discordConfigured === false ? $_('discord.not_configured') : null}>{$_('settings.general.discord_rich_presence')}</Setting>
					</div>
				</section>
			{:else if activeItem === 'extraction'}
				<section>
					<div class="group">
						<Setting {afterChange} id="extract_overwrite_mode" type="select" value={AppSettings.extract_overwrite_mode} choices={extractOverwriteModes} help={$_('settings.extract_overwrite_mode.tooltip')}>{$_('settings.extract_overwrite_mode.extract_overwrite_mode')}</Setting>
						<Setting {afterChange} id="open_folder_after_extract" type="bool" value={AppSettings.open_folder_after_extract} help={$_('settings.general.open_folder_after_extract_tooltip')}>{$_('settings.general.open_folder_after_extract')}</Setting>
						<Setting afterChange={changeOpenedExtensions} id="open_extracted_extensions" type="text" value={AppSettings.open_extracted_extensions.join(', ')} help={$_('settings.extraction.open_extensions_tooltip')}>{$_('settings.extraction.open_extensions')}</Setting>
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.workshop_details')}</h3>
					<div class="group">
						<Setting {afterChange} id="extract_workshop_title" type="bool" value={AppSettings.extract_workshop_title} help={$_('settings.extraction.workshop_title_tooltip')}>{$_('settings.extraction.workshop_title')}</Setting>
						<Setting {afterChange} id="extract_workshop_icon" type="bool" value={AppSettings.extract_workshop_icon} help={$_('settings.extraction.workshop_icon_tooltip')}>{$_('settings.extraction.workshop_icon')}</Setting>
						<Setting afterChange={changeSaveMetadata} id="extract_workshop_metadata" type="bool" value={saveMetadata} help={$_('settings.extraction.workshop_metadata_tooltip')}>{$_('settings.extraction.workshop_metadata')}</Setting>
						<Setting afterChange={changeMetadataName} id="extract_metadata_filename" type="text" value={AppSettings.extract_metadata_filename} disabled={!saveMetadata}>{$_('settings.extraction.metadata_filename')}</Setting>
					</div>
				</section>
			{:else if activeItem === 'installed'}
				<section>
					<div class="group">
						<Setting {afterChange} id="addon_delete_mode" type="select" value={$settings.addon_delete_mode} choices={addonDeleteModes}>{$_('settings.installed.delete_mode')}</Setting>
						<Setting {afterChange} id="unsubscribe_delete_files" type="bool" value={$settings.unsubscribe_delete_files} help={$_('settings.installed.unsubscribe_delete_files_tooltip')}>{$_('settings.installed.unsubscribe_delete_files')}</Setting>
					</div>
				</section>
			{:else if activeItem === 'editors'}
				<section>
					<h3>{$_('settings.groups.typing')}</h3>
					<div class="group">
						<Setting {afterChange} id="bbcode_autocomplete" type="bool" value={$settings.bbcode_autocomplete} help={$_('settings.editors.autocomplete_help')}>{$_('settings.editors.autocomplete')}</Setting>
						<Setting {afterChange} id="bbcode_indent" type="bool" value={$settings.bbcode_indent} help={$_('settings.editors.indent_help')}>{$_('settings.editors.indent')}</Setting>
						<Setting {afterChange} id="bbcode_auto_close_tags" type="bool" value={$settings.bbcode_auto_close_tags} help={$_('settings.general.bbcode_auto_close_tags_tooltip')}>{$_('settings.general.bbcode_auto_close_tags')}</Setting>
						<Setting {afterChange} id="bbcode_wrap_selection" type="bool" value={$settings.bbcode_wrap_selection} help={$_('settings.general.bbcode_wrap_selection_tooltip')}>{$_('settings.general.bbcode_wrap_selection')}</Setting>
						<Setting {afterChange} id="bbcode_convert_pasted_markdown" type="bool" value={AppSettings.bbcode_convert_pasted_markdown} help={$_('settings.general.bbcode_convert_pasted_markdown_tooltip')}>{$_('settings.general.bbcode_convert_pasted_markdown')}</Setting>
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.preview')}</h3>
					<div class="group">
						<Setting {afterChange} id="bbcode_show_preview" type="bool" value={$settings.bbcode_show_preview}>{$_('bbcode.show_preview')}</Setting>
						<Setting {afterChange} id="bbcode_preview_layout" type="select" value={$settings.bbcode_preview_layout} choices={layouts}>{$_('bbcode.layout')}</Setting>
						<Setting {afterChange} id="bbcode_preview_first" type="bool" value={$settings.bbcode_preview_first}>{$_('bbcode.preview_first')}</Setting>
						<Setting {afterChange} id="bbcode_sync_scroll" type="bool" value={$settings.bbcode_sync_scroll}>{$_('bbcode.sync_scroll')}</Setting>
						<Setting {afterChange} id="bbcode_steam_colors" type="bool" value={$settings.bbcode_steam_colors} help={$_('settings.editors.steam_colors_help')}>{$_('settings.editors.steam_colors')}</Setting>
						<Setting {afterChange} id="bbcode_syntax_highlighting" type="bool" value={$settings.bbcode_syntax_highlighting}>{$_('settings.editors.highlighting')}</Setting>
					</div>
				</section>
			{:else if activeItem === 'changelog'}
				<section>
					<ChangelogDefaults id="global-changelog" global active={active}/>
				</section>
				<section>
					<div class="group">
						<Setting {afterChange} id="changelog_commit_style" type="select" value={$settings.changelog_commit_style} choices={commitStyles} help={$_('git_changelog.style_help')}>{$_('git_changelog.style')}</Setting>
						<Setting {afterChange} id="bbcode_convert_pasted_changelogs" type="bool" value={AppSettings.bbcode_convert_pasted_changelogs} help={$_('settings.general.bbcode_convert_pasted_changelogs_tooltip')}>{$_('settings.general.bbcode_convert_pasted_changelogs')}</Setting>
					</div>
				</section>
			{:else if activeItem === 'paths'}
				<section>
					<div class="group">
						<Setting {afterChange} id="gmod" type="directory" initial={AppData.gmod_dir ?? $_('ERR_UNKNOWN')} value={AppSettings.gmod} beforeChange={validateGmod}>{$_('settings.paths.gmod')}</Setting>
						<Setting {afterChange} id="downloads" type="directory" initial={AppData.downloads_dir} value={AppSettings.downloads}>{$_('settings.paths.downloads')}</Setting>
						<Setting {afterChange} id="user_data" type="directory" initial={AppData.user_data_dir} value={AppSettings.user_data}>{$_('settings.paths.user_data')}</Setting>
						<Setting {afterChange} id="temp" type="directory" initial={AppData.temp_dir} value={AppSettings.temp}>{$_('settings.paths.temp')}</Setting>
						<Setting {afterChange} id="logs" type="directory" initial={AppData.logs_dir} value={AppSettings.logs}>{$_('settings.paths.logs')}</Setting>
						<div class="group-action"><button type="button" class="action" on:click={openLogs}><FolderOpen size="1rem"/>{$_('settings.paths.open_logs')}</button></div>
					</div>
				</section>
			{:else if activeItem === 'appearance'}
				<section>
					<div class="group">
						<Setting id="theme" type="select" value={AppSettings.theme} choices={themes} afterChange={chooseTheme}>{$_('settings.theme.theme')}</Setting>
						<Setting id="interface_scale" type="select" value={AppSettings.interface_scale} choices={interfaceScales} afterChange={chooseInterfaceScale}>{$_('settings.interface_scale')}</Setting>
						<Setting id="size_unit" type="select" value={AppSettings.size_unit} choices={sizeUnits} {afterChange}>{$_('settings.size_unit.label')}</Setting>
						<Setting {afterChange} id="animate_previews_on_hover" type="bool" value={AppSettings.animate_previews_on_hover} help={$_('settings.general.animate_previews_on_hover_tooltip')}>{$_('settings.general.animate_previews_on_hover')}</Setting>
						<Setting {afterChange} id="show_news" type="bool" value={AppSettings.show_news}>{$_('settings.show_news')}</Setting>
						{#if $settings.show_news}<Setting {afterChange} id="news_latest_only" type="bool" value={AppSettings.news_latest_only}>{$_('settings.news_latest_only')}</Setting>{/if}
					</div>
				</section>
				<section>
					<h3>{$_('settings.groups.colors')}</h3>
					<div class="group">
						<Setting afterChange={changeCustomColor} id="color_neutral" type="color" value={AppSettings.color_neutral}>{$_('settings.accessibility.color_neutral')}</Setting>
						<Setting afterChange={changeCustomColor} id="color_success" type="color" value={AppSettings.color_success}>{$_('settings.accessibility.color_success')}</Setting>
						<Setting afterChange={changeCustomColor} id="color_warning" type="color" value={AppSettings.color_warning}>{$_('settings.accessibility.color_warning')}</Setting>
						<Setting afterChange={changeCustomColor} id="color_error" type="color" value={AppSettings.color_error}>{$_('settings.accessibility.color_error')}</Setting>
					</div>
				</section>
			{:else if activeItem === 'advanced'}
				<section>
					<h3>{$_('settings.advanced.threads')}</h3>
					<p class="note">{$_('settings.advanced.restart')}</p>
					<div class="group">
						<Setting {afterChange} id="worker_threads" type="number" value={AppSettings.worker_threads} initial={AppData.performance_defaults.worker_threads} min="1" max="64" help={$_('settings.advanced.worker_threads_tooltip')}>{$_('settings.advanced.worker_threads')}</Setting>
						<Setting {afterChange} id="extraction_jobs" type="number" value={AppSettings.extraction_jobs} initial={AppData.performance_defaults.extraction_jobs} min="1" max="64">{$_('settings.advanced.extraction_jobs')}</Setting>
						<Setting {afterChange} id="download_threads" type="number" value={AppSettings.download_threads} initial={AppData.performance_defaults.download_threads} min="1" max="64" help={$_('settings.advanced.download_threads_tooltip')}>{$_('settings.advanced.download_threads')}</Setting>
					</div>
				</section>
				<section>
					<h3>{$_('settings.advanced.files')}</h3>
					<div class="group">
						<Setting {afterChange} id="extraction_threads" type="number" value={AppSettings.extraction_threads} initial={AppData.performance_defaults.extraction_threads} min="1" max="64" help={$_('settings.advanced.extraction_threads_tooltip')}>{$_('settings.advanced.extraction_threads')}</Setting>
						<Setting {afterChange} id="packing_jobs" type="number" value={AppSettings.packing_jobs} initial={$_('settings.advanced.no_limit')} min="1" max="64" help={$_('settings.advanced.packing_jobs_tooltip')}>{$_('settings.advanced.packing_jobs')}</Setting>
						<Setting {afterChange} id="buffer_size_kib" type="number" value={AppSettings.buffer_size_kib} initial={AppData.performance_defaults.buffer_size_kib} min="8" max="16384" help={$_('settings.advanced.buffer_size_tooltip')}>{$_('settings.advanced.buffer_size')}</Setting>
						<Setting {afterChange} id="lzma_memory_mib" type="number" value={AppSettings.lzma_memory_mib} initial={AppData.performance_defaults.lzma_memory_mib} min="16" max="4096" help={$_('settings.advanced.lzma_memory_tooltip')}>{$_('settings.advanced.lzma_memory')}</Setting>
						<Setting {afterChange} id="sync_extracted_files" type="bool" value={AppSettings.sync_extracted_files} help={$_('settings.advanced.sync_files_tooltip')}>{$_('settings.advanced.sync_files')}</Setting>
					</div>
				</section>
			{/if}
		</div>
		{/key}
	</form>
</Modal>

<button type="button" class="nav-icon" aria-label={$_('settings.settings')} use:tippy={$_('settings.settings')} on:click={toggle}><Gear class="icon" size="1.5rem" stroke-width="1.5" id="settings"/></button>

<style>
	.nav-icon { padding: 0; border: 0; background: none; color: inherit; font: inherit; line-height: 0; }
	.nav-icon:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }
	.nav-icon:focus-visible > :global(.icon) { opacity: 1; }

	:global(#settings > .hide-scroll) {
		display: flex;
		flex-direction: row;
		width: 56rem;
		height: 42rem;
	}
	:global(#settings-sidebar) {
		width: 12rem;
		flex-shrink: 0;
		overflow-y: auto;
		scrollbar-width: thin;
		background-color: var(--bg-panel);
		border-inline-end: 1px solid var(--border);
	}
	h2 { margin: 0; font-size: 1.1rem; }
	nav { display: flex; flex-direction: column; gap: .25rem; margin-top: 1rem; }
	nav button {
		font: inherit;
		text-align: start;
		padding: .6rem .7rem;
		border: 0;
		border-radius: 4px;
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}
	nav button:hover, nav button.active { background: var(--control); color: var(--text); }
	nav button:focus-visible { outline: 2px solid #127cff; }
	.open-count { margin: 1.5rem 0 0; color: var(--text-muted); font-size: .75rem; line-height: 1.4; }

	#content {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	header {
		display: flex;
		align-items: center;
		gap: 1rem;
		padding: 1rem 1.5rem;
		border-bottom: 1px solid var(--border);
	}
	.save-status { flex: 1; color: var(--text-muted); font-size: .8rem; text-align: end; }
	.close { flex-shrink: 0; padding: .4rem; border: 0; border-radius: 4px; background: none; color: var(--text-muted); line-height: 0; cursor: pointer; }
	.close:hover { background: var(--control); color: var(--text); }
	.page {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		scrollbar-gutter: stable;
		padding: 1.5rem;
		container: settings / inline-size;
	}
	.save-error { margin: 0 0 1.5rem; color: var(--text-error-soft); overflow-wrap: anywhere; }

	section + section { margin-top: 1.5rem; }
	h3 { margin: 0 0 .6rem; font-size: .9rem; }
	.note { margin: -.25rem 0 .6rem; color: var(--text-muted); font-size: .8rem; }
	.group { border: 1px solid var(--border); border-radius: 6px; background: var(--bg-panel); }
	.group > :global(.setting + .setting), .group > :global(.group-action + .setting) { border-top: 1px solid var(--border); }
	.group-action { padding: 0 1rem .8rem; }
	.action {
		display: inline-flex;
		align-items: center;
		gap: .5rem;
		padding: .55rem .8rem;
		border: 0;
		border-radius: 4px;
		background: var(--control);
		box-shadow: 0px 0px 2px 0px rgb(0 0 0 / 40%);
		color: var(--text);
		font: inherit;
		font-size: .85rem;
		cursor: pointer;
	}
	.action:hover:enabled { background: var(--control-hover); }
	.action:disabled { opacity: .5; cursor: default; }
	.action:focus-visible, .close:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }

	.trusted-links { padding: 0 1rem .8rem; }
	h4 { margin: 0 0 .5rem; color: var(--text-muted); font-size: .8rem; font-weight: 400; }
	ul { max-height: 10rem; margin: 0; padding: 0; overflow-y: auto; border: 1px solid var(--border); border-radius: 4px; list-style: none; font-size: .85rem; }
	li { display: flex; align-items: center; justify-content: space-between; gap: .5rem; padding: .3rem .4rem; padding-inline-start: .75rem; }
	li + li { border-top: 1px solid var(--border); }
	li span { min-width: 0; overflow-wrap: anywhere; }
	li button { flex-shrink: 0; padding: .3rem; border: 0; border-radius: 4px; background: none; color: var(--text-muted); line-height: 0; cursor: pointer; }
	li button:hover { background: var(--control); color: var(--text); }
	li button:focus-visible { outline: 2px solid #127cff; }
</style>
