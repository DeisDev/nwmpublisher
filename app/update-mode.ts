import type { FileChanges, WorkshopUpdateMode } from './types';

/** An action in the publish menu. `local` only saves the .gma file. */
export type PublishAction = WorkshopUpdateMode | 'local';

export interface UpdateState {
	/** The mode picked from the menu, which always wins. */
	chosen: WorkshopUpdateMode | null;
	/** The default from Settings, for when there is no upload to compare with. */
	saved: WorkshopUpdateMode;
	/** What changed since the last upload, or null when that is unknown. */
	fileChanges: FileChanges | null;
	/** Whether there is a folder to upload. */
	hasFolder: boolean;
	/** Whether something other than the files needs a full upload: the icon, changelog, type, or tags. */
	packageChanged: boolean;
	/** Whether the title, description, or a translation changed. */
	detailsChanged: boolean;
}

export function hasFileChanges(changes: FileChanges | null): boolean {
	return !!changes && changes.changed + changes.added + changes.removed > 0;
}

/** What updating the addon does right now. */
export function updateMode({ chosen, saved, fileChanges, hasFolder, packageChanged, detailsChanged }: UpdateState): WorkshopUpdateMode | 'none' {
	if (chosen) return chosen;
	if (!fileChanges) {
		// Without a folder there are no files to upload, so changed details are sent by themselves.
		return !hasFolder && detailsChanged ? 'description' : saved;
	}
	if (hasFileChanges(fileChanges) || packageChanged) return 'package';
	return detailsChanged ? 'description' : 'none';
}
