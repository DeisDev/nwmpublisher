<script>
	import { tippy } from '../tippy';
	import { _ } from 'svelte-i18n';
	import Rss from '@lucide/svelte/icons/rss';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import Settings from './Settings.svelte';
	import Shortcuts from './Shortcuts.svelte';
	import { playSound } from '../sounds';
	import UpdateNotification from './UpdateNotification.svelte';

	let timeOfDay = 'morning';
	{
		const hours = new Date().getHours();

		// morning   = 04:00 - 11:59
		// afternoon = 12:00 - 16:59
		// evening   = 17:00 - 03:59

		if (hours >= 12 || hours < 4) {
			if (hours >= 12 && hours <= 16) {
				timeOfDay = 'afternoon';
			} else {
				timeOfDay = 'evening';
			}
		}
	}

	let steamConnected = false;
	let connectionLost = false;
	{
		let statusEventReceived = false;

		// Listen before asking for the current state so a change in between is not lost,
		// and let any status event win over the possibly older answer
		Promise.all([
			listen('SteamConnected', () => {
				statusEventReceived = true;
				if (!steamConnected && connectionLost) {
					playSound('success');
					connectionLost = false;
				}
				steamConnected = true;
			}),

			listen('SteamDisconnected', () => {
				statusEventReceived = true;
				if (steamConnected) {
					playSound('error');
					connectionLost = true;
				}
				steamConnected = false;
			}),
		])
			.then(() => invoke('is_steam_connected'))
			.then(connected => {
				if (!statusEventReceived) steamConnected = connected;
			});
	}

	let steamUser = invoke('get_current_user');
</script>

<nav>
	{#await steamUser}
		<img src="/img/steam_anonymous.jpg" id="avatar" alt=""/>
		<span id="greeting">{$_('loading')}</span>
	{:then [name, avatar]}
		<img src={avatar ? `data:image/png;base64,${avatar}` : '/img/steam_anonymous.jpg'} id="avatar" alt=""/>
		<span id="greeting">{$_('greetings.' + timeOfDay, { values: { name } })}</span>
	{:catch}
		<img src="/img/steam_anonymous.jpg" id="avatar" alt=""/>
		<span id="greeting">{$_('greetings.' + timeOfDay + '.anon')}</span>
	{/await}

	<UpdateNotification/>

	{#if steamConnected}
		<span class="nav-icon" use:tippy={'✔ ' + $_('steam_connected')}><Rss class="icon" id="steam-connection" size="1.5rem" stroke-width="1.5"/></span>
	{:else}
		<span class="nav-icon" use:tippy={'❌ ' + $_('steam_disconnected')}><TriangleAlert class="icon error" id="steam-connection" size="1.5rem" stroke-width="1.5"/></span>
	{/if}

	<Shortcuts/>

	<Settings/>
</nav>

<style>
	nav {
		position: fixed;
		width: 100%;
		height: 70px;
		min-height: 70px;
		max-height: 70px;
		padding: .8rem;
		padding-right: 1.5rem;
		background-color: var(--bg-navbar);
		box-shadow: 0px 0px 10px rgba(0,0,0,0.4);
		top: 0;
		left: 0;
		display: flex;
		align-items: center;
		z-index: 998;
	}
	#avatar {
		border-radius: 50%;
		margin-right: 1rem;
		height: 100%;
	}

	:global(#steam-connection.error) {
		color: red;
		animation: steam-connection-error 1.5s 5 alternate;
		opacity: 1 !important;
	}

	:global(nav .nav-icon:not(:last-child)) {
		margin-right: 1rem;
	}
	:global(nav .nav-icon > .icon) {
		opacity: .4;
		transition: opacity .1s;
	}
	:global(nav .nav-icon:hover > .icon) {
		opacity: 1;
	}

	:global(.nav-icon > #settings) {
		cursor: pointer;
	}

	#greeting {
		font-size: 1.2em;
		margin-right: auto;
	}

	@keyframes steam-connection-error {
		0% {
			color: var(--text);
		}
		100% {
			color: red;
		}
	}
</style>
