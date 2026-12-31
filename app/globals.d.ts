import type { invoke } from '@tauri-apps/api/core';
import type { listen } from '@tauri-apps/api/event';
import type { Transaction } from './transactions';
import type { AppInfo, JobSnapshot, Settings, WorkshopItem } from './types';

interface PrismToken {
	type: string;
	content: string | PrismToken | (string | PrismToken)[];
}
type PrismRule = RegExp | { pattern: RegExp; greedy?: boolean } | PrismRule[];
type PrismGrammar = Record<string, PrismRule>;

declare global {
	// Set by app/plugins/AppData.js and ErrorReporter.js, which Rust injects before the page loads.
	var AppSettings: Settings;
	var AppData: Readonly<AppInfo>;
	var PATH_SEPARATOR: '\\' | '/';
	var DEFAULT_IGNORE_GLOBS: string[];
	var DEBUG_MODE: boolean;
	var __WS_DEAD__: Partial<WorkshopItem>;
	var __NWMPUBLISHER__: (appDataCallback?: () => void) => Promise<void>;
	var __TAURI__: { core: { invoke: typeof invoke }; event: { listen: typeof listen } };
	interface WindowEventMap {
		'job-ended': CustomEvent<Transaction>;
		'recovered-job': CustomEvent<JobSnapshot>;
		'settings-save-error': CustomEvent<unknown>;
	}
	namespace svelteHTML {
		interface HTMLAttributes {
			// Sent by openInBrowse in app/browse.js; the detail opens the page.
			'on:workshoplink'?: (event: CustomEvent<() => void>) => void;
		}
	}
	interface Console {
		report(type: 'error' | 'warn' | 'info', ...data: unknown[]): void;
	}

	// Set by app/main.js and app/i18n.js.
	var updateCustomColor: (name: string, color: number) => void;
	var APP_LANGUAGES: Record<string, string>;

	// Replaced by Vite; see vite.config.js.
	const __NWMPUBLISHER_APP_LANGUAGES__: Record<string, string>;

	// public/js/lib/prism.min.js
	var Prism: {
		languages: { lua: Record<'comment' | 'keyword', PrismRule> & { operator: PrismRule[] }; extend(id: string, grammar: PrismGrammar): PrismGrammar };
		tokenize(source: string, grammar: PrismGrammar): (string | PrismToken)[];
		highlight(source: string, grammar: PrismGrammar, language: string): string;
	};
}
