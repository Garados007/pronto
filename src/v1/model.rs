use std::convert::{TryFrom, TryInto};

use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::api_error::ApiError;

#[derive(Serialize, Deserialize)]
pub struct GameServerInfo {
    pub name: String,
    pub uri: String,
    pub developer: bool,
    pub fallback: bool,
    pub full: bool,
    pub maintenance: bool,
    #[serde(rename= "max-clients")]
    pub max_clients: Option<u32>,
    pub games: Vec<GameServerEntry>,
}

impl TryFrom<crate::db::model::ServerInfo> for GameServerInfo {
    type Error = ApiError;

    fn try_from(value: crate::db::model::ServerInfo) -> Result<Self, Self::Error> {
        Ok(GameServerInfo {
            name: value.name,
            uri: value.uri,
            developer: value.developer,
            fallback: value.fallback,
            full: value.full,
            maintenance: value.maintenance,
            max_clients: value.max_clients.map(|x| x as u32),
            games: crate::db::model::ServerGame::find_by_info(value.id)?
                .iter()
                .map(|x| x.into())
                .collect(),
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct GameServerEntry {
    pub name: String,
    pub uri: String,
    pub rooms: u32,
    #[serde(rename = "max-rooms")]
    pub max_rooms: Option<u32>,
    pub clients: u32,
}

impl From<crate::db::model::ServerGame> for GameServerEntry {
    fn from(value: crate::db::model::ServerGame) -> Self {
        GameServerEntry {
            name: value.name,
            uri: value.uri,
            rooms: value.rooms as u32,
            max_rooms: value.max_rooms.map(|x| x as u32),
            clients: value.clients as u32,
        }
    }
}

impl From<&crate::db::model::ServerGame> for GameServerEntry {
    fn from(value: &crate::db::model::ServerGame) -> Self {
        GameServerEntry {
            name: value.name.clone(),
            uri: value.uri.clone(),
            rooms: value.rooms as u32,
            max_rooms: value.max_rooms.map(|x| x as u32),
            clients: value.clients as u32,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct GameServer {
    pub id: String,
    #[serde(rename = "last-seen")]
    pub last_seen: String,
    #[serde(rename = "last-seen-sec")]
    pub last_seen_sec: f32,
    pub info: GameServerInfo,
}

impl GameServer {
    pub fn save(&mut self, token: &str) -> Result<(), ApiError> {
        let now = chrono::Utc::now().naive_utc();
        let server = crate::db::model::Server {
            id: Uuid::new_v4(),
            last_seen: now,
            token: token.to_string(),
            created_at: now,
            updated_at: None,
        };
        let info = crate::db::model::ServerInfo {
            id: Uuid::new_v4(),
            name: self.info.name.clone(),
            uri: self.info.uri.clone(),
            developer: self.info.developer,
            fallback: self.info.fallback,
            full: self.info.full,
            maintenance: self.info.maintenance,
            max_clients: self.info.max_clients
                .map(|x| x as i32),
            server_id: server.id,
            created_at: now,
            updated_at: None,
        };
        let games = self.info.games.iter()
            .map(|game| crate::db::model::ServerGame {
                id: Uuid::new_v4(),
                name: game.name.clone(),
                uri: game.uri.clone(),
                rooms: game.rooms as i32,
                max_rooms: game.max_rooms.map(|x| x as i32),
                clients: game.clients as i32,
                game_info_id: info.id,
                created_at: now,
                updated_at: None,
            })
            .collect();
        let id = crate::db::model::Server::save_with_info(server, info, games)?.id;

        self.id = id.simple()
            .encode_lower(&mut Uuid::encode_buffer())
            .to_string();
        self.last_seen = now.to_string();
        self.last_seen_sec = 0.0;

        Ok(())
    }
}

impl TryFrom<crate::db::model::Server> for GameServer {
    type Error = ApiError;

    fn try_from(value: crate::db::model::Server) -> Result<Self, Self::Error> {
        Ok(GameServer {
            id: Uuid::simple(value.id)
                .encode_lower(&mut Uuid::encode_buffer())
                .to_string(),
            last_seen: chrono::NaiveDateTime::to_string(&value.last_seen),
            last_seen_sec: chrono::Utc::now()
                .naive_utc()
                .signed_duration_since(value.last_seen)
                .num_milliseconds() as f32
                * 0.001,
            info: crate::db::model::ServerInfo::find_by_server(value.id)?
                .try_into()?
        })
    }
}

impl TryFrom<(crate::db::model::Server, crate::db::model::ServerInfo)> for GameServer {
    type Error = ApiError;

    fn try_from((v1, v2): (crate::db::model::Server, crate::db::model::ServerInfo)) -> Result<Self, Self::Error> {
        Ok(GameServer {
            id: Uuid::simple(v1.id)
                .encode_lower(&mut Uuid::encode_buffer())
                .to_string(),
            last_seen: chrono::NaiveDateTime::to_string(&v1.last_seen),
            last_seen_sec: chrono::Utc::now()
                .naive_utc()
                .signed_duration_since(v1.last_seen)
                .num_milliseconds() as f32
                * 0.001,
            info: v2.try_into()?
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct UpdateResponse {
    pub id: String,
}

#[derive(Serialize, Deserialize)]
pub struct ListQuery {
    #[serde(rename = "include-dev")]
    pub include_dev: Option<bool>,
    #[serde(rename = "include-fallback")]
    pub include_fallback: Option<bool>,
    #[serde(rename = "exclude-full")]
    pub exclude_full: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct ListResponse (pub Vec<GameServer>);


#[derive(Serialize, Deserialize)]
pub struct NewRequest {
    pub game: String,
    pub developer: Option<bool>,
    pub fallback: Option<bool>,
    pub ignore: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize)]
pub struct NewResponse {
    pub id: String,
    #[serde(rename = "api-uri")]
    pub api_uri: String,
    #[serde(rename = "game-uri")]
    pub game_uri: String,
}

#[derive(Serialize, Deserialize)]
pub struct FastTokenAddRequest {
    pub game: String,
    pub lobby: String,
}

// Fast token lifecycle:
// - for the first FAST_TOKEN_VALID_MINUTES a token can be fetched,
// - afterwards it stays blocked in the database, so it isn't handed out again right away,
// - once it is older than FAST_TOKEN_LIFETIME_MINUTES it gets deleted by `cleanup_fast_tokens`.
const FAST_TOKEN_VALID_MINUTES: i64 = 20;
const FAST_TOKEN_LIFETIME_MINUTES: i64 = 60;

const MIN_FAST_TOKEN_SIZE: usize = 4;
const FAST_TOKEN_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
/// The stored tokens may use up to 1/FAST_TOKEN_MAX_USAGE (5%) of all possible tokens.
const FAST_TOKEN_MAX_USAGE: u128 = 20;

fn minutes_ago(minutes: i64) -> chrono::NaiveDateTime {
    chrono::Utc::now().naive_utc() - chrono::Duration::minutes(minutes)
}

/// Tokens created after this point in time are valid.
pub fn fast_token_valid_since() -> chrono::NaiveDateTime {
    minutes_ago(FAST_TOKEN_VALID_MINUTES)
}

/// Deletes all fast tokens that are no longer valid or blocked. Returns how many were deleted.
pub fn cleanup_fast_tokens() -> Result<usize, ApiError> {
    crate::db::model::FastToken::delete_created_before(minutes_ago(FAST_TOKEN_LIFETIME_MINUTES))
}

/// The token size to use when `count` tokens are stored: the smallest size (but at least
/// `MIN_FAST_TOKEN_SIZE`) for which the stored tokens don't use more than 5% of all possible tokens.
fn fast_token_size(count: i64) -> usize {
    let count = count.max(0) as u128;
    let mut size = MIN_FAST_TOKEN_SIZE;
    while count * FAST_TOKEN_MAX_USAGE > (FAST_TOKEN_ALPHABET.len() as u128).pow(size as u32) {
        size += 1;
    }
    size
}

/// Creates a random fast token of `size` chars from `FAST_TOKEN_ALPHABET`.
fn random_fast_token(size: usize) -> String {
    let mut rng = rand::rng();
    (0..size)
        .map(|_| *FAST_TOKEN_ALPHABET.choose(&mut rng).expect("alphabet is empty") as char)
        .collect()
}

impl TryFrom<(Uuid, FastTokenAddRequest)> for crate::db::model::FastToken {
    type Error = ApiError;

    fn try_from((server_id, value): (Uuid, FastTokenAddRequest)) -> Result<Self, Self::Error> {
        let now = chrono::Utc::now().naive_utc();
        let size = fast_token_size(crate::db::model::FastToken::count()?);
        // valid and blocked tokens are still in the table, so try_create only accepts unused tokens
        loop {
            let entry = crate::db::model::FastToken {
                id: Uuid::new_v4(),
                token: random_fast_token(size),
                server_id,
                game: value.game.clone(),
                lobby: value.lobby.clone(),
                created_at: now,
                updated_at: None,
            };
            if let Some(created) = crate::db::model::FastToken::try_create(entry)? {
                return Ok(created);
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct FastTokenAddResponse {
    pub token: String,
}

impl From<crate::db::model::FastToken> for FastTokenAddResponse {
    fn from(value: crate::db::model::FastToken) -> Self {
        FastTokenAddResponse {
            token: value.token,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct FastTokenFetchResponse {
    pub server: String,
    pub game: String,
    pub lobby: String,
    #[serde(rename = "api-uri")]
    pub api_uri: String,
    #[serde(rename = "game-uri")]
    pub game_uri: Option<String>,
}

impl TryFrom<crate::db::model::FastToken> for FastTokenFetchResponse {
    type Error = ApiError;

    fn try_from(value: crate::db::model::FastToken) -> Result<Self, Self::Error> {
        let server: GameServer = crate::db::model::Server::find_by_id(value.server_id)?
            .try_into()?;
        for game in &server.info.games {
            if game.name == value.game {
                return Ok(FastTokenFetchResponse {
                    server: Uuid::simple(value.server_id)
                        .encode_lower(&mut Uuid::encode_buffer())
                        .to_string(),
                    game: value.game,
                    lobby: value.lobby,
                    api_uri: server.info.uri,
                    game_uri: Some(game.uri.clone()),
                });
            }
        }

        Ok(FastTokenFetchResponse {
            server: Uuid::simple(value.server_id)
                .encode_lower(&mut Uuid::encode_buffer())
                .to_string(),
            game: value.game,
            lobby: value.lobby,
            api_uri: server.info.uri,
            game_uri: None,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::model::{self as db, tests::{new_game, new_info, new_server, now}};
    use crate::test_support::{init_db, unique};

    fn db_game() -> db::ServerGame {
        db::ServerGame {
            id: Uuid::new_v4(),
            name: "chess".to_string(),
            uri: "ws://game".to_string(),
            rooms: 3,
            max_rooms: None,
            clients: 7,
            game_info_id: Uuid::new_v4(),
            created_at: now(),
            updated_at: None,
        }
    }

    fn info(name: &str, games: Vec<(&str, &str)>) -> GameServerInfo {
        GameServerInfo {
            name: name.to_string(),
            uri: "http://api".to_string(),
            developer: false,
            fallback: true,
            full: false,
            maintenance: false,
            max_clients: Some(20),
            games: games.into_iter()
                .map(|(name, uri)| GameServerEntry {
                    name: name.to_string(),
                    uri: uri.to_string(),
                    rooms: 1,
                    max_rooms: Some(2),
                    clients: 3,
                })
                .collect(),
        }
    }

    fn simple(id: Uuid) -> String {
        id.simple().to_string()
    }

    #[test]
    fn game_entry_from_db_game() {
        let game = db_game();
        let by_ref: GameServerEntry = (&game).into();
        let owned: GameServerEntry = game.into();
        for entry in [by_ref, owned] {
            assert_eq!(entry.name, "chess");
            assert_eq!(entry.uri, "ws://game");
            assert_eq!(entry.rooms, 3);
            assert_eq!(entry.max_rooms, None);
            assert_eq!(entry.clients, 7);
        }
    }

    #[test]
    fn serde_uses_kebab_case_names() {
        let json = serde_json::to_value(GameServer {
            id: "id".to_string(),
            last_seen: "now".to_string(),
            last_seen_sec: 1.5,
            info: info("server", vec![("chess", "ws://chess")]),
        }).unwrap();
        assert_eq!(json["last-seen"], "now");
        assert_eq!(json["last-seen-sec"], 1.5);
        assert_eq!(json["info"]["max-clients"], 20);
        assert_eq!(json["info"]["games"][0]["max-rooms"], 2);

        let query: ListQuery = serde_json::from_str(
            r#"{"include-dev":true,"include-fallback":false,"exclude-full":true}"#
        ).unwrap();
        assert_eq!(query.include_dev, Some(true));
        assert_eq!(query.include_fallback, Some(false));
        assert_eq!(query.exclude_full, Some(true));

        let json = serde_json::to_value(NewResponse {
            id: "id".to_string(),
            api_uri: "api".to_string(),
            game_uri: "game".to_string(),
        }).unwrap();
        assert_eq!(json["api-uri"], "api");
        assert_eq!(json["game-uri"], "game");
    }

    #[test]
    fn fast_token_add_response_from_db() {
        let response: FastTokenAddResponse = db::FastToken {
            id: Uuid::new_v4(),
            token: "ABCD".to_string(),
            server_id: Uuid::new_v4(),
            game: "game".to_string(),
            lobby: "lobby".to_string(),
            created_at: now(),
            updated_at: None,
        }.into();
        assert_eq!(response.token, "ABCD");
    }

    #[test]
    fn random_fast_token_uses_alphabet() {
        for size in [4, 5] {
            let token = random_fast_token(size);
            assert_eq!(token.len(), size);
            assert!(token.bytes().all(|c| FAST_TOKEN_ALPHABET.contains(&c)), "{}", token);
        }
    }

    #[test]
    fn fast_token_size_grows_above_five_percent_usage() {
        // 36^4 = 1_679_616 possible tokens, 5% of them are 83_980.8
        assert_eq!(fast_token_size(-1), 4);
        assert_eq!(fast_token_size(0), 4);
        assert_eq!(fast_token_size(83_980), 4);
        assert_eq!(fast_token_size(83_981), 5);
        // 36^5 = 60_466_176, 5% are 3_023_308.8
        assert_eq!(fast_token_size(3_023_308), 5);
        assert_eq!(fast_token_size(3_023_309), 6);
        assert_eq!(fast_token_size(i64::MAX), 14);
    }

    #[test]
    fn fast_token_alphabet_is_complete() {
        let expected: Vec<u8> = (b'A'..=b'Z').chain(b'0'..=b'9').collect();
        assert_eq!(FAST_TOKEN_ALPHABET, expected.as_slice());
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn save_creates_and_replaces_server() {
        init_db();
        let token = unique("save");
        let mut server = GameServer {
            id: String::new(),
            last_seen: String::new(),
            last_seen_sec: 99.0,
            info: info("first", vec![("chess", "ws://chess"), ("go", "ws://go")]),
        };
        server.save(&token).unwrap();
        assert_eq!(server.last_seen_sec, 0.0);
        let first_id = server.id.clone();
        let stored = db::Server::find_by_token(&token).unwrap();
        assert_eq!(simple(stored.id), first_id);
        assert_eq!(stored.updated_at, None);

        // saving again with the same token replaces the info and games
        server.info = info("second", vec![("chess", "ws://chess2")]);
        server.save(&token).unwrap();
        assert_eq!(server.id, first_id);

        let stored = db::Server::find_by_token(&token).unwrap();
        assert!(stored.updated_at.is_some());
        let loaded: GameServer = stored.try_into().unwrap();
        assert_eq!(loaded.id, first_id);
        assert_eq!(loaded.info.name, "second");
        assert_eq!(loaded.info.games.len(), 1);
        assert_eq!(loaded.info.games[0].uri, "ws://chess2");
        assert!(loaded.last_seen_sec < 60.0);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn concurrent_saves_keep_a_single_info() {
        init_db();
        const THREADS: usize = 4;
        const ROUNDS: usize = 25;
        let token = unique("concurrent");
        let barrier = std::sync::Barrier::new(THREADS);

        // the first round also races for creating the server entry
        let results: Vec<Result<(), ApiError>> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..THREADS).map(|thread| {
                let (token, barrier) = (&token, &barrier);
                scope.spawn(move || (0..ROUNDS).map(|round| {
                    let mut server = GameServer {
                        id: String::new(),
                        last_seen: String::new(),
                        last_seen_sec: 0.0,
                        info: info(&format!("{}-{}", thread, round), vec![("chess", "ws://chess")]),
                    };
                    barrier.wait();
                    server.save(token)
                }).collect::<Vec<_>>())
            }).collect();
            threads.into_iter().flat_map(|x| x.join().unwrap()).collect()
        });
        // checked after all threads are done, a panic inside of them would block the others
        for result in results {
            result.unwrap();
        }

        let server = db::Server::find_by_token(&token).unwrap();
        let infos: Vec<_> = db::ServerInfo::find_all().unwrap()
            .into_iter()
            .filter(|x| x.server_id == server.id)
            .collect();
        assert_eq!(infos.len(), 1);
        assert_eq!(db::ServerGame::find_by_info(infos[0].id).unwrap().len(), 1);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn save_recovers_server_without_info() {
        init_db();
        let stored = new_server();
        let mut server = GameServer {
            id: String::new(),
            last_seen: String::new(),
            last_seen_sec: 0.0,
            info: info("recovered", vec![]),
        };
        server.save(&stored.token).unwrap();
        assert_eq!(server.id, simple(stored.id));
        assert_eq!(db::ServerInfo::find_by_server(stored.id).unwrap().name, "recovered");
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn game_server_from_server_and_info() {
        init_db();
        let server = new_server();
        let db_info = new_info(server.id, true, false, true);
        new_game(db_info.id, "chess");

        let loaded: GameServer = (server, db_info).try_into().unwrap();
        assert!(loaded.info.developer);
        assert!(loaded.info.full);
        assert_eq!(loaded.info.max_clients, Some(10));
        assert_eq!(loaded.info.games[0].name, "chess");
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn game_server_without_info_fails() {
        init_db();
        let result: Result<GameServer, _> = new_server().try_into();
        assert_eq!(result.err().unwrap().status_code, 404);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn fast_token_create_and_fetch() {
        init_db();
        let server = new_server();
        let db_info = new_info(server.id, false, false, false);
        new_game(db_info.id, "chess");

        let request = |game: &str| FastTokenAddRequest {
            game: game.to_string(),
            lobby: "lobby-1".to_string(),
        };

        let token: db::FastToken = (server.id, request("chess")).try_into().unwrap();
        assert!(token.token.len() >= MIN_FAST_TOKEN_SIZE);
        let fetched: FastTokenFetchResponse = token.try_into().unwrap();
        assert_eq!(fetched.server, simple(server.id));
        assert_eq!(fetched.game, "chess");
        assert_eq!(fetched.lobby, "lobby-1");
        assert_eq!(fetched.api_uri, "http://api.example");
        assert_eq!(fetched.game_uri.as_deref(), Some("http://game.example"));

        // a game the server doesn't host has no game uri
        let token: db::FastToken = (server.id, request("go")).try_into().unwrap();
        let fetched: FastTokenFetchResponse = token.try_into().unwrap();
        assert_eq!(fetched.game, "go");
        assert_eq!(fetched.game_uri, None);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn cleanup_deletes_only_tokens_past_their_lifetime() {
        init_db();
        let server = new_server();
        let token = |age: i64| db::FastToken::create(db::FastToken {
            id: Uuid::new_v4(),
            token: unique("fast"),
            server_id: server.id,
            game: "game".to_string(),
            lobby: "lobby".to_string(),
            created_at: minutes_ago(age),
            updated_at: None,
        }).unwrap();
        let valid = token(10);
        let blocked = token(FAST_TOKEN_VALID_MINUTES + 10);
        let expired = token(FAST_TOKEN_LIFETIME_MINUTES + 1);

        // a blocked token can't be fetched anymore ...
        assert!(db::FastToken::find_by_token_checked(&valid.token, fast_token_valid_since()).is_ok());
        assert!(db::FastToken::find_by_token_checked(&blocked.token, fast_token_valid_since()).is_err());

        // ... but it stays in the database until its lifetime is over
        assert!(cleanup_fast_tokens().unwrap() >= 1);
        assert!(db::FastToken::find_by_id(valid.id).is_ok());
        assert!(db::FastToken::find_by_id(blocked.id).is_ok());
        assert!(db::FastToken::find_by_id(expired.id).is_err());
    }
}
