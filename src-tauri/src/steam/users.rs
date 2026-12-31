use std::time::{Duration, Instant};

use rayon::iter::{IndexedParallelIterator, IntoParallelIterator, ParallelIterator};
use serde::Serialize;

use steamworks::{Friend, SteamId};

use super::Steam;

const USER_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SteamUser {
	#[serde(serialize_with = "super::serialize_steamid")]
	pub steamid: SteamId,
	pub name: String,
	pub avatar: Option<crate::Base64Image>,
}
impl From<Friend> for SteamUser {
	fn from(friend: Friend) -> Self {
		SteamUser {
			steamid: friend.id(),
			name: friend.name(),
			avatar: friend.medium_avatar().map(|buf| crate::base64_image::Base64Image::new(buf, 64, 64)),
		}
	}
}

impl Steam {
	// Users //

	pub fn fetch_user(&'static self, steamid: SteamId) -> SteamUser {
		main_thread_forbidden!();

		// Steam's bindings keep one PersonaStateChange callback at a time, so users fetched together would replace each other's.
		// Steam answers false once it has the user's details.
		let started = Instant::now();
		while self.client().friends().request_user_information(steamid, false) && started.elapsed() < USER_TIMEOUT {
			self.run_callbacks();
		}

		let user = SteamUser::from(self.client().friends().get_friend(steamid));

		{
			let user = user.clone();
			steam!().users.write(move |users| {
				users.insert(user.steamid, user);
			});
		}

		user
	}

	pub fn fetch_users(&'static self, steamids: Vec<SteamId>) -> Vec<SteamUser> {
		let mut users = Vec::with_capacity(steamids.len());
		steamids
			.into_par_iter()
			.map(|steamid| self.fetch_user(steamid))
			.collect_into_vec(&mut users);
		users
	}

	pub fn fetch_user_async<F>(&'static self, steamid: SteamId, f: F)
	where
		F: FnOnce(&SteamUser) + 'static + Send,
	{
		match self.users.read().get(&steamid) {
			Some(user) => f(user),
			None => {
				if self.users.task(steamid, f) {
					if self.client().friends().request_user_information(steamid, false) {
						rayon::spawn(move || {
							steam!().users.execute(&steamid, steam!().fetch_user(steamid));
						});
					} else {
						steam!().users.execute(&steamid, steam!().fetch_user(steamid));
					}
				}
			}
		}
	}

	pub fn fetch_users_async<F>(&'static self, steamids: Vec<SteamId>, f: F)
	where
		F: FnOnce(Vec<SteamUser>) + 'static + Send,
	{
		rayon::spawn(move || f(self.fetch_users(steamids)));
	}
}

// Waits for Steam, so it must not hold up the thread that runs the other commands.
#[tauri::command]
pub async fn get_steam_user(steamid64: String) -> Result<Option<SteamUser>, String> {
	let Ok(steamid64) = steamid64.parse::<u64>() else { return Ok(None) };
	tauri::async_runtime::spawn_blocking(move || Some(steam!().fetch_user(SteamId::from_raw(steamid64)))).await.map_err(|error| error.to_string())
}
