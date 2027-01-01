//! The LiveKit server that carries voice.
//!
//! The server lets people into a room's voice, with a pass that works for a minute, and puts them out. Who hears
//! whom is each speaker's own app's to say, and LiveKit's to hold to.
//!
//! LiveKit is told a number for each person and a name for each room that nobody can work back to its link.

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit as _, Mac as _};
use serde_json::{Value, json};
use sha2::Sha256;
use url::Url;

use crate::config::{Secret, VoiceConfig};
use crate::room::identity::RoomId;
use crate::room::protocol::PersonId;
use crate::room::protocol::voice::{Caption, VoicePass};
use crate::tenant::TenantId;

/// How long someone has to come into voice with a pass. LiveKit renews it while they're there.
const PASS_LASTS: Duration = Duration::from_mins(1);

/// How far LiveKit's clock can be behind ours.
const CLOCKS: Duration = Duration::from_secs(10);

/// How long LiveKit has to do what it's asked.
const PATIENCE: Duration = Duration::from_secs(5);

/// The kinds of track an app can send: one for the square and one for private talk. They're only what LiveKit calls two
/// different sounds, so nobody can send a picture where they aren't allowed.
const TRACKS: [&str; 2] = ["microphone", "screen_share_audio"];

/// What someone's app can send as well, where cameras are allowed.
const CAMERA: &str = "camera";

/// Why LiveKit couldn't be asked something.
#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    /// It couldn't be reached, or took too long.
    #[error("the voice server can't be reached: {0}")]
    Reach(#[from] reqwest::Error),
    /// It refused.
    #[error("the voice server refused, with {0}")]
    Refused(reqwest::StatusCode),
}

/// The voice server. Every room has a copy, and they share what's in it.
#[derive(Clone)]
pub struct LiveKit(Arc<Server>);

struct Server {
    /// Where browsers reach it.
    public: Url,
    /// Where this server does.
    api: Url,
    key: String,
    secret: Secret,
    client: reqwest::Client,
}

impl fmt::Debug for LiveKit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut server = f.debug_struct("LiveKit");
        server
            .field("api", &self.0.api.as_str())
            .finish_non_exhaustive()
    }
}

impl LiveKit {
    /// The server an instance's settings name.
    ///
    /// # Errors
    ///
    /// Returns an error if there's no way to make HTTPS connections.
    pub fn new(config: &VoiceConfig) -> Result<Self, VoiceError> {
        Ok(Self(Arc::new(Server {
            public: config.url.clone(),
            api: config.api_url.clone(),
            key: config.api_key.clone(),
            secret: config.api_secret.clone(),
            client: reqwest::Client::builder().timeout(PATIENCE).build()?,
        })))
    }

    fn sign(&self, words: &str) -> Vec<u8> {
        let mac = Hmac::<Sha256>::new_from_slice(self.0.secret.expose().as_bytes());
        // A key can be any length.
        mac.map_or_default(|mac| mac.chain_update(words).finalize().into_bytes().to_vec())
    }

    /// What LiveKit calls a room. It's always the same, so voice carries on while this server restarts.
    #[must_use]
    pub fn name_of(&self, tenant: &TenantId, room: &RoomId) -> String {
        URL_SAFE_NO_PAD.encode(self.sign(&format!("room {tenant} {}", room.as_str())))
    }

    /// The mark that shows this server sent someone a caption, which nobody else can make.
    #[must_use]
    pub fn mark(&self, room: &str, to: PersonId, at: u32, caption: &Caption) -> String {
        let Caption {
            person,
            private,
            words,
            ..
        } = caption;
        let all = format!(
            "caption {room} {} {} {at} {private} {}",
            to.0, person.0, words.0
        );
        URL_SAFE_NO_PAD.encode(self.sign(&all))
    }

    fn token(&self, who: Option<PersonId>, may: &Value) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default();
        let mut claims = json!({
            "iss": self.0.key,
            "nbf": now.saturating_sub(CLOCKS).as_secs(),
            "exp": (now + PASS_LASTS).as_secs(),
            "video": may,
        });
        if let Some(who) = who {
            claims["sub"] = json!(identity(who));
        }
        let head = json!({ "alg": "HS256", "typ": "JWT" });
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let body = format!("{}.{}", part(&head), part(&claims));
        let signed = URL_SAFE_NO_PAD.encode(self.sign(&body));
        format!("{body}.{signed}")
    }

    /// Lets someone into a room's voice: to send their two tracks, and their `camera` if they may, and to have those
    /// they're given. They can't send
    /// anyone messages through it, or say anything about themselves.
    #[must_use]
    pub fn pass(&self, room: &str, who: PersonId, camera: bool) -> VoicePass {
        let mut sends = TRACKS.to_vec();
        sends.extend(camera.then_some(CAMERA));
        let may = json!({
            "room": room,
            "roomJoin": true,
            "canPublish": true,
            "canPublishSources": sends,
            "canSubscribe": true,
            "canPublishData": false,
            "canUpdateOwnMetadata": false,
        });
        VoicePass {
            url: self.0.public.to_string(),
            token: self.token(Some(who), &may),
        }
    }

    /// Puts someone out of a room's voice.
    ///
    /// # Errors
    ///
    /// Returns an error if LiveKit can't be reached, or refuses. It isn't one if they're not there.
    pub async fn put_out(&self, room: &str, who: PersonId) -> Result<(), VoiceError> {
        let asks = json!({ "room": room, "identity": identity(who) });
        let may = json!({ "room": room, "roomAdmin": true });
        match self.ask("RemoveParticipant", &may, &asks).await {
            Err(VoiceError::Refused(reqwest::StatusCode::NOT_FOUND)) => Ok(()),
            answer => answer,
        }
    }

    /// Checks that LiveKit is there and knows the key.
    ///
    /// # Errors
    ///
    /// Returns an error if it isn't, or doesn't.
    pub async fn answers(&self) -> Result<(), VoiceError> {
        let may = json!({ "roomList": true });
        self.ask("ListRooms", &may, &json!({ "names": ["none"] }))
            .await
    }

    async fn ask(&self, method: &str, may: &Value, body: &Value) -> Result<(), VoiceError> {
        let mut url = self.0.api.clone();
        url.set_path(&format!("/twirp/livekit.RoomService/{method}"));
        let asked = self.0.client.post(url).bearer_auth(self.token(None, may));
        let answer = asked.json(body).send().await?;
        let status = answer.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(VoiceError::Refused(status))
        }
    }
}

/// What LiveKit calls someone, which their app is told of them too.
fn identity(who: PersonId) -> String {
    who.0.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn livekit() -> LiveKit {
        with_secret("a secret only for this test")
    }

    fn with_secret(secret: &str) -> LiveKit {
        LiveKit::new(&VoiceConfig {
            url: "wss://voice.example.org".parse().unwrap(),
            api_url: "http://voice:7880".parse().unwrap(),
            api_key: "key".to_owned(),
            api_secret: Secret::new(secret),
        })
        .unwrap()
    }

    fn read(part: &str) -> Value {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
    }

    #[test]
    fn a_pass_is_for_one_person_and_for_a_picture_only_where_they_may() {
        let voice = livekit();
        let pass = voice.pass("a-room", PersonId(7), false);
        let parts: Vec<&str> = pass.token.split('.').collect();
        assert_eq!(read(parts[0]), json!({ "alg": "HS256", "typ": "JWT" }));
        let says = read(parts[1]);
        assert_eq!((&says["iss"], &says["sub"]), (&json!("key"), &json!("7")));
        let lasts = says["exp"].as_u64().unwrap() - says["nbf"].as_u64().unwrap();
        assert!((70..=71).contains(&lasts));
        assert_eq!(
            says["video"],
            json!({
                "room": "a-room", "roomJoin": true, "canPublish": true, "canSubscribe": true,
                "canPublishSources": ["microphone", "screen_share_audio"],
                "canPublishData": false, "canUpdateOwnMetadata": false,
            })
        );
        let signed = voice.sign(&format!("{}.{}", parts[0], parts[1]));
        assert_eq!(parts[2], URL_SAFE_NO_PAD.encode(signed));
        assert!(!format!("{pass:?} {voice:?}").contains("eyJ"));
        let pass = voice.pass("a-room", PersonId(7), true);
        let says = read(pass.token.split('.').nth(1).unwrap());
        assert_eq!(
            says["video"]["canPublishSources"],
            json!(["microphone", "screen_share_audio", "camera"])
        );
    }

    #[test]
    fn a_signature_is_the_standard_one() {
        // RFC 4231's second case.
        let signed = with_secret("Jefe").sign("what do ya want for nothing?");
        assert_eq!(signed[..4], [0x5b, 0xdc, 0xc1, 0x46]);
        assert_eq!(signed.len(), 32);
    }

    #[test]
    fn a_rooms_name_stays_the_same_and_gives_nothing_away() {
        let voice = livekit();
        let room = RoomId::random().unwrap();
        let tenant: TenantId = "lantern".parse().unwrap();
        let name = voice.name_of(&tenant, &room);
        assert_eq!(name, livekit().name_of(&tenant, &room));
        assert!(!name.contains(room.as_str()));
        let other: TenantId = "other".parse().unwrap();
        assert_ne!(name, voice.name_of(&other, &room));
    }
}
