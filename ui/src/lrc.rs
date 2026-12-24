//! Lecture du format LRC : `[mm:ss.xx] paroles`.

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn parse(source: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for raw in source.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        // Une ligne repetee peut porter plusieurs temps.
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(time) = timestamp(tag) else { break };
            times.push(time);
            rest = after.trim_start();
        }
        let text = without_word_tags(rest);
        lines.extend(times.into_iter().map(|start| Line {
            start,
            end: start,
            text: text.clone(),
        }));
    }
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    for i in 0..lines.len() {
        lines[i].end = lines.get(i + 1).map_or(lines[i].start + 5000.0, |n| n.start);
    }
    lines
}

/// L'inverse de `parse`.
pub fn write<'a>(lines: impl Iterator<Item = (f64, &'a str)>) -> String {
    let line = |(start, text): (f64, &str)| {
        let hundredths = (start.max(0.0) / 10.0).round() as u64;
        format!("[{:02}:{:02}.{:02}] {text}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100)
    };
    lines.map(line).collect::<Vec<_>>().join("\n")
}

fn timestamp(tag: &str) -> Option<f64> {
    let (minutes, seconds) = tag.split_once(':')?;
    let minutes: f64 = minutes.parse().ok()?;
    let seconds: f64 = seconds.parse().ok()?;
    Some((minutes * 60.0 + seconds) * 1000.0)
}

fn without_word_tags(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else { break };
        if timestamp(&rest[open + 1..open + close]).is_some() {
            out.push_str(&rest[..open]);
        } else {
            out.push_str(&rest[..=open + close]);
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ligne en cours, `None` avant la premiere.
pub fn active(lines: &[Line], position: f64) -> Option<usize> {
    lines.partition_point(|l| l.start <= position).checked_sub(1)
}

/// Avancement dans la ligne, de 0 a 1. Une longue pause instrumentale ne doit
/// pas ralentir le balayage, d'ou une duree maximale liee au texte.
pub fn progress(line: &Line, position: f64) -> f64 {
    let sung = 900.0 + line.text.chars().count() as f64 * 130.0;
    let length = (line.end - line.start).min(sung).max(1.0);
    ((position - line.start) / length).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_et_trie() {
        let l = parse("[ar:X]\n[00:10.50] deux\n[00:01.00][00:20.00] un\n[00:15.00]");
        let texts: Vec<_> = l.iter().map(|l| (l.start, l.text.as_str())).collect();
        assert_eq!(texts, [(1000.0, "un"), (10500.0, "deux"), (15000.0, ""), (20000.0, "un")]);
        assert_eq!(l[0].end, 10500.0);
    }

    #[test]
    fn mots_horodates() {
        assert_eq!(parse("[00:01.00] <00:01.00> salut <00:02.00> toi <3>")[0].text, "salut toi <3>");
    }

    #[test]
    fn ligne_active() {
        let l = parse("[00:01.00] a\n[00:03.00] b");
        assert_eq!(active(&l, 0.0), None);
        assert_eq!(active(&l, 1000.0), Some(0));
        assert_eq!(active(&l, 9000.0), Some(1));
        assert_eq!(progress(&l[0], 99999.0), 1.0);
    }
}
