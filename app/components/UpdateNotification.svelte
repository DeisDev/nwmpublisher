<script>
	import CloudAlert from '@lucide/svelte/icons/cloud-alert';
	import CloudDownload from '@lucide/svelte/icons/cloud-download';
	import { _ } from 'svelte-i18n';
	import tippy from 'tippy.js';

	import { getUpdate } from '../update-check.js';
	import Modal from './Modal.svelte';
	import { saveSettings, settings } from '../settings.js';

	const current = AppData.nightly_version ?? AppData.version;
	let showNotes = false;
	let saving = false;
	let updateAvailable = checkForUpdate();

	function checkForUpdate(options) {
		const nightly = AppData.nightly_version != null;
		return getUpdate(current, { ...options, nightly }).catch(error => {
			console.warn('Could not check for updates', error);
			throw error;
		});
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

	function retry() {
		updateAvailable = checkForUpdate({ retry: false });
	}

	function failedTooltip(node) {
		const instance = tippy(node, {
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
		const instance = tippy(node, {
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

{#await updateAvailable then update}
	{#if update && update.version !== $settings.ignored_update_version}
		<button type="button" use:tooltip={update.version} class="nav-icon" on:click={() => showNotes = true}
			aria-label={$_('update_available', { values: { version: update.version } })} aria-haspopup="dialog">
			<CloudDownload class="icon" size="1.5rem" stroke-width="1.5" id="update-icon"/>
		</button>
		<Modal active={showNotes} cancel={() => showNotes = false} padding="1.5rem" labelledby="update-title">
			<div class="update">
				<h2 id="update-title">{$_('update_title')}</h2>
				<div class="versions">{$_('update_versions', { values: { name: AppData.name, current, version: update.version } })}</div>
				<div class="notes scrollbar select">
					{#each update.notes as section}
						{#if section.title}<h3>{section.title}</h3>{/if}
						<ul>
							{#each section.items as item}<li>{item}</li>{/each}
						</ul>
					{:else}
						{$_('update_no_notes')}
					{/each}
				</div>
				<div class="actions">
					<button type="button" on:click={() => showNotes = false}>{$_('close')}</button>
					<button type="button" disabled={saving} on:click={() => ignore(update.version)}>{$_('update_ignore')}</button>
					<a href={update.url} target="_blank">{$_('update')}</a>
				</div>
			</div>
		</Modal>
	{/if}
{:catch}
	<button type="button" class="nav-icon" on:click={retry} use:failedTooltip aria-label={$_('update_check_failed')}>
		<CloudAlert class="icon" size="1.5rem" stroke-width="1.5"/>
	</button>
{/await}

<style>
	.update {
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
	h3 { margin: 1rem 0 .35rem; font-size: 1rem; }
	h3:first-child { margin-top: 0; }
	ul { margin: 0; padding-inline-start: 1.25rem; }
	li + li { margin-top: .35rem; }
	.actions {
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
	.actions a { background: var(--neutral); color: white; }
	.actions button:hover, .actions a:hover { filter: brightness(1.15); }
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
