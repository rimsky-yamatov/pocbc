//! Lexer for PocketBasic. Identifiers are normalized to upper case.

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Real(f64),
    Str(String),
    Ident(String),
    Const(String),
    Label(String),
    Op(String),
    Colon,
    Newline,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut line = 1u32;
    let mut out: Vec<Token> = Vec::new();
    let mut brace = 0i32;
    let n = chars.len();
    macro_rules! push {
        ($t:expr) => {
            out.push(Token { tok: $t, line })
        };
    }
    while i < n {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => i += 1,
            '\n' => {
                push!(Tok::Newline);
                line += 1;
                i += 1;
            }
            '\'' => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                loop {
                    if i >= n || chars[i] == '\n' {
                        return Err(format!("{}: 構文エラー: 文字列が閉じられていません", line));
                    }
                    let ch = chars[i];
                    if ch == '"' {
                        if i + 1 < n && chars[i + 1] == '"' {
                            s.push('"');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    if ch == '\\' && i + 1 < n {
                        match chars[i + 1] {
                            'n' => { s.push('\n'); i += 2; continue; }
                            't' => { s.push('\t'); i += 2; continue; }
                            '\\' => { s.push('\\'); i += 2; continue; }
                            _ => {}
                        }
                    }
                    s.push(ch);
                    i += 1;
                }
                push!(Tok::Str(s));
            }
            '0'..='9' => {
                let st = i;
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let mut real = false;
                if i + 1 < n && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                    real = true;
                    i += 1;
                    while i < n && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                if i < n && (chars[i] == 'e' || chars[i] == 'E') {
                    let mut j = i + 1;
                    if j < n && (chars[j] == '+' || chars[j] == '-') {
                        j += 1;
                    }
                    if j < n && chars[j].is_ascii_digit() {
                        while j < n && chars[j].is_ascii_digit() {
                            j += 1;
                        }
                        real = true;
                        i = j;
                    }
                }
                let text: String = chars[st..i].iter().collect();
                if real {
                    push!(Tok::Real(text.parse::<f64>().map_err(|_| format!("{}: 構文エラー: 数値が不正です", line))?));
                } else {
                    match text.parse::<i64>() {
                        Ok(v) => push!(Tok::Int(v)),
                        Err(_) => push!(Tok::Real(text.parse::<f64>().unwrap_or(0.0))),
                    }
                }
            }
            '&' => {
                if i + 1 < n && (chars[i + 1] == 'H' || chars[i + 1] == 'h') {
                    let st = i + 2;
                    let mut j = st;
                    while j < n && chars[j].is_ascii_hexdigit() {
                        j += 1;
                    }
                    let t: String = chars[st..j].iter().collect();
                    let v = i64::from_str_radix(&t, 16).map_err(|_| format!("{}: 構文エラー: 16進数が不正です", line))?;
                    push!(Tok::Int(v));
                    i = j;
                } else if i + 1 < n && (chars[i + 1] == 'B' || chars[i + 1] == 'b') {
                    let st = i + 2;
                    let mut j = st;
                    while j < n && (chars[j] == '0' || chars[j] == '1') {
                        j += 1;
                    }
                    let t: String = chars[st..j].iter().collect();
                    let v = i64::from_str_radix(&t, 2).map_err(|_| format!("{}: 構文エラー: 2進数が不正です", line))?;
                    push!(Tok::Int(v));
                    i = j;
                } else {
                    return Err(format!("{}: 構文エラー: 不正な文字 '&'", line));
                }
            }
            '#' | '@' => {
                let st = i + 1;
                let mut j = st;
                while j < n && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j == st {
                    return Err(format!("{}: 構文エラー: '{}' の後に名前が必要です", line, c));
                }
                let name: String = chars[st..j].iter().collect::<String>().to_uppercase();
                push!(if c == '#' { Tok::Const(name) } else { Tok::Label(name) });
                i = j;
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let st = i;
                while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let mut name: String = chars[st..i].iter().collect::<String>().to_uppercase();
                if i < n && (chars[i] == '%' || chars[i] == '$') {
                    name.push(chars[i]);
                    i += 1;
                } else if i < n && chars[i] == '#' {
                    i += 1; // A# == A
                }
                if name == "_" {
                    // line continuation if only blanks/comment remain on the line
                    let mut j = i;
                    while j < n && (chars[j] == ' ' || chars[j] == '\t' || chars[j] == '\r') {
                        j += 1;
                    }
                    if j < n && chars[j] == '\'' {
                        while j < n && chars[j] != '\n' {
                            j += 1;
                        }
                    }
                    if j >= n || chars[j] == '\n' {
                        if j < n {
                            line += 1;
                            j += 1;
                        }
                        i = j;
                        continue;
                    }
                }
                if name == "REM" {
                    let at_start = matches!(out.last().map(|t| &t.tok), None | Some(Tok::Newline) | Some(Tok::Colon));
                    if at_start {
                        while i < n && chars[i] != '\n' {
                            i += 1;
                        }
                        continue;
                    }
                }
                push!(Tok::Ident(name));
            }
            _ => {
                let two: String = if i + 1 < n { chars[i..i + 2].iter().collect() } else { String::new() };
                if ["<<", ">>", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "<>"].contains(&two.as_str()) {
                    let op = if two == "<>" { "!=".to_string() } else { two };
                    push!(Tok::Op(op));
                    i += 2;
                    continue;
                }
                match c {
                    ':' => {
                        if brace > 0 {
                            push!(Tok::Op(":".into()));
                        } else {
                            push!(Tok::Colon);
                        }
                    }
                    '{' => {
                        brace += 1;
                        push!(Tok::Op("{".into()));
                    }
                    '}' => {
                        brace -= 1;
                        push!(Tok::Op("}".into()));
                    }
                    '+' | '-' | '*' | '/' | '(' | ')' | '[' | ']' | ',' | '.' | ';' | '=' | '<' | '>' | '!' => {
                        push!(Tok::Op(c.to_string()));
                    }
                    _ => return Err(format!("{}: 構文エラー: 使えない文字 '{}' があります(日本語は文字列とコメントのみ)", line, c)),
                }
                i += 1;
            }
        }
    }
    push!(Tok::Newline);
    push!(Tok::Eof);
    Ok(out)
}
