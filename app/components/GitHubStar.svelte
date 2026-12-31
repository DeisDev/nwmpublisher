<script context="module">
	import { invoke } from '@tauri-apps/api/core';
	import Star from '@lucide/svelte/icons/star';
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
			detail: translate('github_star_publish_help', { values: { app: AppData.name } }),
			icon: Star,
			label: translate('github_star'),
			dismissible: true,
			run: () => invoke('open_url', { url: repositoryUrl }).catch(error => taskError(translate('bbcode.link_failed', { values: { error: String(error) } }))),
		};
	}
</script>

<script>
	import { _ } from 'svelte-i18n';
</script>

<a class="sidebar-footer-action" href={repositoryUrl} target="_blank" rel="noopener noreferrer">
	<Star size="1rem" aria-hidden="true"/>
	<span>{$_('github_star')}</span>
</a>
