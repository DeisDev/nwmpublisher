export const DESCRIPTION_MAX_BYTES = 7999;
const TITLE_MAX_BYTES = 128;

/** Type and tag values as Steam and gmad expect them. */
export const ADDON_TYPES = ['ServerContent', 'gamemode', 'map', 'weapon', 'vehicle', 'npc', 'tool', 'effects', 'model', 'entity'];
export const ADDON_TAGS = ['fun', 'roleplay', 'scenic', 'movie', 'realism', 'cartoon', 'water', 'comic', 'build'];

/** The type select's value before one is chosen. */
export const NO_TYPE = 'default';

export type ChosenTags = (string | null)[];

const encoder = new TextEncoder();
export const byteLength = (text: string): number => encoder.encode(text).length;

export function titleProblem(title: string, published: boolean): string | null {
	if (byteLength(title.trim()) > TITLE_MAX_BYTES) return 'ERR_TITLE_TOO_LONG';
	if (title.includes('\0')) return 'ERR_TITLE_CONTAINS_NUL';
	return published && !title.trim() ? 'ERR_TITLE_EMPTY' : null;
}

export function descriptionProblem(description: string): string | null {
	if (byteLength(description) > DESCRIPTION_MAX_BYTES) return 'ERR_DESCRIPTION_TOO_LONG';
	return description.includes('\0') ? 'ERR_DESCRIPTION_CONTAINS_NUL' : null;
}

/** Identifies a type and set of tags, whatever the order of the tags. */
export function tagKey(type: string, tags: ChosenTags): string {
	return [type, ...tags.filter(Boolean).sort()].join();
}

/** Splits an addon's Workshop tags into its type and tags. */
export function readWorkshopTags(workshopTags: string[]): { type: string; tags: ChosenTags } {
	let type = NO_TYPE;
	const tags: ChosenTags = [null, null, null];
	let count = 0;
	for (const workshopTag of workshopTags) {
		const tag = workshopTag.toLowerCase();
		if (workshopTag === 'ServerContent') type = workshopTag;
		else if (ADDON_TAGS.includes(tag)) tags[count++] = tag;
		else if (ADDON_TYPES.includes(tag)) type = tag;
	}
	return { type, tags };
}

/** Keeps the suggested .gma name in the same shape the backend accepts. */
export function gmaNameFromTitle(title: string): string {
	return title
		.replace(/[/\\:*?"<>|]/g, '')
		.replace(/\s+/g, ' ')
		.trim()
		.replace(/\.+$/, '')
		.trim();
}
