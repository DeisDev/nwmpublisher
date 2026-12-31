<script>
	import { tick } from 'svelte';
	import Check from '@lucide/svelte/icons/check';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';

	export let id;
	export let label;
	export let iconOnly = false;
	export let disabled = false;
	/** `{ label, shortcut, keys, separator, action }`; `checked` and `radio` make an option, which keeps the menu open. */
	export let items;

	let open = false;
	let alignEnd = false;
	let root;
	let trigger;
	let list;

	$: if (disabled) open = false;

	async function show(last = false) {
		open = true;
		alignEnd = false;
		await tick();
		if (!list) return;
		const button = trigger.getBoundingClientRect();
		const bounds = root.closest('[role="toolbar"]').getBoundingClientRect();
		alignEnd = getComputedStyle(root).direction === 'rtl' ? button.right - list.offsetWidth < bounds.left : button.left + list.offsetWidth > bounds.right;
		const options = list.querySelectorAll('button');
		options[last ? options.length - 1 : 0].focus();
	}

	function choose(item) {
		if (item.checked === undefined) open = false;
		item.action();
	}

	function onKeydown(event) {
		if (event.ctrlKey || event.metaKey || event.altKey) return;
		if (!open) {
			if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
			event.preventDefault();
			event.stopPropagation();
			show(event.key === 'ArrowUp');
			return;
		}
		if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			open = false;
			trigger.focus();
			return;
		}
		const options = Array.from(list.querySelectorAll('button'));
		const index = options.indexOf(document.activeElement);
		const next = {
			ArrowDown: index + 1,
			ArrowUp: index === -1 ? options.length - 1 : index - 1,
			Home: 0,
			End: options.length - 1,
		}[event.key];
		if (next === undefined) return;
		event.preventDefault();
		event.stopPropagation();
		options[(next + options.length) % options.length].focus();
	}

	function onFocusout(event) {
		if (event.relatedTarget && !root.contains(event.relatedTarget)) open = false;
	}

	function dismiss(event) {
		if (open && !root.contains(event.target)) open = false;
	}
</script>

<svelte:window on:pointerdown={dismiss}/>

<!-- svelte-ignore a11y-no-static-element-interactions -->
<div class="toolbar-menu" bind:this={root} on:keydown={onKeydown} on:focusout={onFocusout}>
	<button type="button" class="tool" class:open title={iconOnly ? label : undefined} aria-label={iconOnly ? label : undefined} aria-haspopup="menu" aria-expanded={open} aria-controls={open ? id : undefined} {disabled} bind:this={trigger} on:click={() => open ? open = false : show()}>
		{#if !iconOnly}{label}{/if}<ChevronDown size=".85rem" aria-hidden="true"/>
	</button>
	{#if open}
		<div {id} class="menu" class:align-end={alignEnd} role="menu" aria-label={label} bind:this={list}>
			{#each items as item}
				{#if item.separator}<div class="separator" role="separator"></div>{/if}
				<button type="button" role={item.checked === undefined ? 'menuitem' : item.radio ? 'menuitemradio' : 'menuitemcheckbox'} aria-checked={item.checked} aria-keyshortcuts={item.keys} tabindex="-1" on:click={() => choose(item)}>
					{#if item.checked !== undefined}<span class="check">{#if item.checked}<Check size=".9rem" aria-hidden="true"/>{/if}</span>{/if}
					<span class="name">{item.label}</span>
					{#if item.shortcut}<span class="shortcut" aria-hidden="true">{item.shortcut}</span>{/if}
				</button>
			{/each}
		</div>
	{/if}
</div>

<style>
	.toolbar-menu { position: relative; display: flex; }
	.menu {
		position: absolute;
		top: calc(100% + .35rem);
		inset-inline-start: 0;
		z-index: 5;
		min-width: 13rem;
		padding: .25rem;
		border: 1px solid var(--border-strong);
		border-radius: 6px;
		background: var(--bg-raised);
		box-shadow: 0 6px 18px #0008;
	}
	.menu.align-end { inset-inline: auto 0; }
	.menu button {
		display: flex;
		align-items: center;
		gap: .5rem;
		width: 100%;
		padding: .45rem .5rem;
		border: 0;
		border-radius: 4px;
		background: transparent;
		color: var(--text);
		font: inherit;
		font-size: .8em;
		text-align: start;
		white-space: nowrap;
		cursor: pointer;
	}
	.menu button:hover, .menu button:focus-visible { background: var(--control-hover); }
	.menu button:focus-visible { outline: 2px solid #127cff; outline-offset: -2px; }
	.name { flex: 1; }
	.check { display: inline-flex; width: .9rem; }
	.shortcut { padding-inline-start: 1rem; color: var(--text-muted); }
	.separator { margin: .25rem 0; border-top: 1px solid var(--border-strong); }
</style>
