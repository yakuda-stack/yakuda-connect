use crate::logic::system::shell;

const WRAPPERS: &[&str] = &[
    "env", "gamemoderun", "mangohud", "nice", "ionice", "taskset", "prime-run",
"nohup", "setsid", "exec", "sudo", "pkexec", "stdbuf", "systemd-run",
];
const SHELLS: &[&str] = &["bash", "sh", "zsh"];

pub fn suggest(cmd: &str) -> String {
    let tokens = split(cmd);
    if tokens.iter().any(|token| token == "-applaunch") {
        return String::new();
    }
    if let Some(id) = flatpak_id(&tokens) {
        return format!("flatpak kill {}", quote(&id));
    }
    let name = program_name(&tokens);
    if name.is_empty() {
        return String::new();
    }
    format!("pkill -f {}", quote(&name))
}

pub fn program(cmd: &str) -> String {
    let tokens = split(cmd);
    flatpak_id(&tokens).unwrap_or_else(|| program_name(&tokens))
}

pub fn arguments(cmd: &str) -> Vec<String> {
    split(cmd).into_iter().skip_while(|token| is_prefix(token)).skip(1).collect()
}

pub fn flatpak(cmd: &str) -> Option<String> {
    flatpak_id(&split(cmd))
}

fn flatpak_id(tokens: &[String]) -> Option<String> {
    if !tokens.first().is_some_and(|first| base(first) == "flatpak") {
        return None;
    }
    let run = tokens.iter().position(|token| token == "run")?;
    tokens[run + 1..].iter().find(|token| !token.starts_with('-')).cloned()
}

fn program_name(tokens: &[String]) -> String {
    let Some(i) = tokens.iter().position(|token| !is_prefix(token)) else {
        return String::new();
    };
    let first = base(&tokens[i]);
    if SHELLS.contains(&first)
        && let Some(flag) = tokens[i + 1..].iter().position(|token| token == "-c")
        {
            return tokens
            .get(i + flag + 2)
            .map(|inner| program_name(&split(inner)))
            .unwrap_or_default();
        }
        first.to_string()
}

fn is_prefix(token: &str) -> bool {
    token.starts_with('-') || is_env_assign(token) || WRAPPERS.contains(&base(token))
}

fn is_env_assign(token: &str) -> bool {
    token.split_once('=').is_some_and(|(key, _)| {
        !key.is_empty()
        && !key.starts_with(|c: char| c.is_ascii_digit())
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn base(token: &str) -> &str {
    let trimmed = token.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

fn split(cmd: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in cmd.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => current.push(c),
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            None => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn quote(text: &str) -> String {
    shell::quote_if_needed(text)
}
