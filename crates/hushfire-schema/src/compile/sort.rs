//! Sorting a pack's files by what they hold.

use hushfire_engine::id::Name;
use hushfire_engine::language::script;

use crate::diagnostic::Problem;
use crate::pack::{ArtName, Language, RoleId, SetupId};

use super::{DataFile, Limits, Sorted, data_stem, is_note};

/// Puts one file where it belongs, or says why it can't be.
pub(super) fn sort_file<'a>(
    path: &'a str,
    bytes: &'a [u8],
    limits: &Limits,
    sorted: &mut Sorted<'a>,
) -> Result<(), Problem> {
    let segments: Vec<&str> = path.split('/').collect();
    let bad_path = path.is_empty()
        || path.contains('\\')
        || segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == "..");
    if bad_path {
        return Err(Problem::BadPath);
    }
    // Files such as `.DS_Store` and `__MACOSX/` that archivers and systems add.
    if segments
        .iter()
        .any(|s| s.starts_with('.') || *s == "__MACOSX")
    {
        return Ok(());
    }

    let is_art = segments.first() == Some(&"art");
    let limit = if is_art {
        limits.max_art_bytes
    } else {
        limits.max_text_bytes
    };
    if bytes.len() > limit {
        return Err(Problem::FileTooLarge {
            size: bytes.len(),
            limit,
        });
    }
    if is_art {
        let ["art", file] = segments.as_slice() else {
            return Err(Problem::UnexpectedFile);
        };
        let name = ArtName::new(*file).map_err(Problem::Field)?;
        sorted.art.insert(name, (path, bytes));
        return Ok(());
    }

    let text = std::str::from_utf8(bytes).map_err(|_| Problem::NotUtf8)?;
    match segments.as_slice() {
        ["pack.yaml" | "pack.yml" | "pack.json"] => {
            if sorted.manifest.is_some() {
                return Err(Problem::DuplicateDefinition {
                    kind: "pack",
                    id: "pack.yaml".to_owned(),
                });
            }
            sorted.manifest = Some((path, text));
        }
        [file] if is_note(file) => {}
        ["roles", file] => {
            let id = data_stem(file)
                .and_then(|s| RoleId::new(s).ok())
                .ok_or(Problem::BadFileName)?;
            sorted.roles.push(DataFile { path, text, id });
        }
        ["setups", file] => {
            let id = data_stem(file)
                .and_then(|s| SetupId::new(s).ok())
                .ok_or(Problem::BadFileName)?;
            sorted.setups.push(DataFile { path, text, id });
        }
        ["rules", file] => {
            let id = data_stem(file)
                .and_then(|s| Name::new(s).ok())
                .ok_or(Problem::BadFileName)?;
            sorted.rules.push(DataFile { path, text, id });
        }
        ["modifiers", file] => {
            let id = data_stem(file)
                .and_then(|s| Name::new(s).ok())
                .ok_or(Problem::BadFileName)?;
            sorted.modifiers.push(DataFile { path, text, id });
        }
        ["i18n", file] => {
            let id = file
                .strip_suffix(".ftl")
                .and_then(|s| Language::new(s).ok())
                .ok_or(Problem::BadTranslationName)?;
            sorted.translations.push(DataFile { path, text, id });
        }
        ["scripts", file] if script::AVAILABLE => {
            let id = file
                .strip_suffix(".rhai")
                .and_then(|s| Name::new(s).ok())
                .ok_or(Problem::BadScriptName)?;
            sorted.scripts.push(DataFile { path, text, id });
        }
        ["scripts", ..] if !script::AVAILABLE => return Err(Problem::NotSupportedYet("scripts")),
        _ => return Err(Problem::UnexpectedFile),
    }
    Ok(())
}
