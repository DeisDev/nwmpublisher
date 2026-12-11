<script>
	import { _ } from 'svelte-i18n';
	import ArrowDownUp from '@lucide/svelte/icons/arrow-down-up';
	import { tippy } from '../tippy.js';

	export let id;

	let control;
	let button;
	let open = false;

	function dismissOutside(event) {
		if (open && !control.contains(event.target)) open = false;
	}

	function dismissWithEscape(event) {
		if (!open || event.key !== 'Escape' || !control.contains(event.target)) return;
		event.preventDefault();
		event.stopPropagation();
		open = false;
		button.focus();
	}
</script>

<svelte:window on:pointerdown={dismissOutside} on:keydown|capture={dismissWithEscape} on:resize={() => open = false}/>

<div class="sort" bind:this={control}>
	<button type="button" class="toolbar-button toggle" bind:this={button} aria-controls={id} aria-expanded={open} aria-label={$_('workshop_sort')} use:tippy={$_('workshop_sort')} on:click={() => open = !open}><ArrowDownUp size="1rem"/></button>
	<div {id} class="options" class:open>
		<slot/>
	</div>
</div>

<style>
	.sort { position: relative; min-inline-size: 0; }
	.sort .toggle { display: none; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--control); color: var(--text); cursor: pointer; }
	.toggle:hover { background: var(--control-hover); }
	.toggle:focus-visible { outline: 2px solid var(--text); outline-offset: 2px; }
	.toggle[aria-expanded='true'] { border-color: var(--neutral); background: var(--neutral-dark); color: #fff; }
	.options { display: flex; gap: .4rem; min-inline-size: 0; }
	@container page-toolbar (max-width: 52rem) {
		.sort .toggle { display: inline-flex; }
		.options {
			position: absolute;
			inset-block-start: calc(100% + .5rem);
			inset-inline-end: 0;
			z-index: 5;
			display: none;
			flex-direction: column;
			inline-size: min(18rem, 50vw);
			padding: .6rem;
			border: 1px solid var(--border-strong);
			border-radius: 4px;
			background: var(--bg-raised);
			box-shadow: 0 6px 18px #0008;
		}
		.options.open { display: flex; }
		.sort .options :global(.toolbar-select) { inline-size: 100%; max-inline-size: none; }
	}
</style>
