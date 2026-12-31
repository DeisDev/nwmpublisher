<script>
	import CloudAlert from '@lucide/svelte/icons/cloud-alert';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import CloudDownload from '@lucide/svelte/icons/cloud-download';
	import Info from '@lucide/svelte/icons/info';
	import OctagonAlert from '@lucide/svelte/icons/octagon-alert';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { _, locale } from 'svelte-i18n';
	import tippy from 'tippy.js';

	import { Channel, invoke } from '@tauri-apps/api/core';
	import { checkForUpdate, cleanerBusy, collectionUpdateBlocked, noticeParts, updateCheck, updateHistory, updateNotices } from '../update-check.js';
	import { publisherPresence } from '../discord.js';
	import { removalJob } from '../addon-removal.js';
	import Modal from './Modal.svelte';
	import { saveSettings, settings, settingsSave } from '../settings.js';

	const automatic = AppData.automatic_updates;
	const current = AppData.nightly_version ?? AppData.version;
	const noticeIcons = { critical: OctagonAlert, warning: TriangleAlert, info: Info, success: CircleCheck };
	let showNotes = false;
	let releases;
	let loadingHistory = false;
	let notices;
	let loadingNotices = false;
	let saving = false;
	if (AppSettings.check_updates) checkForUpdate();
	$: if ($updateCheck) releases = notices = null;
	$: manual = !!notices?.some(notice => notice.manual === true);
	let progress = null;
	let cancelling = false;
	let error = '';
	$: blocked = $settingsSave.state !== 'saved' || $collectionUpdateBlocked || $cleanerBusy || !!$publisherPresence || !!$removalJob;

	function open(update) {
		showNotes = true;
		if (!releases) loadHistory(update);
		if (!notices && !loadingNotices) loadNotices(update);
	}

	async function loadNotices(update) {
		loadingNotices = true;
		try {
			notices = await updateNotices(current, update, AppData.nightly_version != null, AppData.package);
		} catch (reason) {
			console.warn('Could not load update notices', current, update.version, reason);
		} finally {
			loadingNotices = false;
		}
	}

	async function loadHistory(update) {
		releases = update.notes.length ? [update] : [];
		loadingHistory = true;
		try {
			releases = await updateHistory(current, update, AppData.nightly_version != null);
		} catch (reason) {
			console.warn('Could not load update history', current, update.version, reason);
		} finally {
			loadingHistory = false;
		}
	}

	async function install(version) {
		if (!automatic || manual || loadingNotices || blocked || progress !== null) return;
		error = '';
		progress = 0;
		const channel = new Channel();
		channel.onmessage = percent => progress = percent;
		try {
			await invoke('install_update', { version, progress: channel });
		} catch (reason) {
			console.warn('Update failed', reason);
			error = reason === 'update_busy' ? 'update_busy' : 'update_failed';
		} finally {
			channel.onmessage = () => {};
			progress = null;
			cancelling = false;
		}
	}

	async function close() {
		if (progress === null) {
			showNotes = false;
			error = '';
		} else if (!cancelling) {
			cancelling = true;
			try {
				if (!await invoke('cancel_update')) cancelling = false;
			} catch (reason) {
				console.warn('Could not cancel update', reason);
				error = 'update_cancel_failed';
				cancelling = false;
			}
		}
	}

	async function ignore(version) {
		saving = true;
		try {
			await saveSettings({ ignored_update_version: version });
			showNotes = false;
		} catch {
			// saveSettings reports the error and leaves the notification available.
		} finally {
			saving = false;
		}
	}

	function failedTooltip(node) {
		const instance = tippy(/** @type {Element} */ (node), {
			content: $_('update_check_failed'),
			interactive: false,
		});
		return {
			destroy() {
				instance.destroy();
			}
		};
	}

	function tooltip(node, version) {
		const instance = tippy(/** @type {Element} */ (node), {
			content: $_('update_available', { values: { version } }),
			interactive: false,
			showOnCreate: true,
			trigger: 'manual',
		});
		const hide = () => instance.hide();
		node.addEventListener('click', hide);
		instance.popper.classList.add('update-popper');

		const timeout = setTimeout(() => {
			instance.hide();
			instance.setProps({
				trigger: 'mouseenter'
			});
		}, 10000);

		return {
			destroy() {
				node.removeEventListener('click', hide);
				clearTimeout(timeout);
				instance.destroy();
			}
		};
	}
</script>

{#await $updateCheck then update}
	{#if update && update.version !== $settings.ignored_update_version}
		<button type="button" use:tooltip={update.version} class="nav-icon" on:click={() => open(update)}
			aria-label={$_('update_available', { values: { version: update.version } })} aria-haspopup="dialog">
			<CloudDownload class="icon" size="1.5rem" stroke-width="1.5" id="update-icon"/>
		</button>
		<Modal active={showNotes} cancel={close} padding="1.5rem" labelledby="update-title">
			<div class="update">
				<h2 id="update-title">{$_('update_title')}</h2>
				<div class="versions">{$_('update_versions', { values: { name: AppData.name, current, version: update.version } })}</div>
				<div class="notes scrollbar select">
					{#if notices?.length}
						<div class="notices">
							{#each notices as notice}
								<div class="notice {notice.level}">
									<svelte:component this={noticeIcons[notice.level]} class="notice-icon" size="1.25rem" aria-hidden="true"/>
									<p>{#each noticeParts(notice.text, $locale) as part}{#if part.url}<a href={part.url} target="_blank">{part.text}</a>{:else if part.bold}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}</p>
								</div>
							{/each}
						</div>
					{/if}
					{#each releases ?? [] as release}
						{#if release.unchanged}<div class="unchanged">{$_('update_notes_unchanged')}</div>{/if}
						{#if releases.length > 1 || release.version !== update.version}
							<h3 class="version">{release.version}</h3>
						{/if}
						{#each release.notes as section}
							{#if section.title}<h3>{section.title}</h3>{/if}
							<ul>
								{#each section.items as item}<li>{item}</li>{/each}
							</ul>
						{/each}
					{/each}
					{#if loadingHistory && !releases?.length}
						<span role="status">{$_('loading')}</span>
					{:else if !releases?.length}
						{$_('update_no_notes')}
					{/if}
				</div>
				{#if error}
					<p class="error" role="alert">{$_(error)}</p>
				{/if}
				{#if progress !== null}
					<div class="actions">
						<span role="status">{$_(cancelling ? 'update_cancelling' : progress === 100 ? 'update_verifying' : 'update_downloading', { values: { percent: progress / 100 } })}</span>
						<button type="button" disabled={cancelling} on:click={close}>{$_('cancel')}</button>
					</div>
					<progress max="100" value={progress} aria-label={$_('update')}></progress>
				{:else}
					{#if automatic && !manual}
						<div class="details">
							<span>{$_(blocked ? 'update_busy' : 'update_restart')}</span>
							<a href={update.url} target="_blank">{$_('update_manual')}</a>
						</div>
					{/if}
					<div class="actions">
						<button type="button" on:click={close}>{$_('close')}</button>
						<button type="button" disabled={saving} on:click={() => ignore(update.version)}>{$_('update_ignore')}</button>
						{#if automatic && !manual}
							<button type="button" class="primary" disabled={blocked || saving || loadingNotices} on:click={() => install(update.version)}>{$_('update')}</button>
						{:else}
							<a class="primary" href={update.url} target="_blank">{$_(manual ? 'update_manual' : 'update')}</a>
						{/if}
					</div>
				{/if}
			</div>
		</Modal>
	{/if}
{:catch}
	<button type="button" class="nav-icon" on:click={() => checkForUpdate({ retry: false })} use:failedTooltip aria-label={$_('update_check_failed')}>
		<CloudAlert class="icon" size="1.5rem" stroke-width="1.5"/>
	</button>
{/await}

<style>
	.update {
		display: flex;
		flex-direction: column;
		max-height: calc(90vh - 3rem);
		width: min(35rem, 78vw);
		overflow-wrap: anywhere;
	}
	h2 { margin: 0; font-size: 1.25rem; }
	.versions { margin-top: .35rem; color: var(--text-muted); }
	.notes {
		max-height: 48vh;
		margin: 1rem 0;
		padding: 1rem;
		overflow-y: auto;
		background: var(--bg-panel);
		border: 1px solid var(--border);
		border-radius: .3rem;
		line-height: 1.5;
	}
	.notices { display: grid; gap: .5rem; margin-bottom: 1rem; }
	.notices:last-child { margin-bottom: 0; }
	.notice {
		--notice: var(--neutral);
		display: flex;
		gap: .7rem;
		padding: .7rem .85rem;
		background: color-mix(in srgb, var(--notice) 24%, var(--bg-panel));
		border: 1px solid color-mix(in srgb, var(--notice) 70%, var(--bg-panel));
		border-radius: .3rem;
	}
	:global(:root[data-theme='light']) .notice { background: color-mix(in srgb, var(--notice) 14%, var(--bg-panel)); }
	.notice.critical { --notice: var(--error); }
	.notice.warning { --notice: var(--warning); }
	.notice.success { --notice: var(--success); }
	.notice p { min-width: 0; margin: 0; white-space: pre-line; }
	.notice a { color: inherit; }
	.notice :global(.notice-icon) {
		flex-shrink: 0;
		margin-top: .1rem;
		color: color-mix(in srgb, var(--notice) 60%, var(--text));
	}
	h3 { margin: 1rem 0 .35rem; font-size: 1rem; }
	.version { font-size: 1.15rem; color: var(--link); }
	.version:not(:first-child) { padding-top: 1rem; border-top: 1px solid var(--border); }
	.unchanged { color: var(--text-muted); }
	h3:first-child { margin-top: 0; }
	ul { margin: 0; padding-inline-start: 1.25rem; }
	li + li { margin-top: .35rem; }
	.details {
		display: flex;
		flex-wrap: wrap;
		gap: .5rem;
		color: var(--text-soft);
		font-size: .9rem;
		margin-bottom: 1rem;
	}
	.details a { color: var(--link); margin-inline-start: auto; }
	.error { color: var(--text-error-soft); }
	progress { width: 100%; accent-color: var(--neutral); }
	.actions span { margin-inline-end: auto; }
	.actions {
		align-items: center;
		display: flex;
		justify-content: flex-end;
		flex-wrap: wrap;
		gap: .75rem;
	}
	.actions button, .actions a {
		padding: .65rem .85rem;
		border: 0;
		border-radius: .25rem;
		background: var(--control);
		color: var(--text);
		font: inherit;
		text-decoration: none;
		cursor: pointer;
	}
	.actions button:first-child { margin-inline-end: auto; }
	.actions .primary { background: var(--neutral); color: white; }
	.actions button:disabled { opacity: .5; cursor: default; }
	.actions button:enabled:hover, .actions a:hover { filter: brightness(1.15); }
	.nav-icon {
		display: flex;
		padding: 0;
		border: none;
		background: none;
		color: inherit;
		cursor: pointer;
	}
	:global(.update-popper) {
		text-align: center !important;
	}
	:global(#update-icon) {
		animation: update-available 1.5s 6 alternate forwards;
		opacity: 1 !important;
	}

	@keyframes update-available {
		0% {
			color: var(--text-success);
		}
		100% {
			color: var(--text);
		}
	}
</style>
