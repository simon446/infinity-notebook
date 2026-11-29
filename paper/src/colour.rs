//! Code in colour: what in a block of code is a word of the language, a
//! string, a number, a name being given, a remark. Not a parser of any
//! language: one reader for all of them, told for each which its words are
//! and how its strings and remarks are written. That is enough to colour
//! code as it is usually coloured, and it is the same everywhere.

use crate::draw::Ink;

struct Language {
    /// words of the language (and what is built into it), in the red of code
    words: &'static [&'static str],
    /// words that are values (true, null), in the blue of numbers
    values: &'static [&'static str],
    /// words after which a name is being given (def, class, fn)
    naming: &'static [&'static str],
    /// what starts a remark that goes to the end of the line
    remark: &'static [&'static str],
    /// what starts and ends a remark that may go over several lines
    long_remark: Option<(&'static str, &'static str)>,
    /// what strings are in between (the longest first)
    quotes: &'static [&'static str],
    /// whether a name with a capital first letter is that of a kind of thing
    capitals: bool,
}

const PYTHON: Language = Language {
    words: &["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match", "case", "print", "len", "range", "sorted", "sum", "min", "max", "abs", "round", "int", "float", "str", "list", "dict", "set", "tuple", "bool", "enumerate", "zip", "map", "filter", "open", "isinstance", "type", "super", "self"],
    values: &["True", "False", "None"],
    naming: &["def", "class"],
    remark: &["#"],
    long_remark: None,
    quotes: &["\"\"\"", "'''", "\"", "'"],
    capitals: false,
};
const JAVASCRIPT: Language = Language {
    words: &["async", "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "export", "extends", "finally", "for", "from", "function", "if", "import", "in", "instanceof", "let", "new", "of", "return", "static", "super", "switch", "this", "throw", "try", "typeof", "var", "void", "while", "with", "yield", "interface", "type", "enum", "implements", "public", "private", "protected", "readonly", "as", "console", "document", "window", "Math", "JSON", "Object", "Array", "Promise", "Map", "Set"],
    values: &["true", "false", "null", "undefined", "NaN", "Infinity"],
    naming: &["function", "class", "interface", "type", "enum"],
    remark: &["//"],
    long_remark: Some(("/*", "*/")),
    quotes: &["`", "\"", "'"],
    capitals: false,
};
const RUST: Language = Language {
    words: &["as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use", "where", "while", "println", "print", "format", "vec", "panic", "assert", "assert_eq"],
    values: &["true", "false", "None", "Some", "Ok", "Err"],
    naming: &["fn", "struct", "enum", "trait", "mod", "type", "impl"],
    remark: &["//"],
    long_remark: Some(("/*", "*/")),
    quotes: &["\""],
    capitals: true,
};
const C_LIKE: Language = Language {
    words: &["abstract", "auto", "bool", "break", "case", "catch", "char", "class", "const", "continue", "default", "defer", "do", "double", "else", "enum", "extends", "extern", "final", "finally", "float", "for", "func", "go", "goto", "if", "implements", "import", "inline", "int", "interface", "long", "namespace", "new", "operator", "override", "package", "private", "protected", "public", "return", "short", "signed", "sizeof", "static", "struct", "switch", "template", "this", "throw", "throws", "try", "typedef", "union", "unsigned", "using", "var", "virtual", "void", "volatile", "while", "let", "fun", "val", "when", "string", "map", "chan", "range", "type", "include", "define"],
    values: &["true", "false", "null", "nil", "NULL", "nullptr"],
    naming: &["class", "struct", "interface", "enum", "func", "fun", "namespace", "type"],
    remark: &["//"],
    long_remark: Some(("/*", "*/")),
    quotes: &["\"", "'"],
    capitals: true,
};
const SHELL: Language = Language {
    words: &["if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "in", "function", "return", "exit", "export", "local", "readonly", "set", "unset", "echo", "cd", "ls", "cat", "grep", "sed", "awk", "curl", "git", "npm", "cargo", "sudo", "mkdir", "rm", "cp", "mv", "source"],
    values: &["true", "false"],
    naming: &["function"],
    remark: &["#"],
    long_remark: None,
    quotes: &["\"", "'"],
    capitals: false,
};
const SQL: Language = Language {
    words: &["select", "from", "where", "and", "or", "not", "insert", "into", "values", "update", "set", "delete", "create", "table", "drop", "alter", "add", "join", "left", "right", "inner", "outer", "on", "as", "group", "by", "order", "having", "limit", "offset", "union", "all", "distinct", "primary", "key", "foreign", "references", "index", "in", "is", "like", "between", "case", "when", "then", "else", "end", "count", "sum", "avg", "min", "max", "SELECT", "FROM", "WHERE", "AND", "OR", "NOT", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE", "TABLE", "DROP", "ALTER", "ADD", "JOIN", "LEFT", "RIGHT", "INNER", "OUTER", "ON", "AS", "GROUP", "BY", "ORDER", "HAVING", "LIMIT", "OFFSET", "UNION", "ALL", "DISTINCT", "PRIMARY", "KEY", "FOREIGN", "REFERENCES", "INDEX", "IN", "IS", "LIKE", "BETWEEN", "CASE", "WHEN", "THEN", "ELSE", "END", "COUNT", "SUM", "AVG", "MIN", "MAX"],
    values: &["null", "NULL", "true", "false", "TRUE", "FALSE"],
    naming: &[],
    remark: &["--"],
    long_remark: Some(("/*", "*/")),
    quotes: &["'", "\""],
    capitals: false,
};
/// Data that is names and what they are (JSON, YAML, TOML): a name before a colon or an equals sign is brown.
const DATA: Language = Language { words: &[], values: &["true", "false", "null", "yes", "no"], naming: &[], remark: &["#"], long_remark: None, quotes: &["\"", "'"], capitals: false };

fn language(name: &str) -> Option<(&'static Language, bool)> {
    Some(match name.split_whitespace().next()?.to_ascii_lowercase().as_str() {
        "python" | "py" | "python3" | "micropython" => (&PYTHON, false),
        "javascript" | "js" | "jsx" | "typescript" | "ts" | "tsx" | "mjs" | "node" => (&JAVASCRIPT, false),
        "rust" | "rs" => (&RUST, false),
        "c" | "cpp" | "c++" | "h" | "hpp" | "java" | "go" | "golang" | "csharp" | "cs" | "c#" | "swift" | "kotlin" | "kt" | "scala" | "dart" | "php" => (&C_LIKE, false),
        "bash" | "sh" | "shell" | "zsh" | "console" | "fish" => (&SHELL, false),
        "sql" | "sqlite" | "postgres" | "postgresql" | "mysql" => (&SQL, false),
        "json" | "json5" | "jsonc" | "yaml" | "yml" | "toml" | "ini" => (&DATA, true),
        _ => return None,
    })
}

/// The ink of each character of `code`, written in `language` (as the
/// block names it); nothing where the language is not one that is known:
/// the code is then all in the page's ink.
pub fn of(code: &str, language_name: &str) -> Vec<Ink> {
    let characters: Vec<char> = code.chars().collect();
    let mut inks = vec![Ink::Ink; characters.len()];
    let name = language_name.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if name == "diff" || name == "patch" {
        // What was added is green, what was taken away red, and where in the file it is blue.
        let mut at = 0;
        for line in code.split_inclusive('\n') {
            let long = line.chars().count();
            let ink = if line.starts_with("@@") { Ink::Worked } else if line.starts_with('+') { Ink::Green } else if line.starts_with('-') { Ink::Wrong } else { Ink::Ink };
            inks[at..at + long].fill(ink);
            at += long;
        }
        return inks;
    }
    let Some((language, data)) = language(&name) else { return inks };
    let starts = |index: usize, with: &str| characters[index..].iter().take(with.chars().count()).copied().eq(with.chars());
    let word = |character: char| character.is_alphanumeric() || character == '_';
    let mut index = 0;
    let mut naming = false;
    while index < characters.len() {
        let character = characters[index];
        // a remark, to the end of the line or to where it ends
        if let Some(mark) = language.remark.iter().find(|mark| starts(index, mark)) {
            let _ = mark;
            let end = characters[index..].iter().position(|other| *other == '\n').map_or(characters.len(), |length| index + length);
            inks[index..end].fill(Ink::Faded);
            index = end;
            continue;
        }
        if let Some((open, close)) = language.long_remark {
            if starts(index, open) {
                let mut end = index + open.chars().count();
                while end < characters.len() && !starts(end, close) {
                    end += 1;
                }
                end = (end + close.chars().count()).min(characters.len());
                inks[index..end].fill(Ink::Faded);
                index = end;
                continue;
            }
        }
        // a string, to the quote that ends it (one in three quotes, or in backticks, may go over lines)
        if let Some(quote) = language.quotes.iter().find(|quote| starts(index, quote)) {
            let long = quote.chars().count();
            let many = long > 1 || *quote == "`";
            let mut end = index + long;
            while end < characters.len() && !starts(end, quote) && (many || characters[end] != '\n') {
                end += if characters[end] == '\\' { 2 } else { 1 };
            }
            end = (end + long).min(characters.len());
            // (in data, a string before a colon is a name)
            let mut after = end;
            while after < characters.len() && characters[after] == ' ' {
                after += 1;
            }
            let ink = if data && characters.get(after) == Some(&':') { Ink::Brown } else { Ink::Green };
            inks[index..end].fill(ink);
            index = end;
            naming = false;
            continue;
        }
        // a number
        if character.is_ascii_digit() && (index == 0 || !word(characters[index - 1])) {
            let mut end = index;
            while end < characters.len() && (characters[end].is_alphanumeric() || characters[end] == '.' || characters[end] == '_') {
                end += 1;
            }
            inks[index..end].fill(Ink::Worked);
            index = end;
            continue;
        }
        // a word
        if character.is_alphabetic() || character == '_' {
            let mut end = index;
            while end < characters.len() && word(characters[end]) {
                end += 1;
            }
            let text: String = characters[index..end].iter().collect();
            let mut after = end;
            while after < characters.len() && characters[after] == ' ' {
                after += 1;
            }
            let ink = if naming {
                Some(Ink::Brown)
            } else if language.values.contains(&text.as_str()) {
                Some(Ink::Worked)
            } else if language.words.contains(&text.as_str()) {
                Some(Ink::Wrong)
            } else if data && matches!(characters.get(after), Some(':') | Some('=')) && characters[..index].iter().rev().take_while(|other| **other != '\n').all(|other| other.is_whitespace() || *other == '-') {
                Some(Ink::Brown)
            } else if language.capitals && character.is_uppercase() && text.chars().any(char::is_lowercase) {
                Some(Ink::Brown)
            } else {
                None
            };
            if let Some(ink) = ink {
                inks[index..end].fill(ink);
            }
            naming = language.naming.contains(&text.as_str());
            index = end;
            continue;
        }
        if !character.is_whitespace() {
            naming = false;
        }
        index += 1;
    }
    inks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inks(code: &str, language: &str) -> Vec<(String, Ink)> {
        // (runs of one ink, for reading)
        let all = of(code, language);
        let mut runs: Vec<(String, Ink)> = Vec::new();
        for (character, ink) in code.chars().zip(all) {
            match runs.last_mut() {
                Some((text, last)) if *last == ink => text.push(character),
                _ => runs.push((character.to_string(), ink)),
            }
        }
        runs
    }

    #[test]
    fn python() {
        let runs = inks("def area(r):  # round\n    return 3.14 * r \"\"\"doc\nmore\"\"\"\n", "python");
        assert!(runs.contains(&("def".into(), Ink::Wrong)));
        assert!(runs.contains(&("area".into(), Ink::Brown)));
        assert!(runs.contains(&("# round".into(), Ink::Faded)));
        assert!(runs.contains(&("3.14".into(), Ink::Worked)));
        assert!(runs.contains(&("\"\"\"doc\nmore\"\"\"".into(), Ink::Green)));
    }

    #[test]
    fn a_diff_and_what_is_not_known() {
        assert_eq!(inks("- old\n+ new\n", "diff"), [("- old\n".into(), Ink::Wrong), ("+ new\n".into(), Ink::Green)]);
        assert_eq!(inks("anything at all", "brainfog"), [("anything at all".into(), Ink::Ink)]);
        assert_eq!(of("", "python").len(), 0);
    }

    #[test]
    fn names_in_data() {
        let runs = inks("{\"name\": \"Ada\", \"age\": 36, \"ok\": true}", "json");
        assert!(runs.contains(&("\"name\"".into(), Ink::Brown)));
        assert!(runs.contains(&("\"Ada\"".into(), Ink::Green)));
        assert!(runs.contains(&("36".into(), Ink::Worked)));
        assert!(runs.contains(&("true".into(), Ink::Worked)));
    }
}
