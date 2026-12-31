<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { _ } from 'svelte-i18n';
	import BBCodeEditor from './BBCodeEditor.svelte';
	import TranslationPicker from './TranslationPicker.svelte';
	import { DESCRIPTION_MAX_BYTES, byteLength } from '../addon-details';
	import { readAddonDocument } from '../addon-documents';
	import { markdownPasteToBBCode, markdownToBBCode } from '../bbcode';
	import type { Translation, TranslationFailure, Translations } from '../types';

	export let addonId: number | null = null;
	export let contentPath: string | null = null;
	export let description: string;
	export let error: string | null = null;
	export let active = false;
	/** Whether the tab is on screen. */
	export let visible = false;
	export let disabled = false;
	/** Changes when another addon opens, which clears the undo history. */
	export let historyKey: number;
	/** Unpublished translations by language. */
	export let drafts: Translations = {};
	export let translationsBusy = false;
	export let translationsInvalid: string | null = null;

	const dispatch = createEventDispatcher<{ input: string }>();
	let picker: TranslationPicker;
	let editor: BBCodeEditor;
	let importing = false;
	let language = '';
	let languageName = '';
	let translation: Translation | null = null;
	let translationError: string | null = null;

	$: text = language ? translation?.description ?? '' : description;
	$: bytes = byteLength(text);

	function onInput(event: CustomEvent<string>) {
		if (language) picker.setDescription(event.detail);
		else dispatch('input', event.detail);
	}

	function convertPaste(pasted: string) {
		return AppSettings.bbcode_convert_pasted_markdown ? markdownPasteToBBCode(pasted) : null;
	}

	async function importReadme() {
		importing = true;
		try {
			const readme = await readAddonDocument(contentPath, 'readme', 'README.md');
			if (readme !== null) editor.insert(markdownToBBCode(readme));
		} finally {
			importing = false;
		}
	}

	export function flush(): Promise<void> {
		return picker.flush();
	}

	export function published(sent: Translations, failures: TranslationFailure[]) {
		picker.published(sent, failures);
	}

	export function languageNameOf(code: string): string {
		return picker.nameOf(code);
	}
</script>

<TranslationPicker bind:this={picker} {addonId} {contentPath} {active} {disabled} bind:language bind:drafts bind:current={translation} bind:languageName bind:descriptionError={translationError} bind:busy={translationsBusy} bind:invalid={translationsInvalid}/>
<BBCodeEditor bind:this={editor} id="description" label={language ? $_('translation_description', { values: { language: languageName } }) : $_('workshop_description')} value={text} on:input={onInput} {convertPaste} importLabel={$_('addon_document.import', { values: { file: 'README.md' } })} importDisabled={!contentPath || importing} on:import={importReadme} disabled={disabled || (!!language && !translation)} error={language ? translationError : error} help={language ? '' : $_('workshop_description_help')} size={$_('workshop_description_size', { values: { bytes, max: DESCRIPTION_MAX_BYTES } })} active={active && visible} historyKey={`${historyKey}:${language}`}/>
