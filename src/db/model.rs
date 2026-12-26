use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use diesel::prelude::*;
use crate::api_error::ApiError;
use crate::schema::{server, server_game, server_info, fast_token};

#[derive(Serialize, Deserialize, AsChangeset, Queryable, Insertable)]
#[diesel(table_name = server)]
pub struct Server {
    pub id: Uuid,
    pub last_seen: NaiveDateTime,
    pub token: String,
    pub created_at: NaiveDateTime,
    pub updated_at: Option<NaiveDateTime>,
}

impl Server {
    pub fn find_all() -> Result<Vec<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let servers = server::table
            .load::<Server>(&mut conn)?;

        Ok(servers)
    }

    pub fn find_by_filter(
        include_dev: bool, 
        include_fallback: bool, 
        exclude_full: bool
    ) -> Result<Vec<(Self, ServerInfo)>, ApiError> {
        let mut conn = crate::db::connection()?;

        let mut result = server::table
            .inner_join(server_info::table)
            .into_boxed();
        
        if !include_dev {
            result = result
                .filter(server_info::developer.eq(false));
        }
        if !include_fallback {
            result = result
                .filter(server_info::fallback.eq(false));
        }
        if exclude_full {
            result = result
                .filter(server_info::full.eq(false));
        }

        let result = result.load::<(Self, ServerInfo)>(&mut conn)?;

        Ok(result)
    }

    pub fn find_by_id(id: Uuid) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let server = server::table
            .filter(server::id.eq(id))
            .first(&mut conn)?;
        
        Ok(server)
    }

    pub fn find_by_token(token: &str) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let server = server::table
            .filter(server::token.eq(token))
            .first(&mut conn)?;
        
        Ok(server)
    }

    pub fn create(server: Server) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let server = diesel::insert_into(server::table)
            .values(server)
            .get_result(&mut conn)?;
        
        Ok(server)
    }

    /// Creates the server or, if its token is already known, refreshes the existing entry. The
    /// info and games of the server are replaced with the given ones.
    ///
    /// Everything happens in a single transaction. The upsert locks the server row, so concurrent
    /// calls for the same token are executed one after another.
    pub fn save_with_info(
        server: Server,
        mut info: ServerInfo,
        mut games: Vec<ServerGame>
    ) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        conn.transaction(|conn| {
            let now = server.last_seen;
            let server: Server = diesel::insert_into(server::table)
                .values(server)
                .on_conflict(server::token)
                .do_update()
                .set((
                    server::last_seen.eq(now),
                    server::updated_at.eq(Some(now)),
                ))
                .get_result(conn)?;

            let old_infos = server_info::table
                .filter(server_info::server_id.eq(server.id))
                .select(server_info::id);
            diesel::delete(
                server_game::table
                    .filter(server_game::game_info_id.eq_any(old_infos))
            ).execute(conn)?;
            diesel::delete(
                server_info::table
                    .filter(server_info::server_id.eq(server.id))
            ).execute(conn)?;

            info.server_id = server.id;
            for game in &mut games {
                game.game_info_id = info.id;
            }
            diesel::insert_into(server_info::table)
                .values(info)
                .execute(conn)?;
            diesel::insert_into(server_game::table)
                .values(games)
                .execute(conn)?;

            Ok(server)
        })
    }

    pub fn update(server: Server) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let server = diesel::update(server::table)
            .filter(server::id.eq(server.id))
            .set(server)
            .get_result(&mut conn)?;
        
        Ok(server)
    }

    pub fn delete(id: Uuid) -> Result<usize, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::delete(
            server::table
                .filter(server::id.eq(id))
        ).execute(&mut conn)?;

        Ok(res)
    }
}

#[derive(Serialize, Deserialize, AsChangeset, Queryable, Insertable)]
#[diesel(table_name = server_info)]
pub struct ServerInfo {
    pub id: Uuid,
    pub name: String,
    pub uri: String,
    pub developer: bool,
    pub fallback: bool,
    pub full: bool,
    pub maintenance: bool,
    pub max_clients: Option<i32>,
    pub server_id: Uuid,
    pub created_at: NaiveDateTime,
    pub updated_at: Option<NaiveDateTime>,
}

impl ServerInfo {
    pub fn find_all() -> Result<Vec<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let infos = server_info::table
            .load::<ServerInfo>(&mut conn)?;
        
        Ok(infos)
    }

    pub fn find_by_server(server_id: Uuid) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let info = server_info::table
            .filter(server_info::server_id.eq(server_id))
            .first(&mut conn)?;

        Ok(info)
    }

    pub fn find_by_filter(
        incl_developer: bool, 
        incl_fallback: bool, 
        excl_full: bool
    ) -> Result<Vec<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let mut infos = server_info::table
            .into_boxed();
        if !incl_developer {
            infos = infos.filter(server_info::developer.eq(false));
        }
        if !incl_fallback {
            infos = infos.filter(server_info::fallback.eq(false));
        }
        if excl_full {
            infos = infos.filter(server_info::full.eq(false));
        }

        let infos = infos.load::<ServerInfo>(&mut conn)?;

        Ok(infos)
    }

    pub fn create(value: Self) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::insert_into(server_info::table)
            .values(value)
            .get_result(&mut conn)?;
        
        Ok(res)
    }

    pub fn update(value: Self) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::update(server_info::table)
            .filter(server_info::id.eq(value.id))
            .set(value)
            .get_result(&mut conn)?;
        
        Ok(res)
    }

    pub fn delete(id: Uuid) -> Result<usize, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::delete(
            server_info::table
                .filter(server_info::id.eq(id))
        ).execute(&mut conn)?;

        Ok(res)
    }
}

#[derive(Serialize, Deserialize, AsChangeset, Queryable, Insertable)]
#[diesel(table_name = server_game)]
pub struct ServerGame {
    pub id: Uuid,
    pub name: String,
    pub uri: String,
    pub rooms: i32,
    pub max_rooms: Option<i32>,
    pub clients: i32,
    pub game_info_id: Uuid,
    pub created_at: NaiveDateTime,
    pub updated_at: Option<NaiveDateTime>,
}

impl ServerGame {
    pub fn find_all() -> Result<Vec<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let servers = server_game::table
            .load::<ServerGame>(&mut conn)?;

        Ok(servers)
    }

    pub fn find_by_id(id: Uuid) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let game = server_game::table
            .filter(server_game::id.eq(id))
            .first(&mut conn)?;
        
        Ok(game)
    }

    pub fn find_by_info(server_info_id: Uuid) -> Result<Vec<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let games = server_game::table
            .filter(server_game::game_info_id.eq(server_info_id))
            .load::<ServerGame>(&mut conn)?;
        
        Ok(games)
    }

    pub fn create(game: Self) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let server = diesel::insert_into(server_game::table)
            .values(game)
            .get_result(&mut conn)?;

        Ok(server)
    }

    pub fn update(game: Self) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let game = diesel::update(server_game::table)
            .filter(server_game::id.eq(game.id))
            .set(game)
            .get_result(&mut conn)?;

        Ok(game)
    }

    pub fn delete(id: Uuid) -> Result<usize, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::delete(
            server_game::table
                .filter(server_game::id.eq(id))
        ).execute(&mut conn)?;

        Ok(res)
    }

    pub fn delete_by_info(game_info_id: Uuid) -> Result<usize, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::delete(
            server_game::table
                .filter(server_game::game_info_id.eq(game_info_id))
        ).execute(&mut conn)?;

        Ok(res)
    }
}

#[derive(Serialize, Deserialize, AsChangeset, Queryable, Insertable)]
#[diesel(table_name = fast_token)]
pub struct FastToken {
    pub id: Uuid,
    pub token: String,
    pub server_id: Uuid,
    pub game: String,
    pub lobby: String,
    pub created_at: NaiveDateTime,
    pub updated_at: Option<NaiveDateTime>,
}

impl FastToken {
    pub fn find_all() -> Result<Vec<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = fast_token::table
            .load::<FastToken>(&mut conn)?;
        
        Ok(result)
    }

    pub fn find_by_id(id: Uuid) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = fast_token::table
            .filter(fast_token::id.eq(id))
            .first(&mut conn)?;

        Ok(result)
    }
    
    pub fn find_by_token(token: &String) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;
        
        let result = fast_token::table
        .filter(fast_token::token.eq(token))
        .first(&mut conn)?;
        
        Ok(result)
    }
    
    pub fn find_by_token_checked(token: &String, limit: NaiveDateTime) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = fast_token::table
            .filter(fast_token::token.eq(token))
            .filter(fast_token::created_at.gt(limit))
            .first(&mut conn)?;

        Ok(result)
    }
    
    /// Inserts the entry unless its token is already in the table. Returns `None` in that case.
    pub fn try_create(entry: Self) -> Result<Option<Self>, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = diesel::insert_into(fast_token::table)
            .values(entry)
            .on_conflict(fast_token::token)
            .do_nothing()
            .get_result(&mut conn)
            .optional()?;

        Ok(result)
    }

    pub fn count() -> Result<i64, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = fast_token::table
            .count()
            .get_result(&mut conn)?;

        Ok(result)
    }

    /// Deletes all tokens created before `limit`.
    pub fn delete_created_before(limit: NaiveDateTime) -> Result<usize, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::delete(
            fast_token::table
                .filter(fast_token::created_at.lt(limit))
        ).execute(&mut conn)?;

        Ok(res)
    }

    pub fn create(entry: Self) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = diesel::insert_into(fast_token::table)
            .values(entry)
            .get_result(&mut conn)?;
        
        Ok(result)
    }

    pub fn update(entry: Self) -> Result<Self, ApiError> {
        let mut conn = crate::db::connection()?;

        let result = diesel::update(fast_token::table)
            .filter(fast_token::id.eq(entry.id))
            .set(entry)
            .get_result(&mut conn)?;

        Ok(result)
    }

    pub fn delete(id: Uuid) -> Result<usize, ApiError> {
        let mut conn = crate::db::connection()?;

        let res = diesel::delete(
            fast_token::table
                .filter(fast_token::id.eq(id))
        ).execute(&mut conn)?;

        Ok(res)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::{init_db, unique};

    pub(crate) fn now() -> NaiveDateTime {
        chrono::Utc::now().naive_utc()
    }

    pub(crate) fn new_server() -> Server {
        Server::create(Server {
            id: Uuid::new_v4(),
            last_seen: now(),
            token: unique("token"),
            created_at: now(),
            updated_at: None,
        }).unwrap()
    }

    pub(crate) fn new_info(server_id: Uuid, developer: bool, fallback: bool, full: bool) -> ServerInfo {
        ServerInfo::create(ServerInfo {
            id: Uuid::new_v4(),
            name: unique("info"),
            uri: "http://api.example".to_string(),
            developer,
            fallback,
            full,
            maintenance: false,
            max_clients: Some(10),
            server_id,
            created_at: now(),
            updated_at: None,
        }).unwrap()
    }

    pub(crate) fn new_game(game_info_id: Uuid, name: &str) -> ServerGame {
        ServerGame::create(ServerGame {
            id: Uuid::new_v4(),
            name: name.to_string(),
            uri: "http://game.example".to_string(),
            rooms: 1,
            max_rooms: Some(5),
            clients: 2,
            game_info_id,
            created_at: now(),
            updated_at: None,
        }).unwrap()
    }

    fn new_fast_token(server_id: Uuid, created_at: NaiveDateTime) -> FastToken {
        FastToken::create(FastToken {
            id: Uuid::new_v4(),
            token: unique("fast"),
            server_id,
            game: "game".to_string(),
            lobby: "lobby".to_string(),
            created_at,
            updated_at: None,
        }).unwrap()
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn server_crud() {
        init_db();
        let mut server = new_server();

        assert_eq!(Server::find_by_id(server.id).unwrap().token, server.token);
        assert_eq!(Server::find_by_token(&server.token).unwrap().id, server.id);
        assert!(Server::find_all().unwrap().iter().any(|x| x.id == server.id));

        let token = unique("updated");
        server.token = token.clone();
        let server = Server::update(server).unwrap();
        assert_eq!(Server::find_by_id(server.id).unwrap().token, token);

        assert_eq!(Server::delete(server.id).unwrap(), 1);
        assert_eq!(Server::find_by_id(server.id).err().unwrap().status_code, 404);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn server_find_by_filter() {
        init_db();
        let combinations = [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ];
        let ids: Vec<Uuid> = combinations.iter()
            .map(|&(dev, fallback, full)| {
                let server = new_server();
                new_info(server.id, dev, fallback, full);
                server.id
            })
            .collect();

        // returns which of the servers created above are found
        let found = |dev, fallback, excl_full| -> Vec<bool> {
            let result = Server::find_by_filter(dev, fallback, excl_full).unwrap();
            ids.iter()
                .map(|id| result.iter().any(|(s, i)| s.id == *id && i.server_id == *id))
                .collect()
        };

        assert_eq!(found(false, false, false), vec![true, false, false, true]);
        assert_eq!(found(true, true, false), vec![true, true, true, true]);
        assert_eq!(found(true, true, true), vec![true, true, true, false]);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn server_info_crud() {
        init_db();
        let server = new_server();
        let mut info = new_info(server.id, false, false, false);

        assert_eq!(ServerInfo::find_by_server(server.id).unwrap().id, info.id);
        assert!(ServerInfo::find_all().unwrap().iter().any(|x| x.id == info.id));

        info.name = "renamed".to_string();
        let info = ServerInfo::update(info).unwrap();
        assert_eq!(ServerInfo::find_by_server(server.id).unwrap().name, "renamed");

        assert_eq!(ServerInfo::delete(info.id).unwrap(), 1);
        assert!(ServerInfo::find_by_server(server.id).is_err());
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn server_has_only_one_info() {
        init_db();
        let info = new_info(new_server().id, false, false, false);
        let duplicate = ServerInfo { id: Uuid::new_v4(), ..info };
        assert_eq!(ServerInfo::create(duplicate).err().unwrap().status_code, 409);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn server_info_find_by_filter() {
        init_db();
        let combinations = [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ];
        let ids: Vec<Uuid> = combinations.iter()
            .map(|&(dev, fallback, full)| new_info(new_server().id, dev, fallback, full).id)
            .collect();

        let found = |dev, fallback, excl_full| -> Vec<bool> {
            let result = ServerInfo::find_by_filter(dev, fallback, excl_full).unwrap();
            ids.iter().map(|id| result.iter().any(|x| x.id == *id)).collect()
        };

        assert_eq!(found(false, false, false), vec![true, false, false, true]);
        assert_eq!(found(true, true, false), vec![true, true, true, true]);
        assert_eq!(found(true, true, true), vec![true, true, true, false]);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn server_game_crud() {
        init_db();
        let server = new_server();
        let info = new_info(server.id, false, false, false);
        let mut game = new_game(info.id, "chess");
        let other = new_game(info.id, "go");

        assert_eq!(ServerGame::find_by_id(game.id).unwrap().name, "chess");
        assert_eq!(ServerGame::find_by_info(info.id).unwrap().len(), 2);
        assert!(ServerGame::find_all().unwrap().iter().any(|x| x.id == game.id));

        game.clients = 42;
        let game = ServerGame::update(game).unwrap();
        assert_eq!(ServerGame::find_by_id(game.id).unwrap().clients, 42);

        assert_eq!(ServerGame::delete(other.id).unwrap(), 1);
        assert_eq!(ServerGame::delete_by_info(info.id).unwrap(), 1);
        assert!(ServerGame::find_by_info(info.id).unwrap().is_empty());
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn fast_token_crud() {
        init_db();
        let server = new_server();
        let mut token = new_fast_token(server.id, now());
        let old = new_fast_token(server.id, now() - chrono::Duration::minutes(30));
        let limit = now() - chrono::Duration::minutes(20);

        assert_eq!(FastToken::find_by_id(token.id).unwrap().token, token.token);
        assert_eq!(FastToken::find_by_token(&token.token).unwrap().id, token.id);
        assert!(FastToken::find_all().unwrap().iter().any(|x| x.id == token.id));
        assert_eq!(FastToken::find_by_token_checked(&token.token, limit).unwrap().id, token.id);
        assert!(FastToken::find_by_token(&old.token).is_ok());
        assert!(FastToken::find_by_token_checked(&old.token, limit).is_err());

        token.lobby = "other".to_string();
        let token = FastToken::update(token).unwrap();
        assert_eq!(FastToken::find_by_id(token.id).unwrap().lobby, "other");

        assert_eq!(FastToken::delete(token.id).unwrap(), 1);
        assert!(FastToken::find_by_id(token.id).is_err());
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn fast_token_try_create_skips_existing_tokens() {
        init_db();
        let server = new_server();
        let existing = new_fast_token(server.id, now());
        let count = FastToken::count().unwrap();
        assert!(count >= 1);

        let entry = |token: String| FastToken {
            id: Uuid::new_v4(),
            token,
            server_id: server.id,
            game: "game".to_string(),
            lobby: "lobby".to_string(),
            created_at: now(),
            updated_at: None,
        };
        assert!(FastToken::try_create(entry(existing.token.clone())).unwrap().is_none());
        let created = FastToken::try_create(entry(unique("fast"))).unwrap().unwrap();
        assert_eq!(FastToken::find_by_id(created.id).unwrap().token, created.token);
    }

    #[test]
    #[ignore = "requires DATABASE_URL"]
    fn fast_token_delete_created_before() {
        init_db();
        let server = new_server();
        let recent = new_fast_token(server.id, now() - chrono::Duration::minutes(30));
        let expired = new_fast_token(server.id, now() - chrono::Duration::minutes(61));

        assert!(FastToken::delete_created_before(now() - chrono::Duration::minutes(60)).unwrap() >= 1);
        assert!(FastToken::find_by_id(recent.id).is_ok());
        assert!(FastToken::find_by_id(expired.id).is_err());
    }
}
