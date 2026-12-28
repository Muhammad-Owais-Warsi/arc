const SHOWN_NAMESPACES: &[&str] = &[
    "arc",
    "agent",
    "env",
    "settings",
    "file_panel",
    "request",
    "tabs",
    "stress",
    "git",
    "theme",
    "feedback",
];

const HIDDEN_ACTIONS: &[&str] = &[
    "arc::FinishSetup",
    "arc::RestartToUpdate",
    "agent::AllowOnce",
    "agent::AllowAlways",
    "agent::Reject",
    "command_palette::Toggle",
    "arc::ReloadVariables",
    "arc::OpenFolderVariables",
];

const WORD_START_BONUS: i64 = 8;
const CONSECUTIVE_BONUS: i64 = 5;
const LEADING_BONUS: i64 = 3;
const LARGEST_GAP_PENALTY: i64 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub score: i64,
    pub positions: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ranked {
    pub index: usize,
    pub positions: Vec<usize>,
}

pub fn is_shown(action_name: &str) -> bool {
    let namespace = action_name.split("::").next().unwrap_or_default();
    SHOWN_NAMESPACES.contains(&namespace) && !HIDDEN_ACTIONS.contains(&action_name)
}

pub fn humanize(action_name: &str) -> String {
    match action_name.rsplit_once("::") {
        Some((namespace, name)) => format!("{}: {}", namespace.replace('_', " "), words(name)),
        None => words(action_name),
    }
}

fn words(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 8);
    for (at, &letter) in chars.iter().enumerate() {
        if letter == '_' {
            out.push(' ');
            continue;
        }
        if at > 0 && letter.is_uppercase() && starts_word(&chars, at) && !out.ends_with(' ') {
            out.push(' ');
        }
        out.extend(letter.to_lowercase());
    }
    out
}

fn starts_word(chars: &[char], at: usize) -> bool {
    let before = chars[at - 1];
    let after = chars.get(at + 1).copied();
    before.is_lowercase()
        || before.is_ascii_digit()
        || (before.is_uppercase() && after.is_some_and(char::is_lowercase))
}

pub fn fuzzy_match(query: &str, candidate: &str) -> Option<Match> {
    let wanted: Vec<char> = query
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if wanted.is_empty() {
        return Some(Match {
            score: 0,
            positions: Vec::new(),
        });
    }
    let letters: Vec<(usize, char)> = candidate
        .char_indices()
        .map(|(at, letter)| (at, letter.to_lowercase().next().unwrap_or(letter)))
        .collect();
    let width = letters.len();
    let mut best: Vec<Vec<Option<(i64, usize)>>> = vec![vec![None; width]; wanted.len()];
    for (step, &needed) in wanted.iter().enumerate() {
        for column in 0..width {
            if letters[column].1 != needed {
                continue;
            }
            let bonus = letter_bonus(&letters, column);
            if step == 0 {
                best[0][column] = Some((bonus, usize::MAX));
                continue;
            }
            best[step][column] = (0..column)
                .filter_map(|previous| {
                    best[step - 1][previous].map(|(score, _)| {
                        (score + bonus + link(previous, column), previous)
                    })
                })
                .max_by_key(|(score, _)| *score);
        }
    }
    let last = wanted.len() - 1;
    let (end, (score, _)) = best[last]
        .iter()
        .enumerate()
        .filter_map(|(column, cell)| cell.map(|cell| (column, cell)))
        .max_by_key(|(_, (score, _))| *score)?;
    let mut columns = vec![end];
    let mut column = end;
    for step in (1..=last).rev() {
        column = best[step][column]?.1;
        columns.push(column);
    }
    columns.reverse();
    Some(Match {
        score,
        positions: columns.into_iter().map(|column| letters[column].0).collect(),
    })
}

fn letter_bonus(letters: &[(usize, char)], column: usize) -> i64 {
    let at_word_start = column == 0 || matches!(letters[column - 1].1, ' ' | ':' | '_' | '-');
    let mut bonus = 1;
    if at_word_start {
        bonus += WORD_START_BONUS;
    }
    if column == 0 {
        bonus += LEADING_BONUS;
    }
    bonus
}

fn link(previous: usize, column: usize) -> i64 {
    let gap = (column - previous - 1) as i64;
    if gap == 0 {
        CONSECUTIVE_BONUS
    } else {
        -gap.min(LARGEST_GAP_PENALTY)
    }
}

pub fn rank(query: &str, names: &[String], recent: &[String]) -> Vec<Ranked> {
    let recency = |name: &str| recent.iter().position(|used| used == name).unwrap_or(usize::MAX);
    if query.trim().is_empty() {
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_by(|&a, &b| {
            recency(&names[a])
                .cmp(&recency(&names[b]))
                .then_with(|| names[a].cmp(&names[b]))
        });
        return order
            .into_iter()
            .map(|index| Ranked {
                index,
                positions: Vec::new(),
            })
            .collect();
    }
    let mut found: Vec<(usize, Match)> = names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| fuzzy_match(query, name).map(|found| (index, found)))
        .collect();
    found.sort_by(|(a, first), (b, second)| {
        second
            .score
            .cmp(&first.score)
            .then_with(|| recency(&names[*a]).cmp(&recency(&names[*b])))
            .then_with(|| names[*a].cmp(&names[*b]))
    });
    found
        .into_iter()
        .map(|(index, found)| Ranked {
            index,
            positions: found.positions,
        })
        .collect()
}

pub fn remember(recent: &mut Vec<String>, name: &str, limit: usize) {
    recent.retain(|used| used != name);
    recent.insert(0, name.to_string());
    recent.truncate(limit);
}
