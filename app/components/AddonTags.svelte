<script lang="ts">
	import { _ } from 'svelte-i18n';
	import { ADDON_TAGS } from '../addon-details';
	import type { ChosenTags } from '../addon-details';

	export let tags: ChosenTags;

	function choose(index: number, value: string) {
		tags = [0, 1, 2].map(other => (other === index ? value === 'default' ? null : value : tags[other] ?? null));
	}
</script>

<div id="addon-tags">
	{#each [0, 1, 2] as index}
		<select on:change={event => choose(index, event.currentTarget.value)} class="tag-choice" value={tags[index] ?? 'default'}>
			<option value="default">{$_('tag_' + (index + 1))}</option>
			{#each ADDON_TAGS as tag}
				<option value={tag} disabled={tags.includes(tag)}>{$_('addon_tags.' + tag)}</option>
			{/each}
		</select>
	{/each}
</div>

<style>
	#addon-tags {
		display: flex;
		flex-shrink: 0;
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
	#addon-tags select {
		flex: 1;
		flex-basis: 0;
		min-width: 0;
	}
	select:nth-child(2) {
		margin-left: 1rem;
		margin-right: 1rem;
	}
</style>
