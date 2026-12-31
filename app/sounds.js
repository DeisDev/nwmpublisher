const audio = {
	'alert': new Audio('/sound/alert.wav'),
	'success': new Audio('/sound/success.ogg'),
	'error': new Audio('/sound/error.wav'),
	'delete': new Audio('/sound/delete.ogg'),
	'confirmed': new Audio('/sound/confirmed.ogg'),
	'btn-on': new Audio('/sound/btn_on.ogg'),
	'btn-off': new Audio('/sound/btn_off.ogg'),
};

for (let sound in audio) {
	audio[sound].load();
}

export function playSound(sound) {
	if (AppSettings && AppSettings.sounds) {
		audio[sound].volume = AppSettings.sound_volume / 100;
		audio[sound].play().catch(error => {
			// Stopping a sound right after it starts is not a failure.
			if (error.name !== 'AbortError') console.warn('Could not play a sound:', sound, error);
		});
	}
}

export function stopSound(sound) {
	audio[sound].pause();
	audio[sound].currentTime = 0;
}
