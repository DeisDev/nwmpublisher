use serde::{Deserialize, Serialize};
use std::{
	cell::RefCell,
	collections::{HashMap, HashSet, VecDeque},
	ops::DerefMut,
	path::PathBuf,
	sync::{
		atomic::{AtomicBool, Ordering},
		Arc,
	},
};

use steamworks::{PublishedFileId, QueryResult, QueryResults, SteamError, SteamId};

use parking_lot::Mutex;

use super::{collections::ItemKind, users::SteamUser, Steam};

use crate::{appdata::InstalledAddonsSort, webview::Addon, GMOD_APP_ID};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkshopVisibility {
	Public,
	FriendsOnly,
	Private,
	Unlisted,
}

impl From<steamworks::PublishedFileVisibility> for WorkshopVisibility {
	fn from(visibility: steamworks::PublishedFileVisibility) -> Self {
		match visibility {
			steamworks::PublishedFileVisibility::Public => Self::Public,
			steamworks::PublishedFileVisibility::FriendsOnly => Self::FriendsOnly,
			steamworks::PublishedFileVisibility::Private => Self::Private,
			steamworks::PublishedFileVisibility::Unlisted => Self::Unlisted,
		}
	}
}
impl From<WorkshopVisibility> for steamworks::PublishedFileVisibility {
	fn from(visibility: WorkshopVisibility) -> Self {
		match visibility {
			WorkshopVisibility::Public => Self::Public,
			WorkshopVisibility::FriendsOnly => Self::FriendsOnly,
			WorkshopVisibility::Private => Self::Private,
			WorkshopVisibility::Unlisted => Self::Unlisted,
		}
	}
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopItem {
	pub id: PublishedFileId,
	pub title: String,
	pub owner: Option<SteamUser>,
	pub time_created: u32,
	pub time_updated: u32,
	pub visibility: Option<WorkshopVisibility>,
	pub description: Option<String>,
	pub score: f32,
	pub tags: Vec<String>,
	pub preview_url: Option<String>,
	pub subscriptions: Option<u64>,
	pub banned: Option<bool>,
	pub file_size: Option<u64>,
	pub file_name: Option<String>,
	pub upvotes: Option<u32>,
	pub downvotes: Option<u32>,
	pub favorites: Option<u64>,
	pub views: Option<u64>,
	pub comments: Option<u64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub kind: Option<super::collections::ItemKind>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub num_children: Option<u32>,
	pub local_file: Option<PathBuf>,
	//pub search_title: String,
	#[serde(serialize_with = "super::serialize_opt_steamid", rename = "steamid64")]
	pub steamid: Option<SteamId>,

	pub dead: bool,
}
impl From<QueryResult> for WorkshopItem {
	fn from(result: QueryResult) -> Self {
		// Steam counts no subscribers for collections, and their file size is the preview image.
		let collection = matches!(result.file_type, steamworks::FileType::Collection);
		WorkshopItem {
			id: result.published_file_id,
			title: result.title.clone(),
			steamid: Some(result.owner),
			owner: None,
			time_created: result.time_created,
			time_updated: result.time_updated,
			visibility: Some(result.visibility.into()),
			description: Some(result.description),
			score: result.score,
			tags: result.tags,
			preview_url: None,
			subscriptions: None,
			banned: Some(result.banned),
			file_size: (!collection && result.file_size > 0).then_some(u64::from(result.file_size)),
			file_name: original_file_name(&result.file_name),
			upvotes: Some(result.num_upvotes),
			downvotes: Some(result.num_downvotes),
			favorites: None,
			views: None,
			comments: None,
			kind: collection.then_some(ItemKind::Collection),
			num_children: None,
			local_file: None,
			//search_title: result.title.to_lowercase(),
			dead: false,
		}
	}
}
impl From<PublishedFileId> for WorkshopItem {
	fn from(id: PublishedFileId) -> Self {
		WorkshopItem {
			id,
			title: id.0.to_string(),
			steamid: None,
			owner: None,
			time_created: 0,
			time_updated: 0,
			visibility: None,
			description: None,
			score: 0.,
			tags: Vec::with_capacity(0),
			preview_url: None,
			subscriptions: None,
			banned: None,
			file_size: None,
			file_name: None,
			upvotes: None,
			downvotes: None,
			favorites: None,
			views: None,
			comments: None,
			kind: None,
			num_children: None,
			local_file: None,
			//search_title: id.0.to_string(),
			dead: true,
		}
	}
}
// Only legacy uploads keep the name Steam stored, under a folder such as "uploads/addons/".
pub fn original_file_name(stored: &str) -> Option<String> {
	stored.rsplit('/').next().filter(|name| !name.is_empty()).map(str::to_owned)
}

impl WorkshopItem {
	pub fn read_statistics(&mut self, results: &QueryResults<'_>, index: u32) {
		use steamworks::UGCStatisticType::*;
		if self.kind != Some(ItemKind::Collection) {
			self.subscriptions = results.statistic(index, Subscriptions);
		}
		self.favorites = results.statistic(index, Favorites);
		self.views = results.statistic(index, UniqueWebsiteViews);
		self.comments = results.statistic(index, Comments);
	}
}

impl PartialEq for WorkshopItem {
	fn eq(&self, other: &Self) -> bool {
		if self.time_created == 0 {
			if self.time_updated == 0 {
				self.id.eq(&other.id)
			} else {
				self.time_updated.eq(&other.time_updated)
			}
		} else if other.time_created == 0 {
			self.id.eq(&other.id)
		} else {
			self.time_created.eq(&other.time_created)
		}
	}
}
impl Eq for WorkshopItem {}
impl PartialOrd for WorkshopItem {
	fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for WorkshopItem {
	fn cmp(&self, other: &Self) -> std::cmp::Ordering {
		if self.time_created == 0 {
			if self.time_updated == 0 {
				self.id.cmp(&other.id)
			} else {
				self.time_updated.cmp(&other.time_updated)
			}
		} else if other.time_created == 0 {
			self.id.cmp(&other.id)
		} else {
			self.time_created.cmp(&other.time_created)
		}
	}
}

#[derive(derive_more::Deref)]
struct FetcherBacklog(RefCell<VecDeque<PublishedFileId>>);
unsafe impl Sync for FetcherBacklog {}
static FETCHER_BACKLOG: std::sync::LazyLock<FetcherBacklog> = std::sync::LazyLock::new(|| FetcherBacklog(RefCell::new(VecDeque::new())));
static TITLES_CHANGED: AtomicBool = AtomicBool::new(false);
static FETCHER_NEXT: std::sync::LazyLock<AtomicBool> = std::sync::LazyLock::new(|| AtomicBool::new(false));
impl Steam {
	pub fn workshop_fetcher() {
		loop {
			steam!().workshop.write(|workshop| {
				if workshop.1.is_empty() {
					FETCHER_NEXT.store(true, Ordering::Release);
					return;
				} else {
					FETCHER_NEXT.store(false, Ordering::Release);
				}

				let mut backlog = FETCHER_BACKLOG.borrow_mut();

				backlog.reserve(workshop.1.len());
				for data in std::mem::take(&mut workshop.1) {
					backlog.push_back(data);
				}

				while !backlog.is_empty() {
					let backlog_len = backlog.len();
					let mut queue = backlog.split_off((steamworks::RESULTS_PER_PAGE as usize).min(backlog_len));
					std::mem::swap(&mut queue, &mut *backlog);

					let queue: Vec<PublishedFileId> = queue.into();

					let next = Arc::new(AtomicBool::new(false));
					let next_ref = next.clone();

					steam!()
						.client()
						.ugc()
						.query_items(queue.to_owned())
						.unwrap()
						.include_long_desc(true)
						.allow_cached_response(600)
						.fetch(move |results: Result<QueryResults<'_>, SteamError>| {
							if let Ok(results) = results {
								for (i, item) in results.iter().enumerate() {
									let item = Addon::from(if let Some(item) = item {
										let mut item: WorkshopItem = item.into();
										item.preview_url = results.preview_url(i as u32);
										item.read_statistics(&results, i as u32);
										let previous = steam!().workshop_titles.write().insert(item.id, item.title.clone());
										if previous.as_ref() != Some(&item.title) {
											TITLES_CHANGED.store(true, Ordering::Release);
										}
										item
									} else {
										WorkshopItem::from(queue[i])
									});

									steam!().workshop_channel.data(item);
								}
							} else {
								steam!().workshop.write(move |workshop| {
									for id in queue.into_iter() {
										workshop.0.remove(&id);
									}
								});
							}
							next_ref.store(true, Ordering::Release);
						});

					while !next.load(Ordering::Acquire) {
						steam!().run_callbacks();
					}
				}

				FETCHER_NEXT.store(true, Ordering::Release);
			});

			// The list may have been sorted before Steam sent these titles.
			if TITLES_CHANGED.swap(false, Ordering::AcqRel) && app_data!().settings.read().installed_addons_sort == InstalledAddonsSort::Name {
				webview_emit!("InstalledAddonsRefreshed");
			}

			sleep_ms!(50);
			while !FETCHER_NEXT.load(Ordering::Acquire) {
				sleep_ms!(50);
			}
		}
	}

	pub fn workshop_titles(&self) -> parking_lot::RwLockReadGuard<'_, HashMap<PublishedFileId, String>> {
		self.workshop_titles.read()
	}

	pub fn fetch_workshop_items(&'static self, ids: Vec<PublishedFileId>) {
		self.workshop.write(move |workshop| {
			let (cache, queue) = workshop.deref_mut();
			queue.reserve(ids.len());
			for id in ids.into_iter().filter(|id| cache.insert(*id)) {
				queue.push(id);
			}
		});
	}

	// Collections //

	pub fn fetch_collection_items(&'static self, collection: PublishedFileId) -> Option<Vec<PublishedFileId>> {
		main_thread_forbidden!();

		let response = Arc::new(Mutex::new(None));
		{
			let response = response.clone();
			self.client()
				.ugc()
				.query_item(collection)
				.unwrap()
				.include_children(true)
				.fetch(move |query: Result<QueryResults<'_>, SteamError>| {
					if let Ok(results) = query {
						if let Some(result) = results.get(0) {
							if matches!(result.file_type, steamworks::FileType::Collection) {
								if let Some(children) = results.get_children(0) {
									if !children.is_empty() {
										*response.lock() = Some(Some(children));
										return;
									}
								}
							}
						}
					}
					*response.lock() = Some(None);
				});
		}

		mutex_wait!(response, {
			self.run_callbacks();
		});

		Arc::try_unwrap(response).unwrap().into_inner().unwrap()
	}

	pub fn fetch_collection_items_async<F>(&'static self, collection: PublishedFileId, f: F)
	where
		F: FnOnce(&Option<Vec<PublishedFileId>>) + 'static + Send,
	{
		rayon::spawn(move || f(&self.fetch_collection_items(collection)));
	}

	pub fn browse_my_workshop(&'static self, page: u32) -> Result<(u32, Vec<Addon>), String> {
		let results = Arc::new(Mutex::new(None));

		let results_ref = results.clone();
		let client = self.client();
		client
			.ugc()
			.query_user(
				client.steam_id.account_id(),
				steamworks::UserList::Published,
				steamworks::UGCType::ItemsReadyToUse,
				steamworks::UserListOrder::LastUpdatedDesc,
				steamworks::AppIDs::ConsumerAppId(GMOD_APP_ID),
				page,
			)
			.map_err(|error| format!("Failed to query Workshop page {page}: {error}"))?
			.require_tag("addon")
			.include_long_desc(true)
			.fetch(move |result: Result<QueryResults<'_>, SteamError>| {
				*results_ref.lock() = Some(
					result
						.map_err(|error| format!("Failed to load Workshop page {page}: {error}"))
						.and_then(|data| {
							let items = data
								.iter()
								.enumerate()
								.map(|(i, result)| {
									let mut item: WorkshopItem = result.ok_or_else(|| format!("Missing Workshop item {i} on page {page}"))?.into();
									item.preview_url = data.preview_url(i as u32);
									item.read_statistics(&data, i as u32);
									item.subscriptions.ok_or_else(|| format!("Missing subscriber count for Workshop item {}", item.id.0))?;
									Ok(item.into())
								})
								.collect::<Result<Vec<Addon>, String>>()?;
							Ok((data.total_results(), items))
						}),
				);
			});

		mutex_wait!(results, {
			self.run_callbacks();
		});

		Arc::try_unwrap(results).unwrap().into_inner().unwrap()
	}
}

// Waits for Steam, so it must not hold up the thread that runs the other commands.
#[tauri::command]
pub async fn browse_my_workshop(page: u32) -> Result<(u32, Vec<Addon>), String> {
	tauri::async_runtime::spawn_blocking(move || {
		steam!().client_wait();
		rayon::scope(|_| steam!().browse_my_workshop(page))
	}).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn fetch_workshop_items(items: Vec<PublishedFileId>) {
	steam!().fetch_workshop_items(items);
}

#[tauri::command]
pub fn fetch_workshop_item(item: PublishedFileId) {
	steam!().fetch_workshop_items(vec![item]);
}

#[tauri::command]
pub fn workshop_item_channel() -> u32 {
	steam!().workshop_channel.id
}

pub fn free_caches() {
	*steam!().users.write_sync() = HashMap::new();
	*steam!().workshop.write_sync() = (HashSet::new(), Vec::new());
	steam!().workshop_titles.write().clear();
}
