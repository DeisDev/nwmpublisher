import { invoke } from '@tauri-apps/api/core';
import { get } from 'svelte/store';
import { _ } from 'svelte-i18n';
import { activeJobs } from './transactions.js';

const LONG_JOB_MS = 10000;
// A finished download starts its extraction moments later, and a list of addons runs one after another.
const SETTLE_MS = 2000;

let batch = null;
let timer;

function settled() {
	if (!batch || activeJobs().length) return;
	const { startedAt, endedAt, failed } = batch;
	batch = null;
	if (!AppSettings.notify_jobs || endedAt - startedAt < LONG_JOB_MS) return;
	const message = failed ? get(_)('notify_jobs_failed', { values: { count: failed } }) : get(_)('notify_jobs_finished');
	invoke('notify_jobs_ended', { message }).catch(error => console.error('Job notification:', error));
}

window.addEventListener('job-ended', ({ detail: job }) => {
	if (!job.context) return;
	if (!job.cancelled) {
		batch ??= { startedAt: job.startedAt, failed: 0 };
		batch.startedAt = Math.min(batch.startedAt, job.startedAt);
		batch.endedAt = Date.now();
		if (job.error) batch.failed++;
	}
	clearTimeout(timer);
	timer = setTimeout(settled, SETTLE_MS);
});
