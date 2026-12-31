<script>
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import Folder from '@lucide/svelte/icons/folder';
	import Switch from "./Switch.svelte";
	import * as dialog from '@tauri-apps/plugin-dialog';
	import { invoke } from '@tauri-apps/api/core';
	import { playSound } from "../sounds";
	import { _ } from "svelte-i18n";

	export let id;
	export let type;
	export let value;
	export let choices = null;
	export let initial = null;
	export let beforeChange = null;
	export let afterChange = null;
	export let help = null;
	export let disabled = false;
	export let min = null;
	export let max = null;
	export let step = 1;
	/** @type {(value: number) => string} */
	export let format = String;

	let shown = value;
	$: describedby = help ? id + '-help' : null;

	if (!beforeChange && type === 'directory') {
		beforeChange = async (before, after) => {
			if (after.trim().length > 0) {
				if (!(await invoke('check_dir', { path: after }))) {
					return before;
				} else {
					playSound('success');
				}
			}
			return after;
		};
	}

	let prevVal;
	$: prevVal = String(value ?? '');

	function browse() {
		const input = this.parentNode.querySelector(':scope > input');

		dialog.open({
			defaultPath: input.value.trim().length > 0 ? input.value : (input.placeholder.length > 0 ? input.placeholder : null),
			directory: true,
		}).then(async path => {
			if (path) {
				if (input.value === path) return;
				if (beforeChange) {
					const checkedVal = await beforeChange(prevVal, path);
					if (checkedVal === prevVal) {
						playSound('error');
						return;
					} else {
						input.value = checkedVal;
						prevVal = input.value;
					}
				} else {
					input.value = path;
				}
				if (afterChange) afterChange.call(input);
			}
		});
	}

	/** @this {HTMLInputElement | HTMLSelectElement} */
	async function change() {
		if (this.value === prevVal) return;
		if (type === 'number' && !this.checkValidity()) {
			this.value = prevVal;
			playSound('error');
			return;
		}
		if (beforeChange) {
			this.value = await beforeChange(prevVal, this.value);
			if (this.value === prevVal) {
				playSound('error');
				return;
			}
		}
		prevVal = this.value;
		if (afterChange) afterChange.call(this);
	}
</script>

<div class="setting" class:stacked={type === 'directory' || type === 'text'} class:disabled>
	<div class="name">
		<label id={id + '-label'} for={type === 'bool' ? id + '-switch' : id}><slot></slot></label>
		{#if help}<p id={id + '-help'}>{help}</p>{/if}
	</div>
	{#if type === 'bool'}
		<Switch {id} {value} {beforeChange} {afterChange} labelledby={id + '-label'} {describedby} {disabled}/>
	{:else if type === 'select'}
		<div class="select">
			<select {id} {value} {disabled} aria-describedby={describedby} on:change={beforeChange || afterChange ? change : null}>
				{#each choices as [key, label]}
					<option value={key}>
						{#if Array.isArray(label)}
							{$_(label[0])}
						{:else}
							{label}
						{/if}
					</option>
				{/each}
			</select>
			<ChevronDown size="1rem"/>
		</div>
	{:else if type === 'color'}
		<input type="color" {id} name={id} aria-describedby={describedby} value={'#' + value.toString(16).toLowerCase().padStart(6, '0')} on:change={beforeChange || afterChange ? change : null} required={initial == null ? true : null}/>
	{:else if type === 'range'}
		<div class="range">
			<input type="range" {id} name={id} {value} {min} {max} {step} {disabled} aria-describedby={describedby} aria-valuetext={format(shown)} on:input={event => shown = event.currentTarget.valueAsNumber} on:change={afterChange}/>
			<output for={id}>{format(shown)}</output>
		</div>
	{:else if type === 'directory'}
		<div class="path-container">
			<input type="text" {id} name={id} placeholder={initial} {value} spellcheck="false" aria-describedby={describedby} on:change={beforeChange || afterChange ? change : null} required={initial == null ? true : null}/>
			<button type="button" class="browse icon-button" aria-label={$_('browse')} on:click={browse}><Folder class="icon" size="1rem"/></button>
		</div>
	{:else if type === 'text'}
		<input type="text" {id} name={id} {value} {disabled} spellcheck="false" aria-describedby={describedby} on:change={beforeChange || afterChange ? change : null}/>
	{:else if type === 'number'}
		<input type="number" {id} name={id} placeholder={initial} {value} {min} {max} step="1" {disabled} aria-describedby={describedby} on:change={beforeChange || afterChange ? change : null}/>
	{/if}
</div>

<style>
	.setting {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: .6rem 1.5rem;
		padding: .8rem 1rem;
	}
	.stacked {
		flex-direction: column;
		align-items: stretch;
	}
	.name {
		min-width: 0;
		line-height: 1.4;
		overflow-wrap: anywhere;
	}
	label {
		font-size: .9rem;
	}
	.disabled .name {
		opacity: .5;
	}
	p {
		max-width: 34rem;
		margin: .2rem 0 0;
		color: var(--text-muted);
		font-size: .8rem;
	}

	select, input[type='text'], input[type='number'] {
		appearance: none;
		box-sizing: border-box;
		padding: .55rem .7rem;
		border: none;
		border-radius: 4px;
		background: var(--fill);
		box-shadow: 0px 0px 2px 0px rgb(0 0 0 / 40%);
		color: var(--text);
		font: inherit;
		font-size: .85rem;
	}
	.select {
		position: relative;
		flex: 0 0 13rem;
	}
	.select > :global(svg) {
		position: absolute;
		inset-block: 0;
		inset-inline-end: .6rem;
		margin-block: auto;
		color: var(--text-muted);
		pointer-events: none;
	}
	select {
		width: 100%;
		padding-inline-end: 2rem;
		text-overflow: ellipsis;
		cursor: pointer;
	}
	input[type='number'] {
		flex: 0 0 7rem;
		width: 7rem;
	}
	input[type='text'] {
		width: 100%;
	}
	select:focus, input[type='text']:focus, input[type='number']:focus {
		outline: none;
		box-shadow: inset 0 0 0px 1.5px #127cff;
	}
	input:disabled {
		opacity: .5;
		cursor: not-allowed;
	}
	select:disabled {
		opacity: .5;
		cursor: default;
	}
	option {
		background: var(--control);
		color: var(--text);
	}
	input[type='color'] {
		flex-shrink: 0;
		width: 4rem;
		height: 2rem;
		border: none;
		border-radius: 4px;
		background: var(--fill);
		box-shadow: 0px 0px 2px 0px rgb(0 0 0 / 40%);
		cursor: pointer;
	}
	.range {
		flex: 0 0 13rem;
		display: flex;
		align-items: center;
		gap: .75rem;
	}
	.range input {
		flex: 1;
		min-width: 0;
		margin: 0;
		accent-color: var(--neutral);
		cursor: pointer;
	}
	output {
		min-width: 3rem;
		color: var(--text-muted);
		font-size: .8rem;
		text-align: end;
	}
	input[type='range']:focus-visible, input[type='color']:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
	.path-container {
		display: flex;
		gap: .5rem;
	}
	.path-container > input {
		flex: 1;
		min-width: 0;
	}
	.browse {
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 2.2rem;
		padding: 0;
	}

	@container settings (max-width: 26rem) {
		.setting:has(> .select, > .range) {
			flex-direction: column;
			align-items: stretch;
		}
		.select, .range {
			flex: none;
		}
	}
</style>
