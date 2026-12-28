import { filesize } from 'filesize';
import { locale } from 'svelte-i18n';
import { derived, get } from 'svelte/store';
import { settings } from './settings.js';

const sizeUnit = derived(settings, values => values.size_unit);
export const formatSize = derived([locale, sizeUnit], ([selectedLocale, standard]) => {
	// The Korean translation uses "kr" as its application language key.
	const numberLocale = selectedLocale === 'kr' ? 'ko' : (selectedLocale ?? 'en');
	return bytes => filesize(bytes, {
		standard,
		round: 2,
		locale: numberLocale,
	});
});

export const formatRate = derived(formatSize, size => bytesPerSecond => size(bytesPerSecond) + '/s');

export function formatPercent(ratio, selectedLocale = get(locale)) {
	const numberLocale = selectedLocale === 'kr' ? 'ko' : (selectedLocale ?? 'en');
	return new Intl.NumberFormat(numberLocale, { style: 'percent', maximumFractionDigits: 1 }).format(ratio);
}

export function formatDate(unix, selectedLocale = get(locale)) {
	const dateLocale = selectedLocale === 'kr' ? 'ko' : (selectedLocale ?? 'en');
	return new Intl.DateTimeFormat(dateLocale, { dateStyle: 'medium' }).format(new Date(unix * 1000));
}

/** Month and day, for tight spaces next to text that already gives the year. */
export function formatShortDate(unix, selectedLocale = get(locale)) {
	const dateLocale = selectedLocale === 'kr' ? 'ko' : (selectedLocale ?? 'en');
	return new Intl.DateTimeFormat(dateLocale, { month: 'short', day: 'numeric' }).format(new Date(unix * 1000));
}
