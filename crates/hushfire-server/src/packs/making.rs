//! Makes packs for people who fill in a form instead of writing one
//! ([ADR 0104](../../../../docs/adr/0104-the-role-maker.md)). What's made is sent back and not kept: it's checked and
//! added like any other pack.

use axum::Json;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use hushfire_maker::{Base, MakeError, Recipe, bases, make};
use hushfire_packs::write_zip;

use crate::account::session::CurrentSession;
use crate::account::{AccountError, unavailable};

/// `GET /api/packs/make`: the games new roles can be added to.
pub(crate) async fn starts() -> Json<Vec<Base>> {
    Json(bases())
}

/// `POST /api/packs/make`: the zip of a pack made from a recipe, for whoever is signed in. If it can't be made, says
/// which part of the recipe is why.
pub(crate) async fn made(
    _: CurrentSession,
    Json(recipe): Json<Recipe>,
) -> Result<Response, AccountError> {
    match make(&recipe) {
        Ok(files) => {
            let zip = write_zip(&files).map_err(unavailable)?;
            Ok(([(CONTENT_TYPE, "application/zip")], zip).into_response())
        }
        Err(MakeError::Recipe(problem)) => {
            Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(problem)).into_response())
        }
        Err(error @ MakeError::Base(_)) => Err(unavailable(error)),
    }
}
