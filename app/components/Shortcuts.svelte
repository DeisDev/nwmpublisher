<script>
	import { _ } from 'svelte-i18n';
	import Keyboard from '@lucide/svelte/icons/keyboard';
	import X from '@lucide/svelte/icons/x';
	import { tippy } from '../tippy';
	import Modal from './Modal.svelte';

	// Each shortcut lists its alternatives, and each alternative the keys pressed together.
	const groups = [
		['general', [
			['show', [['?']]],
			['search', [['ctrl', 'F']]],
			['clear', [['escape']]],
		]],
		['lists', [
			['move', [['←'], ['→'], ['↑'], ['↓']]],
			['page', [['page_up'], ['page_down']]],
			['ends', [['home'], ['end']]],
			['open', [['enter']]],
			['menu', [['shift', 'F10']]],
			['select_all', [['ctrl', 'A']]],
			['select', [['space']]],
			['select_range', [['shift', '↑'], ['shift', '↓']]],
			['remove', [['delete']]],
		]],
		['browse', [
			['quick_look', [['space']]],
			['back', [['alt', '←']]],
		]],
		['publisher', [
			['publish', [['ctrl', 'enter']]],
		]],
		['editor', [
			['format', [['ctrl', 'B'], ['ctrl', 'I'], ['ctrl', 'U']]],
			['link', [['ctrl', 'K']]],
			['suggest', [['ctrl', 'space']]],
			['undo', [['ctrl', 'Z']]],
			['redo', [['ctrl', 'Y'], ['ctrl', 'shift', 'Z']]],
		]],
		['images', [
			['image', [['←'], ['→']]],
			['zoom', [['+'], ['-']]],
			['fit', [['0']]],
		]],
	];
	const named = new Set(['ctrl', 'shift', 'alt', 'escape', 'enter', 'space', 'delete', 'home', 'end', 'page_up', 'page_down']);

	let active = false;
	function toggle() {
		active = !active;
	}

	const typing = target => target.closest?.('textarea, select, [contenteditable], input:not([type="checkbox"], [type="radio"], [type="range"])');

	function onKeydown(event) {
		if (event.key !== '?' || event.defaultPrevented || event.repeat || event.ctrlKey || event.metaKey || event.altKey || typing(event.target)) return;
		event.preventDefault();
		toggle();
	}
</script>

<svelte:window on:keydown={onKeydown}/>

<Modal {active} cancel={toggle} labelledby="shortcuts-title">
	<div class="shortcuts">
		<header>
			<h2 id="shortcuts-title">{$_('shortcuts.title')}</h2>
			<button type="button" class="close" aria-label={$_('close')} on:click={toggle}><X size="1.1rem"/></button>
		</header>
		<div class="groups scrollbar">
			{#each groups as [group, shortcuts]}
				<section>
					<h3>{$_(`shortcuts.${group}.title`)}</h3>
					<dl>
						{#each shortcuts as [name, alternatives]}
							<div>
								<dt>{$_(`shortcuts.${group}.${name}`)}</dt>
								<dd>
									{#each alternatives as keys}
										<span class="keys">{#each keys as key}<kbd>{named.has(key) ? $_('shortcuts.keys.' + key) : key}</kbd>{/each}</span>
									{/each}
								</dd>
							</div>
						{/each}
					</dl>
				</section>
			{/each}
		</div>
	</div>
</Modal>

<button type="button" class="nav-icon" aria-label={$_('shortcuts.title')} aria-keyshortcuts="?" use:tippy={$_('shortcuts.tooltip', { values: { key: '?' } })} on:click={toggle}><Keyboard class="icon" size="1.5rem" stroke-width="1.5"/></button>

<style>
	.nav-icon { padding: 0; border: 0; background: none; color: inherit; font: inherit; line-height: 0; cursor: pointer; }
	.nav-icon:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }
	.nav-icon:focus-visible > :global(.icon) { opacity: 1; }

	.shortcuts { display: flex; flex-direction: column; width: min(54rem, 80vw); max-height: 80vh; }
	header { display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: 1rem 1.5rem; border-bottom: 1px solid var(--border); }
	h2 { margin: 0; font-size: 1.1rem; }
	.close { padding: .4rem; border: 0; border-radius: 4px; background: none; color: var(--text-muted); line-height: 0; cursor: pointer; }
	.close:hover { background: var(--control); color: var(--text); }
	.close:focus-visible { outline: 2px solid #127cff; outline-offset: 2px; }

	.groups { min-height: 0; overflow-y: auto; columns: 22rem; column-gap: 1.5rem; padding: 1.5rem; }
	section { break-inside: avoid; margin-bottom: 1.5rem; }
	h3 { margin: 0 0 .6rem; font-size: .9rem; }
	dl { margin: 0; border: 1px solid var(--border); border-radius: 6px; background: var(--bg-panel); }
	dl > div { display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: .5rem .8rem; font-size: .85rem; line-height: 1.4; }
	dl > div + div { border-top: 1px solid var(--border); }
	dt { min-width: 0; overflow-wrap: anywhere; }
	dd { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .3rem .6rem; margin: 0; }
	.keys { display: inline-flex; gap: .2rem; white-space: nowrap; }
	kbd {
		min-width: 1.5rem;
		box-sizing: border-box;
		padding: .1rem .4rem;
		border: 1px solid var(--border-strong);
		border-radius: 4px;
		background: var(--control);
		font: inherit;
		font-size: .75rem;
		text-align: center;
	}
</style>
