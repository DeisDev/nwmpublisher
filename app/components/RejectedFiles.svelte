<script>
	import { _ } from 'svelte-i18n';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { getFileTypeInfo } from '../steam.js';

	// The app lists at most nine files, then "...".
	export let files;

	const guide = 'https://nwmpublisher.catsniffer.com/guides/addon-folder-structure/';
</script>

<div class="rejected">
	<div class="message" role="alert">
		<TriangleAlert class="alert-icon" size="1.25rem" aria-hidden="true"/>
		<div>
			<strong>{$_('rejected_files_title')}</strong>
			<p>{$_('rejected_files_help', { values: { setting: $_('ignored_file_patterns') } })}</p>
			<a href={guide} target="_blank" rel="noopener noreferrer" data-external>{$_('rejected_files_guide')}<ExternalLink size=".85rem" aria-hidden="true"/></a>
		</div>
	</div>
	<ul>
		{#each files as file}
			<li>{#if file !== '...'}<img src="/img/silkicons/{getFileTypeInfo(file)[0]}" alt=""/>{/if}<span class="select">{file}</span></li>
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
	ul { margin: .75rem 0 0; padding: 0; list-style: none; }
	li { display: flex; align-items: center; gap: .6rem; padding: .5rem .25rem; overflow-wrap: anywhere; }
	li + li { border-top: 1px solid var(--border); }
	li span { min-width: 0; }
	img { flex-shrink: 0; width: 16px; height: 16px; }
	@keyframes appear { from { opacity: 0; } }
	@media (prefers-reduced-motion: reduce) { .rejected { animation: none; } }
</style>
