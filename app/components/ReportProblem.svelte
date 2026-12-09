<script>
	import { tick } from 'svelte';
	import { _ } from 'svelte-i18n';
	import { invoke } from '@tauri-apps/api/core';
	import { writeText } from '@tauri-apps/plugin-clipboard-manager';
	import Copy from '@lucide/svelte/icons/copy';
	import Check from '@lucide/svelte/icons/check';
	import FolderOpen from '@lucide/svelte/icons/folder-open';
	import Bug from '@lucide/svelte/icons/bug';
	import MonitorX from '@lucide/svelte/icons/monitor-x';
	import Lightbulb from '@lucide/svelte/icons/lightbulb';
	import LinkOut from '@lucide/svelte/icons/external-link';
	import CircleHelp from '@lucide/svelte/icons/circle-help';
	import X from '@lucide/svelte/icons/x';
	import { translateError } from '../i18n';

	const issues = 'https://github.com/DeisDev/nwmpublisher/issues';
	// GitHub limits an issue to 65,536 characters, and the rest of the form needs some of them.
	const longLog = 60000;

	let open = false;
	let root;
	let toggleButton;
	let heading;
	let copying = false;
	let copied = false;
	let long = false;
	let error = null;

	function issueUrl(template) {
		return issues + '/new?' + new URLSearchParams({ template, version: AppData.version });
	}

	function toggle() {
		if (open) {
			close();
			return;
		}
		copied = false;
		error = null;
		open = true;
		tick().then(() => heading?.focus());
	}

	function close() {
		open = false;
		toggleButton.focus();
	}

	function dismiss(event) {
		if (open && !root.contains(event.target)) open = false;
	}

	function onKeydown(event) {
		if (open && event.key === 'Escape') close();
	}

	// A fence longer than any backtick run in the log keeps it in one code block on GitHub.
	function codeBlock(log) {
		let longest = 2;
		for (const match of log.matchAll(/`+/g)) longest = Math.max(longest, match[0].length);
		const fence = '`'.repeat(longest + 1);
		return `${fence}text\n${log.trimEnd()}\n${fence}`;
	}

	async function copyLog() {
		copying = true;
		copied = false;
		error = null;
		try {
			const text = codeBlock(await invoke('read_current_log'));
			await writeText(text);
			long = text.length > longLog;
			copied = true;
		} catch (err) {
			error = $_('report_copy_failed', { values: { error: translateError(err) } });
		} finally {
			copying = false;
		}
	}

	function openLogs() {
		error = null;
		invoke('open_logs').catch(err => error = translateError(err));
	}
</script>

<svelte:window on:pointerdown={dismiss} on:keydown={onKeydown}/>

<div class="report" bind:this={root}>
	<button type="button" class="toggle" aria-expanded={open} aria-controls={open ? 'report-problem' : undefined} bind:this={toggleButton} on:click={toggle}>
		<CircleHelp size="1rem" aria-hidden="true"/>{$_('report_problem')}
	</button>
	{#if open}
		<div id="report-problem" class="popover" role="dialog" aria-labelledby="report-problem-title">
			<header>
				<h2 id="report-problem-title" tabindex="-1" bind:this={heading}>{$_('report_problem')}</h2>
				<button type="button" class="close" aria-label={$_('close')} on:click={close}><X size="1rem"/></button>
			</header>
			<section>
				<h3>{$_('report_step_log')}</h3>
				<p class="note">{$_('report_log_help')}</p>
				<div class="row">
					<button type="button" class="action primary" disabled={copying} on:click={copyLog} aria-live="polite">
						{#if copied}<Check size="1rem"/>{$_('report_log_copied')}{:else}<Copy size="1rem"/>{$_('report_copy_log')}{/if}
					</button>
					<button type="button" class="action" on:click={openLogs}><FolderOpen size="1rem"/>{$_('settings.paths.open_logs')}</button>
				</div>
				{#if copied && long}<p class="note">{$_('report_log_long')}</p>{/if}
				{#if error}<p class="note error" role="alert">{error}</p>{/if}
			</section>
			<section>
				<h3>{$_('report_choose')}</h3>
				<a class="action link" href={issueUrl('1-bug.yml')} target="_blank" rel="noopener noreferrer">
					<Bug size="1rem" aria-hidden="true"/>
					<span><strong>{$_('report_bug')}</strong><small>{$_('report_bug_help')}</small></span>
					<LinkOut size=".8rem" aria-hidden="true"/>
				</a>
				<a class="action link" href={issueUrl('2-crash-or-display.yml')} target="_blank" rel="noopener noreferrer">
					<MonitorX size="1rem" aria-hidden="true"/>
					<span><strong>{$_('report_crash')}</strong><small>{$_('report_crash_help')}</small></span>
					<LinkOut size=".8rem" aria-hidden="true"/>
				</a>
				<div class="row report-links">
					<a class="existing" href={issues} target="_blank" rel="noopener noreferrer">{$_('report_existing')}</a>
					<a class="action suggestion" href={issues + '/new?template=3-suggestion.yml'} target="_blank" rel="noopener noreferrer">
						<Lightbulb size=".9rem" aria-hidden="true"/>{$_('report_suggest_feature')}
					</a>
				</div>
			</section>
		</div>
	{/if}
</div>

<style>
	.report {
		position: relative;
		display: flex;
		justify-content: center;
	}
	.toggle {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: .4rem;
		padding: .15rem .45rem;
		border: 0;
		border-radius: 4px;
		background: none;
		color: var(--text-muted);
		font: inherit;
		cursor: pointer;
	}
	.toggle:hover, .toggle[aria-expanded='true'] {
		background: var(--fill);
		color: var(--text);
	}
	.popover {
		position: absolute;
		inset-block-end: calc(100% + .5rem);
		inset-inline-start: 0;
		box-sizing: border-box;
		width: min(22rem, calc(100vw - 2rem));
		max-height: calc(100vh - 13.5rem);
		overflow-y: auto;
		padding: .8rem;
		border: 1px solid var(--border-strong);
		border-radius: 6px;
		background: var(--bg-raised);
		box-shadow: 0 6px 18px #0008;
		color: var(--text);
		font-size: .85rem;
		line-height: 1.5;
		text-align: start;
	}
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: .5rem;
	}
	h2 {
		margin: 0;
		font-size: 1rem;
	}
	h3 {
		margin: 0;
		font-size: .85rem;
	}
	section {
		display: grid;
		gap: .35rem;
		margin-block-start: .55rem;
		padding-block-start: .55rem;
		border-block-start: 1px solid var(--border);
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		gap: .4rem;
	}
	.action {
		display: inline-flex;
		align-items: center;
		gap: .45rem;
		padding: .4rem .65rem;
		border: 0;
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		font: inherit;
		text-decoration: none;
		cursor: pointer;
	}
	.action:hover:not(:disabled) {
		background: var(--control-hover);
	}
	.action.primary {
		background: var(--neutral);
		color: #fff;
	}
	.action.primary:hover:not(:disabled) {
		background: var(--neutral);
		filter: brightness(1.15);
	}
	.action:disabled {
		opacity: .6;
		cursor: default;
	}
	.link {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		gap: .65rem;
		border: 1px solid var(--border);
	}
	.link small {
		display: block;
		color: var(--text-muted);
		font-size: .8rem;
	}
	.report-links {
		align-items: center;
		justify-content: space-between;
	}
	.action.suggestion {
		padding: .1rem .45rem;
		border: 1px solid var(--border);
	}
	.existing {
		color: var(--link);
		text-underline-offset: 3px;
	}
	.note {
		margin: 0;
		color: var(--text-muted);
		font-size: .8rem;
	}
	.error {
		color: var(--text);
		border-inline-start: 3px solid var(--error);
		padding-inline-start: .5rem;
		overflow-wrap: anywhere;
	}
	.close {
		display: inline-flex;
		padding: .25rem;
		border: 0;
		border-radius: 4px;
		background: none;
		color: var(--text-muted);
		cursor: pointer;
	}
	.close:hover {
		background: var(--control);
		color: var(--text);
	}
	button:focus-visible, a:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 2px;
	}
</style>
