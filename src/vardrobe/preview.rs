//! Shows a piece alive. It runs code from any project, so it is shut in.

use std::collections::BTreeSet;

use super::{Piece, Stage};

/// Nothing gets in or out. The code runs in a place of its own, without the
/// session of the person who looks at it, and without a network.
pub const POLICY: &str = "sandbox allow-scripts; default-src 'none'; style-src 'unsafe-inline'; \
    script-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; \
    base-uri 'none'; form-action 'none'; frame-ancestors 'self'";

const PAGE: &str = include_str!("preview.html");

/// A page with nothing but the piece. A small one is made to fit its frame.
pub fn preview(piece: &Piece, stage: Stage, is_small: bool) -> String {
    let (ground, ink) = match stage {
        Stage::Light => ("#f6f7f8", "#16181d"),
        Stage::Dark => ("#14161a", "#eceef2"),
    };
    // From the end of the page to its beginning, so that no code is taken for a marker.
    PAGE.replacen("%title%", &format!("No. {}", piece.card.number), 1)
        .replacen("%stage%", stage.as_str(), 1)
        .replacen("%ground%", ground, 1)
        .replacen("%ink%", ink, 1)
        .replacen("%size%", if is_small { "small" } else { "large" }, 1)
        .replacen("%js%", &piece.js.replace("</script", "<\\/script"), 1)
        .replacen("%html%", &piece.html, 1)
        .replacen("%css%", &piece.css.replace("</style", "<\\/style"), 1)
}

/// Letters of `data:` pictures in an old format that are not worth a word.
const FEW: usize = 8_000;

/// How many letters the code spends on pictures that AVIF or JPEG XL would make
/// much smaller.
fn heavy_pictures(code: &str) -> usize {
    code.split("data:image/")
        .skip(1)
        .filter(|rest| ["png", "jpeg", "jpg", "gif", "webp"].iter().any(|kind| rest.starts_with(kind)))
        .map(|rest| rest.find(['"', '\'', ')', '`', ' ', '<']).unwrap_or(rest.len()))
        .sum()
}

/// What will not work in the preview or is too heavy, for the AI that made it.
pub fn doubts(piece: &Piece) -> Vec<String> {
    let mut doubts = Vec::new();
    let all = [&piece.html, &piece.css, &piece.js];
    let outside = ["url(http", "url(\"http", "url('http", "src=\"http", "src='http", "@import", "<link"];
    let found: Vec<_> =
        outside.iter().filter(|part| all.iter().any(|text| text.contains(**part))).copied().collect();
    if !found.is_empty() {
        doubts.push(format!(
            "The preview has no network, so what these load will be missing: {}. Put it in as `data:`, or \
             do without it.",
            found.join(", ")
        ));
    }
    let heavy: usize = all.iter().map(|text| heavy_pictures(text)).sum();
    if heavy > FEW {
        doubts.push(format!(
            "The pictures in its code take {} KB. Make them AVIF or JPEG XL, no larger than they are shown, \
             and send that part again with the same `number`.",
            heavy.div_ceil(1024)
        ));
    }
    let classes: BTreeSet<&str> = piece
        .html
        .split("class=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"'))
        .flat_map(|(names, _)| names.split_whitespace())
        .collect();
    // Characters like the colon in `hover:underline` are written with a backslash.
    let css = piece.css.replace('\\', "");
    let bare: Vec<_> = classes
        .iter()
        .filter(|name| !css.contains(&format!(".{name}")) && !piece.js.contains(*name))
        .copied()
        .collect();
    if bare.len() > 3 && bare.len() * 2 > classes.len() {
        let shown: Vec<_> = bare.iter().take(8).copied().collect();
        doubts.push(format!(
            "The CSS says nothing about {} of {} classes, such as {}. Write the rules out, or the preview \
             looks bare.",
            bare.len(),
            classes.len(),
            shown.join(", ")
        ));
    }
    doubts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vardrobe::{PieceCard, PieceKind};

    fn piece(html: &str, css: &str, js: &str) -> Piece {
        Piece {
            card: PieceCard {
                number: 7,
                name: "Ghost button".into(),
                kind: PieceKind::Button,
                summary: String::new(),
                tags: Vec::new(),
                stage: Stage::Dark,
                runs: true,
                has_picture: false,
                project: (None, "Boat".into()),
                source_path: String::new(),
                uses: 0,
                updated_at: 0,
                who: None,
                via: String::new(),
            },
            how_to: String::new(),
            html: html.into(),
            css: css.into(),
            js: js.into(),
            source_commit: String::new(),
            files: Vec::new(),
            used_in: Vec::new(),
            created_at: 0,
        }
    }

    #[test]
    fn an_ai_hears_what_its_preview_will_lack() {
        let fine = piece(
            r#"<button class="ghost hover:lit">Go</button>"#,
            r".ghost { color: red } .hover\:lit:hover { color: blue }",
            "",
        );
        assert_eq!(doubts(&fine), Vec::<String>::new());
        let bare = piece(
            r#"<button class="flex px-4 py-2 rounded-md font-medium"><img src="https://a.org/x.png"></button>"#,
            "",
            "",
        );
        let doubts = doubts(&bare);
        assert!(doubts[0].contains("no network") && doubts[1].contains("5 of 5 classes"), "{doubts:?}");
    }

    #[test]
    fn an_ai_hears_that_its_pictures_are_heavy() {
        let with = |kind: &str, letters: usize| {
            let data = "A".repeat(letters);
            doubts(&piece(&format!(r#"<img src="data:image/{kind};base64,{data}">"#), "", ""))
        };
        assert!(with("png", 20_000)[0].contains("take 20 KB"), "{:?}", with("png", 20_000));
        assert_eq!(with("png", 500), Vec::<String>::new());
        assert_eq!(with("avif", 20_000), Vec::<String>::new());
    }

    #[test]
    fn code_in_a_preview_cannot_end_its_element() {
        let page = preview(&piece("<b>x</b>", "a{}", "x = '</script>'"), Stage::Dark, false);
        assert!(page.contains(r"x = '<\/script>'") && page.contains("color-scheme: dark"), "{page}");
        assert_eq!(page.matches("</script>").count(), 2);
    }
}
