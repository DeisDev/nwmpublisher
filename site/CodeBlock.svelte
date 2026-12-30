<script>
	import { onDestroy } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { Check, Copy } from '@lucide/svelte';

	export let code;
	export let copyable = false;

	let status = 'copy';
	let timer;

	async function copy() {
		clearTimeout(timer);
		try {
			await navigator.clipboard.writeText(code);
			status = 'copied';
		} catch (error) {
			console.error('Could not copy the command:', error);
			status = 'copy_failed';
		}
		timer = setTimeout(() => status = 'copy', 2500);
	}

	onDestroy(() => clearTimeout(timer));
</script>

<div class="code-block">
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<pre role="region" aria-label={$_('website.code')} tabindex="0"><code>{code}</code></pre>
	{#if copyable}
		<button type="button" class="copy-button" on:click={copy}>
			{#if status === 'copied'}<Check size={16}/>{:else}<Copy size={16}/>{/if}
			<span role="status">{$_(`website.${status}`)}</span>
		</button>
	{/if}
</div>
