//! Les stickers de Lagon : un petit vinyle et ses humeurs, en SVG anime.

use leptos::prelude::*;

use crate::i18n::txt;

pub const STICKERS: [(&str, &str); 12] = [
    ("salut", "Salut"),
    ("coeur", "J'adore"),
    ("mdr", "Mort de rire"),
    ("danse", "Ça danse"),
    ("feu", "C'est du feu"),
    ("cool", "Tranquille"),
    ("gg", "Bien joué"),
    ("fete", "C'est la fête"),
    ("choc", "Quoi ?!"),
    ("dodo", "Dodo"),
    ("triste", "Triste"),
    ("colere", "En colère"),
];

const DOTS: &str = "<circle cx='49' cy='58' r='4' fill='#15181b'/><circle cx='71' cy='58' r='4' fill='#15181b'/><circle cx='50.500' cy='56.500' r='1.300' fill='#fff'/><circle cx='72.500' cy='56.500' r='1.300' fill='#fff'/>";
const SMILE: &str = "<path d='M51 68q9 9 18 0' fill='none' stroke='#15181b' stroke-width='3.200' stroke-linecap='round'/>";
const CHEEKS: &str = "<circle cx='42' cy='67' r='3.600' fill='#ff6b6b' opacity='.45'/><circle cx='78' cy='67' r='3.600' fill='#ff6b6b' opacity='.45'/>";
const HEART: &str = "M0 3.500C-3-3-10-1-10 4.500-10 10-3 14 0 17 3 14 10 10 10 4.500 10-1 3-3 0 3.500Z";

/// Disque, couleur de l'etiquette, visage ; `back` et `front` : ce qui l'entoure.
fn vinyl(color: &str, face: &str, back: &str, front: &str, class: &str) -> String {
    format!(
        "<svg viewBox='4 0 112 112' aria-hidden='true'><g stroke='none' fill='none'>{back}<g class='st {class}'>\
         <circle cx='60' cy='62' r='43' fill='#15181b' stroke='#f4f2ec' stroke-width='3'/>\
         <g stroke='#30373d' stroke-width='1.300'><circle cx='60' cy='62' r='39.500'/><circle cx='60' cy='62' r='36'/></g>\
         <path d='M26 45a38 38 0 0 1 18-17M94 79a38 38 0 0 1-18 17' stroke='#fff' stroke-width='3' stroke-linecap='round' opacity='.28'/>\
         <circle cx='60' cy='62' r='32' fill='{color}'/><path d='M34 50a29 29 0 0 1 17-15' stroke='#fff' stroke-width='3' stroke-linecap='round' opacity='.45'/>\
         {face}</g>{front}</g></svg>"
    )
}

fn drawing(name: &str) -> Option<String> {
    let smile = format!("{DOTS}{SMILE}{CHEEKS}");
    let svg = match name {
        "salut" => vinyl("#ffd166", &smile, "",
            "<g class='st st-wave'><path d='M92 48 104 32' stroke='#15181b' stroke-width='7' stroke-linecap='round'/><circle cx='106' cy='26' r='8.500' fill='#ffd166'/><path d='M101 20v-8M106 18V9M111 20v-8' stroke='#ffd166' stroke-width='4.500' stroke-linecap='round'/></g>", "st-tilt"),
        "coeur" => vinyl("#ff8fab",
            &format!("<g fill='#d90429'><path class='st st-beat' d='{HEART}' transform='translate(48 51) scale(.8)'/><path class='st st-beat' d='{HEART}' transform='translate(72 51) scale(.8)'/></g><path d='M50 70q10 12 20 0Z' fill='#15181b'/>"),
            "", &format!("<g fill='#ff4d6d'><g class='st st-up'><path d='{HEART}' transform='translate(18 26) scale(.75)'/></g><g class='st st-up late'><path d='{HEART}' transform='translate(103 22)'/></g><g class='st st-up later'><path d='{HEART}' transform='translate(108 70) scale(.55)'/></g></g>"), "st-beat"),
        "mdr" => vinyl("#ffd166",
            "<path d='M43 59q5-7 11 0M66 59q5-7 11 0' stroke='#15181b' stroke-width='3.400' stroke-linecap='round'/><path d='M46 66h28q-2 17-14 17T46 66Z' fill='#15181b'/><path d='M52 78q8-6 16 0-3 5-8 5t-8-5Z' fill='#ff6b6b'/>",
            "", "<g fill='#4cc9f0'><path class='st st-drip' d='M27 60q-10 9-5 15 7 4 9-3 1-6-4-12Z'/><path class='st st-drip late' d='M93 60q10 9 5 15-7 4-9-3-1-6 4-12Z'/></g>", "st-shake"),
        "danse" => vinyl("#9b8cff", &format!("<path d='M44 58q5-6 10 0M66 58q5-6 10 0' stroke='#15181b' stroke-width='3.400' stroke-linecap='round'/>{SMILE}{CHEEKS}<path d='M20 60a40 40 0 0 1 80 0' stroke='#f4f2ec' stroke-width='6'/><rect x='12' y='54' width='14' height='25' rx='7' fill='#ff5d8f'/><rect x='94' y='54' width='14' height='25' rx='7' fill='#ff5d8f'/>"),
            "", "<g fill='#ffd166'><path class='st st-up' d='M10 34V16l12-3v17a5 4 0 1 1-3-4v-8l-6 2v14a5 4 0 1 1-3 0Z'/><path class='st st-up late' d='M104 36V20h3q1 5 6 7-3 1-6-1v11a5 4 0 1 1-3-1Z'/></g>", "st-sway"),
        "feu" => vinyl("#ff9f1c", "<path d='m43 52 11 4M77 52l-11 4' stroke='#15181b' stroke-width='3.200' stroke-linecap='round'/><circle cx='50' cy='60' r='4' fill='#15181b'/><circle cx='70' cy='60' r='4' fill='#15181b'/><path d='M48 69h24q-3 11-12 11T48 69Z' fill='#15181b'/><path d='M50 69h20v3H50Z' fill='#fff'/>",
            "<g class='st st-flame'><path d='M60 2c5 14 19 16 25 7 1 11 14 13 21 24 9 14 10 34 0 49-10 17-27 25-46 25S24 99 14 82C4 67 5 47 14 33 21 22 34 20 35 9c6 9 20 7 25-7Z' fill='#f3363d'/></g><g class='st st-flame late'><path d='M60 14c6 10 16 13 22 9 3 9 13 13 17 22 6 13 4 27-3 38-9 13-22 18-36 18S33 96 24 83c-7-11-9-25-3-38 4-9 14-13 17-22 6 4 16 1 22-9Z' fill='#ffb703'/></g>", "", "st-bob"),
        "cool" => vinyl("#4cc9f0", "<g class='st st-drop'><path d='M33 50h54v5q-1 13-12 13-10 0-12-11h-6q-2 11-12 11-11 0-12-13Z' fill='#15181b'/><path d='m40 54 7 9M69 54l7 9' stroke='#fff' stroke-width='2.600' stroke-linecap='round' opacity='.6'/></g><path d='M53 76q9 5 16-3' stroke='#15181b' stroke-width='3.200' stroke-linecap='round'/>", "", "", "st-sway slow"),
        "gg" => vinyl("#80ed99", &smile, "",
            "<g class='st st-thumb'><path d='M84 82h7V66h-7Z' fill='#f4f2ec'/><path d='M91 66q7-5 7-15 7-3 8 5 0 5-2 9h9q5 1 4 6l-3 13q-1 4-6 4H91Z' fill='#ffd166' stroke='#15181b' stroke-width='2.500' stroke-linejoin='round'/></g><g fill='#ffd166'><path class='st st-twinkle' d='m18 14 3 8 8 3-8 3-3 8-3-8-8-3 8-3Z'/><path class='st st-twinkle late' d='m98 10 2 6 6 2-6 2-2 6-2-6-6-2 6-2Z'/></g>", "st-tilt"),
        "fete" => vinyl("#f786aa", &format!("{DOTS}<path d='M49 67h22q-2 13-11 13T49 67Z' fill='#15181b'/>{CHEEKS}"),
            "", "<g class='st st-tilt'><path d='M60 1 77 30q-17 8-34 0Z' fill='#7b5cff'/><path d='m53 14 13 5M47 24l26 7' stroke='#ffd166' stroke-width='3.500'/><circle cx='60' cy='3' r='4.500' fill='#ffd166'/></g><g><rect class='st st-fall' x='14' y='12' width='6' height='9' rx='1.500' fill='#4cc9f0'/><rect class='st st-fall late' x='98' y='8' width='6' height='9' rx='1.500' fill='#80ed99'/><rect class='st st-fall later' x='28' y='4' width='6' height='9' rx='1.500' fill='#ffd166'/><circle class='st st-fall later' cx='88' cy='10' r='3.500' fill='#ff6b6b'/><circle class='st st-fall' cx='108' cy='30' r='3.500' fill='#ffd166'/><circle class='st st-fall late' cx='10' cy='34' r='3.500' fill='#ff6b6b'/></g>", "st-hop"),
        "choc" => vinyl("#a5e6ba", "<circle cx='48' cy='57' r='8' fill='#fff'/><circle cx='72' cy='57' r='8' fill='#fff'/><circle cx='48' cy='57' r='3' fill='#15181b'/><circle cx='72' cy='57' r='3' fill='#15181b'/><path d='m40 44 9-3M80 44l-9-3' stroke='#15181b' stroke-width='3' stroke-linecap='round'/><ellipse class='st st-gasp' cx='60' cy='77' rx='6' ry='8' fill='#15181b'/>",
            "", "<g class='st st-twinkle' stroke='#ffd166' stroke-width='5' stroke-linecap='round'><path d='M60 3v9M27 11l5 8M93 11l-5 8M7 35l8 4M113 35l-8 4'/></g>", "st-hop"),
        "dodo" => vinyl("#7597de", "<path d='M43 58q5 5 11 0M66 58q5 5 11 0' stroke='#15181b' stroke-width='3.200' stroke-linecap='round'/><ellipse class='st st-gasp' cx='60' cy='73' rx='4.500' ry='4' fill='#15181b'/>",
            "", "<g stroke='#f4f2ec' stroke-width='4.500' stroke-linecap='round' stroke-linejoin='round'><path class='st st-up' d='M84 26h12L84 40h12'/><path class='st st-up late' d='M101 8h10l-10 12h10'/></g><path d='M27 34Q38 6 68 17q12 5 14 13-30-9-55 4Z' fill='#3d3a8c'/><path d='M25 37q27-15 59-5' stroke='#f4f2ec' stroke-width='7' stroke-linecap='round'/><circle cx='22' cy='17' r='6' fill='#f4f2ec'/><path d='M27 18q9-6 18-5L32 28Z' fill='#3d3a8c'/>", "st-breathe"),
        "triste" => vinyl("#8ecae6", "<path d='m42 51 9-4M78 51l-9-4' stroke='#15181b' stroke-width='3' stroke-linecap='round'/><circle cx='49' cy='59' r='4.500' fill='#15181b'/><circle cx='71' cy='59' r='4.500' fill='#15181b'/><circle cx='50.500' cy='57' r='1.600' fill='#fff'/><circle cx='72.500' cy='57' r='1.600' fill='#fff'/><path d='M52 78q8-8 16 0' stroke='#15181b' stroke-width='3.200' stroke-linecap='round'/><path class='st st-drip' d='M44 65q-6 8-2 11 5 2 6-3 0-4-4-8Z' fill='#0077b6'/>", "", "", "st-breathe"),
        "colere" => vinyl("#ff6b6b", "<path d='m41 49 13 6M79 49l-13 6' stroke='#15181b' stroke-width='4' stroke-linecap='round'/><circle cx='50' cy='61' r='4' fill='#15181b'/><circle cx='70' cy='61' r='4' fill='#15181b'/><path d='M50 77q10-9 20 0' stroke='#15181b' stroke-width='3.600' stroke-linecap='round'/>",
            "", "<g fill='#f4f2ec'><g class='st st-up'><circle cx='16' cy='26' r='6'/><circle cx='24' cy='21' r='7'/><circle cx='29' cy='28' r='5'/></g><g class='st st-up late'><circle cx='92' cy='27' r='5'/><circle cx='98' cy='20' r='7'/><circle cx='106' cy='26' r='6'/></g></g>", "st-shake"),
        _ => return None,
    };
    Some(svg)
}

#[component]
pub fn Sticker(#[prop(into)] name: String) -> impl IntoView {
    let label = STICKERS.iter().find(|(n, _)| *n == name).map(|(_, l)| txt(l));
    match drawing(&name) {
        Some(svg) => view! { <span class="sticker" role="img" aria-label=label inner_html=svg></span> }.into_any(),
        None => view! { <span class="muted">{txt("Ce sticker existe dans une version plus récente de Lagon")}</span> }.into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tous_dessines() {
        for (name, _) in STICKERS {
            let svg = drawing(name).expect(name);
            assert_eq!(svg.matches("<g").count(), svg.matches("</g>").count(), "{name}");
        }
        assert!(drawing("inconnu").is_none());
    }
}
