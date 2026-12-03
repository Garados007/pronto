use actix_web::http::StatusCode;
use actix_web::{HttpResponse, ResponseError};
use diesel::result::Error as DieselError;
use serde::{Serialize, Deserialize};
use serde_json::json;
use std::fmt;

#[derive(Debug, Serialize, Deserialize)]
pub struct ApiError {
    pub status_code: u16,
    pub message: String,
}

impl ApiError {
    pub fn new(status_code: u16, message: String) -> ApiError {
        ApiError { status_code, message }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.message.as_str())
    }
}

impl From<DieselError> for ApiError {
    fn from(error: DieselError) -> ApiError {
        match error {
            DieselError::DatabaseError(_, err) => ApiError::new(409, err.message().to_string()),
            DieselError::NotFound => ApiError::new(404, "Record not found".to_string()),
            err => ApiError::new(500, format!("Diesel error: {}", err)),
        }
    }
}

impl ResponseError for ApiError {
    fn error_response(&self) -> HttpResponse {
        let status_code = match StatusCode::from_u16(self.status_code) {
            Ok(status_code) => status_code,
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };

        let message = match status_code.as_u16() < 500 {
            true => self.message.clone(),
            false => {
                error!("{}", self.message);
                "Internal server error".to_string()
            },
        };

        HttpResponse::build(status_code)
            .json(json!({ "message": message }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::body::MessageBody;
    use diesel::result::DatabaseErrorKind;

    fn body_json(response: HttpResponse) -> serde_json::Value {
        let bytes = response.into_body().try_into_bytes().expect("body is not in memory");
        serde_json::from_slice(&bytes).expect("body is not json")
    }

    #[test]
    fn display_shows_message() {
        assert_eq!(ApiError::new(400, "bad".to_string()).to_string(), "bad");
    }

    #[test]
    fn diesel_not_found_is_404() {
        let err: ApiError = DieselError::NotFound.into();
        assert_eq!(err.status_code, 404);
        assert_eq!(err.message, "Record not found");
    }

    #[test]
    fn diesel_database_error_is_409() {
        let err: ApiError = DieselError::DatabaseError(
            DatabaseErrorKind::UniqueViolation,
            Box::new("duplicate key".to_string()),
        ).into();
        assert_eq!(err.status_code, 409);
        assert_eq!(err.message, "duplicate key");
    }

    #[test]
    fn other_diesel_errors_are_500() {
        let err: ApiError = DieselError::RollbackTransaction.into();
        assert_eq!(err.status_code, 500);
        assert!(err.message.starts_with("Diesel error: "));
    }

    #[test]
    fn client_errors_keep_their_message() {
        let response = ApiError::new(404, "missing".to_string()).error_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(body_json(response)["message"], "missing");
    }

    #[test]
    fn server_errors_hide_their_message() {
        let response = ApiError::new(503, "db is down".to_string()).error_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body_json(response)["message"], "Internal server error");
    }

    #[test]
    fn invalid_status_code_becomes_500() {
        let response = ApiError::new(1000, "weird".to_string()).error_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_json(response)["message"], "Internal server error");
    }
}
