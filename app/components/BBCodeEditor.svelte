<script context="module">
	import { writable } from 'svelte/store';
	const savingPreview = writable(false);
</script>

<script>
	import { _ } from 'svelte-i18n';
	import { saveSettings, settings } from '../settings.js';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import Bold from '@lucide/svelte/icons/bold';
	import Code from '@lucide/svelte/icons/code';
	import Eye from '@lucide/svelte/icons/eye';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import FileInput from '@lucide/svelte/icons/file-input';
	import GitCommit from '@lucide/svelte/icons/git-commit-horizontal';
	import Heading1 from '@lucide/svelte/icons/heading-1';
	import Heading2 from '@lucide/svelte/icons/heading-2';
	import Heading3 from '@lucide/svelte/icons/heading-3';
	import Image from '@lucide/svelte/icons/image';
	import Italic from '@lucide/svelte/icons/italic';
	import Link from '@lucide/svelte/icons/link';
	import List from '@lucide/svelte/icons/list';
	import ListOrdered from '@lucide/svelte/icons/list-ordered';
	import Maximize from '@lucide/svelte/icons/maximize';
	import Minimize from '@lucide/svelte/icons/minimize';
	import Quote from '@lucide/svelte/icons/quote';
	import Redo from '@lucide/svelte/icons/redo-2';
	import Strikethrough from '@lucide/svelte/icons/strikethrough';
	import Underline from '@lucide/svelte/icons/underline';
	import Undo from '@lucide/svelte/icons/undo-2';
	import { createEventDispatcher, onDestroy, tick, afterUpdate } from 'svelte';
	import { canLinkSelection, closingTag, linkText, listBreak, unwrapTag, highlightBBCode, tagCompletions, completeTag, indentLines } from '../bbcode';
	import { syncBBCodeScroll } from '../bbcodeScroll';
	import { closeDialog, openDialog } from '../modals.js';
	import { toolbar } from '../toolbar.js';
	import SyntaxText from './SyntaxText.svelte';
	import BBCode from './BBCode.svelte';
	import ToolbarMenu from './ToolbarMenu.svelte';

	export let id;
	export let label;
	export let value = '';
	export let disabled = false;
	/** @type {string | null} */
	export let error = null;
	export let help = '';
	export let size = '';
	export let active = true;
	/** @type {string | number} */
	export let historyKey = 0;
	/** @type {((text: string) => string | null) | null} */
	export let convertPaste = null;
	export let importLabel = '';
	export let importDisabled = false;
	export let commitsLabel = '';
	export let changelog = false;

	async function savePreview(patch) {
		if ($savingPreview) return;
		$savingPreview = true;
		try {
			await saveSettings(patch);
			Object.assign(AppSettings, patch);
		} catch {
			return;
		} finally {
			$savingPreview = false;
		}
	}

	$: showPreview = $settings.bbcode_show_preview;
	$: previewOptions = [
		{ label: $_('bbcode.horizontal'), radio: true, checked: horizontal, action: () => savePreview({ bbcode_preview_layout: 'horizontal' }) },
		{ label: $_('bbcode.vertical'), radio: true, checked: !horizontal, action: () => savePreview({ bbcode_preview_layout: 'vertical' }) },
		{ label: $_('bbcode.preview_first'), separator: true, checked: $settings.bbcode_preview_first, action: () => savePreview({ bbcode_preview_first: !$settings.bbcode_preview_first }) },
		{ label: $_('bbcode.sync_scroll'), checked: $settings.bbcode_sync_scroll, action: () => savePreview({ bbcode_sync_scroll: !$settings.bbcode_sync_scroll }) },
	];

	const paneMinRem = 9;
	let panes;
	let splitter;
	let split;
	let resizing = null;
	let splitTimer = null;
	$: split = $settings.bbcode_preview_split;
	$: horizontal = $settings.bbcode_preview_layout === 'horizontal';

	function firstSplit() {
		return $settings.bbcode_preview_first ? 1 - split : split;
	}

	function splitSpace() {
		const bounds = panes.getBoundingClientRect();
		const handle = splitter.getBoundingClientRect();
		return horizontal ? bounds.width - handle.width : bounds.height - handle.height;
	}

	function splitDirection() {
		return horizontal && getComputedStyle(panes).direction === 'rtl' ? -1 : 1;
	}

	function moveSplitter(first, space = splitSpace()) {
		const limit = Math.min(.5, Math.max(.1, paneMinRem * parseFloat(getComputedStyle(document.documentElement).fontSize) / space));
		first = Math.min(1 - limit, Math.max(limit, first));
		// Rounding keeps 1 - first from drifting outside the saved range.
		split = Math.round(($settings.bbcode_preview_first ? 1 - first : first) * 10000) / 10000;
	}

	function startResize(event) {
		if (event.button !== 0) return;
		event.preventDefault();
		splitter.setPointerCapture(event.pointerId);
		const direction = splitDirection();
		resizing = { origin: (horizontal ? event.clientX : event.clientY) * direction, direction, first: firstSplit(), space: splitSpace() };
	}

	function resize(event) {
		if (!resizing) return;
		const offset = (horizontal ? event.clientX : event.clientY) * resizing.direction - resizing.origin;
		moveSplitter(resizing.first + offset / resizing.space, resizing.space);
	}

	function endResize() {
		if (!resizing) return;
		resizing = null;
		saveSplit();
	}

	function resizeKey(event) {
		const step = (horizontal ? { ArrowLeft: -1, ArrowRight: 1 } : { ArrowUp: -1, ArrowDown: 1 })[event.key];
		if (!step || event.altKey || event.ctrlKey || event.metaKey) return;
		event.preventDefault();
		moveSplitter(firstSplit() + step * splitDirection() * .05);
		clearTimeout(splitTimer);
		splitTimer = setTimeout(saveSplit, 500);
	}

	function resetSplit(event) {
		if (event.detail !== 2) return;
		split = .5;
		saveSplit();
	}

	async function saveSplit() {
		clearTimeout(splitTimer);
		splitTimer = null;
		const value = split;
		if (value === $settings.bbcode_preview_split) return;
		try {
			await saveSettings({ bbcode_preview_split: value });
			AppSettings.bbcode_preview_split = value;
		} catch {
			split = $settings.bbcode_preview_split;
		}
	}

	const dispatch = createEventDispatcher();
	const toolGroups = [
		[{ tag: 'b', icon: Bold, key: 'b' }, { tag: 'i', icon: Italic, key: 'i' }, { tag: 'u', icon: Underline, key: 'u' }, { tag: 'strike', icon: Strikethrough, key: 'x', shift: true }],
		[{ tag: 'h1', icon: Heading1, key: '1', shift: true }, { tag: 'h2', icon: Heading2, key: '2', shift: true }, { tag: 'h3', icon: Heading3, key: '3', shift: true }],
		[{ tag: 'list', icon: List, key: '8', shift: true }, { tag: 'olist', icon: ListOrdered, key: '7', shift: true }],
		[{ tag: 'url', icon: Link, key: 'k' }, { tag: 'img', icon: Image, key: 'm', shift: true }, { tag: 'quote', icon: Quote, key: 'q', shift: true }, { tag: 'code', icon: Code, key: 'e', shift: true }],
	];
	const moreFormats = [
		{ tag: 'spoiler', key: 's', shift: true }, { tag: 'hr', key: 'h', shift: true }, { tag: 'noparse', key: 'l', shift: true },
		{ tag: 'table', key: '4', shift: true, separator: true }, { tag: 'tr', key: '5', shift: true }, { tag: 'th', key: '6', shift: true }, { tag: 'td', key: '9', shift: true },
	];
	const formats = [...toolGroups.flat(), ...moreFormats];
	$: moreItems = moreFormats.map(format => ({
		label: $_('bbcode.' + format.tag), separator: format.separator, shortcut: 'Ctrl+' + shortcut(format), keys: keyShortcuts(format), action: () => formatText(format.tag),
	}));
	let input;
	let host;
	let editor;
	let fullscreenDialog;
	let fullscreenButton;
	let fullscreen = false;
	let undoStack = [];
	let redoStack = [];
	let current = { value, selection: [0, 0, 'none'], scrollTop: 0, scrollLeft: 0 };
	let previousHistoryKey = historyKey;
	let beforeInput = null;
	let composition = null;
	let lastEdit = null;
	let listItem = null;
	let highlight;
	let suggestions;
	let completion = null;
	let completionIndex = 0;
	let tabEscape = false;
	$: highlighted = $settings.bbcode_syntax_highlighting ? highlightBBCode(value) : [{ text: value, kind: '' }];
	$: if (!active || disabled || !$settings.bbcode_autocomplete) completion = null;
	afterUpdate(() => tick().then(syncHighlight));

	function syncHighlight() {
		if (!input || !highlight) return;
		highlight.style.setProperty('width', input.clientWidth + 'px');
		highlight.style.setProperty('height', input.clientHeight + 'px');
		highlight.scrollTo(input.scrollLeft, input.scrollTop);
		positionSuggestions();
	}

	function positionSuggestions() {
		if (!completion || !suggestions) return;
		const walker = document.createTreeWalker(highlight, NodeFilter.SHOW_TEXT);
		let offset = completion.end;
		let node;
		while ((node = /** @type {Text | null} */ (walker.nextNode()))) {
			if (offset <= node.length) break;
			offset -= node.length;
		}
		if (!node) return;
		const range = document.createRange();
		range.setStart(node, offset);
		range.collapse(true);
		const caret = range.getBoundingClientRect();
		const pane = suggestions.offsetParent.getBoundingClientRect();
		const below = caret.bottom - pane.top + 4;
		suggestions.style.setProperty('top', Math.max(8, below + suggestions.offsetHeight <= pane.height - 8 ? below : caret.top - pane.top - suggestions.offsetHeight - 4) + 'px');
		suggestions.style.setProperty('left', Math.max(8, Math.min(caret.left - pane.left, pane.width - suggestions.offsetWidth - 8)) + 'px');
	}

	function observeInput(node) {
		const observer = new ResizeObserver(syncHighlight);
		observer.observe(node);
		return { destroy: () => observer.disconnect() };
	}

	function updateCompletion() {
		const next = active && !disabled && !composition && $settings.bbcode_autocomplete && input.selectionStart === input.selectionEnd
			? tagCompletions(input.value, input.selectionStart) : null;
		if (next?.start !== completion?.start || next?.end !== completion?.end) completionIndex = 0;
		completion = next;
	}

	function acceptCompletion(index = completionIndex) {
		if (!completion || disabled || composition) return;
		const before = snapshot();
		const result = completeTag(input.value, completion, completion.options[index], $settings.bbcode_auto_close_tags);
		completion = null;
		input.setRangeText(result.text, result.start, result.end, 'end');
		input.focus({ preventScroll: true });
		input.setSelectionRange(result.caret, result.caret);
		recordChange(before);
	}

	function indentSelection(outdent) {
		const before = snapshot();
		const result = indentLines(input.value, input.selectionStart, input.selectionEnd, outdent);
		input.setRangeText(result.text, result.start, result.end, 'end');
		input.setSelectionRange(...result.selection);
		recordChange(before);
	}

	function onKeyup(event) {
		if (['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) updateCompletion();
	}

	function blurInput() {
		lastEdit = completion = null;
		tabEscape = false;
	}
	$: syncHistory(value, historyKey);
	$: describedBy = [help && `${id}-help`, size && `${id}-size`, error && `${id}-error`].filter(Boolean).join(' ') || undefined;
	$: if (!active && fullscreen) closeFullscreen(false);

	onDestroy(() => {
		if (fullscreenDialog?.open) fullscreenDialog.close();
		if (fullscreenDialog) closeDialog(fullscreenDialog);
		if (splitTimer) saveSplit();
	});

	function toggleFullscreen() {
		if (fullscreen) {
			closeFullscreen();
			return;
		}
		if (!active) return;
		const selection = [input.selectionStart, input.selectionEnd, input.selectionDirection];
		const scrollTop = input.scrollTop;
		// Keep the same textarea when entering or leaving fullscreen.
		fullscreenDialog.append(editor);
		fullscreenDialog.showModal();
		openDialog(fullscreenDialog);
		fullscreen = true;
		(disabled ? fullscreenButton : input).focus({ preventScroll: true });
		input.setSelectionRange(...selection);
		input.scrollTop = scrollTop;
	}

	function closeFullscreen(restoreFocus = true) {
		const selection = [input.selectionStart, input.selectionEnd, input.selectionDirection];
		const scrollTop = input.scrollTop;
		fullscreenDialog.close();
		closeDialog(fullscreenDialog);
		host.append(editor);
		fullscreen = false;
		if (restoreFocus) fullscreenButton.focus({ preventScroll: true });
		input.setSelectionRange(...selection);
		input.scrollTop = scrollTop;
	}

	function shortcut(format) {
		return (format.shift ? 'Shift+' : '') + format.key.toUpperCase();
	}

	function keyShortcuts(format) {
		return `Control+${shortcut(format)} Meta+${shortcut(format)}`;
	}

	function onKeydown(event) {
		if (disabled || composition || event.isComposing || event.keyCode === 229) return;
		if (completion && !event.ctrlKey && !event.metaKey && !event.altKey) {
			if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
				event.preventDefault();
				completionIndex = (completionIndex + (event.key === 'ArrowDown' ? 1 : completion.options.length - 1)) % completion.options.length;
				tick().then(() => document.getElementById(id + '-suggestion-' + completionIndex)?.scrollIntoView({ block: 'nearest' }));
				return;
			}
			if ((event.key === 'Enter' || event.key === 'Tab') && !event.shiftKey) {
				event.preventDefault();
				acceptCompletion();
				return;
			}
		}
		if (event.key === 'Escape' && (completion || ($settings.bbcode_indent && !tabEscape))) {
			event.preventDefault();
			event.stopPropagation();
			completion = null;
			tabEscape = true;
			return;
		}
		if (event.key === 'Tab' && $settings.bbcode_indent && !event.ctrlKey && !event.metaKey && !event.altKey && !tabEscape) {
			event.preventDefault();
			completion = null;
			indentSelection(event.shiftKey);
			return;
		}
		tabEscape = false;
		if (event.code === 'Space' && (event.ctrlKey || event.metaKey) && !event.altKey) {
			if ($settings.bbcode_autocomplete) {
				event.preventDefault();
				updateCompletion();
			}
			return;
		}
		if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown'].includes(event.key)) lastEdit = null;
		listItem = null;
		if (event.key === 'Enter' && !event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey) {
			breakLine(event);
			return;
		}
		if (event.altKey || !(event.ctrlKey || event.metaKey)) return;
		const key = /^Digit\d$/.test(event.code) ? event.code.slice(-1) : event.key.toLowerCase();
		if (key === 'z' || (key === 'y' && event.ctrlKey && !event.shiftKey)) {
			event.preventDefault();
			event.stopPropagation();
			restoreHistory(key === 'y' || event.shiftKey);
			return;
		}
		const format = formats.find(format => format.key === key && !!format.shift === event.shiftKey);
		if (!format) return;
		event.preventDefault();
		event.stopPropagation();
		if (!event.repeat) formatText(format.tag);
	}

	function breakLine(event) {
		if (input.selectionStart !== input.selectionEnd) return;
		const result = listBreak(input.value, input.selectionStart);
		if (!result) {
			if ($settings.bbcode_indent) {
				const caret = input.selectionStart;
				const from = caret === 0 ? 0 : input.value.lastIndexOf('\n', caret - 1) + 1;
				const indent = /^[\t ]*/.exec(input.value.slice(from, caret))[0];
				if (indent) {
					event.preventDefault();
					const before = snapshot();
					input.setRangeText('\n' + indent, caret, caret, 'end');
					recordChange(before);
				}
			}
			return;
		}
		// Let the browser insert the line break so it keeps the caret in view, then add the marker.
		if (result.marker) {
			listItem = result;
			return;
		}
		event.preventDefault();
		const before = snapshot();
		input.setRangeText(result.text, result.start, result.end, 'end');
		recordChange(before);
	}

	function insertListItem() {
		const caret = input.selectionStart;
		input.setRangeText(listItem.marker + listItem.suffix, caret, caret, 'start');
		input.setSelectionRange(caret + listItem.marker.length, caret + listItem.marker.length);
	}

	function typeBracket(text) {
		const start = input.selectionStart;
		const end = input.selectionEnd;
		let replacement;
		if (text === ']' && start === end && input.value[start] === ']' && ($settings.bbcode_auto_close_tags || $settings.bbcode_autocomplete) && closingTag(input.value, start)) {
			input.setSelectionRange(start + 1, start + 1);
			lastEdit = completion = null;
			return true;
		}
		if (text === '[' && start !== end && $settings.bbcode_wrap_selection) {
			replacement = `[${input.value.slice(start, end)}]`;
		} else if (text === ']' && start === end && $settings.bbcode_auto_close_tags) {
			const closing = closingTag(input.value, start);
			if (!closing) return false;
			replacement = ']' + closing;
		} else {
			return false;
		}
		const before = snapshot();
		input.setRangeText(replacement, start, end, 'start');
		input.setSelectionRange(start + 1, text === '[' ? end + 1 : start + 1);
		recordChange(before, text === ']' ? 'insertText' : undefined);
		return true;
	}

	function onPaste(event) {
		if (disabled || composition) return;
		const start = input.selectionStart;
		const end = input.selectionEnd;
		const text = (event.clipboardData?.getData('text/plain') ?? '').replace(/\r\n?/g, '\n');
		const converted = convertPaste?.(text);
		if (converted != null) {
			event.preventDefault();
			// Record the original paste first so a single undo restores it.
			const before = snapshot();
			input.setRangeText(text, start, end, 'end');
			recordChange(before, 'insertFromPaste');
			const pasted = snapshot();
			input.setRangeText(converted, start, start + text.length, 'end');
			recordChange(pasted);
			return;
		}
		const selected = input.value.slice(start, end);
		const link = linkText(text);
		if (!selected.trim() || !link || linkText(selected) || !canLinkSelection(input.value, start)) return;
		event.preventDefault();
		const before = snapshot();
		input.setRangeText(`[url=${link}]${selected}[/url]`, start, end, 'end');
		recordChange(before, 'insertFromPaste');
	}

	export function insert(text, ownLine = false) {
		if (disabled || composition) return;
		const before = snapshot();
		if (ownLine && before.selection[0] > 0 && before.value[before.selection[0] - 1] !== '\n') text = '\n' + text;
		input.focus({ preventScroll: true });
		input.setRangeText(text, before.selection[0], before.selection[1], 'end');
		recordChange(before);
	}

	function changed() {
		current = snapshot();
		value = current.value;
		dispatch('input', value);
	}

	function snapshot() {
		return {
			value: input.value,
			selection: [input.selectionStart, input.selectionEnd, input.selectionDirection],
			scrollTop: input.scrollTop,
			scrollLeft: input.scrollLeft,
		};
	}

	function syncHistory(nextValue, nextKey) {
		if (nextValue === current.value && nextKey === previousHistoryKey) return;
		// Loading another addon starts fresh, even when its text matches this one.
		current = { value: nextValue, selection: [0, 0, 'none'], scrollTop: 0, scrollLeft: 0 };
		previousHistoryKey = nextKey;
		undoStack = [];
		redoStack = [];
		beforeInput = composition = lastEdit = completion = null;
	}

	function recordChange(before, inputType) {
		beforeInput = completion = null;
		if (before.value === input.value) return;
		const time = Date.now();
		const groupable = ['insertText', 'deleteContentBackward', 'deleteContentForward'].includes(inputType);
		const continuing = groupable && lastEdit?.type === inputType && time - lastEdit.time < 1000
			&& before.selection[0] === before.selection[1] && before.selection[0] === lastEdit.end;
		if (!continuing) undoStack = [...undoStack, before].slice(-100);
		redoStack = [];
		lastEdit = groupable ? { type: inputType, time, end: input.selectionEnd } : null;
		changed();
	}

	function restoreHistory(redo = false) {
		if (disabled || composition) return;
		lastEdit = beforeInput = completion = null;
		const stack = redo ? redoStack : undoStack;
		if (!stack.length) return;
		const state = stack[stack.length - 1];
		if (redo) {
			undoStack = [...undoStack, snapshot()];
			redoStack = redoStack.slice(0, -1);
		} else {
			redoStack = [...redoStack, snapshot()];
			undoStack = undoStack.slice(0, -1);
		}
		input.value = state.value;
		input.focus({ preventScroll: true });
		input.setSelectionRange(...state.selection);
		input.scrollTop = state.scrollTop;
		input.scrollLeft = state.scrollLeft;
		changed();
	}

	function onBeforeInput(event) {
		if (disabled || composition) return;
		if (event.inputType === 'historyUndo' || event.inputType === 'historyRedo') {
			event.preventDefault();
			restoreHistory(event.inputType === 'historyRedo');
		} else if (event.inputType === 'insertText' && typeBracket(event.data)) {
			event.preventDefault();
		} else {
			beforeInput = snapshot();
		}
	}

	function onInput(event) {
		if (composition) changed();
		else {
			if (listItem && ['insertLineBreak', 'insertParagraph'].includes(event.inputType)) insertListItem();
			recordChange(beforeInput ?? current, event.inputType);
		}
		listItem = null;
		updateCompletion();
	}

	function onCompositionStart() {
		composition = snapshot();
		beforeInput = lastEdit = completion = null;
	}

	function onCompositionEnd() {
		const before = composition;
		composition = null;
		if (before) recordChange(before);
	}

	function formatText(tag) {
		if (disabled || composition) return;
		const before = snapshot();
		const start = input.selectionStart;
		let end = input.selectionEnd;
		const wrapped = unwrapTag(input.value, start, end, tag);
		if (wrapped) {
			input.setRangeText(wrapped.text, wrapped.start, wrapped.end, 'select');
			input.focus();
			recordChange(before);
			return;
		}
		let text = input.value.slice(start, end) || (tag === 'img' ? 'https://' : $_(tag === 'url' ? 'bbcode.link_text' : 'bbcode.text'));
		let opening = tag === 'url' ? '[url=https://]' : `[${tag}]`;
		let closing = `[/${tag}]`;
		if (tag === 'hr') {
			opening = (start > 0 && input.value[start - 1] !== '\n' ? '\n' : '') + '[hr][/hr]\n';
			text = closing = '';
			end = start;
		} else if (tag === 'quote') {
			opening = `[quote=${$_('bbcode.author')}]`;
		} else if (tag === 'table') {
			opening = `[table]\n[tr][th]${$_('bbcode.header')} 1[/th][th]${$_('bbcode.header')} 2[/th][/tr]\n[tr][td]`;
			closing = `[/td][td]${$_('bbcode.text')}[/td][/tr]\n[/table]`;
		} else if (tag === 'tr') {
			opening = '[tr][td]';
			closing = '[/td][/tr]';
		} else if (tag === 'list' || tag === 'olist') {
			opening += '\n';
			closing = '\n' + closing;
			text = text.split('\n').map(line => '[*]' + line).join('\n');
		}
		input.setRangeText(opening + text + closing, start, end, 'select');
		input.focus();
		if (tag === 'url' || tag === 'quote') input.setSelectionRange(start + tag.length + 2, start + opening.length - 1);
		else input.setSelectionRange(start + opening.length, start + opening.length + text.length);
		recordChange(before);
	}
</script>

<div class="editor-host" bind:this={host}>
	<dialog id={`${id}-fullscreen`} bind:this={fullscreenDialog} aria-label={label} on:cancel|preventDefault|stopPropagation={() => closeFullscreen()}></dialog>
	<div class="editor" bind:this={editor}>
		<div class="editor-heading">
			<div class="editor-title">
				{#if fullscreen}
					<button type="button" class="back-button" title={$_('bbcode.restore')} on:click={() => closeFullscreen()}>
						<ArrowLeft size=".9rem" aria-hidden="true"/>{$_('bbcode.back')}
					</button>
				{/if}
				<label for={id}>{label}</label>
			</div>
			{#if importLabel || commitsLabel}
				<div class="editor-actions">
					{#if importLabel}
						<button type="button" disabled={disabled || importDisabled} on:click={() => dispatch('import')}><FileInput size=".9rem" aria-hidden="true"/>{importLabel}</button>
					{/if}
					{#if commitsLabel}
						<button type="button" {disabled} on:click={() => dispatch('commits')}><GitCommit size=".9rem" aria-hidden="true"/>{commitsLabel}</button>
					{/if}
				</div>
			{/if}
		</div>
		<div class="bbcode-toolbar" role="toolbar" aria-label={$_('bbcode.toolbar')} aria-controls={id} use:toolbar>
			<div class="tool-group">
				<button type="button" class="tool" title={`${$_('bbcode.undo')} (Ctrl/Cmd+Z)`} aria-label={$_('bbcode.undo')} aria-keyshortcuts="Control+Z Meta+Z" disabled={disabled || !!composition || !undoStack.length} on:click={() => restoreHistory()}><Undo size="1rem" aria-hidden="true"/></button>
				<button type="button" class="tool" title={`${$_('bbcode.redo')} (Ctrl+Y / Ctrl/Cmd+Shift+Z)`} aria-label={$_('bbcode.redo')} aria-keyshortcuts="Control+Y Control+Shift+Z Meta+Shift+Z" disabled={disabled || !!composition || !redoStack.length} on:click={() => restoreHistory(true)}><Redo size="1rem" aria-hidden="true"/></button>
			</div>
			{#each toolGroups as group}
				<div class="tool-group">
					{#each group as format}
						<button type="button" class="tool" title={`${$_('bbcode.' + format.tag)} (Ctrl/Cmd+${shortcut(format)})`} aria-label={$_('bbcode.' + format.tag)} aria-keyshortcuts={keyShortcuts(format)} {disabled} on:click={() => formatText(format.tag)}><svelte:component this={format.icon} size="1rem" aria-hidden="true"/></button>
					{/each}
				</div>
			{/each}
			<div class="tool-group"><ToolbarMenu id={`${id}-more`} label={$_('bbcode.more')} items={moreItems} {disabled}/></div>
			<div class="tool-group view">
				<button type="button" class="tool" title={$_('bbcode.show_preview')} aria-label={$_('bbcode.show_preview')} aria-pressed={showPreview} disabled={$savingPreview} on:click={() => savePreview({ bbcode_show_preview: !showPreview })}>
					{#if showPreview}<Eye size="1rem" aria-hidden="true"/>{:else}<EyeOff size="1rem" aria-hidden="true"/>{/if}<span class="preview-label">{$_('bbcode.preview')}</span>
				</button>
				<ToolbarMenu id={`${id}-preview-options`} label={$_('bbcode.preview_options')} items={previewOptions} iconOnly disabled={!showPreview}/>
				<button type="button" class="tool" bind:this={fullscreenButton} title={$_(fullscreen ? 'bbcode.restore' : 'bbcode.fullscreen')} aria-label={$_('bbcode.fullscreen')} aria-pressed={fullscreen} on:click={toggleFullscreen}>
					{#if fullscreen}<Minimize size="1rem" aria-hidden="true"/>{:else}<Maximize size="1rem" aria-hidden="true"/>{/if}
				</button>
			</div>
		</div>
		<div class="editor-panes" class:input-only={!showPreview} class:horizontal={showPreview && horizontal} class:preview-first={showPreview && $settings.bbcode_preview_first} style:--editor-size={`${split * 100}fr`} style:--preview-size={`${(1 - split) * 100}fr`}
			bind:this={panes} use:syncBBCodeScroll={{ enabled: active && showPreview && $settings.bbcode_sync_scroll, value }}>
			<div class="input-pane" id={`${id}-input-pane`}>
				<div class="source-input">
					<pre class="highlight" class:plain={!$settings.bbcode_syntax_highlighting} bind:this={highlight} aria-hidden="true"><SyntaxText tokens={highlighted}/>{'\n'}</pre>
					<textarea {id} bind:this={input} use:observeInput value={value} {disabled} spellcheck={!$settings.bbcode_syntax_highlighting}
						on:beforeinput={onBeforeInput} on:input={onInput} on:keydown={onKeydown} on:keyup={onKeyup} on:paste={onPaste}
						on:compositionstart={onCompositionStart} on:compositionend={onCompositionEnd}
						on:pointerdown={() => lastEdit = null} on:click={updateCompletion} on:blur={blurInput} on:scroll={syncHighlight}
						class:highlighted={$settings.bbcode_syntax_highlighting} class:error={error !== null} aria-invalid={error !== null} aria-describedby={describedBy}
						aria-autocomplete={$settings.bbcode_autocomplete ? 'list' : 'none'} aria-controls={completion ? id + '-suggestions' : undefined}
						aria-activedescendant={completion ? id + '-suggestion-' + completionIndex : undefined}
					></textarea>
				</div>
				{#if completion}
					<div class="suggestions" bind:this={suggestions} id={id + '-suggestions'} role="listbox" aria-label={$_('bbcode.suggestions')}>
						{#each completion.options as tag, index}
							<button type="button" role="option" id={id + '-suggestion-' + index} aria-selected={index === completionIndex} tabindex="-1"
								on:mousedown|preventDefault on:click={() => acceptCompletion(index)}>
								<code>[{completion.closing ? '/' : ''}{tag}]</code><span>{$_('bbcode.' + (tag === '*' ? 'list_item' : tag))}</span>
							</button>
						{/each}
					</div>
				{/if}
			</div>
			<!-- A focusable separator is the ARIA window splitter pattern, which the check doesn't know. -->
			<!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
			<div class="splitter" class:resizing={!!resizing} bind:this={splitter} role="separator" tabindex="0" aria-label={$_('bbcode.resize')} title={$_('bbcode.resize_help')}
				aria-controls={`${id}-input-pane`} aria-orientation={horizontal ? 'vertical' : 'horizontal'} aria-valuenow={Math.round(split * 100)} aria-valuemin="10" aria-valuemax="90"
				on:pointerdown={startResize} on:pointermove={resize} on:lostpointercapture={endResize} on:click={resetSplit} on:keydown={resizeKey}></div>
			<div class="preview-pane">
				<!-- Keyboard users need the focus to scroll the preview. -->
				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<div class="preview select" class:steam-colors={$settings.bbcode_steam_colors} role="region" aria-label={$_('bbcode.preview')} tabindex="0">
					<div class="preview-content" class:changelog={changelog && value}>{#if value && showPreview}<BBCode {value} widgets={active} sourceMap={true} steam={true}/>{:else}<span class="empty">{$_('bbcode.preview_empty')}</span>{/if}</div>
				</div>
			</div>
		</div>
		<div class="editor-footer">
			{#if help || size}
				<div class="notes">
					{#if help}<p id={`${id}-help`}>{help}</p>{/if}
					{#if size}<p id={`${id}-size`} class="size">{size}</p>{/if}
				</div>
			{/if}
			{#if error}<p id={`${id}-error`} class="error-message" role="alert">{$_(error)}</p>{/if}
		</div>
	</div>
</div>

<style>
	.editor-host {
		display: flex;
		flex: 1;
		min-height: 0;
		min-width: 0;
	}
	dialog[open] {
		display: flex;
		position: fixed;
		inset: 0;
		width: 100%;
		height: 100%;
		max-width: none;
		max-height: none;
		margin: 0;
		padding: 1rem;
		border: 0;
		background: var(--bg-app);
		color: inherit;
		font: inherit;
	}
	.editor {
		display: flex;
		flex-direction: column;
		gap: .5rem;
		flex: 1;
		min-height: 0;
		min-width: 0;
		overflow: auto;
		padding: 2px;
	}
	.editor-panes {
		display: grid;
		grid-template-areas: 'input' 'splitter' 'preview';
		grid-template-rows: minmax(8rem, var(--editor-size)) .75rem minmax(8rem, var(--preview-size));
		flex: 1;
		min-height: 18rem;
		min-width: 0;
	}
	.editor-panes.preview-first {
		grid-template-areas: 'preview' 'splitter' 'input';
		grid-template-rows: minmax(8rem, var(--preview-size)) .75rem minmax(8rem, var(--editor-size));
	}
	.editor-panes.horizontal {
		grid-template-areas: 'input splitter preview';
		grid-template-columns: minmax(0, var(--editor-size)) .75rem minmax(0, var(--preview-size));
		grid-template-rows: minmax(14rem, 1fr);
		min-height: 14rem;
	}
	.editor-panes.horizontal.preview-first {
		grid-template-areas: 'preview splitter input';
		grid-template-columns: minmax(0, var(--preview-size)) .75rem minmax(0, var(--editor-size));
	}
	.editor-panes.input-only {
		grid-template-areas: 'input';
		grid-template-rows: minmax(14rem, 1fr);
		min-height: 14rem;
	}
	.input-only > .splitter, .input-only > .preview-pane { display: none; }
	.input-pane { grid-area: input; }
	.preview-pane { grid-area: preview; }
	.splitter {
		grid-area: splitter;
		position: relative;
		border-radius: 4px;
		cursor: row-resize;
		touch-action: none;
	}
	.horizontal > .splitter { cursor: col-resize; }
	.splitter::after {
		content: '';
		position: absolute;
		inset: calc(50% - 1.5px) calc(50% - 1.25rem);
		border-radius: 2px;
		background: var(--border);
	}
	.horizontal > .splitter::after { inset: calc(50% - 1.25rem) calc(50% - 1.5px); }
	.splitter:hover::after, .splitter.resizing::after { background: var(--text-muted); }
	.splitter:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	.editor-footer { display: flex; flex-direction: column; gap: .25rem; flex-shrink: 0; }
	.input-pane, .preview-pane {
		display: flex;
		flex-direction: column;
		min-height: 0;
		min-width: 0;
	}
	.editor-heading {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: .5rem .75rem;
		min-height: 1.9rem;
		flex-shrink: 0;
	}
	.editor-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: .4rem;
		min-width: 0;
		max-width: 100%;
	}
	.editor-title {
		display: flex;
		align-items: center;
		gap: .75rem;
		min-width: 0;
	}
	button {
		display: inline-flex;
		align-items: center;
		gap: .35rem;
		font: inherit;
		font-size: .8em;
		padding: .35rem .5rem;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--control);
		color: var(--text);
		cursor: pointer;
	}
	button:hover:not(:disabled) {
		background: var(--control-hover);
	}
	button:focus-visible, .preview:focus-visible {
		outline: 2px solid #127cff;
		outline-offset: 1px;
	}
	button:disabled {
		opacity: .5;
		cursor: default;
	}
	.bbcode-toolbar {
		container-type: inline-size;
		position: relative;
		z-index: 2;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		row-gap: .25rem;
		flex-shrink: 0;
		padding: .25rem;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: var(--bg-panel);
	}
	.tool-group {
		display: flex;
		align-items: center;
		gap: .125rem;
	}
	.tool-group:not(:nth-last-child(-n + 2)) {
		margin-inline-end: .35rem;
		padding-inline-end: .35rem;
		border-inline-end: 1px solid var(--border-strong);
	}
	.view { margin-inline-start: auto; }
	@container (max-width: 48rem) {
		.preview-label { display: none; }
	}
	.bbcode-toolbar :global(.tool) {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: .35rem;
		min-width: 1.9rem;
		min-height: 1.9rem;
		padding: 0 .4rem;
		border: 0;
		border-radius: 4px;
		background: transparent;
		color: var(--text);
		font: inherit;
		font-size: .8em;
		cursor: pointer;
	}
	.bbcode-toolbar :global(.tool:hover:not(:disabled)), .bbcode-toolbar :global(.tool.open), .bbcode-toolbar :global(.tool[aria-pressed='true']) {
		background: var(--control-hover);
	}
	.bbcode-toolbar :global(.tool:disabled) {
		opacity: .4;
		cursor: default;
	}
	.bbcode-toolbar :global(.tool:focus-visible) {
		outline: 2px solid #127cff;
		outline-offset: -2px;
	}
	.bbcode-toolbar :global(.toolbar-menu .tool[aria-label]) {
		min-width: 1.5rem;
		padding: 0 .2rem;
	}
	.input-pane { position: relative; }
	.source-input {
		position: relative;
		flex: 1;
		min-height: 7rem;
		border-radius: 4px;
		background: var(--fill);
		box-shadow: 0 0 2px rgb(0 0 0 / 40%);
		overflow: hidden;
	}
	textarea, .highlight {
		position: absolute;
		inset: 0;
		margin: 0;
		padding: .7rem;
		font: .85rem/1.5 monospace;
		font-variant-ligatures: none;
		letter-spacing: normal;
		tab-size: 4;
		white-space: pre-wrap;
		overflow-wrap: break-word;
		word-break: normal;
		border: 0;
		border-radius: 4px;
		color: var(--text);
		background: transparent;
	}
	textarea {
		appearance: none;
		width: 100%;
		height: 100%;
		resize: none;
	}
	.highlight { overflow: hidden; pointer-events: none; }
	.highlight.plain { visibility: hidden; }
	textarea.highlighted { color: transparent; caret-color: var(--text); }
	textarea.highlighted::selection { color: var(--text); background: var(--control-hover); }
	.suggestions {
		position: absolute;
		width: min(24rem, calc(100% - 1rem));
		max-height: min(10rem, 70%);
		overflow: auto;
		z-index: 1;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--bg-panel);
		box-shadow: 0 2px 8px rgb(0 0 0 / 25%);
	}
	.suggestions button {
		display: flex;
		justify-content: space-between;
		gap: .75rem;
		width: 100%;
		border: 0;
		border-radius: 0;
		text-align: start;
		background: transparent;
	}
	.suggestions button[aria-selected='true'] { background: var(--control-hover); }
	.suggestions code { color: var(--syntax-keyword); }
	.suggestions span { color: var(--text-muted); }
	@media (forced-colors: active) {
		textarea.highlighted { color: CanvasText; }
		.highlight { visibility: hidden; }
		.splitter::after { background: CanvasText; }
	}
	textarea:focus {
		box-shadow: inset 0 0 0 1.5px #127cff;
		outline: none;
	}
	textarea.error {
		box-shadow: inset 0 0 0 1.5px var(--error);
	}
	p {
		margin: 0;
		flex-shrink: 0;
		font-size: .8em;
		line-height: 1.5;
	}
	.notes {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0 1.5rem;
		color: var(--text-muted);
	}
	.notes p { flex-shrink: 1; min-width: 0; }
	.size {
		margin-inline-start: auto;
		font-variant-numeric: tabular-nums;
	}
	.error-message {
		color: var(--error);
	}
	.empty {
		color: var(--text-muted);
		font-size: .85em;
	}
	.preview {
		flex: 1 1 0;
		min-height: 7rem;
		overflow: auto;
		padding: .8rem;
		border-radius: 4px;
		background: var(--bg-preview);
		font-size: .9em;
		line-height: 1.5;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.preview.steam-colors {
		--text: #acb2b8;
		--text-muted: #7e8391;
		--link: #ebebeb;
		--border: #4d4d4d;
		--border-muted: #4d4d4d;
		--bg-subtle: rgb(0 0 0 / 20%);
		--bbcode-heading: #5aa9d6;
		--bbcode-link-hover: #66c0f4;
		--bbcode-quote-border: #56707f;
		--bbcode-code-border: #535354;
		color-scheme: dark;
		background: #1b2838;
		color: var(--text);
	}
	.changelog {
		padding: 16px;
		background: var(--fill);
	}
	.steam-colors .changelog {
		background: rgb(0 0 0 / 20%);
		color: #cfd8e1;
	}
</style>
