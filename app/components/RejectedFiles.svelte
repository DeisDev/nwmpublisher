<script>
	import { _ } from 'svelte-i18n';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { getFileTypeInfo } from '../steam.js';
	import { ignoreMenu } from '../ignored-patterns.js';

	// The app lists at most nine files, then "...".
	export let files;
	export let editIgnored = null;
	/** @type {((pattern: string) => unknown) | null} */
	export let ignore = null;

	const guide = 'https://nwmpublisher.catsniffer.com/guides/addon-folder-structure/';
</script>

<div class="rejected">
	<div class="message" role="alert">
		<TriangleAlert class="alert-icon" size="1.25rem" aria-hidden="true"/>
		<div>
			<strong>{$_('rejected_files_title')}</strong>
			<p>{$_('rejected_files_help', { values: { setting: $_('ignored_file_patterns') } })}</p>
			<div class="actions">
				{#if editIgnored}<button type="button" on:click={editIgnored}>{$_('ignored_patterns.edit')}</button>{/if}
				<a href={guide} target="_blank" rel="noopener noreferrer" data-external>{$_('rejected_files_guide')}<ExternalLink size=".85rem" aria-hidden="true"/></a>
			</div>
		</div>
	</div>
	<ul>
		{#each files as file}
			{#if file === '...'}
				<li><span>{file}</span></li>
			{:else}
				<li use:ignoreMenu={{ path: file, ignore }}>
					<img src="/img/silkicons/{getFileTypeInfo(file)[0]}" alt=""/>
					<span class="select">{file}</span>
					{#if ignore}<button type="button" aria-label={$_('ignored_patterns.ignore_file', { values: { name: file } })} on:click={() => ignore(file)}>{$_('ignored_patterns.ignore')}</button>{/if}
				</li>
			{/if}
		{/each}
	</ul>
</div>

<style>
	.rejected { padding: 1rem; font-size: .9em; animation: appear .15s ease-out; }
	.message {
		display: flex;
		gap: .7rem;
		padding: .85rem 1rem;
		line-height: 1.45;
		background: color-mix(in srgb, var(--error) 24%, var(--bg-panel));
		border: 1px solid color-mix(in srgb, var(--error) 70%, var(--bg-panel));
		border-radius: .3rem;
	}
	:global(:root[data-theme='light']) .message { background: color-mix(in srgb, var(--error) 14%, var(--bg-panel)); }
	.message :global(.alert-icon) { flex-shrink: 0; color: color-mix(in srgb, var(--error) 60%, var(--text)); }
	p { max-width: 70ch; margin: .25rem 0 .6rem; }
	a { display: inline-flex; align-items: center; gap: .35rem; color: inherit; }
	.actions { display: flex; flex-wrap: wrap; align-items: center; gap: .6rem 1rem; }
	button { padding: .5rem .75rem; border: 0; border-radius: .25rem; background: var(--control); color: var(--text); font: inherit; cursor: pointer; }
	button:hover { background: var(--control-hover); }
	ul { margin: .75rem 0 0; padding: 0; list-style: none; }
	li { display: flex; align-items: center; gap: .6rem; padding: .5rem .25rem; overflow-wrap: anywhere; }
	li + li { border-top: 1px solid var(--border); }
	li span { flex: 1; min-width: 0; }
	li button { flex-shrink: 0; padding: .3rem .65rem; }
	img { flex-shrink: 0; width: 16px; height: 16px; }
	@keyframes appear { from { opacity: 0; } }
	@media (prefers-reduced-motion: reduce) { .rejected { animation: none; } }
</style>
