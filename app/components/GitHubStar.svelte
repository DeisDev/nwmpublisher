<script context="module">
	import { invoke } from '@tauri-apps/api/core';
	import { taskError } from '../transactions.js';

	const repositoryUrl = 'https://github.com/DeisDev/nwmpublisher';
	const legacyPromptKey = 'nwmpublisher.github-star-prompt-shown';

	export async function starAfterPublish({ result }, translate) {
		if (result?.outcome !== 'published' || result.settingsError || result.translationFailures?.length || !document.hasFocus()) return null;
		if (AppSettings.github_star_prompt_seen || (AppSettings.open_workshop_after_publish && !AppSettings.open_workshop_pages_in_app)) return null;

		try {
			const previouslyShown = Boolean(localStorage.getItem(legacyPromptKey));
			const claimed = await invoke('claim_github_star_prompt', { previouslyShown });
			if (!claimed || !document.hasFocus()) return null;
		} catch (error) {
			console.warn('Could not save GitHub star prompt state:', error);
			return null;
		}

		return {
			message: translate('github_star_publish_done'),
			label: translate('github_star'),
			dismissible: true,
			run: () => invoke('open_url', { url: repositoryUrl }).catch(error => taskError(translate('bbcode.link_failed', { values: { error: String(error) } }))),
		};
	}
</script>

<script>
	import { _ } from 'svelte-i18n';
	import Star from '@lucide/svelte/icons/star';
</script>

<div class="support">
	<p>{$_('github_star_hint')}</p>
	<a href={repositoryUrl} target="_blank" rel="noopener noreferrer">
		<Star size="1rem" aria-hidden="true"/>
		{$_('github_star')}
	</a>
</div>

<style>
	.support {
		display: grid;
		gap: .35rem;
		justify-items: center;
		width: 100%;
		padding-block-start: .5rem;
		border-block-start: 1px solid var(--border);
	}
	p {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.35;
	}
	a {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: .45rem;
		padding: .25rem .65rem;
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		text-decoration: none;
	}
	a:hover {
		background: var(--control-hover);
		border-color: var(--neutral);
	}
	a:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
</style>
