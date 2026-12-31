<script>
	import { _, locale } from 'svelte-i18n';
	import { createEventDispatcher } from 'svelte';
	import Check from '@lucide/svelte/icons/check';
	import Tag from '@lucide/svelte/icons/tag';
	import Modal from './Modal.svelte';
	import { formatDate } from '../format.js';

	export let history;

	const dispatch = createEventDispatcher();
	const seen = new Set();
	let selected = new Set();

	$: selectNew(history);
	$: fresh = history.commits.filter(commit => commit.isNew);
	$: older = history.commits.filter(commit => !commit.isNew);
	$: groups = [
		{ title: 'git_changelog.new', commits: fresh },
		{ title: history.sinceUpload ? 'git_changelog.uploaded' : null, commits: older },
	].filter(group => group.commits.length);

	$: chosen = [...fresh, ...older].filter(commit => selected.has(commit.commit));

	// The list can refresh while open, so keep the choices already made.
	function selectNew({ commits }) {
		for (const { commit, isNew } of commits) {
			if (isNew && !seen.has(commit)) selected.add(commit);
			seen.add(commit);
		}
		selected = selected;
	}

	function toggle({ commit }) {
		if (!selected.delete(commit)) selected.add(commit);
		selected = selected;
	}

	function cancel() {
		dispatch('close');
	}
</script>

<Modal active={true} {cancel} padding="1.5rem" labelledby="insert-commits-title" describedby="insert-commits-help">
	<div class="picker">
		<h2 id="insert-commits-title">{$_('git_changelog.insert')}</h2>
		<p id="insert-commits-help">{$_(!history.sinceUpload ? 'git_changelog.help' : fresh.length ? 'git_changelog.help_new' : 'git_changelog.help_none')}</p>
		<div class="list">
			{#each groups as { title, commits } (title)}
				{#if title}<h3>{$_(title)}</h3>{/if}
				<ul aria-label={title ? $_(title) : null}>
					{#each commits as commit (commit.commit)}
						{@const checked = selected.has(commit.commit)}
						<li>
							<button type="button" role="checkbox" aria-checked={checked} on:click={() => toggle(commit)}>
								<span class="box" class:checked aria-hidden="true">{#if checked}<Check size=".8rem" strokeWidth={3}/>{/if}</span>
								<span class="text">
									<span class="subject">{commit.subject}</span>
									<small>{formatDate(commit.time, $locale)}{#each commit.tags as tag}<span class="tag-name"><Tag size=".7rem"/>{tag}</span>{/each}</small>
								</span>
							</button>
						</li>
					{/each}
				</ul>
			{/each}
		</div>
		{#if history.uncommitted}<p class="note">{$_('git_changelog.uncommitted', { values: { count: history.uncommitted } })}</p>{/if}
		<div class="actions">
			{#if chosen.length}
				<button type="button" class="link" on:click={() => selected = new Set()}>{$_('git_changelog.clear')}</button>
			{:else}
				<button type="button" class="link" on:click={() => selected = new Set(history.commits.map(commit => commit.commit))}>{$_('git_changelog.select_all')}</button>
			{/if}
			<button type="button" on:click={cancel}>{$_('cancel')}</button>
			<button type="button" class="primary" disabled={!chosen.length} on:click={() => dispatch('insert', chosen)}>{$_('git_changelog.insert_count', { values: { count: chosen.length } })}</button>
		</div>
	</div>
</Modal>

<style>
	.picker { display: flex; flex-direction: column; width: min(34rem, 75vw); }
	h2 { margin: 0 0 .5rem; font-size: 1.1rem; }
	p { margin: 0 0 1rem; color: var(--text-muted); font-size: .85rem; line-height: 1.5; }
	.list { max-height: min(24rem, 50vh); margin-bottom: 1rem; overflow-y: auto; border: 1px solid var(--border); border-radius: 4px; }
	h3 { position: sticky; top: 0; z-index: 1; margin: 0; padding: .5rem .75rem; border-bottom: 1px solid var(--border); background: var(--bg-panel); color: var(--text-muted); font-size: .8rem; font-weight: 600; }
	ul { margin: 0; padding: 0; list-style: none; }
	ul + h3, li + li { border-top: 1px solid var(--border); }
	li > button { display: flex; align-items: center; gap: .75rem; width: 100%; padding: .6rem .75rem; border: 0; background: none; color: var(--text); font: inherit; text-align: start; cursor: pointer; }
	li > button:hover { background: var(--bg-hover); }
	.box { display: flex; align-items: center; justify-content: center; flex-shrink: 0; width: 1rem; height: 1rem; border: 2px solid var(--border-strong); border-radius: 3px; color: #fff; }
	.box.checked { border-color: var(--neutral); background: var(--neutral); }
	.text { display: flex; flex-direction: column; min-width: 0; }
	.subject { font-size: .9rem; overflow-wrap: anywhere; }
	small { display: flex; flex-wrap: wrap; gap: .15rem .6rem; margin-top: .2rem; color: var(--text-muted); font-size: .8rem; }
	.tag-name { display: inline-flex; align-items: center; gap: .25rem; }
	.actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: .75rem; }
	.actions button { padding: .65rem .85rem; border: 0; border-radius: .25rem; background: var(--control); color: var(--text); font: inherit; cursor: pointer; }
	.actions .primary { background: var(--neutral); color: #fff; }
	.actions .link { margin-inline-end: auto; padding-inline: 0; background: none; color: var(--link); }
	.actions button:hover:enabled { filter: brightness(1.15); }
	.actions button:disabled { opacity: .45; cursor: default; }
	button:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
	li > button:focus-visible { outline-offset: -2px; }
</style>
