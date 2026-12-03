// #[macro_use]
// extern crate log;

use std::convert::TryInto;

use actix_web::{get, post, web, HttpRequest, HttpResponse, Responder};
use actix_files::NamedFile;
use serde_json::json;
use uuid::Uuid;
use super::model::*;

fn get_header(req: &HttpRequest, name: &str) -> Option<String> {
    Some(req.headers()
        .get(name)?
        .to_str()
        .ok()?
        .to_string()
    )
}

#[get("/")]
async fn redirect() -> impl Responder {
    HttpResponse::TemporaryRedirect()
        .append_header((actix_web::http::header::LOCATION, "/v1"))
        .finish()
}

#[get("/v1")]
async fn index() -> actix_web::Result<NamedFile> {
    // let file = NamedFile::open("./open-api-v1.yml")
    let file = NamedFile::open("./doc.html")
        .map_err(|x| {
            warn!("{}", x);
            actix_web::error::ErrorNotImplemented(x)
        });
    file.map(|x|
        x.set_content_disposition(actix_web::http::header::ContentDisposition {
            disposition: actix_web::http::header::DispositionType::Inline,
            parameters: vec![],
        })
        .set_content_type(mime::TEXT_HTML_UTF_8)
    )
}

#[get("/v1.yml")]
async fn index_yml() -> actix_web::Result<NamedFile> {
    // let file = NamedFile::open("./open-api-v1.yml")
    let file = NamedFile::open("./open-api-v1.yml")
        .map_err(|x| {
            warn!("{}", x);
            actix_web::error::ErrorNotImplemented(x)
        });
    file.map(|x|
        x.set_content_disposition(actix_web::http::header::ContentDisposition {
            disposition: actix_web::http::header::DispositionType::Inline,
            parameters: vec![],
        })
        .set_content_type(mime::TEXT_PLAIN_UTF_8)
    )
}

#[get("/v1.json")]
async fn index_json() -> actix_web::Result<NamedFile> {
    // let file = NamedFile::open("./open-api-v1.yml")
    let file = NamedFile::open("./open-api-v1.json")
        .map_err(|x| {
            warn!("{}", x);
            actix_web::error::ErrorNotImplemented(x)
        });
    file.map(|x|
        x.set_content_disposition(actix_web::http::header::ContentDisposition {
            disposition: actix_web::http::header::DispositionType::Inline,
            parameters: vec![],
        })
        .set_content_type(mime::APPLICATION_JSON)
    )
}

#[post("/v1/update")]
async fn update(req: HttpRequest, request: web::Json<GameServerInfo>) -> impl Responder {
    let token = match get_header(&req, "token") {
        Some(token) => token,
        None => return HttpResponse::Forbidden().finish(),
    };
    if !crate::tokens::has_token(token.as_str()) {
        return HttpResponse::Forbidden().finish();
    }
    let mut server = GameServer {
        id:  "".to_string(),
        info: request.into_inner(),
        last_seen: "".to_string(),
        last_seen_sec: 0.0,
    };
    match server.save(&token.as_str()) {
        Ok(()) =>
            HttpResponse::Ok().json(UpdateResponse {
                id: server.id,
            }),
        Err(err) =>
            HttpResponse::InternalServerError().json(json!({
                "error": err,
            })),
    }
    
}

#[get("/v1/list")]
async fn list(query: web::Query<ListQuery>) -> impl Responder {
    let mut result = Vec::new();
    for entry in match crate::db::model::Server::find_by_filter(
        query.include_dev.unwrap_or(false),
        query.include_fallback.unwrap_or(false),
        query.exclude_full.unwrap_or(false)
    ) {
        Ok(x) => x,
        Err(e) => {
            return HttpResponse::InternalServerError().json(json!({
                "error": e,
            }));
        }
    } {
        result.push(match entry.try_into() {
            Ok(x) => x,
            Err(e) => {
                return HttpResponse::InternalServerError().json(json!({
                    "error": e,
                }));
            }
        });
    }

    HttpResponse::Ok().json(ListResponse(result))
}

#[get("/v1/info/{server_id}")]
async fn info(server_id: web::Path<String>) -> impl Responder {
    let id = match Uuid::parse_str(server_id.as_str()) {
        Ok(x) => x,
        Err(_) => {
            return HttpResponse::NotFound().finish();
        },
    };
    let info = match crate::db::model::Server::find_by_id(id) {
        Ok(x) => x,
        Err(_) => {
            return HttpResponse::NotFound().finish();
        },
    };
    let info: Result<GameServer, _> = info.try_into();
    match info {
        Ok(x) => HttpResponse::Ok().json(x),
        Err(e) => HttpResponse::InternalServerError().json(json!({
            "error": e,
        }))
    }
}

async fn find_server(game: &str, dev: bool, fallback: bool, ignore: &Vec<String>) -> Option<GameServer> {
    // search for entries
    for entry in match crate::db::model::Server
        ::find_by_filter(dev, fallback, true) 
    {
        Ok(x) => x,
        Err(_) => {
            return None;
        },
    }
    {
        let entry: GameServer = match entry.try_into() {
            Ok(x) => x,
            Err(_) => continue,
        };
        // check if server is ignored
        if let Ok(_) = ignore.binary_search(&entry.id) {
            continue;
        }
        // check if entry flags matches filter
        if entry.info.developer != dev 
            || entry.info.fallback != fallback
            || entry.info.maintenance
            || entry.info.full 
        {
            continue;
        }
        // check if server is online
        if entry.last_seen_sec >= 60.0 {
            continue;
        }
        // check if entry has game supported
        for game_entry in &entry.info.games {
            if game_entry.name == game {
                return Some(entry);
            }
        }
    }
    None
}

async fn find_server_for_request(request: &NewRequest) -> Option<GameServer> {
    let game = request.game.as_str();
    let developer = request.developer.unwrap_or(false);
    let fallback = request.fallback.unwrap_or(true);
    let empty = vec![];
    let ignore = match &request.ignore {
        Some(x) => x,
        None => &empty,
    };
    if developer {
        if let Some(result) = find_server(game, true, false, ignore).await {
            return Some(result);
        }
        if !fallback {
            return None;
        }
        if let Some(result) = find_server(game, true, true, ignore).await {
            return Some(result);
        }
    }

    if let Some(result) = find_server(game, false, false, ignore).await {
        return Some(result);
    }
    if !fallback {
        return None;
    }
    find_server(game, false, true, ignore).await
}

async fn new(mut request: NewRequest) -> impl Responder {
    if let Some(mut ignore) = request.ignore {
        ignore.sort();
        request = NewRequest {
            developer: request.developer,
            fallback: request.fallback,
            game: request.game,
            ignore: Some(ignore),
        };
    }
    match find_server_for_request(&request).await {
        Some(result) => {
            let game_name = &request.game;
            HttpResponse::Ok().json(NewResponse {
                id: result.id,
                api_uri: result.info.uri,
                game_uri: result.info.games.iter()
                    .filter_map(|game| {
                        if &game.name == game_name {
                            Some(game.uri.clone())
                        } else {
                            None
                        }
                    })
                    .next()
                    .unwrap(),
            })
        },
        None => HttpResponse::NotFound().finish(),
    }
}

#[get("/v1/new")]
async fn new_get(query: web::Query<NewRequest>) -> impl Responder {
    new(query.0).await
}

#[post("/v1/new")]
async fn new_post(request: web::Json<NewRequest>) -> impl Responder {
    new(request.0).await
}

#[post("/v1/token")]
async fn token_post(req: HttpRequest, request: web::Json<FastTokenAddRequest>) -> impl Responder {
    let token = match get_header(&req, "token") {
        Some(token) => token,
        None => return HttpResponse::Forbidden().finish(),
    };
    let server = match crate::db::model::Server::find_by_token(&token.as_str()) {
        Ok(x) => x,
        Err(_) => return HttpResponse::Forbidden().finish(),
    };
    let result: Result<crate::db::model::FastToken, _> = (server.id, request.into_inner()).try_into();
    match result {
        Ok(res) => HttpResponse::Ok().json(Into::<FastTokenAddResponse>::into(res)),
        Err(e) =>
            HttpResponse::InternalServerError().json(json!({
                "error": e,
            })),
    }
}

#[get("/v1/token/{token}")]
async fn token_get(token: web::Path<String>) -> impl Responder {let now = chrono::Utc::now();
    let limit = now.checked_sub_signed(
        chrono::Duration::minutes(20)
    )
        .expect("limit traveled back in time")
        .naive_utc();
    let result = crate::db::model::FastToken::find_by_token_checked(
        &token.into_inner().to_uppercase(), 
        limit
    );
    match result {
        Ok(x) => {
            let x: Result<FastTokenFetchResponse, _> = x.try_into();
            match x {
                Ok(x) => HttpResponse::Ok().json(x),
                Err(e) => HttpResponse::InternalServerError().json(json!({
                    "error": e,
                })),
            }
        },
        Err(_) => HttpResponse::NotFound().finish(),
    }
}

pub fn init_routes(cfg: &mut web::ServiceConfig) {
    cfg.service(redirect);
    cfg.service(index);
    cfg.service(index_yml);
    cfg.service(index_json);
    cfg.service(update);
    cfg.service(list);
    cfg.service(info);
    cfg.service(new_get);
    cfg.service(new_post);
    cfg.service(token_post);
    cfg.service(token_get);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::model::tests::{new_game, new_info, new_server};
    use crate::test_support::{init_db, init_env, unique, TEST_TOKEN};
    use actix_web::http::{header, StatusCode};
    use actix_web::{test, App};
    use serde_json::Value;

    macro_rules! app {
        () => {
            test::init_service(App::new().configure(init_routes)).await
        };
    }

    fn simple(id: Uuid) -> String {
        id.simple().to_string()
    }

    /// Creates an online server that hosts `game` and returns its id.
    fn host(game: &str, developer: bool, fallback: bool) -> Uuid {
        let server = new_server();
        let server_info = new_info(server.id, developer, fallback, false);
        new_game(server_info.id, "other-game");
        new_game(server_info.id, game);
        server.id
    }

    #[actix_web::test]
    async fn root_redirects_to_v1() {
        let app = app!();
        let res = test::call_service(&app, test::TestRequest::get().uri("/").to_request()).await;
        assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(res.headers().get(header::LOCATION).unwrap(), "/v1");
    }

    #[actix_web::test]
    async fn documentation_files() {
        let app = app!();
        // the yaml spec is in the repository root ...
        let res = test::call_service(&app, test::TestRequest::get().uri("/v1.yml").to_request()).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers().get(header::CONTENT_TYPE).unwrap(), "text/plain; charset=utf-8");
        // ... while the html and json files are only generated in the docker image
        for uri in ["/v1", "/v1.json"] {
            let res = test::call_service(&app, test::TestRequest::get().uri(uri).to_request()).await;
            assert_eq!(res.status(), StatusCode::NOT_IMPLEMENTED, "{}", uri);
        }
    }

    #[actix_web::test]
    async fn update_requires_valid_token() {
        init_env();
        let app = app!();
        let body = serde_json::json!({
            "name": "s", "uri": "u", "developer": false, "fallback": false,
            "full": false, "maintenance": false, "max-clients": null, "games": [],
        });
        let res = test::call_service(&app, test::TestRequest::post()
            .uri("/v1/update").set_json(&body).to_request()).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        let res = test::call_service(&app, test::TestRequest::post()
            .uri("/v1/update").insert_header(("token", "wrong")).set_json(&body).to_request()).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        let invalid_utf8 = header::HeaderValue::from_bytes(&[0xff]).unwrap();
        let res = test::call_service(&app, test::TestRequest::post()
            .uri("/v1/update").insert_header(("token", invalid_utf8)).set_json(&body).to_request()).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    #[actix_web::test]
    async fn info_with_invalid_id_is_404() {
        let app = app!();
        let res = test::call_service(&app, test::TestRequest::get()
            .uri("/v1/info/not-a-uuid").to_request()).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[actix_web::test]
    async fn token_post_requires_header() {
        let app = app!();
        let res = test::call_service(&app, test::TestRequest::post()
            .uri("/v1/token").set_json(serde_json::json!({ "game": "g", "lobby": "l" })).to_request()).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    #[actix_web::test]
    #[ignore = "requires DATABASE_URL"]
    async fn update_list_and_info() {
        init_db();
        let app = app!();
        let game = unique("game");
        let body = serde_json::json!({
            "name": "routes", "uri": "http://api", "developer": true, "fallback": false,
            "full": false, "maintenance": false, "max-clients": 4,
            "games": [{ "name": game, "uri": "ws://game", "rooms": 0, "max-rooms": null, "clients": 0 }],
        });
        let res: Value = test::call_and_read_body_json(&app, test::TestRequest::post()
            .uri("/v1/update").insert_header(("token", TEST_TOKEN)).set_json(&body).to_request()).await;
        let id = res["id"].as_str().unwrap().to_string();

        let listed = |servers: &Value| servers.as_array().unwrap().iter().any(|x| x["id"] == id);
        let servers: Value = test::call_and_read_body_json(&app, test::TestRequest::get()
            .uri("/v1/list").to_request()).await;
        assert!(!listed(&servers), "developer servers are hidden by default");
        let servers: Value = test::call_and_read_body_json(&app, test::TestRequest::get()
            .uri("/v1/list?include-dev=true").to_request()).await;
        assert!(listed(&servers));

        let details: Value = test::call_and_read_body_json(&app, test::TestRequest::get()
            .uri(&format!("/v1/info/{}", id)).to_request()).await;
        assert_eq!(details["info"]["name"], "routes");
        assert_eq!(details["info"]["games"][0]["name"], game.as_str());

        let res = test::call_service(&app, test::TestRequest::get()
            .uri(&format!("/v1/info/{}", Uuid::new_v4())).to_request()).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[actix_web::test]
    #[ignore = "requires DATABASE_URL"]
    async fn new_selects_server() {
        init_db();
        let app = app!();
        let game = unique("game");

        let get_new = |query: &str| test::TestRequest::get()
            .uri(&format!("/v1/new?game={}{}", game, query)).to_request();
        let post_new = |body: Value| test::TestRequest::post().uri("/v1/new").set_json(body).to_request();

        // nobody hosts the game yet
        let res = test::call_service(&app, get_new("")).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // only a fallback server, which can be disabled
        let fallback = host(&game, false, true);
        let res: Value = test::call_and_read_body_json(&app, get_new("")).await;
        assert_eq!(res["id"], simple(fallback));
        assert_eq!(res["api-uri"], "http://api.example");
        assert_eq!(res["game-uri"], "http://game.example");
        let res = test::call_service(&app, get_new("&fallback=false")).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // a normal server is preferred over the fallback
        let normal = host(&game, false, false);
        let res: Value = test::call_and_read_body_json(&app, get_new("")).await;
        assert_eq!(res["id"], simple(normal));

        // ignored servers are skipped
        let res: Value = test::call_and_read_body_json(&app, post_new(serde_json::json!({
            "game": game, "ignore": [simple(Uuid::new_v4()), simple(normal)],
        }))).await;
        assert_eq!(res["id"], simple(fallback));

        // developers fall back to normal servers, unless fallbacks are disabled
        let res: Value = test::call_and_read_body_json(&app, post_new(serde_json::json!({
            "game": game, "developer": true,
        }))).await;
        assert_eq!(res["id"], simple(normal));
        let res = test::call_service(&app, post_new(serde_json::json!({
            "game": game, "developer": true, "fallback": false,
        }))).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // developer fallback servers come before normal servers ...
        let dev_fallback = host(&game, true, true);
        let res: Value = test::call_and_read_body_json(&app, post_new(serde_json::json!({
            "game": game, "developer": true,
        }))).await;
        assert_eq!(res["id"], simple(dev_fallback));

        // ... and developer servers before everything else
        let dev = host(&game, true, false);
        let res: Value = test::call_and_read_body_json(&app, post_new(serde_json::json!({
            "game": game, "developer": true, "fallback": false,
        }))).await;
        assert_eq!(res["id"], simple(dev));
    }

    #[actix_web::test]
    #[ignore = "requires DATABASE_URL"]
    async fn new_skips_unavailable_servers() {
        init_db();
        let app = app!();
        let game = unique("game");

        // in maintenance
        let server = new_server();
        let mut server_info = new_info(server.id, false, false, false);
        server_info.maintenance = true;
        let server_info = crate::db::model::ServerInfo::update(server_info).unwrap();
        new_game(server_info.id, &game);

        // offline
        let mut offline = new_server();
        offline.last_seen = offline.last_seen - chrono::Duration::minutes(5);
        let offline = crate::db::model::Server::update(offline).unwrap();
        let server_info = new_info(offline.id, false, false, false);
        new_game(server_info.id, &game);

        let res = test::call_service(&app, test::TestRequest::get()
            .uri(&format!("/v1/new?game={}", game)).to_request()).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[actix_web::test]
    #[ignore = "requires DATABASE_URL"]
    async fn fast_tokens() {
        init_db();
        let app = app!();
        let server = new_server();
        let server_info = new_info(server.id, false, false, false);
        new_game(server_info.id, "chess");

        let body = serde_json::json!({ "game": "chess", "lobby": "lobby-1" });
        let res = test::call_service(&app, test::TestRequest::post()
            .uri("/v1/token").insert_header(("token", "unknown")).set_json(&body).to_request()).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        let res: Value = test::call_and_read_body_json(&app, test::TestRequest::post()
            .uri("/v1/token").insert_header(("token", server.token.as_str())).set_json(&body).to_request()).await;
        let token = res["token"].as_str().unwrap().to_string();

        // tokens are case insensitive
        let res: Value = test::call_and_read_body_json(&app, test::TestRequest::get()
            .uri(&format!("/v1/token/{}", token.to_lowercase())).to_request()).await;
        assert_eq!(res["server"], simple(server.id));
        assert_eq!(res["lobby"], "lobby-1");
        assert_eq!(res["game-uri"], "http://game.example");

        let res = test::call_service(&app, test::TestRequest::get()
            .uri("/v1/token/unknown").to_request()).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }
}
