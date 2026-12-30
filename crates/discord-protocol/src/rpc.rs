//! Bounded, activity-only Discord IPC payloads; no authorization or account RPC commands.
use crate::DecodeError;
use model::{Id, MAX_ACTIVITY_TIMESTAMP};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const MAX_FRAME_BYTES: usize = 16 * 1024;
/// Registered keys are short, but a resolved `mp:external/...` proxy path or the source
/// URL a launcher sends before resolution needs the same room as a proxied presence image.
pub const MAX_ASSET_KEY: usize = 1024;
/// Invite codes are vanity URLs or short random codes; never a path or query string.
pub const MAX_INVITE_CODE: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Activity {
	#[serde(flatten)]
	pub extra: ActivityExtra,
	pub name: String,
	/// Zero for a user-added game Discord does not know; Discord then omits the field too.
	#[serde(skip_serializing_if = "unverified")]
	pub application_id: Id,
	#[serde(rename = "type")]
	pub kind: u8,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub details: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub state: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub timestamps: Option<Timestamps>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub assets: Option<Assets>,
	/// Which text the member list shows after "Listening to": 0 the name, 1 `state`,
	/// 2 `details` (Discord's `status_display_type`; documented for SET_ACTIVITY).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub status_display_type: Option<u8>,
}

/// Extra gateway fields. Custom presence can set all of them; local RPC supplies the
/// links and object-form buttons it accepts, while stream URLs and party stay custom-only.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ActivityExtra {
	#[serde(skip_serializing_if = "Option::is_none")]
	pub url: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub details_url: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub state_url: Option<String>,
	#[serde(skip_serializing_if = "Vec::is_empty")]
	pub buttons: Vec<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub metadata: Option<ButtonMetadata>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub party: Option<Party>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ButtonMetadata {
	pub button_urls: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Party {
	pub size: [u32; 2],
}

fn valid_link(value: &str) -> bool {
	value.len() <= 2048
		&& !value.chars().any(|c| c.is_whitespace() || c.is_control())
		&& url::Url::parse(value).is_ok_and(|url| {
			url.scheme() == "https"
				&& url.has_host()
				&& url.username().is_empty()
				&& url.password().is_none()
		})
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ActivityFields {
	/// Like Discord's own RPC server, Playback types other than Playing, Listening, Watching
	/// and Competing fall back to Playing instead of failing the activity.
	#[serde(default, rename = "type", deserialize_with = "activity_kind")]
	pub kind: u8,
	/// A game's own title overrides the registered application name like Discord's client;
	/// an invalid override falls back to that name rather than refusing the activity.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub name: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub details: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub details_url: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub state: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub state_url: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub timestamps: Option<Timestamps>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub assets: Option<Assets>,
	/// Discord's RPC shape: `[{"label": "...", "url": "..."}]`. Kept as received for
	/// acknowledgement and converted to gateway labels + metadata only when valid.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub buttons: Option<Value>,
	/// Accepted as Discord's own client does; an unknown value is dropped, not refused.
	#[serde(
		default,
		deserialize_with = "status_display_type",
		skip_serializing_if = "Option::is_none"
	)]
	pub status_display_type: Option<u8>,
}

/// Keeps the gateway's activity kinds and maps anything else to Playing, as Discord's client
/// does for activities set over RPC.
fn activity_kind<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
	let value = Value::deserialize(d)?;
	Ok(match value.as_u64() {
		Some(kind @ (0 | 2 | 3 | 5)) => kind as u8,
		_ => 0,
	})
}

/// Keeps 0-2 and drops anything else (negative, out of `u8` range, a string) instead of
/// failing the whole SET_ACTIVITY.
fn status_display_type<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
	Ok(Value::deserialize(d)?
		.as_u64()
		.filter(|kind| *kind <= 2)
		.map(|kind| kind as u8))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Timestamps {
	#[serde(skip_serializing_if = "Option::is_none")]
	pub start: Option<u64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub end: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Assets {
	#[serde(skip_serializing_if = "Option::is_none")]
	pub large_url: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub small_url: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub large_image: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub large_text: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub small_image: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub small_text: Option<String>,
}

/// Discord's limits are in characters (a 128-character Japanese title is 384 bytes). The frame
/// and activity byte bounds still cap what a client can make Serein hold.
fn text_valid(value: &str, limit: usize) -> bool {
	value.chars().count() <= limit && !value.chars().any(char::is_control)
}

fn unverified(id: &Id) -> bool {
	id.0 == 0
}

impl Activity {
	/// Every string, list and number is bounded before Gateway publication.
	pub fn validate(&self) -> Result<(), DecodeError> {
		if self.name.trim().is_empty() || !text_valid(&self.name, 128) {
			return Err(DecodeError);
		}
		// Artwork and links resolve through an application, so an unverified game has neither.
		if unverified(&self.application_id)
			&& (self.kind != 0 || self.assets.is_some() || self.extra != ActivityExtra::default())
		{
			return Err(DecodeError);
		}
		if serde_json::to_vec(self).map_err(|_| DecodeError)?.len() > 3072 {
			return Err(DecodeError);
		}
		let extra = &self.extra;
		if (self.kind == 1) != extra.url.is_some()
			|| extra.details_url.is_some() && self.details.is_none()
			|| extra.state_url.is_some() && self.state.is_none()
			|| [&extra.url, &extra.details_url, &extra.state_url]
				.into_iter()
				.flatten()
				.any(|url| !valid_link(url))
			|| extra.buttons.len() > 2
			|| extra
				.buttons
				.iter()
				.any(|label| label.trim().is_empty() || !text_valid(label, 32))
			|| extra.metadata.as_ref().map_or(0, |m| m.button_urls.len()) != extra.buttons.len()
			|| extra
				.metadata
				.as_ref()
				.is_some_and(|m| m.button_urls.iter().any(|url| !valid_link(url)))
			|| extra
				.party
				.as_ref()
				.is_some_and(|p| p.size[0] == 0 || p.size[0] > p.size[1] || p.size[1] > 9999)
		{
			return Err(DecodeError);
		}
		validate_fields(
			if self.kind == 1 { 0 } else { self.kind },
			&self.details,
			&self.state,
			&self.timestamps,
			&self.assets,
		)
	}
}

fn validate_fields(
	kind: u8,
	details: &Option<String>,
	state: &Option<String>,
	timestamps: &Option<Timestamps>,
	assets: &Option<Assets>,
) -> Result<(), DecodeError> {
	if !matches!(kind, 0 | 2 | 3 | 5)
		|| [details, state]
			.into_iter()
			.flatten()
			.any(|text| !text_valid(text, 128))
		|| timestamps.as_ref().is_some_and(|t| {
			[t.start, t.end]
				.into_iter()
				.flatten()
				.any(|v| v > MAX_ACTIVITY_TIMESTAMP)
				|| matches!((t.start, t.end), (Some(start), Some(end)) if end < start)
		})
		|| assets.as_ref().is_some_and(|a| {
			[&a.large_text, &a.small_text]
				.into_iter()
				.flatten()
				.any(|text| !text_valid(text, 128))
				|| [&a.large_url, &a.small_url]
					.into_iter()
					.flatten()
					.any(|url| !valid_link(url))
				|| [&a.large_image, &a.small_image]
					.into_iter()
					.flatten()
					.any(|text| !text_valid(text, MAX_ASSET_KEY))
		}) {
		return Err(DecodeError);
	}
	Ok(())
}

/// Object-form buttons become the labels and URL metadata Discord's gateway publishes.
/// Malformed or out-of-range pairs are left out instead of refusing the whole activity.
fn activity_buttons(buttons: Option<&Value>) -> (Vec<String>, Option<ButtonMetadata>) {
	let mut labels = Vec::new();
	let mut urls = Vec::new();
	for button in buttons.and_then(Value::as_array).into_iter().flatten() {
		if labels.len() == 2 {
			break;
		}
		let (Some(label), Some(url)) = (
			button.get("label").and_then(Value::as_str),
			button.get("url").and_then(Value::as_str),
		) else {
			continue;
		};
		if label.trim().is_empty() || !text_valid(label, 32) || !valid_link(url) {
			continue;
		}
		labels.push(label.to_owned());
		urls.push(url.to_owned());
	}
	let metadata = (!labels.is_empty()).then_some(ButtonMetadata { button_urls: urls });
	(labels, metadata)
}

impl ActivityFields {
	pub fn into_activity(
		self,
		application_id: Id,
		registered_name: String,
	) -> Result<Activity, DecodeError> {
		let (buttons, metadata) = activity_buttons(self.buttons.as_ref());
		let name = self
			.name
			.filter(|name| !name.trim().is_empty() && text_valid(name, 128))
			.unwrap_or(registered_name);
		let mut activity = Activity {
			extra: ActivityExtra {
				details_url: self.details_url,
				state_url: self.state_url,
				buttons,
				metadata,
				..Default::default()
			},
			name,
			application_id,
			kind: self.kind,
			details: self.details,
			state: self.state,
			timestamps: self.timestamps,
			assets: self.assets,
			status_display_type: self.status_display_type,
		};
		// Legacy RPC sends seconds; modern SDKs send milliseconds (Gateway's unit).
		if let Some(timestamps) = &mut activity.timestamps {
			for timestamp in [&mut timestamps.start, &mut timestamps.end]
				.into_iter()
				.flatten()
			{
				// ponytail: unit heuristic covers current games, but milliseconds before April
				// 1970 are ambiguous; use explicit SDK-version units if historical dates matter.
				if *timestamp < 10_000_000_000 {
					*timestamp *= 1000;
				}
			}
		}
		activity.validate()?;
		Ok(activity)
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetActivity {
	pub nonce: String,
	pub pid: u32,
	pub activity: Option<ActivityFields>,
}

fn payload(bytes: &[u8]) -> Result<Value, DecodeError> {
	if bytes.len() > MAX_FRAME_BYTES {
		return Err(DecodeError);
	}
	let value: Value = serde_json::from_slice(bytes).map_err(|_| DecodeError)?;
	if !value.is_object() {
		return Err(DecodeError);
	}
	Ok(value)
}

pub fn decode_handshake(bytes: &[u8]) -> Result<Id, DecodeError> {
	let value = payload(bytes)?;
	if value.get("v").and_then(Value::as_u64) != Some(1) {
		return Err(DecodeError);
	}
	value
		.get("client_id")
		.and_then(Value::as_str)
		.ok_or(DecodeError)?
		.parse()
		.map_err(|_| DecodeError)
}

pub fn decode_command(bytes: &[u8]) -> Result<SetActivity, DecodeError> {
	let mut value = payload(bytes)?;
	if value.get("cmd").and_then(Value::as_str) != Some("SET_ACTIVITY") {
		return Err(DecodeError);
	}
	let nonce = decode_nonce(&value)?;
	let args = value
		.get_mut("args")
		.and_then(Value::as_object_mut)
		.ok_or(DecodeError)?;
	let pid = args
		.get("pid")
		.and_then(Value::as_u64)
		.and_then(|pid| u32::try_from(pid).ok())
		.filter(|pid| *pid != 0)
		.ok_or(DecodeError)?;
	// Discord's original RPC SDK omits activity when Discord_ClearPresence is called.
	let activity = args.remove("activity").unwrap_or(Value::Null);
	let activity = if activity.is_null() {
		None
	} else {
		let fields = activity.as_object().ok_or(DecodeError)?;
		for key in ["assets", "timestamps"] {
			if fields
				.get(key)
				.is_some_and(|v| !v.is_null() && !v.is_object())
			{
				return Err(DecodeError);
			}
		}
		let fields: ActivityFields = serde_json::from_value(activity).map_err(|_| DecodeError)?;
		validate_fields(
			fields.kind,
			&fields.details,
			&fields.state,
			&fields.timestamps,
			&fields.assets,
		)?;
		Some(fields)
	};
	Ok(SetActivity {
		nonce,
		pid,
		activity,
	})
}

/// Every locally supported RPC request. Unsupported commands answer with an error frame
/// instead of silently succeeding, matching Discord's own RPC surface for absent scopes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
	SetActivity(Box<SetActivity>),
	/// `SUBSCRIBE` / `UNSUBSCRIBE`: acknowledged like Altair's RPC server so games that ask for
	/// Rich Presence events keep their connection healthy.
	Subscribe {
		command: &'static str,
		nonce: String,
		event: Option<String>,
	},
	/// `INVITE_BROWSER`: the caller asks the client to show an invite. Joining stays user-confirmed.
	Invite {
		nonce: String,
		code: String,
	},
}

pub fn decode_request(bytes: &[u8]) -> Result<Request, DecodeError> {
	let value = payload(bytes)?;
	match value.get("cmd").and_then(Value::as_str) {
		Some("SET_ACTIVITY") => {
			decode_command(bytes).map(|activity| Request::SetActivity(Box::new(activity)))
		}
		Some(command @ ("SUBSCRIBE" | "UNSUBSCRIBE")) => {
			let nonce = decode_nonce(&value)?;
			let event = value
				.get("evt")
				.and_then(Value::as_str)
				.filter(|event| text_valid(event, 128))
				.map(str::to_owned);
			Ok(Request::Subscribe {
				command: match command {
					"SUBSCRIBE" => "SUBSCRIBE",
					_ => "UNSUBSCRIBE",
				},
				nonce,
				event,
			})
		}
		Some("INVITE_BROWSER") => {
			let nonce = decode_nonce(&value)?;
			let code = value
				.get("args")
				.and_then(Value::as_object)
				.and_then(|args| args.get("code"))
				.and_then(Value::as_str)
				.filter(|code| valid_invite_code(code))
				.ok_or(DecodeError)?
				.to_owned();
			Ok(Request::Invite { nonce, code })
		}
		_ => Err(DecodeError),
	}
}

/// Invite codes travel into an invite lookup, so keep them to the characters Discord issues.
pub fn valid_invite_code(code: &str) -> bool {
	!code.is_empty()
		&& code.len() <= MAX_INVITE_CODE
		&& code
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn decode_nonce(value: &Value) -> Result<String, DecodeError> {
	value
		.get("nonce")
		.and_then(Value::as_str)
		.filter(|nonce| !nonce.is_empty() && text_valid(nonce, 128))
		.map(str::to_owned)
		.ok_or(DecodeError)
}

/// Answers SUBSCRIBE and UNSUBSCRIBE the way Altair's RPC server does.
pub fn subscribe_acknowledge(command: &str, nonce: &str, event: Option<&str>) -> Vec<u8> {
	json!({"cmd":command,"evt":null,"nonce":nonce,"data":{"evt":event}})
		.to_string()
		.into_bytes()
}

/// Acknowledges that the invite was handed to the client, never that the user joined.
pub fn invite_acknowledge(nonce: &str, code: &str) -> Vec<u8> {
	json!({"cmd":"INVITE_BROWSER","evt":null,"nonce":nonce,"data":{"code":code}})
		.to_string()
		.into_bytes()
}

pub fn ready(user_id: Id, username: &str) -> Vec<u8> {
	let username: String = username
		.chars()
		.filter(|c| !c.is_control())
		.take(128)
		.collect();
	ready_with_user(Some((user_id, &username)))
}

/// READY before the gateway has named the account, like Altair's RPC server.
pub fn ready_waiting() -> Vec<u8> {
	ready_with_user(None)
}

fn ready_with_user(user: Option<(Id, &str)>) -> Vec<u8> {
	let user = user.map_or(
		Value::Null,
		|(user_id, username)| json!({"id":user_id,"username":username,"discriminator":"0","avatar":null}),
	);
	json!({"cmd":"DISPATCH","evt":"READY","data":{
		"v":1,"config":{"cdn_host":"cdn.discordapp.com","api_endpoint":"//discord.com/api","environment":"production"},
		"user":user
	},"nonce":Value::Null}).to_string().into_bytes()
}

/// Acknowledges local acceptance, not confirmation of publication by Discord.
pub fn acknowledge(command: &SetActivity) -> Vec<u8> {
	json!({"cmd":"SET_ACTIVITY","evt":null,"nonce":command.nonce,"data":command.activity})
		.to_string()
		.into_bytes()
}

pub fn error(nonce: Option<&str>) -> Vec<u8> {
	error_response("SET_ACTIVITY", nonce)
}

/// Preserve request correlation even when a game asks for unsupported RPC capabilities.
pub fn error_for_payload(bytes: &[u8]) -> Vec<u8> {
	let value = payload(bytes).ok();
	let command = value
		.as_ref()
		.and_then(|v| v.get("cmd"))
		.and_then(Value::as_str)
		.filter(|cmd| {
			!cmd.is_empty()
				&& cmd.len() <= 64
				&& cmd.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
		})
		.unwrap_or("SET_ACTIVITY");
	let nonce = value
		.as_ref()
		.and_then(|v| v.get("nonce"))
		.and_then(Value::as_str);
	error_response(command, nonce)
}

fn error_response(command: &str, nonce: Option<&str>) -> Vec<u8> {
	let nonce = nonce.filter(|n| !n.is_empty() && text_valid(n, 128));
	json!({"cmd":command,"evt":"ERROR","nonce":nonce,
		"data":{"code":4000,"message":"Unsupported or invalid activity payload"}})
	.to_string()
	.into_bytes()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn command(activity: Value) -> Vec<u8> {
		json!({"cmd":"SET_ACTIVITY","nonce":"synthetic-1","args":{"pid":123,"activity":activity}})
			.to_string()
			.into_bytes()
	}

	#[test]
	fn custom_fields_are_bounded_and_use_gateway_button_metadata() {
		let mut activity = ActivityFields::default()
			.into_activity(Id(42), "Custom".into())
			.unwrap();
		activity.kind = 1;
		activity.extra = ActivityExtra {
			url: Some("https://twitch.tv/synthetic".into()),
			buttons: vec!["Website".into()],
			metadata: Some(ButtonMetadata {
				button_urls: vec!["https://example.com".into()],
			}),
			party: Some(Party { size: [2, 4] }),
			..Default::default()
		};
		assert!(activity.validate().is_ok());
		let wire = serde_json::to_value(&activity).unwrap();
		assert_eq!(wire["buttons"][0], "Website");
		assert_eq!(wire["metadata"]["button_urls"][0], "https://example.com");
		assert_eq!(wire["party"]["size"], json!([2, 4]));
		activity
			.extra
			.metadata
			.as_mut()
			.unwrap()
			.button_urls
			.clear();
		assert!(activity.validate().is_err());
		activity.extra.buttons.clear();
		activity.extra.url = Some("javascript:alert(1)".into());
		assert!(activity.validate().is_err());
		activity.extra.url = Some("https://user:password@example.com".into());
		assert!(activity.validate().is_err());
	}

	#[test]
	fn text_limits_count_characters_like_discord_not_bytes() {
		// A music title is rarely ASCII: 128 characters are valid however many bytes they take.
		let fields = |activity| decode_command(&command(activity)).map(|set| set.activity.unwrap());
		let long =
			fields(json!({"type":2,"details":"あ".repeat(128),"state":"é".repeat(128)})).unwrap();
		long.into_activity(Id(42), "Music".into())
			.unwrap()
			.validate()
			.unwrap();
		assert!(fields(json!({"details":"あ".repeat(129)})).is_err());
		// Counting characters must stay inside the activity size bound: every text field full of
		// four-byte characters still serializes below it.
		let rocket = "🚀".repeat(128);
		let widest = fields(json!({"details":rocket,"state":rocket,
			"assets":{"large_image":"a","large_text":rocket,"small_image":"b","small_text":rocket}}))
		.unwrap()
		.into_activity(Id(42), rocket.clone())
		.unwrap();
		widest.validate().unwrap();
		assert!(serde_json::to_vec(&widest).unwrap().len() <= 3072);
	}

	#[test]
	fn status_display_type_reaches_the_gateway_and_odd_values_are_dropped() {
		for (sent, published) in [
			(json!(2), json!(2)),
			(json!(7), Value::Null),
			(json!(-1), Value::Null),
			(json!(256), Value::Null),
			(json!("2"), Value::Null),
			(Value::Null, Value::Null),
		] {
			let bytes = command(
				json!({"type":2,"details":"Song","state":"by Artist","status_display_type":sent,
				"details_url":"https://example.com/track"}),
			);
			let activity = decode_command(&bytes).unwrap().activity.unwrap();
			let wire =
				serde_json::to_value(activity.into_activity(Id(42), "Player".into()).unwrap())
					.unwrap();
			assert_eq!(
				wire.get("status_display_type")
					.cloned()
					.unwrap_or(Value::Null),
				published
			);
			assert_eq!(wire["details_url"], json!("https://example.com/track"));
		}
	}

	#[test]
	fn rich_activity_survives_without_secrets_or_actions() {
		{
			let bytes = command(json!({"details":"Ranked match","state":"Round 2", "type":0,
				"timestamps":{"start":1_700_000_000,"end":1_700_000_030},
				"assets":{"large_image":"map_key","large_text":"Map","small_image":"123","small_text":"Rank"},
				"secrets":{"join":"synthetic-private-secret"},"buttons":[{"label":"Join","url":"https://example.com"}],
				"name":"Spoofed name","application_id":"99"}));
			let decoded = decode_command(&bytes).unwrap();
			let ack = String::from_utf8(acknowledge(&decoded)).unwrap();
			assert!(ack.contains("synthetic-1"));
			assert!(!ack.contains("secret"));
			let activity = decoded
				.activity
				.unwrap()
				.into_activity(Id(42), "Public app name".into())
				.unwrap();
			let output = serde_json::to_value(activity).unwrap();
			assert_eq!(output["name"], "Spoofed name");
			assert_eq!(output["application_id"], "42");
			assert_eq!(output["details"], "Ranked match");
			assert_eq!(output["timestamps"]["start"], 1_700_000_000_000_u64);
			assert_eq!(output["assets"]["large_image"], "map_key");
			assert_eq!(output["buttons"], json!(["Join"]));
			assert_eq!(
				output["metadata"]["button_urls"],
				json!(["https://example.com"])
			);
			assert!(
				decode_command(&command(Value::Null))
					.unwrap()
					.activity
					.is_none()
			);
			assert!(
				decode_command(br#"{"cmd":"SET_ACTIVITY","nonce":"clear","args":{"pid":123}}"#)
					.unwrap()
					.activity
					.is_none()
			);
			assert_eq!(
				decode_handshake(br#"{"v":1,"client_id":"42"}"#).unwrap(),
				Id(42)
			);
			let ready: Value = serde_json::from_slice(&ready(Id(42), "Synthetic player")).unwrap();
			assert_eq!(ready["evt"], "READY");
			assert_eq!(ready["data"]["v"], 1);
			assert_eq!(ready.as_object().unwrap().get("nonce"), Some(&Value::Null));
			let waiting: Value = serde_json::from_slice(&ready_waiting()).unwrap();
			assert!(waiting["data"]["user"].is_null());
			assert_eq!(
				waiting.as_object().unwrap().get("nonce"),
				Some(&Value::Null)
			);
			let millis = decode_command(&command(
				json!({"timestamps":{"start":1_700_000_000_000_u64}}),
			))
			.unwrap()
			.activity
			.unwrap()
			.into_activity(Id(42), "Modern SDK".into())
			.unwrap();
			assert_eq!(millis.timestamps.unwrap().start, Some(1_700_000_000_000));
			let Request::Subscribe {
				command,
				nonce,
				event,
			} = decode_request(
				br#"{"cmd":"SUBSCRIBE","nonce":"subscribe-1","evt":"ACTIVITY_JOIN"}"#,
			)
			.unwrap()
			else {
				panic!("a subscription request must decode as one")
			};
			assert_eq!(
				(command, nonce.as_str(), event.as_deref()),
				("SUBSCRIBE", "subscribe-1", Some("ACTIVITY_JOIN"))
			);
			let ack: Value =
				serde_json::from_slice(&subscribe_acknowledge(command, &nonce, event.as_deref()))
					.unwrap();
			assert_eq!(ack["cmd"], "SUBSCRIBE");
			assert_eq!(ack["nonce"], "subscribe-1");
			assert_eq!(ack["data"]["evt"], "ACTIVITY_JOIN");
			let error: Value = serde_json::from_slice(&error_for_payload(
				br#"{"cmd":"AUTHORIZE","nonce":"authorize-1","args":{"scopes":["rpc"]}}"#,
			))
			.unwrap();
			assert_eq!(error["cmd"], "AUTHORIZE");
			assert_eq!(error["nonce"], "authorize-1");
			assert_eq!(error["evt"], "ERROR");
			let error: Value = serde_json::from_slice(&error_for_payload(
				json!({"cmd":"x".repeat(1000),"nonce":"x".repeat(1000)})
					.to_string()
					.as_bytes(),
			))
			.unwrap();
			assert_eq!(error["cmd"], "SET_ACTIVITY");
			assert!(error["nonce"].is_null());
		}
		{
			let Request::Invite { nonce, code } = decode_request(
				br#"{"cmd":"INVITE_BROWSER","nonce":"invite-1","args":{"code":"hTKzmak"}}"#,
			)
			.unwrap() else {
				panic!("an invite request must decode as one")
			};
			assert_eq!((nonce.as_str(), code.as_str()), ("invite-1", "hTKzmak"));
			let ack: Value = serde_json::from_slice(&invite_acknowledge(&nonce, &code)).unwrap();
			assert_eq!(ack["cmd"], "INVITE_BROWSER");
			assert_eq!(ack["nonce"], "invite-1");
			assert_eq!(ack["data"]["code"], "hTKzmak");
			assert!(matches!(
				decode_request(&command(json!({}))).unwrap(),
				Request::SetActivity(_)
			));
			for bytes in [
				br#"{"cmd":"INVITE_BROWSER","nonce":"n","args":{"code":"../secret"}}"#.as_slice(),
				br#"{"cmd":"INVITE_BROWSER","nonce":"n","args":{"code":"https://discord.gg/a"}}"#,
				br#"{"cmd":"INVITE_BROWSER","nonce":"n","args":{"code":""}}"#,
				br#"{"cmd":"INVITE_BROWSER","nonce":"n","args":{}}"#,
				br#"{"cmd":"INVITE_BROWSER","args":{"code":"hTKzmak"}}"#,
				br#"{"cmd":"AUTHORIZE","nonce":"n","args":{"scopes":["rpc"]}}"#,
				br#"{"cmd":"GUILD_TEMPLATE_BROWSER","nonce":"n","args":{"code":"hTKzmak"}}"#,
			] {
				assert!(decode_request(bytes).is_err());
			}
			assert!(!valid_invite_code(&"a".repeat(MAX_INVITE_CODE + 1)));
			assert!(valid_invite_code("wumpus-friends_1"));
		}
		{
			for bytes in [
				br#"{"v":2,"client_id":"42"}"#.as_slice(),
				br#"{"v":1,"client_id":42}"#,
				br#"{"v":1,"client_id":"0"}"#,
				br#"{"v":1,"client_id":"18446744073709551616"}"#,
				b"[]",
				b"{",
			] {
				assert!(decode_handshake(bytes).is_err());
			}
			assert!(decode_handshake(&vec![b' '; MAX_FRAME_BYTES + 1]).is_err());
			assert!(decode_command(&vec![b' '; MAX_FRAME_BYTES + 1]).is_err());
			for (sent, decoded) in [
				(json!({"type":1}), 0),
				(json!({"type":4}), 0),
				(json!({"type":7}), 0),
				(json!({"type":"4"}), 0),
				(json!({"type":2}), 2),
				(json!({"type":5}), 5),
			] {
				let fields = decode_command(&command(sent)).unwrap().activity.unwrap();
				assert_eq!(fields.kind, decoded);
			}
			for activity in [
				json!([]),
				json!({"details":"x".repeat(129)}),
				json!({"state":"é".repeat(129)}),
				json!({"details":"bad\ntext"}),
				json!({"timestamps":[]}),
				json!({"assets":[]}),
				json!({"assets":{"large_image":"x".repeat(MAX_ASSET_KEY + 1)}}),
				json!({"timestamps":{"start":u64::MAX}}),
				json!({"timestamps":{"start":-1}}),
				json!({"timestamps":{"start":10,"end":9}}),
			] {
				assert!(decode_command(&command(activity)).is_err());
			}
			for (key, value) in [
				("nonce", json!("")),
				("nonce", json!("x".repeat(129))),
				("nonce", json!(1)),
				("cmd", json!("AUTHORIZE")),
				("args", json!([])),
				("args", json!({"pid":0,"activity":null})),
				("args", json!({"pid":u64::MAX,"activity":null})),
				("args", json!({"activity":null})),
			] {
				// Replace exactly the field under test, keeping all other required fields valid.
				let mut payload: Value = serde_json::from_slice(&command(json!({}))).unwrap();
				payload[key] = value;
				assert!(decode_command(payload.to_string().as_bytes()).is_err());
			}
		}
	}

	#[test]
	fn bitchord_and_mochy_payloads_keep_title_links_artwork_and_buttons() {
		let bitchord = json!({
			"name": "Believer on Apple Music",
			"type": 2,
			"status_display_type": 1,
			"details": "Believer",
			"details_url": "https://music.youtube.com/watch?v=v1",
			"state": "Imagine Dragons",
			"state_url": "https://music.youtube.com/channel/UC1",
			"timestamps": {"start": 1_700_000_000_000_i64, "end": 1_700_000_200_000_i64},
			"assets": {
				"large_image": "https://example.com/cover.png",
				"large_text": "Evolve",
				"large_url": "https://music.youtube.com/watch?v=v1",
				"small_image": "mp:external/hash-01/https/example.com/small.png",
				"small_text": "Hi-Res Lossless",
				"small_url": "https://example.com/album"
			},
			"secrets": {"join": "synthetic-private-secret"},
			"buttons": [
				{"label": "Listen on YouTube Music", "url": "https://music.youtube.com/watch?v=v1"},
				{"label": "Open BitChord", "url": "https://bitchord.example/"},
				{"label": "Third", "url": "https://example.com/third"}
			]
		});
		let decoded = decode_command(&command(bitchord)).unwrap();
		let ack = String::from_utf8(acknowledge(&decoded)).unwrap();
		assert!(ack.contains("Listen on YouTube Music"));
		assert!(!ack.contains("private-secret"));
		let activity = decoded
			.activity
			.unwrap()
			.into_activity(Id(42), "Apple Music".into())
			.unwrap();
		let wire = serde_json::to_value(&activity).unwrap();
		assert_eq!(wire["name"], "Believer on Apple Music");
		assert_eq!(wire["application_id"], "42");
		assert_eq!(wire["type"], 2);
		assert_eq!(wire["details_url"], "https://music.youtube.com/watch?v=v1");
		assert_eq!(wire["state_url"], "https://music.youtube.com/channel/UC1");
		assert_eq!(wire["status_display_type"], 1);
		assert_eq!(wire["timestamps"]["start"], 1_700_000_000_000_i64);
		assert_eq!(wire["timestamps"]["end"], 1_700_000_200_000_i64);
		assert_eq!(
			wire["assets"]["large_url"],
			"https://music.youtube.com/watch?v=v1"
		);
		assert_eq!(
			wire["assets"]["small_image"],
			"mp:external/hash-01/https/example.com/small.png"
		);
		assert_eq!(
			wire["buttons"],
			json!(["Listen on YouTube Music", "Open BitChord"])
		);
		assert_eq!(
			wire["metadata"]["button_urls"],
			json!([
				"https://music.youtube.com/watch?v=v1",
				"https://bitchord.example/"
			])
		);
		assert!(wire.get("secrets").is_none());

		let mochy = json!({
			"type": 0,
			"instance": false,
			"details": "Track",
			"state": "Artist",
			"timestamps": {"start": 1_700_000_000_000_i64},
			"assets": {
				"large_image": "map",
				"large_text": "Album",
				"small_image": "https://example.com/art.png",
				"small_text": "Playing"
			},
			"buttons": [{"label": "Listen", "url": "https://example.com/listen"}]
		});
		let activity = decode_command(&command(mochy))
			.unwrap()
			.activity
			.unwrap()
			.into_activity(Id(42), "Mochy".into())
			.unwrap();
		let wire = serde_json::to_value(&activity).unwrap();
		assert_eq!(wire["name"], "Mochy");
		assert_eq!(wire["type"], 0);
		assert_eq!(wire["details"], "Track");
		assert_eq!(wire["state"], "Artist");
		assert_eq!(wire["assets"]["large_image"], "map");
		assert_eq!(wire["assets"]["small_image"], "https://example.com/art.png");
		assert_eq!(wire["buttons"], json!(["Listen"]));
		assert_eq!(
			wire["metadata"]["button_urls"],
			json!(["https://example.com/listen"])
		);
	}

	#[test]
	fn activity_names_fall_back_and_bad_buttons_are_left_out() {
		let long = "x".repeat(129);
		for name in ["", "   ", "bad\nname", long.as_str()] {
			let activity = decode_command(&command(json!({"name": name})))
				.unwrap()
				.activity
				.unwrap()
				.into_activity(Id(42), "Registered".into())
				.unwrap();
			assert_eq!(activity.name, "Registered", "for {name:?}");
		}
		let activity = decode_command(&command(json!({"name": "Custom title"})))
			.unwrap()
			.activity
			.unwrap()
			.into_activity(Id(42), "Registered".into())
			.unwrap();
		assert_eq!(activity.name, "Custom title");

		let payload = command(json!({
			"details": "Song",
			"buttons": [
				{"label": "", "url": "https://example.com/empty"},
				{"label": "Bad URL", "url": "javascript:alert(1)"},
				{"label": "Good", "url": "https://example.com/good"},
				{"label": "x".repeat(33), "url": "https://example.com/long"},
				"not an object"
			]
		}));
		let malformed = decode_command(&payload).unwrap().activity.unwrap();
		let activity = malformed.into_activity(Id(42), "Game".into()).unwrap();
		let wire = serde_json::to_value(activity).unwrap();
		assert_eq!(wire["buttons"], json!(["Good"]));
		assert_eq!(
			wire["metadata"]["button_urls"],
			json!(["https://example.com/good"])
		);
		let payload = command(json!({"buttons": []}));
		let fields = decode_command(&payload).unwrap().activity.unwrap();
		let activity = fields.into_activity(Id(42), "Game".into()).unwrap();
		let wire = serde_json::to_value(activity).unwrap();
		assert!(wire.get("buttons").is_none());
		assert!(wire.get("metadata").is_none());
	}
}
