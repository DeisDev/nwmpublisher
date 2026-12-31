<svelte:options accessors={true}/>

<script>
	import Cross from '@lucide/svelte/icons/x';
	import Check from '@lucide/svelte/icons/check';
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import { _ } from 'svelte-i18n';
	import { translateError } from '../i18n';
	import { taskHeight, tasksMax, tasks, tasksNum } from '../transactions.js';
	import { onDestroy, onMount } from "svelte";
	import Loading from './Loading.svelte';
	import JobDiagnostics from './JobDiagnostics.svelte';

	export let transaction;
	export let statusTextFn;
	export let pos;
	export let failed = false;
	export let action = null;

	export let expired = false;
	export let destroyed = false;

	let progress = 0;
	let error = null;
	let finished = false;
	let cancelled = false;
	let cancelError = null;

	let taskElem;

	let y = 0;
	export let shift = () => {
		let swingPos = pos;
		if ($tasksNum < $tasksMax)
			swingPos = (($tasksMax - $tasksNum) + pos);

		y = (swingPos * taskHeight) + (swingPos * (taskHeight / 2));
	}
	shift();
	let subscriptions = [tasksNum.subscribe(shift), tasksMax.subscribe(shift), tasks.subscribe(shift)];

	function unsubscribe() {
		for (let i = 0; i < subscriptions.length; i++)
			subscriptions[i]();
	}

	function destroy() {
		if (destroyed) return;
		unsubscribe();
		destroyed = true;
		$tasks = $tasks;
	}
	onDestroy(destroy);

	function expire() {
		if (destroyed || expired) return;
		expired = true;
		setTimeout(destroy, 500);
	}

	async function finish() {
		if (finished || destroyed || expired) return;
		finished = true;
		if (transaction?.warnings?.length || transaction?.result?.cleanupWarnings?.length) return;
		if (transaction?.completionAction) {
			const completionAction = await transaction.completionAction(transaction, $_);
			if (destroyed || expired) return;
			action = completionAction;
		}
		let delay = setTimeout(expire, action?.dismissible ? 10000 : action ? 6000 : 2500);
		subscriptions.push(() => clearTimeout(delay));
	}

	function warningText(transaction) {
		return transaction?.warnings?.map(warning => translateError(warning)).join('\n') || undefined;
	}

	function runAction() {
		if (destroyed || expired) return;
		expire();
		action.run();
	}

	function cancel() {
		if (finished || cancelled || destroyed || expired || !transaction.cancellable) return;
		transaction.cancel();
	}

	function currentStatus(translate) {
		if (cancelError) return translateError(cancelError);
		if (transaction.transportError) return translate('job_connection_error');
		if (transaction.state === 'unknown') return translate('publish_outcome_unknown');
		if (transaction.state === 'committing') return translate(transaction.context?.kind === 'package' ? 'package_saving' : 'extraction_committing');
		if (transaction.state === 'cancelling') return translate('cancelling');
		if (transaction.cancelPending) return translate('cancel_pending');
		return statusTextFn(transaction);
	}

	let statusText;
	onMount(() => {
		if (!transaction) {
			// Task message
			if (failed) finished = true;
			else finish();
		} else {
			progress = transaction.progress;
			if (transaction.error) {
				error = transaction.error;
				finished = true;
			} else if (transaction.finished) {
				finish();
			} else if (transaction.cancelled) {
				cancelled = true;
				expire();
			}
			transaction?.listen(event => {
				transaction = transaction;
				if (event.cancelPending) cancelError = null;
				if (event.cancelError) cancelError = event.cancelError;
				if ('progress' in event) {
					progress = event.progress;
				} else if (event.finished) {
					finish();
				} else if (event.error) {
					error = [event.error, event.data];
					finished = true;
				} else if (event.cancelled) {
					cancelled = true;
					expire();
				}

				if (!finished && !cancelled && statusText) {
					statusText.textContent = currentStatus($_);
				}
			});
		}
	});

</script>

<div bind:this={taskElem} class="task" class:error={error || cancelled || failed} class:pending={!finished && transaction?.state !== 'unknown'} class:uncertain={transaction?.state === 'unknown'} style="transform: translateY({y}px)" class:expired={expired} class:prompt={finished && action?.dismissible}>
	<div>
		{#if !error && !cancelled && !failed}
			<div id="progress" style="width: {finished ? 100 : progress}%"></div>
		{/if}
		<div id="content">
			<div id="status">
				<Loading inline={true}/>
				<Check class="icon" id="finished" stroke-width="3"/>
				<CircleAlert class="icon" id="error" stroke-width="3"/>
			</div>
			{#if error}
				<span class="error-message" title={translateError(...error)}>{translateError(...error)}</span>
			{:else if cancelled}
				{$_('cancelled')}
			{:else if finished}
				{#if action?.dismissible}
					<span class="prompt-text" role="status"><strong>{action.message}</strong><span>{action.detail}</span></span>
				{:else if transaction}
					<span class="error-message" title={warningText(transaction)}>{$_(transaction.warnings?.length || transaction.result?.cleanupWarnings?.length ? 'job_cleanup_warning' : 'done')}</span>
				{:else if failed}
					<span class="error-message" role="alert" title={statusTextFn}>{statusTextFn}</span>
				{:else}
					{statusTextFn}
				{/if}
			{:else if transaction}
				<span bind:this={statusText} role={cancelError ? 'alert' : undefined}>{currentStatus($_)}</span>
			{/if}
		</div>
		{#if error || failed || transaction?.warnings?.length || transaction?.result?.cleanupWarnings?.length}
			<div class="close-actions">
				{#if transaction}<JobDiagnostics {transaction} context={{ task: statusTextFn(transaction) }}/>{/if}
				<button type="button" on:click={expire} aria-label={$_('close')}><Cross class="icon" stroke-width="3"/></button>
			</div>
		{/if}
		{#if action && !expired}
			<button type="button" class="action" on:click={runAction}>{#if action.icon}<svelte:component this={action.icon} size="1rem" aria-hidden="true"/>{/if}{action.label}</button>
			{#if action.dismissible}
				<div class="close-actions">
					<button type="button" on:click={expire} aria-label={$_('close')}><Cross class="icon" stroke-width="3"/></button>
				</div>
			{/if}
		{/if}
		{#if transaction && !finished && !cancelled && !expired}
			<button type="button" id="cancel" disabled={!transaction.cancellable || transaction.cancelPending} aria-label={$_('cancel')} title={transaction.state === 'submitting' ? $_('publish_cannot_cancel') : $_('cancel')} on:click={cancel}><Cross class="icon" stroke-width="3"/></button>
		{/if}
	</div>
</div>

<style>
	.task.uncertain { z-index: 1; }
	.task.uncertain #status :global(#finished) { display: none; }
	.task.uncertain #status :global(#error) { opacity: 1; transform: none; }
	.error-message { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; pointer-events: auto; }
	.close-actions { display: flex; gap: .25rem; padding-right: .5rem; pointer-events: auto; }
	.close-actions button { cursor: pointer; color: inherit; background: transparent; border: 0; }
	.task .action { margin-inline-end: .6rem; padding: .35rem .7rem; border: 0; border-radius: 4px; background: rgb(0 0 0 / 30%); color: inherit; font: inherit; font-weight: 600; line-height: normal; cursor: pointer; pointer-events: auto; }
	.task .action:hover { background: rgb(0 0 0 / 45%); }
	.task .action:focus-visible { outline: 2px solid #fff; outline-offset: 1px; }
	/* A finished job that asks for something is a quiet card, so its text and button stay readable on any success color. */
	.task.prompt { z-index: 1; }
	.task.prompt > div { border: 1px solid var(--border-strong); background-color: var(--bg-raised); color: var(--text); }
	.task.prompt #progress { inset-block-end: 0; height: 2px; }
	.task.prompt #content { justify-content: flex-start; padding-inline: .9rem .75rem; text-align: start; text-shadow: none; }
	.task.prompt #status { flex: none; width: 1.6rem; height: 1.6rem; margin-inline-end: .75rem; border-radius: 50%; background: color-mix(in srgb, var(--success) 22%, transparent); color: color-mix(in srgb, var(--success) 75%, var(--text)); }
	.prompt-text { display: grid; gap: .1rem; min-width: 0; font-size: .85rem; line-height: 1.25; }
	.prompt-text > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.prompt-text > span { color: var(--text-muted); font-size: .75rem; }
	.task.prompt .action { display: inline-flex; flex: none; align-items: center; gap: .4rem; background: var(--neutral); color: #fff; font-size: .85rem; }
	.task.prompt .action:hover { background: var(--neutral-dark); }
	.task.prompt .action:focus-visible, .task.prompt .close-actions button:focus-visible { outline-color: #127cff; }
	.task.prompt .close-actions button { padding: .35rem; border-radius: 4px; color: var(--text-muted); line-height: 0; }
	.task.prompt .close-actions button:hover { background: var(--control); color: var(--text); }
	.task.error:not(.pending) { z-index: 1; }
	.task {
		z-index: 1;
		height: 49px;

		grid-row: 1;
		grid-column: 1;

		transition: transform .5s cubic-bezier(0.34, 1.56, 0.64, 1), opacity .5s;
		opacity: 1;
	}
	.task:not(.pending) {
		z-index: -1;
	}
	.task > div {
		border-radius: .4rem;
		box-shadow: 0 0 6px 1px rgba(0, 0, 0, .35);
		overflow: hidden;
		background-color: var(--neutral);
		color: #fff;

		position: relative;
		display: flex;
		align-items: center;

		transition: transform .5s, opacity .5s;
		transition-timing-function: cubic-bezier(0.16, 1, 0.3, 1);

		animation: init .5s cubic-bezier(0.16, 1, 0.3, 1);
		transform: scale(0, 0);
		opacity: 0;

		z-index: 1;
	}
	.task:not(.expired) > div {
		transform: scale(1, 1);
		opacity: 1;
	}
	.task.expired > div {
		transform: scale(0, 0);
		opacity: 0;
	}
	.task.error #progress {
		display: none;
	}
	.task.error > div {
		background-color: var(--error); color: #fff;
	}
	.task #progress {
		position: absolute;
		height: 100%;
		/*transition: width .25s cubic-bezier(0.16, 1, 0.3, 1);*/
		background-color: var(--success);
		color: #fff;
		z-index: -1;
	}
	.task :global(img), .task :global(.icon) {
		width: 1rem;
		height: 1rem;
	}
	.task #content {
		min-width: 0;
		min-height: 3rem;
		padding: 0 1rem;
		/* #tasks sets line-height: 0, which collapses the clipped labels to nothing. */
		line-height: normal;
		flex: 1;
		display: flex;
		justify-content: center;
		align-items: center;
		text-shadow: 0px 1px 0px rgba(0, 0, 0, 0.6);
	}
	.task #cancel {
		color: inherit;
		background: transparent;
		border: 0;
		padding: 1rem;
		cursor: pointer;
		display: flex;
		position: absolute;
		right: 0;
	}
	.task #cancel:disabled {
		cursor: not-allowed;
		opacity: .4;
	}
	.task.pending #cancel {
		pointer-events: all;
		-webkit-pointer-events: all;
	}
	.task #cancel :global(.icon) {
		width: 1rem;
	}
	.task #status {
		display: grid;
		grid-template-columns: 1fr;
		grid-template-rows: 1fr;
		place-items: center;
		margin-right: .5rem;
	}

	.task #status :global(.loading) {
		grid-row: 1;
		grid-column: 1;
		transition: transform .5s, opacity .5s;
		opacity: 1;
		transform: scale(1, 1);
	}
	.task #status :global(#finished), .task #status :global(#error) {
		grid-row: 1;
		grid-column: 1;
		transition: transform .5s, opacity .5s;
		opacity: 0;
		transform: scale(0, 0) rotate(-90deg);
	}
	.task:not(.pending) #status :global(.loading) {
		opacity: 0;
		transform: scale(0, 0);
	}
	.task:not(.pending):not(.error) #status :global(#finished) {
		opacity: 1;
		transform: scale(1, 1) rotate(0);
	}
	.task.error #status :global(#error) {
		opacity: 1;
		transform: scale(1, 1) rotate(0);
	}

	@keyframes init {
		from {
			transform: scale(0, 0);
			opacity: 0;
		}
		to {
			transform: scale(1, 1);
			opacity: 1;
		}
	}
</style>
