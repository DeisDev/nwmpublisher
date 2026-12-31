import { get, writable } from 'svelte/store';
import { _ } from 'svelte-i18n';
import { formatSize } from './format';
import { translateError } from './i18n';
import { Transaction, taskError } from './transactions';

export const isPublishing = writable(false);
/** Set to reload My Workshop after a change on Steam. */
export const remountAddonScroller = writable(false);

interface PublishJob<Result> {
	/** Starts the job and resolves to its ID, or to null when the user backed out. */
	start(): Promise<number | null>;
	/** Shown until the job reports what it is doing. */
	status: string;
	/** How much is packed or uploaded, for the progress text. */
	size?: number | null;
	completionAction?: (transaction: Transaction, translate: (key: string) => string) => unknown;
	finished(result: Result): void;
}

/** Runs one publishing job. `isPublishing` stays set until it ends or its result is unknown. */
export async function runPublishJob<Result>({ start, status, size, completionAction, finished }: PublishJob<Result>) {
	isPublishing.set(true);
	try {
		const id = await start();
		if (id === null) {
			isPublishing.set(false);
			return;
		}
		const total = size ?? 0;
		new Transaction(id, (transaction: Transaction) => get(_)(transaction.status ?? status, { values: {
			pct: transaction.progress,
			data: get(formatSize)((transaction.progress / 100) * total),
			dataTotal: get(formatSize)(total),
		} }), true, completionAction).listen(event => {
			if (event.finished) finished(event.data as Result);
			if (event.finished || event.error || event.cancelled || event.state === 'unknown') isPublishing.set(false);
		});
	} catch (error) {
		isPublishing.set(false);
		taskError(translateError(String(error)));
	}
}
